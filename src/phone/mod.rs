//! macOS phone approval. There is no runtime option to redirect the relay.
use crate::{
    Lang, Prompt,
    protocol::*,
    provider::{Kind, Request},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use serde::{Deserialize, Serialize};
use std::{
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

mod mac;
mod popup;

const RELAY: &str = "https://bestow.hmm.tips/relay";

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Peer {
    phone_pubkey_b64: String,
    phone_hpke_b64: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    #[serde(default)]
    mutual: bool,
    id: String,
    peer: Peer,
}

impl Pair {
    // A missing, legacy or damaged record is never a reason to probe the relay.
    fn confirmed(&self) -> bool {
        self.mutual
            && self.peer.phone_pubkey_b64 != self.peer.phone_hpke_b64
            && crate::protocol::public(&self.peer.phone_pubkey_b64).is_ok()
            && crate::protocol::public(&self.peer.phone_hpke_b64).is_ok()
    }
}

fn now() -> Option<u64> {
    Some(SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs())
}

type Reply = Option<(i32, Vec<u8>)>;

fn call(key: &mac::Signer, id: &str, message: Message) -> Reply {
    let mut signed = envelope(id, message)?;
    signed.signature_b64 = key.sign(&signed.signing_bytes().ok()?)?;
    dispatch(&signed, mac::http)
}

fn envelope(id: &str, message: Message) -> Option<Signed> {
    Some(Signed {
        v: RELAY_PROTOCOL_VERSION,
        pairing_id: id.into(),
        timestamp: now()?,
        nonce_b64: random_b64::<16>().ok()?,
        message,
        signature_b64: String::new(),
    })
}

fn dispatch(signed: &Signed, send: impl FnOnce(&str, &str, &[u8], u32) -> Reply) -> Reply {
    let id = &signed.pairing_id;
    let (path, method, timeout) = match &signed.message {
        Message::Offer { .. } => ("/pairings".into(), "POST", 10),
        Message::Confirm {
            role: Role::Desktop,
            ..
        } => (format!("/pairings/{id}/confirm"), "POST", 10),
        Message::Status {} => (format!("/pairings/{id}"), "GET", 10),
        Message::Revoke {
            role: Role::Desktop,
        } => (format!("/pairings/{id}"), "DELETE", 10),
        Message::Request { .. } => ("/requests".into(), "POST", u32::from(MAX_WAIT) + 5),
        Message::Poll { request_id, wait } => (
            format!("/requests/{request_id}/response?wait={wait}"),
            "GET",
            u32::from(*wait) + 5,
        ),
        _ => return None,
    };
    let json = serde_json::to_vec(signed).ok()?;
    if json.len() > MAX_BODY {
        return None;
    }
    if method == "POST" {
        return send(&path, method, &json, timeout);
    }
    let header = B64.encode(json);
    if header.len() > 4096 {
        return None;
    }
    send(&path, method, header.as_bytes(), timeout)
}

fn revoke(key: &mac::Signer, id: &str) -> Option<()> {
    let (status, _) = call(
        key,
        id,
        Message::Revoke {
            role: Role::Desktop,
        },
    )?;
    (status == 200).then_some(())
}

fn disconnect(pair: &Pair, revoke_remote: impl FnOnce(&str) -> Option<()>) -> Option<()> {
    if pair.confirmed() {
        revoke_remote(&pair.id)?;
    }
    Some(())
}

fn revoke_saved(id: &str) -> Option<()> {
    revoke(&mac::Signer::acquire(id)?, id)
}

pub fn phone_status(lang: Lang, action: &str) -> Result<(), &'static str> {
    if action == "reset" {
        return manage(lang, false).map(|_| ());
    }
    if action != "list" {
        return Err(lang.t(
            "bestow phone list 또는 bestow phone reset을 사용하세요.",
            "Use bestow phone list or bestow phone reset.",
            "bestow phone list または bestow phone reset を使ってください。",
            "请使用 bestow phone list 或 bestow phone reset。",
        ));
    }
    match mac::load().map_err(|_| keychain_error(lang))? {
        Some(pair) => eprintln!(
            "{} · {}",
            lang.t(
                "연결된 폰",
                "Paired phone",
                "接続中のスマホ",
                "已配对的手机"
            ),
            &pair.id[..6]
        ),
        None => eprintln!(
            "{}",
            lang.t(
                "연결된 폰이 없습니다",
                "No phones connected",
                "接続したスマホはありません",
                "没有已连接的手机"
            )
        ),
    }
    Ok(())
}

fn keychain_error(lang: Lang) -> &'static str {
    lang.t(
        "연결 정보를 열 수 없습니다. Mac 키체인 잠금 상태를 확인하세요.",
        "Cannot access the pairing. Check whether your Mac keychain is locked.",
        "接続情報を開けません。Mac のキーチェーンがロックされていないか確認してください。",
        "无法读取配对信息。请检查 Mac 钥匙串是否已锁定。",
    )
}

