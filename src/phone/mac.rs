//! All slices are borrowed only for the synchronous native call. Native code
//! checks output capacity and returns the number of bytes actually copied.
use super::*;
use std::ffi::{CString, c_char, c_int, c_void};
use std::ptr::NonNull;

unsafe extern "C" {
    fn bw_create(pid: *const c_char, out: *mut u8, cap: usize) -> *mut c_void;
    fn bw_acquire(pid: *const c_char) -> *mut c_void;
    fn bw_release(key: *mut c_void);
    fn bw_sign(key: *mut c_void, input: *const u8, n: usize, out: *mut u8, cap: usize) -> c_int;
    fn bw_load(out: *mut u8, cap: usize) -> c_int;
    fn bw_save(input: *const u8, n: usize) -> c_int;
    fn bw_delete(pid: *const c_char, peer: c_int) -> c_int;
    fn bw_dialog(
        title: *const c_char,
        body: *const c_char,
        cancel: *const c_char,
        ok: *const c_char,
        qr: *const u8,
        n: usize,
        timeout: u32,
    ) -> c_int;
    fn bw_http(
        url: *const c_char,
        method: *const c_char,
        payload: *const u8,
        n: usize,
        timeout: u32,
        out: *mut u8,
        cap: usize,
        used: *mut usize,
    ) -> c_int;
}

/// One retained, non-exportable Security.framework key per operation.
/// Each retry still signs a new timestamp and nonce. Never cache a signature.
pub struct Signer(NonNull<c_void>);

impl Drop for Signer {
    fn drop(&mut self) {
        // SAFETY: bw_create and bw_acquire transfer one retained SecKeyRef.
        unsafe { bw_release(self.0.as_ptr()) }
    }
}

impl Signer {
    pub fn create(id: &str) -> Option<(Self, String)> {
        let id = CString::new(id).ok()?;
        let mut raw = [0; 65];
        let key = NonNull::new(unsafe { bw_create(id.as_ptr(), raw.as_mut_ptr(), raw.len()) })?;
        Some((Self(key), B64.encode(raw)))
    }

    pub fn acquire(id: &str) -> Option<Self> {
        let id = CString::new(id).ok()?;
        Some(Self(NonNull::new(unsafe { bw_acquire(id.as_ptr()) })?))
    }

    pub fn sign(&self, input: &[u8]) -> Option<String> {
        let mut der = [0; 80];
        let n = unsafe {
            bw_sign(
                self.0.as_ptr(),
                input.as_ptr(),
                input.len(),
                der.as_mut_ptr(),
                der.len(),
            )
        };
        let sig = p256::ecdsa::Signature::from_der(der.get(..n as usize)?).ok()?;
        Some(B64.encode(sig.to_bytes()))
    }
}

// Serialize interactive changes across processes without holding a lock during a request.
pub fn change_lock() -> Option<std::fs::File> {
    use std::os::unix::{fs::OpenOptionsExt, io::AsRawFd};
    let lock = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(crate::github::home()?.join(".bestow-pair.lock"))
        .ok()?;
    if !lock.metadata().ok()?.is_file() {
        return None;
    }
    // SAFETY: the open descriptor stays alive until the returned guard is dropped.
    (unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0).then_some(lock)
}

pub fn load() -> Result<Option<Pair>, ()> {
    let mut raw = [0; 8192];
    let n = unsafe { bw_load(raw.as_mut_ptr(), raw.len()) };
    if n == 0 {
        return Ok(None);
    }
    decode_pair(raw.get(..n as usize).ok_or(())?).map(Some)
}

pub fn decode_pair(raw: &[u8]) -> Result<Pair, ()> {
    let pair: Pair = serde_json::from_slice(raw).map_err(|_| ())?;
    if B64.decode(&pair.id).map_err(|_| ())?.len() != 16 || !pair.confirmed() {
        return Err(());
    }
    Ok(pair)
}

pub fn save(pair: &Pair) -> Option<()> {
    let data = serde_json::to_vec(pair).ok()?;
    decode_pair(&data).ok()?;
    (unsafe { bw_save(data.as_ptr(), data.len()) } == 1).then_some(())
}

pub fn delete(id: &str, peer: bool) -> Option<()> {
    if peer && load().ok()??.id != id {
        return None;
    }
    let id = CString::new(id).ok()?;
    (unsafe { bw_delete(id.as_ptr(), peer.into()) } == 1).then_some(())
}

pub fn dialog(
    lang: Lang,
    title: &str,
    body: &str,
    ok: &str,
    qr: &[u8],
    timeout: u32,
) -> Option<()> {
    let title = CString::new(title).ok()?;
    let body = CString::new(body).ok()?;
    let cancel = CString::new(lang.t("취소", "Cancel", "キャンセル", "取消")).ok()?;
    let ok = CString::new(ok).ok()?;
    (unsafe {
        bw_dialog(
            title.as_ptr(),
            body.as_ptr(),
            cancel.as_ptr(),
            ok.as_ptr(),
            qr.as_ptr(),
            qr.len(),
            timeout,
        )
    } == 1)
        .then_some(())
}

pub fn http(path: &str, method: &str, payload: &[u8], timeout: u32) -> Option<(i32, Vec<u8>)> {
    let url = CString::new(format!("{RELAY}{path}")).ok()?;
    let method = CString::new(method).ok()?;
    let mut raw = vec![0; MAX_BODY];
    let mut n = 0;
    let status = unsafe {
        bw_http(
            url.as_ptr(),
            method.as_ptr(),
            payload.as_ptr(),
            payload.len(),
            timeout,
            raw.as_mut_ptr(),
            raw.len(),
            &mut n,
        )
    };
    raw.truncate(n);
    (status != 0).then_some((status, raw))
}
