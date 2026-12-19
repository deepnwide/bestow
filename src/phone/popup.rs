use super::*;
use std::{
    io::Read,
    process::{Command, Output, Stdio},
    sync::mpsc,
};

fn drain(mut pipe: impl Read + Send + 'static) -> thread::JoinHandle<std::io::Result<Vec<u8>>> {
    thread::spawn(move || {
        let mut data = Vec::new();
        pipe.read_to_end(&mut data)?;
        Ok(data)
    })
}

pub(super) fn race(
    cmd: &mut Command,
    deadline: Instant,
    lang: Lang,
    poll: impl FnOnce() -> Option<Vec<u8>> + Send + 'static,
    accept: impl FnOnce(&[u8]) -> Option<Result<String, String>>,
) -> Result<String, String> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("osascript: {e}"))?;
    // Drain both pipes while waiting so large input cannot block the child.
    let stdout = drain(child.stdout.take().unwrap());
    let stderr = drain(child.stderr.take().unwrap());
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        if let Some(body) = poll() {
            let _ = tx.send(body);
        }
    });
    let mut accept = Some(accept);
    let error = || {
        lang.t("팝업 오류", "Popup error", "ポップアップエラー", "弹窗错误")
            .to_owned()
    };
    let expired = || {
        lang.t(
            "승인 요청이 만료됐습니다",
            "Approval request expired",
            "承認リクエストの期限が切れました",
            "审批请求已过期",
        )
        .to_owned()
    };
    let status = loop {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(expired());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error());
            }
            Ok(None) => {}
        }
        if let Ok(body) = rx.try_recv()
            && let Some(verify) = accept.take()
            && let Some(answer) = verify(&body)
        {
            let _ = child.kill();
            let status = child.wait().map_err(|_| error())?;
            // A local cancellation that completed during verification wins.
            if status.code().is_some() {
                break status;
            }
            return if Instant::now() < deadline {
                answer
            } else {
                Err(expired())
            };
        }
        thread::sleep(Duration::from_millis(20));
    };
    let stdout = stdout.join().map_err(|_| error())?.map_err(|_| error())?;
    let stderr = stderr.join().map_err(|_| error())?.map_err(|_| error())?;
    if Instant::now() >= deadline {
        return Err(expired());
    }
    crate::timed_popup_result(
        lang,
        Output {
            status,
            stdout,
            stderr,
        },
        MAX_TTL as u32,
    )
}