pub fn manage(lang: Lang, pairing: bool) -> Result<&'static str, &'static str> {
    let failed = lang.t(
        "폰 연결 설정을 완료하지 못했습니다",
        "Phone setup did not finish",
        "スマホの設定を完了できませんでした",
        "未完成手机设置",
    );
    let _guard = mac::change_lock().ok_or(failed)?;
    let current = mac::load().map_err(|_| keychain_error(lang))?;
    match (pairing, current) {
        (false, None) => Err(lang.t(
            "연결된 폰이 없습니다",
            "No paired phone",
            "接続済みのスマホはありません",
            "没有配对的手机",
        )),
        (false, Some(pair)) => {
            mac::dialog(
                lang,
                "bestow",
                lang.t(
                    "이 컴퓨터와 폰의 연결을 해제할까요?",
                    "Disconnect the phone from this computer?",
                    "このパソコンとの接続を解除しますか？",
                    "要解除与这台电脑 的配对吗？",
                ),
                lang.t("연결 해제", "Disconnect", "解除", "解除配对"),
                &[],
                120,
            )
            .ok_or(failed)?;
            if disconnect(&pair, revoke_saved).is_none() {
                mac::dialog(lang,"bestow",lang.t(
                    "서버에서 해제를 확인하지 못했습니다. 이 컴퓨터에서만 삭제하면 폰에서도 직접 해제해야 합니다.",
                    "The relay did not confirm removal. If you remove this computer's keys, also disconnect on the phone.",
                    "サーバーでの解除を確認できません。このパソコンの鍵を削除する場合はスマホでも解除してください。",
                    "中继未确认解除。若删除此 Mac 的密钥，请同时在手机上解除配对。"),
                    lang.t("이 컴퓨터에서만 삭제","Remove locally","このパソコンからのみ削除","仅在此 Mac 上删除"),&[],120).ok_or(failed)?;
                mac::delete(&pair.id, true).ok_or(failed)?;
                return Ok(lang.t(
                    "컴퓨터에서만 삭제했습니다",
                    "Removed locally only",
                    "このパソコンからのみ削除しました",
                    "仅在此 Mac 上删除了配对",
                ));
            }
            mac::delete(&pair.id, true).ok_or(failed)?;
            Ok(lang.t(
                "연결을 해제했습니다",
                "Phone disconnected",
                "接続を解除しました",
                "已解除配对",
            ))
        }
        (true, old) => {
            let id = random_b64::<16>().map_err(|_| failed)?;
            let (key, desktop) = mac::Signer::create(&id).ok_or(failed)?;
            let mut cancelled = false;
            let next = connect(lang, &id, desktop, &key, old.is_some(), &mut cancelled);
            if cancelled {
                cancel_offer(&key, &id);
                return Err(lang.t(
                    "연결을 취소했습니다",
                    "Pairing cancelled",
                    "接続をキャンセルしました",
                    "已取消配对",
                ));
            }
            if next
                .and_then(|new| replace(old.as_ref(), &new, mac::save, revoke_saved))
                .is_none()
            {
                let _ = revoke(&key, &id);
                let _ = mac::delete(&id, false);
                return Err(failed);
            }
            if let Some(previous) = old
                && mac::delete(&previous.id, false).is_none()
            {
                return Err(lang.t(
                    "폰 교체 완료. 이전 키를 삭제할 수 없습니다.",
                    "Phone replaced. Could not delete the old key.",
                    "スマホを変更しましたが、以前の鍵を削除できません。",
                    "已更换手机，但无法删除旧密钥。",
                ));
            }
            Ok(lang.t(
                "폰을 연결했습니다",
                "Phone paired",
                "接続しました",
                "已配对",
            ))
        }
    }
}

use std::sync::atomic::{AtomicBool, Ordering};
static POLL_FINISHED: AtomicBool = AtomicBool::new(false);
#[unsafe(no_mangle)]
extern "C" fn bw_scan_ready() -> i32 {
    POLL_FINISHED.load(Ordering::Acquire).into()
}

