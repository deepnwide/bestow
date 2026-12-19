//! External providers require approval before receiving any request.
use crate::recipient;
use crate::{Lang, Prompt, ask};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub const PROTOCOL_VERSION: u32 = 1;
pub const EXIT_DENIED: i32 = 10;
pub const EXIT_TIMEOUT: i32 = 11;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// `bestow <id> | command` or direct delivery
    Pipe,
    /// `bestow` called by sudo / git / ssh
    Askpass,
}

impl Kind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Kind::Pipe => "pipe",
            Kind::Askpass => "askpass",
        }
    }
}

/// Everything a provider needs to show the request to the user.
#[derive(Debug, Clone)]
pub struct Request {
    pub kind: Kind,
    /// `<id>` for `Kind::Pipe`.
    pub id: Option<String>,
    /// The caller's prompt for `Kind::Askpass`, e.g. "Password:".
    pub question: Option<String>,
    /// The command line the agent ran.
    pub command: String,
    /// Program asking, for `Kind::Askpass` (e.g. "sudo", "git").
    pub caller: Option<String>,
    /// Whether the input should be masked.
    pub hidden: bool,
    pub lang: Lang,
    /// Localized text for the input screen (same as the macOS popup).
    pub message: String,
    /// Localized warning text; empty when there is no warning.
    pub warning: String,
    /// Individual warnings, localized.
    pub warnings: Vec<String>,
    /// Short host name of this computer.
    pub host: String,
}

impl Request {
    pub(crate) fn input_type(&self) -> &'static str {
        if self.kind == Kind::Pipe && self.command.starts_with("\"env-login\" ") {
            return "credentials";
        }
        if self.kind == Kind::Askpass && !self.hidden {
            return "username";
        }
        let label = self
            .id
            .as_deref()
            .or(self.question.as_deref())
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let target = if self.command.starts_with("\"env-file\" ") {
            self.command
                .rsplit_once(' ')
                .map(|(_, key)| key.trim_matches('"').to_ascii_lowercase())
                .unwrap_or_default()
        } else {
            String::new()
        };
        if [
            "otp",
            "one-time",
            "verification code",
            "인증번호",
            "認証コード",
            "验证码",
        ]
        .iter()
        .any(|p| {
            label == *p
                || label.starts_with(&format!("{p}:"))
                || label.ends_with(&format!("-{p}"))
                || target == *p
                || target.ends_with(&format!("_{p}"))
        }) {
            return "otp";
        }
        if self.kind == Kind::Askpass
            || [
                "password",
                "passwd",
                "passphrase",
                "비밀번호",
                "パスワード",
                "密码",
            ]
            .iter()
            .any(|p| label.contains(p) || target.contains(p))
        {
            return "password";
        }
        "token"
    }
    pub fn to_json(&self) -> String {
        let opt = |v: &Option<String>| match v {
            Some(s) => json_str(s),
            None => "null".to_string(),
        };
        let warnings: Vec<String> = self.warnings.iter().map(|w| json_str(w)).collect();
        format!(
            "{{\"version\":{PROTOCOL_VERSION},\"kind\":{},\"id\":{},\"question\":{},\"command\":{},\"caller\":{},\"hidden\":{},\"lang\":{},\"message\":{},\"warning\":{},\"warnings\":[{}],\"host\":{}}}",
            json_str(self.kind.as_str()),
            opt(&self.id),
            opt(&self.question),
            json_str(&self.command),
            opt(&self.caller),
            self.hidden,
            json_str(self.lang.code()),
            json_str(&self.message),
            json_str(&self.warning),
            warnings.join(","),
            json_str(&self.host),
        )
    }
}

/// JSON string literal with escaping.
pub fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `provider = /path` from a config file's text.
pub fn parse_config_provider(text: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .find(|(k, _)| k.trim() == "provider")
        .map(|(_, v)| v.trim().trim_matches('"').to_string())
        .filter(|v| !v.is_empty())
}

