//! Input providers.
//!
//! By default bestow asks with a macOS popup. A *provider* is an external
//! program that answers instead, for example one that asks on your phone.
//! See `docs/provider.md` for the protocol.
//!
//! A provider only ever *returns* a value. Pointing bestow at a fake provider
//! cannot reveal a secret the user typed elsewhere.

use crate::{Lang, Prompt, ask};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

pub const PROTOCOL_VERSION: u32 = 1;
pub const EXIT_DENIED: i32 = 10;
pub const EXIT_TIMEOUT: i32 = 11;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// `bestow <id> | cmd`
    Pipe,
    /// `bestow-askpass` called by sudo / git / ssh
    Askpass,
}

impl Kind {
    fn as_str(self) -> &'static str {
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

pub fn config_path() -> Option<PathBuf> {
    if let Ok(x) = std::env::var("XDG_CONFIG_HOME")
        && !x.is_empty()
    {
        return Some(PathBuf::from(x).join("bestow/config"));
    }
    std::env::var("HOME")
        .ok()
        .map(|h| PathBuf::from(h).join(".config/bestow/config"))
}

/// `BESTOW_PROVIDER`, else `provider =` in the config file. `popup` means the built-in popup.
pub fn configured_provider() -> Option<PathBuf> {
    let raw = std::env::var("BESTOW_PROVIDER")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| {
            config_path()
                .and_then(|p| std::fs::read_to_string(p).ok())
                .and_then(|t| parse_config_provider(&t))
        })?;
    if raw == "popup" {
        return None;
    }
    let expanded = match raw.strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var("HOME").ok()?).join(rest),
        None => PathBuf::from(raw),
    };
    Some(expanded)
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
pub fn run_provider(path: &std::path::Path, req: &Request) -> Result<String, String> {
    let lang = req.lang;
    let mut child = Command::new(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("provider {}: {e}", path.display()))?;
    {
        let mut stdin = child.stdin.take().ok_or("provider: no stdin")?;
        // A provider may exit without reading; ignore a broken pipe here.
        let _ = stdin.write_all(req.to_json().as_bytes());
        let _ = stdin.write_all(b"\n");
    }
    let mut value = String::new();
    let mut err = String::new();
    if let Some(mut out) = child.stdout.take() {
        out.read_to_string(&mut value).map_err(|_| {
            lang.t(
                "UTF-8이 아닌 입력",
                "Input is not UTF-8",
                "UTF-8 ではない入力です",
                "输入不是 UTF-8",
            )
            .to_string()
        })?;
    }
    if let Some(mut e) = child.stderr.take() {
        let _ = e.read_to_string(&mut err);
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
        code => Err(format!(
            "provider {} ({}): {}",
            path.display(),
            code.map(|c| c.to_string())
                .unwrap_or_else(|| "signal".into()),
            err.trim()
        )),
    }
}

/// Get the value from the configured provider, or from the built-in popup.
pub fn obtain(req: &Request) -> Result<String, String> {
    match configured_provider() {
        Some(path) => run_provider(&path, req),
        None => ask(
            req.lang,
            &Prompt {
                message: &req.message,
                warning: &req.warning,
                hidden: req.hidden,
            },
        ),
    }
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
            command: "bestow github-token | gh auth login --with-token".into(),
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
        assert!(e.contains("boom") && e.contains("(2)"), "{e}");
        let empty = script("empty", "exit 0");
        assert!(run_provider(&empty, &req()).unwrap_err().contains("Empty"));
    }
}