// Only run after both peers have confirmed. Never revoke the previous
// phone on a cancelled scan or a failed keychain write.
fn replace(
    old: Option<&Pair>,
    next: &Pair,
    mut save: impl FnMut(&Pair) -> Option<()>,
    revoke_old: impl FnOnce(&str) -> Option<()>,
) -> Option<()> {
    if !next.confirmed() || old.is_some_and(|p| p.id == next.id) {
        return None;
    }
    save(next)?;
    if let Some(old) = old
        && disconnect(old, revoke_old).is_none()
    {
        save(old)?;
        return None;
    }
    Some(())
}

// Before local confirmation a failed DELETE can only leave a short-lived
// unconfirmed offer. Never wait for the status HTTP timeout on dismissal.
fn cancel_offer(key: &mac::Signer, id: &str) {
    let signed = envelope(
        id,
        Message::Revoke {
            role: Role::Desktop,
        },
    )
    .and_then(|mut e| {
        e.signature_b64 = key.sign(&e.signing_bytes().ok()?)?;
        Some(e)
    });
    let (tx, rx) = std::sync::mpsc::channel();
    if let Some(e) = signed {
        thread::spawn(move || {
            let _ = dispatch(&e, mac::http);
            let _ = tx.send(());
        });
    } else {
        drop(tx);
    }
    let _ = mac::delete(id, false);
    let _ = rx.recv_timeout(Duration::from_millis(350));
}

fn pair_url(offer: &PairingOffer) -> Option<String> {
    let wire = B64.encode(serde_json::to_vec(offer).ok()?);
    let url = format!("https://bestow.hmm.tips/pair#{wire}");
    (url.len() <= 2048).then_some(url)
}

fn connect(
    lang: Lang,
    id: &str,
    desktop: String,
    key: &mac::Signer,
    replacing: bool,
    cancelled: &mut bool,
) -> Option<Pair> {
    let call = |id: &str, message| self::call(key, id, message);
    let offer = PairingOffer {
        v: 2,
        pairing_id: id.into(),
        relay_url: RELAY.into(),
        desktop_pubkey_b64: desktop.clone(),
        host: Some(crate::provider::host_name()),
        confirmation_secret_b64: random_b64::<32>().ok()?,
    };
    let deadline = Instant::now() + Duration::from_secs(600);
    let (201, _) = call(
        id,
        Message::Offer {
            desktop_pubkey_b64: desktop,
        },
    )?
    else {
        return None;
    };
    let qr = pair_url(&offer)?;
    POLL_FINISHED.store(false, Ordering::Release);
    let (stop, stopping) = std::sync::mpsc::channel::<()>();
    let pairing = id.to_owned();
    let poll = thread::spawn(move || {
        let peer = (|| {
            let signing = mac::Signer::acquire(&pairing)?;
            while Instant::now() < deadline
                && matches!(
                    stopping.try_recv(),
                    Err(std::sync::mpsc::TryRecvError::Empty)
                )
            {
                match self::call(&signing, &pairing, Message::Status {}) {
                    Some((200, body)) => return serde_json::from_slice::<Peer>(&body).ok(),
                    Some((204 | 429 | 500..=599, _)) | None => {
                        if !matches!(
                            stopping.recv_timeout(Duration::from_millis(1500)),
                            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                        ) {
                            break;
                        }
                    }
                    _ => break,
                }
            }
            None
        })();
        POLL_FINISHED.store(true, Ordering::Release);
        peer
    });
    let result = mac::dialog(
        lang,
        lang.t(
            "폰으로 QR 코드 스캔",
            "Scan with your phone",
            "スマホで QR コードをスキャン",
            "用手机扫描二维码",
        ),
        lang.t(
            "bestow에서 스캔하세요. 앱이 없다면 기본 카메라로 찍어 설치하세요.",
            "Scan with bestow. To install it, scan with your phone camera.",
            "bestow で読み取ってください。未インストールの場合は標準カメラで読み取れます。",
            "请用 bestow 扫码。尚未安装时，请用手机相机扫码安装。",
        ),
        "",
        qr.as_bytes(),
        480,
    );
    drop(stop);
    if result.is_none() {
        *cancelled = true;
        return None;
    }
    let peer = poll.join().ok()??;
    let code = pair_code(&offer, &peer)?;
    let remaining = deadline
        .checked_duration_since(Instant::now())?
        .as_secs()
        .min(120) as u32;
    if remaining == 0 {
        return None;
    }
    if mac::dialog(
        lang,
        lang.t(
            "여섯 자리 확인",
            "Compare all six digits",
            "6 桁の数字を確認",
            "核对六位数字",
        ),
        &format!(
            "{}\n\n{code}",
            if replacing {
                lang.t(
                    "두 화면의 번호가 같을 때만 확인하세요. 연결하면 이전 폰은 해제됩니다.",
                    "Confirm only if both codes match. This replaces your previous phone.",
                    "番号の一致を確認してください。接続すると以前のスマホは解除されます。",
                    "请核对两端号码。确认后将断开旧手机。",
                )
            } else {
                lang.t(
                    "여섯 자리가 같을 때만 컴퓨터와 폰에서 각각 확인하세요.",
                    "Confirm on both devices only if all six digits match.",
                    "6桁が一致した場合のみ、両方の端末で確認してください。",
                    "仅当六位数字完全一致时才在两台设备上确认。",
                )
            }
        ),
        lang.t(
            "일치함 · 연결",
            "Match and pair",
            "一致して接続",
            "一致并配对",
        ),
        &[],
        remaining,
    )
    .is_none()
    {
        *cancelled = true;
        return None;
    }
    if Instant::now() >= deadline {
        return None;
    }
    let until = deadline.min(Instant::now() + Duration::from_secs(120));
    confirm_peer(&offer, &peer, until, call)?;
    Some(Pair {
        mutual: true,
        id: id.into(),
        peer,
    })
}