fn choose_user_provider(
    config: &std::path::Path,
    selection: Option<&str>,
    home: &std::path::Path,
) -> Result<Option<PathBuf>, ()> {
    let raw = if let Some(v) = selection.filter(|v| !v.is_empty()) {
        v.to_owned()
    } else {
        match std::fs::symlink_metadata(config) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Ok(_) if config.is_absolute() && crate::trust::appropriate(config, false) => {}
            _ => return Err(()),
        }
        let text = std::fs::read_to_string(config).map_err(|_| ())?;
        let Some(v) = parse_config_provider(&text) else {
            return Ok(None);
        };
        v
    };
    if raw == "popup" {
        return Ok(None);
    }
    let path = match raw.strip_prefix("~/") {
        Some(rel) => home.join(rel),
        None => PathBuf::from(raw),
    };
    if !path.is_absolute() {
        return Err(());
    }
    let real = path.canonicalize().map_err(|_| ())?;
    if crate::pipe::target(&real, &[]).as_deref() != Some(real.as_path())
        || !crate::trust::appropriate(&real, true)
        || !recipient::safe_text(real.to_str().ok_or(())?)
    {
        return Err(());
    }
    Ok(Some(real))
}

fn approve_provider(lang: Lang, path: &std::path::Path, hash: &str) -> bool {
    let message=lang.t(
        "이 입력 프로그램이 요청과 입력값을 볼 수 있습니다. 처음 사용하거나 변경된 프로그램입니다. 신뢰하는 경우에만 허용하세요.",
        "This new or changed input provider can see requests and secrets. Allow only if you trust it.",
        "初回または変更された入力プログラムは、リクエストと入力値を読み取れます。信頼できる場合のみ許可してください。",
        "这个首次使用或已更改的输入程序可以读取请求及输入值。请仅在信任时允许。");
    recipient::clean(std::path::Path::new("/usr/bin/osascript"))
        .args(["-e",r#"on run argv
activate
set cancelButton to item 2 of argv
set allowButton to item 3 of argv
set resultBox to display alert "bestow" message (item 1 of argv) as critical buttons {cancelButton, allowButton} default button cancelButton cancel button cancelButton giving up after 120
if gave up of resultBox then error number -128
end run"#])
        .arg(format!("{message}\n\n{}\nSHA-256 {hash}",path.display()))
        .arg(lang.t("취소","Cancel","キャンセル","取消"))
        .arg(lang.t("허용","Allow","許可","允许"))
        .status().is_ok_and(|s|s.success())
}

fn configured_provider(lang: Lang) -> Result<Option<PathBuf>, String> {
    let error = || {
        lang.t(
            "허용되지 않은 입력 제공자입니다.",
            "Untrusted input provider.",
            "未承認の入力プロバイダーです。",
            "未授权的输入提供程序。",
        )
        .to_string()
    };
    let config = std::path::Path::new("/private/etc/bestow/config");
    match std::fs::symlink_metadata(config) {
        Ok(_) if recipient::protected(config, false) => {
            let text = std::fs::read_to_string(config).map_err(|_| error())?;
            let path = PathBuf::from(parse_config_provider(&text).ok_or_else(error)?);
            return recipient::approved(&path, "provider")
                .then_some(Some(path))
                .ok_or_else(error);
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        _ => return Err(error()),
    }
    let Some(home) = crate::github::home() else {
        return Err(error());
    };
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"))
        .join("bestow/config");
    let selection = std::env::var_os("BESTOW_PROVIDER")
        .map(|s| s.into_string().map_err(|_| error()))
        .transpose()?;
    let Some(path) =
        choose_user_provider(&config, selection.as_deref(), &home).map_err(|_| error())?
    else {
        return Ok(None);
    };
    let hash = recipient::digest(&path).ok_or_else(error)?;
    let pin = crate::trust::Identity::new("provider", &path, &hash).ok_or_else(error)?;
    if !pin.known() && !approve_provider(lang, &path, &hash) {
        return Err(error());
    }
    if !crate::trust::appropriate(&path, true) || recipient::digest(&path).as_ref() != Some(&hash) {
        return Err(error());
    }
    pin.remember();
    Ok(Some(path))
}

pub fn host_name() -> String {
    Command::new("/bin/hostname")
        .arg("-s")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".into())
}

/// Run a provider: request JSON on stdin, value on stdout.
fn run_provider(path: &std::path::Path, req: &Request) -> Result<String, String> {
    let lang = req.lang;
    let mut child = recipient::clean(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("provider {}: {e}", path.display()))?;
    {
        let mut stdin = child.stdin.take().ok_or("provider: no stdin")?;
        // A provider may exit without reading; ignore a broken pipe here.
        let _ = stdin.write_all(req.to_json().as_bytes());
        let _ = stdin.write_all(b"\n");
    }
    let mut value = String::new();

    if let Some(mut out) = child.stdout.take() {
        out.by_ref()
            .take(32002)
            .read_to_string(&mut value)
            .map_err(|_| {
                lang.t(
                    "UTF-8이 아닌 입력",
                    "Input is not UTF-8",
                    "UTF-8 ではない入力です",
                    "输入不是 UTF-8",
                )
                .to_string()
            })?;
    }
    if value.len() > 32001 {
        let _ = child.kill();
        let _ = child.wait();
        return Err(lang
            .t(
                "입력값이 너무 깁니다",
                "Input too long",
                "入力が長すぎます",
                "输入过长",
            )
            .into());
    }
    let status = child.wait().map_err(|e| format!("provider: {e}"))?;
    match status.code() {
        Some(0) => {
            if value.ends_with('\n') {
                value.pop();
            }
            if value.is_empty() {
                Err(lang
                    .t(
                        "빈 값이 입력되었습니다",
                        "Empty value entered",
                        "空の値が入力されました",
                        "输入了空值",
                    )
                    .into())
            } else {
                Ok(value)
            }
        }
        Some(EXIT_DENIED) => Err(lang
            .t(
                "사용자가 거부했습니다",
                "The user denied the request",
                "ユーザーが拒否しました",
                "用户已拒绝",
            )
            .into()),
        Some(EXIT_TIMEOUT) => Err(lang
            .t(
                "입력 시간이 지나 취소했습니다",
                "No input in time; cancelled",
                "時間内に入力がなかったためキャンセルしました",
                "未在时限内输入，已取消",
            )
            .into()),
        _ => Err(lang
            .t(
                "입력 제공자 오류",
                "Provider failed",
                "入力プロバイダーのエラー",
                "输入提供程序错误",
            )
            .into()),
    }
}

/// An explicitly provisioned provider takes precedence over pairing.
pub fn obtain(req: &Request) -> Result<String, String> {
    let prompt = Prompt {
        message: &req.message,
        warning: &req.warning,
        hidden: req.hidden,
    };
    if let Some(path) = configured_provider(req.lang)? {
        if req.input_type() == "credentials" {
            return Err(recipient::denied(req.lang).into());
        }
        return run_provider(&path, req);
    }
    #[cfg(all(feature = "phone", target_os = "macos"))]
    if let Some(result) = crate::phone::obtain(req, &prompt) {
        return result;
    }
    if req.input_type() == "credentials" {
        return crate::popup_result(
            req.lang,
            crate::popup_for(req.lang, &prompt, true)
                .output()
                .map_err(|_| recipient::denied(req.lang).to_owned())?,
        );
    }
    ask(req.lang, &prompt)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn req() -> Request {
        Request {
            kind: Kind::Pipe,
            id: Some("github-token".into()),
            question: None,
            command: "bestow github-token -- /opt/bin/gh auth login --with-token".into(),
            caller: None,
            hidden: true,
            lang: Lang::En,
            message: "line1\n\"quoted\"".into(),
            warning: String::new(),
            warnings: vec![],
            host: "mac".into(),
        }
    }

    #[test]
    fn chooses_fields_from_the_reviewed_request() {
        let mut r = req();
        assert_eq!(r.input_type(), "token");
        r.command = r#""env-file" "/a/.env" "DB_PASSWORD""#.into();
        assert_eq!(r.input_type(), "password");
        r.command = r#""env-login" "/a/.env" "USER" "PASSWORD""#.into();
        assert_eq!(r.input_type(), "credentials");
        r.kind = Kind::Askpass;
        r.id = None;
        r.question = Some("Verification code: ".into());
        assert_eq!(r.input_type(), "otp");
        r.hidden = false;
        assert_eq!(r.input_type(), "username");
    }

    #[test]
    fn json_escapes() {
        assert_eq!(
            json_str("a\"b\\c\nd\te\u{1}"),
            "\"a\\\"b\\\\c\\nd\\te\\u0001\""
        );
        assert_eq!(json_str("한글 日本 中文"), "\"한글 日本 中文\"");
    }

    #[test]
    fn request_json_shape() {
        let j = req().to_json();
        assert!(j.starts_with(
            "{\"version\":1,\"kind\":\"pipe\",\"id\":\"github-token\",\"question\":null,"
        ));
        assert!(j.contains("\"hidden\":true"));
        assert!(j.contains("\"lang\":\"en\""));
        assert!(j.contains("\"message\":\"line1\\n\\\"quoted\\\"\""));
        assert!(j.ends_with("\"warnings\":[],\"host\":\"mac\"}"));
    }

    #[test]
    fn config_parsing() {
        assert_eq!(
            parse_config_provider("provider = /usr/local/bin/bestow-remote\n").as_deref(),
            Some("/usr/local/bin/bestow-remote")
        );
        assert_eq!(
            parse_config_provider("# provider = /x\nprovider=\"~/bin/p\"").as_deref(),
            Some("~/bin/p")
        );
        assert_eq!(parse_config_provider("other = 1"), None);
        assert_eq!(parse_config_provider("provider ="), None);
    }

    fn script(name: &str, body: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bestow-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("provider.sh");
        std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    #[test]
    fn provider_paths_and_overrides() {
        let dir = std::env::temp_dir().join(format!("bestow-choice-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let cfg = dir.join("config");
        std::fs::write(
            &cfg,
            format!("provider = {}", std::env::current_exe().unwrap().display()),
        )
        .unwrap();
        assert!(choose_user_provider(&cfg, Some("/bin/sh"), &dir).is_err());
        assert_eq!(
            choose_user_provider(&cfg, None, &dir).unwrap(),
            Some(std::env::current_exe().unwrap().canonicalize().unwrap())
        );
        assert_eq!(
            choose_user_provider(&cfg, Some("popup"), &dir).unwrap(),
            None
        );
        assert!(choose_user_provider(&cfg, Some("relative"), &dir).is_err());
        assert!(choose_user_provider(&cfg, Some("~/missing"), &dir).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn provider_returns_value_and_receives_request() {
        // Echo back the id field to prove the request arrived on stdin.
        let p = script(
            "ok",
            "read line; case \"$line\" in *'\"id\":\"github-token\"'*) printf 'secret-value\\n';; *) exit 3;; esac",
        );
        assert_eq!(run_provider(&p, &req()).unwrap(), "secret-value");
    }

    #[test]
    fn provider_exit_codes() {
        let denied = script("denied", "exit 10");
        assert!(
            run_provider(&denied, &req())
                .unwrap_err()
                .contains("denied")
        );
        let timeout = script("timeout", "exit 11");
        assert!(
            run_provider(&timeout, &req())
                .unwrap_err()
                .contains("cancelled")
        );
        let broken = script("broken", "echo boom >&2; exit 2");
        let e = run_provider(&broken, &req()).unwrap_err();
        assert_eq!(e, "Provider failed");
        let empty = script("empty", "exit 0");
        assert!(run_provider(&empty, &req()).unwrap_err().contains("Empty"));
    }
}