// A relay status flag is never evidence of human confirmation. Check the
// other device's signed, role-specific proof against this exact QR session.
fn confirm_peer(
    offer: &PairingOffer,
    peer: &Peer,
    until: Instant,
    mut send: impl FnMut(&str, Message) -> Reply,
) -> Option<()> {
    let id = &offer.pairing_id;
    let phone = &peer.phone_pubkey_b64;
    let hpke = &peer.phone_hpke_b64;
    let mine = confirmation(offer, phone, hpke, Role::Desktop).ok()?;
    let expected = confirmation(offer, phone, hpke, Role::Phone).ok()?;
    while Instant::now() < until {
        match send(id, mine.clone())? {
            (202, _) => thread::sleep(Duration::from_secs(2)),
            (200, body) => {
                let proof: Signed = serde_json::from_slice(&body).ok()?;
                proof.verify(phone).ok()?;
                let t = now()?;
                return (proof.pairing_id == *id
                    && proof.message == expected
                    && proof.timestamp <= t + MAX_SKEW
                    && t <= proof.timestamp + 600 + MAX_SKEW
                    && Instant::now() < until)
                    .then_some(());
            }
            _ => return None,
        }
    }
    None
}

fn pair_code(offer: &PairingOffer, peer: &Peer) -> Option<String> {
    let p = &peer.phone_pubkey_b64;
    let h = &peer.phone_hpke_b64;
    if p == h || p == &offer.desktop_pubkey_b64 || h == &offer.desktop_pubkey_b64 {
        return None;
    }
    confirmation_code(offer, p, h).ok()
}

// The private reply key stays on the caller's thread. Dropping Pending
// invalidates a late response even if the background poll is still in flight.
struct Pending {
    pair: Pair,
    request_id: String,
    expires: u64,
    reply: ReplyKey,
    kind: Kind,
}

impl Pending {
    fn new(req: &Request, pair: Pair) -> Option<(Self, Message)> {
        if !pair.confirmed() {
            return None;
        }
        let request_id = random_b64::<16>().ok()?;
        let expires = now()? + MAX_TTL;
        let (reply, reply_pubkey_b64) = reply_keypair();
        let body = RequestBody {
            cli_version: Some(crate::CLI_VERSION.to_owned()),
            input_type: Some(req.input_type().to_owned()),
            kind: req.kind.as_str().into(),
            id: req.id.clone(),
            question: req.question.clone(),
            command: req.command.clone(),
            caller: req.caller.clone(),
            hidden: req.hidden,
            lang: req.lang.code().into(),
            message: req.message.clone(),
            warning: req.warning.clone(),
            host: req.host.clone(),
            reply_pubkey_b64,
        };
        let info = hpke_info(Direction::Request, &pair.id, &request_id, expires).ok()?;
        let json = serde_json::to_vec(&body).ok()?;
        if json.len() > MAX_BODY {
            return None;
        }
        let ciphertext_b64 = seal(&pair.peer.phone_hpke_b64, &info, &json).ok()?;
        let message = Message::Request {
            request_id: request_id.clone(),
            expires_at: expires,
            ciphertext_b64,
        };
        Some((
            Self {
                pair,
                request_id,
                expires,
                reply,
                kind: req.kind,
            },
            message,
        ))
    }

    // Consume the pending request on the first answer. Invalid data cannot
    // dismiss the local prompt or produce output.
    fn finish(self, raw: &[u8], lang: Lang) -> Option<Result<String, String>> {
        let signed: Signed = serde_json::from_slice(raw).ok()?;
        if signed.pairing_id != self.pair.id || now()? >= self.expires {
            return None;
        }
        signed.verify(&self.pair.peer.phone_pubkey_b64).ok()?;
        let Message::Respond {
            request_id,
            expires_at,
            answer,
        } = signed.message
        else {
            return None;
        };
        if request_id != self.request_id
            || expires_at != self.expires
            || signed.timestamp >= expires_at
        {
            return None;
        }
        match answer {
            Answer::Denied {} => Some(Err(lang
                .t(
                    "폰에서 거부했습니다",
                    "Denied on the phone",
                    "スマホで拒否されました",
                    "已在手机上拒绝",
                )
                .into())),
            Answer::Value { ciphertext_b64 } => {
                let info =
                    hpke_info(Direction::Value, &self.pair.id, &request_id, expires_at).ok()?;
                let plain = open(&self.reply, &info, &ciphertext_b64).ok()?;
                let ResponseBody { value } = serde_json::from_slice(&plain).ok()?;
                if value.is_empty()
                    || now()? >= expires_at
                    || (self.kind == Kind::Askpass && value.contains(['\r', '\n', '\0']))
                {
                    return None;
                }
                Some(Ok(value))
            }
        }
    }
}

// Check only local Keychain state. A request already waiting when the user
// disconnects or replaces a phone must not start another poll.
fn paired_relay(
    selected: &Pair,
    message: Message,
    mut load: impl FnMut() -> Result<Option<Pair>, ()>,
    mut send: impl FnMut(&str, Message) -> Reply,
) -> Option<Vec<u8>> {
    if !selected.confirmed() || load().ok().flatten().as_ref() != Some(selected) {
        return None;
    }
    let id = &selected.id;
    let Message::Request {
        ref request_id,
        expires_at,
        ..
    } = message
    else {
        return None;
    };
    let request_id = request_id.clone();
    match send(id, message) {
        Some((200, answer)) => return Some(answer),
        // An older relay, elapsed wait or lost connection. Only query the
        // original ID. Reposting would risk another push.
        Some((201 | 500..=599, _)) | None => {}
        _ => return None,
    }
    for attempt in 0..5 {
        let wait = expires_at.saturating_sub(now()?).min(u64::from(MAX_WAIT)) as u8;
        if wait == 0 || load().ok().flatten().as_ref() != Some(selected) {
            break;
        }
        let poll = Message::Poll {
            request_id: request_id.clone(),
            wait,
        };
        match send(id, poll) {
            Some((200, body)) => return Some(body),
            Some((204, _)) => continue,
            Some((429, _)) => thread::sleep(Duration::from_secs(5)),
            None | Some((500..=599, _)) => thread::sleep(Duration::from_millis(500 << attempt)),
            _ => break,
        }
    }
    None
}

pub(crate) fn obtain(req: &Request, prompt: &Prompt) -> Option<Result<String, String>> {
    let pair = match mac::load() {
        Ok(pair) => pair?,
        Err(()) => return Some(Err(keychain_error(req.lang).to_owned())),
    };
    // The same deadline covers all local dialogs and the phone, including ad playback.
    let deadline = Instant::now() + Duration::from_secs(MAX_TTL);
    let (pending, message) = Pending::new(req, pair)?;
    let selected = pending.pair.clone();
    let lang = req.lang;
    let mut cmd = crate::timed_popup(
        lang,
        prompt,
        req.input_type() == "credentials",
        MAX_TTL as u32,
    );
    Some(popup::race(
        &mut cmd,
        deadline,
        lang,
        move || {
            let key = mac::Signer::acquire(&selected.id)?;
            paired_relay(&selected, message, mac::load, |id, msg| {
                let creating = matches!(msg, Message::Request { .. });
                let result = call(&key, id, msg);
                if creating && matches!(result, Some((429, _))) {
                    eprintln!(
                        "{}",
                        lang.t(
                            "폰 요청이 많습니다. 잠시 후 다시 시도하세요.",
                            "Too many phone requests. Try again later.",
                            "リクエストが多すぎます。しばらくしてから再試行してください。",
                            "手机请求过多，请稍后重试。"
                        )
                    );
                }
                result
            })
        },
        move |body| {
            if mac::load().ok()?? != pending.pair {
                return None;
            }
            pending.finish(body, lang)
        },
    ))
}

#[cfg(test)]
mod tests;
