//! bestow 공통: 언어, 프로세스 정보, 명령 분석, 문구, macOS 팝업.

#[cfg(target_os = "macos")]
pub mod admin;
mod dotenv;
mod github;
#[cfg(all(feature = "phone", target_os = "macos"))]
pub mod phone;
pub mod pipe;
pub mod protocol;
pub mod provider;
pub mod recipient;
mod trust;

use std::os::unix::fs::FileTypeExt;
use std::process::{Command, exit};

pub const CLI_VERSION: &str = env!("BESTOW_VERSION");
pub const MAX_SHOWN: usize = 800;
pub const DIALOG_TIMEOUT_SECS: u32 = 120;

// ───────────── 언어 ─────────────

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lang {
    Ko,
    En,
    Ja,
    /// 중국어(간체). zh-* 전부 간체로 표시.
    Zh,
}

impl Lang {
    /// "ko-KR", "ja_JP.UTF-8", "zh-Hans-CN", "en" … → Lang
    pub fn from_tag(tag: &str) -> Lang {
        let t = tag.trim().to_ascii_lowercase();
        if t.starts_with("ko") {
            Lang::Ko
        } else if t.starts_with("ja") {
            Lang::Ja
        } else if t.starts_with("zh") {
            Lang::Zh
        } else {
            Lang::En
        }
    }

    /// "ko" / "en" / "ja" / "zh"
    pub fn code(self) -> &'static str {
        match self {
            Lang::Ko => "ko",
            Lang::En => "en",
            Lang::Ja => "ja",
            Lang::Zh => "zh",
        }
    }

    /// 한국어 / 영어 / 일본어 / 중국어 중 하나를 고른다.
    pub fn t<'a>(self, ko: &'a str, en: &'a str, ja: &'a str, zh: &'a str) -> &'a str {
        match self {
            Lang::Ko => ko,
            Lang::En => en,
            Lang::Ja => ja,
            Lang::Zh => zh,
        }
    }
}

/// `BESTOW_LANG` → macOS AppleLanguages → LC_ALL / LC_MESSAGES / LANG → 영어.
pub fn detect_lang() -> Lang {
    if let Ok(v) = std::env::var("BESTOW_LANG")
        && !v.is_empty()
    {
        return Lang::from_tag(&v);
    }
    if let Ok(out) = Command::new("/usr/bin/defaults")
        .args(["read", "-g", "AppleLanguages"])
        .output()
        && let Some(tag) = first_apple_language(&String::from_utf8_lossy(&out.stdout))
    {
        return Lang::from_tag(&tag);
    }
    for k in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(k)
            && !v.is_empty()
            && v != "C"
            && v != "POSIX"
        {
            return Lang::from_tag(&v);
        }
    }
    Lang::En
}

/// `(\n    "ko-KR",\n    "en-KR"\n)` → "ko-KR"
pub fn first_apple_language(s: &str) -> Option<String> {
    s.lines()
        .map(|l| l.trim().trim_end_matches(',').trim_matches('"').trim())
        .find(|l| !l.is_empty() && *l != "(" && *l != ")")
        .map(|l| l.to_string())
}

pub fn fail(prog: &str, msg: &str) -> ! {
    eprintln!("{prog}: {msg}");
    exit(1);
}

// ───────────── 프로세스 ─────────────

#[derive(Debug, PartialEq)]
pub enum StdoutKind {
    Fifo,
    File,
    Tty,
    Other,
}

pub fn stdout_kind() -> StdoutKind {
    match std::fs::metadata("/dev/fd/1") {
        Ok(m) => {
            let ft = m.file_type();
            if ft.is_fifo() {
                StdoutKind::Fifo
            } else if ft.is_file() {
                StdoutKind::File
            } else if ft.is_char_device() {
                StdoutKind::Tty
            } else {
                StdoutKind::Other
            }
        }
        Err(_) => StdoutKind::Other,
    }
}

fn ps(pid: u32, field: &str) -> Option<String> {
    let out = Command::new("/bin/ps")
        .args(["-o", field, "-p", &pid.to_string()])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

/// macOS `ps` prints newlines and tabs inside arguments as `\012` / `\011`.
pub fn unescape_ps(s: &str) -> String {
    s.replace("\\012", "\n").replace("\\011", "\t")
}

pub fn cmdline(pid: u32) -> Option<String> {
    ps(pid, "command=").map(|s| unescape_ps(&s))
}

/// 실행 파일 이름(경로 제외).
pub fn exe_name(pid: u32) -> Option<String> {
    let comm = ps(pid, "comm=")?;
    Some(comm.rsplit('/').next().unwrap_or(&comm).to_string())
}

pub fn ppid_of(pid: u32) -> Option<u32> {
    ps(pid, "ppid=")?.parse().ok()
}

/// `pid`부터 조상으로 올라가며 Claude Code 등이 쓴 `eval '<명령>'`을 찾는다.
pub fn outer_command(pid: u32) -> Option<String> {
    let mut p = pid;
    for _ in 0..8 {
        if let Some(c) = cmdline(p)
            && let Some(e) = extract_eval(&c)
        {
            return Some(e);
        }
        p = ppid_of(p)?;
        if p <= 1 {
            break;
        }
    }
    None
}

/// `eval '<...>'` 안의 명령을 꺼내고 `'"'"'` 를 `'` 로 되돌린다.
pub fn extract_eval(raw: &str) -> Option<String> {
    let start = raw.rfind("eval '")? + "eval '".len();
    let rest = &raw[start..];
    let mut out = String::new();
    let mut i = 0;
    while i < rest.len() {
        if rest[i..].starts_with("'\"'\"'") {
            out.push('\'');
            i += 5;
        } else if rest.as_bytes()[i] == b'\'' {
            return Some(out);
        } else {
            let ch = rest[i..].chars().next()?;
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    None
}

// ───────────── 명령 분석 ─────────────

/// 값을 그대로 출력할 수 있는 소비자.
pub(crate) const PRINTERS: &[&str] = &[
    "cat", "tee", "echo", "printf", "base64", "xxd", "od", "hexdump", "head", "tail", "less",
    "more", "strings", "rev", "tr", "sed", "awk", "grep", "pbcopy",
];

fn is_bestow(word: &str) -> bool {
    word == "bestow" || word.ends_with("/bestow")
}

fn words(s: &str) -> Vec<&str> {
    s.split(|c: char| {
        c.is_whitespace() || matches!(c, ';' | '&' | '(' | ')' | '<' | '>' | '`' | '"' | '\'')
    })
    .filter(|w| !w.is_empty())
    .collect()
}

/// 명령 치환 `$(…)` 또는 백틱 안에 bestow가 있는가.
pub fn bestow_in_substitution(cmd: &str) -> bool {
    let b = cmd.as_bytes();
    let mut i = 0;
    while i + 1 < b.len() {
        if b[i] == b'$' && b[i + 1] == b'(' {
            let mut depth = 1;
            let mut j = i + 2;
            while j < b.len() && depth > 0 {
                match b[j] {
                    b'(' => depth += 1,
                    b')' => depth -= 1,
                    _ => {}
                }
                j += 1;
            }
            let inner = &cmd[i + 2..j.saturating_sub(1).max(i + 2)];
            if words(inner).iter().any(|w| is_bestow(w)) {
                return true;
            }
            i += 2;
        } else {
            i += 1;
        }
    }
    let parts: Vec<&str> = cmd.split('`').collect();
    parts
        .iter()
        .enumerate()
        .any(|(k, p)| k % 2 == 1 && k + 1 < parts.len() && words(p).iter().any(|w| is_bestow(w)))
}

/// `bestow … | X` 에서 X가 값을 출력하는 명령인가.
pub fn printer_after_bestow(cmd: &str) -> Option<String> {
    let segs: Vec<&str> = cmd.split('|').collect();
    for k in 0..segs.len().saturating_sub(1) {
        let next = segs[k + 1];
        if next.is_empty() {
            continue; // `||`
        }
        if words(segs[k]).iter().any(|w| is_bestow(w)) {
            let first = words(next).into_iter().next()?;
            let name = first.rsplit('/').next().unwrap_or(first);
            if PRINTERS.contains(&name) {
                return Some(name.to_string());
            }
        }
    }
    None
}

pub fn warnings(lang: Lang, cmd: &str) -> Vec<String> {
    let mut w = Vec::new();
    if bestow_in_substitution(cmd) {
        w.push(
            lang.t(
                "⚠️ bestow가 $(…) 또는 `…` 안에 있습니다. 값이 셸 변수로 들어가 에이전트에게 보일 수 있습니다.",
                "⚠️ bestow is inside $(…) or `…`. The value goes into a shell variable and the agent may see it.",
                "⚠️ bestow が $(…) または `…` の中にあります。値がシェル変数に入り、エージェントに見える可能性があります。",
                "⚠️ bestow 位于 $(…) 或 `…` 之中。该值会进入 shell 变量，代理可能会看到它。",
            )
            .to_string(),
        );
    }
    if let Some(p) = printer_after_bestow(cmd) {
        w.push(match lang {
            Lang::Ko => format!("⚠️ 받는 명령 '{p}'은(는) 값을 화면에 출력할 수 있습니다."),
            Lang::En => format!("⚠️ The receiving command '{p}' can print the value."),
            Lang::Ja => format!("⚠️ 受け取るコマンド '{p}' は値を画面に出力する可能性があります。"),
            Lang::Zh => format!("⚠️ 接收命令 '{p}' 可能会把该值打印出来。"),
        });
    }
    w
}

fn cmd_label(lang: Lang) -> &'static str {
    lang.t(
        "실행될 명령",
        "Command to run",
        "実行されるコマンド",
        "将要执行的命令",
    )
}

fn requester_label(lang: Lang) -> &'static str {
    lang.t(
        "요청 프로그램",
        "Requesting program",
        "要求元プログラム",
        "请求程序",
    )
}

pub fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(n).collect();
        t.push_str(" …");
        t
    }
}

// ───────────── 문구 ─────────────

/// `bestow` 팝업 문구: (입력창 본문, 경고창 본문 — 없으면 빈 문자열)
pub fn bestow_texts(lang: Lang, id: &str, pipeline: &str) -> (String, String) {
    let shown = pipeline;
    let warns = warnings(lang, pipeline);
    let cmd_label = cmd_label(lang);
    let warning = if warns.is_empty() {
        String::new()
    } else {
        format!("{}\n\n{cmd_label}:\n{shown}", warns.join("\n\n"))
    };
    let (head, tail) = match lang {
        Lang::Ko => (
            "에이전트가 비밀 값을 요청합니다.",
            "이 명령이 맞을 때만 입력하세요.",
        ),
        Lang::En => (
            "An agent is asking for a secret.",
            "Enter it only if this command is what you expect.",
        ),
        Lang::Ja => (
            "エージェントがシークレットを要求しています。",
            "このコマンドが想定どおりの場合のみ入力してください。",
        ),
        Lang::Zh => ("代理正在请求一个密钥。", "仅在该命令符合预期时输入。"),
    };
    let message = format!("{head}\n\nid: {id}\n\n{cmd_label}:\n{shown}\n\n{tail}");
    (message, warning)
}

const KNOWN_CALLERS: &[&str] = &[
    "sudo",
    "ssh",
    "ssh-add",
    "scp",
    "sftp",
    "git",
    "git-remote-https",
    "git-remote-http",
    "git-credential-manager",
];

pub fn is_known_caller(name: &str) -> bool {
    KNOWN_CALLERS.contains(&name)
}

/// 사용자에게 보여줄 호출자 이름: git 내부 도우미는 "git"으로.
pub fn display_caller(name: &str) -> &str {
    if name.starts_with("git-") {
        "git"
    } else {
        name
    }
}

/// git: "Username for 'https://github.com': "
pub fn is_username_question(q: &str) -> bool {
    let q = q.trim_start().to_ascii_lowercase();
    q.starts_with("username") || q.starts_with("user name") || q.starts_with("login:")
}

/// `bestow` 팝업 문구: (입력창 본문, 경고창 본문, 입력값 가림 여부)
pub fn askpass_texts(
    lang: Lang,
    question: &str,
    caller: &str,
    caller_cmd: &str,
    outer: Option<&str>,
) -> (String, String, bool) {
    let who = display_caller(caller);
    let caller_shown = caller_cmd;
    // 에이전트 명령이 요청 프로그램 명령을 포함하면(sudo -A … 등) 한 번만 보여준다.
    let outer = outer.filter(|o| !o.trim().is_empty());
    let detail = match outer {
        Some(o) if o.contains(caller_cmd.trim()) => {
            format!("{}:\n{}", cmd_label(lang), o)
        }
        Some(o) => format!(
            "{}:\n{caller_shown}\n\n{}:\n{}",
            requester_label(lang),
            lang.t(
                "에이전트가 실행한 명령",
                "Command run by the agent",
                "エージェントが実行したコマンド",
                "代理执行的命令"
            ),
            o
        ),
        None => format!("{}:\n{caller_shown}", requester_label(lang)),
    };
    let (by, prompt, tail) = match lang {
        Lang::Ko => ("요청", "질문", "이 요청이 맞을 때만 입력하세요."),
        Lang::En => (
            "Requested by",
            "Prompt",
            "Enter it only if this request is what you expect.",
        ),
        Lang::Ja => (
            "要求元",
            "質問",
            "この要求が想定どおりの場合のみ入力してください。",
        ),
        Lang::Zh => ("请求方", "提示", "仅在该请求符合预期时输入。"),
    };
    let message = format!(
        "{by}: {who}\n{prompt}: {}\n\n{detail}\n\n{tail}",
        question.trim()
    );
    let warning = if is_known_caller(caller) {
        String::new()
    } else {
        let (head, body) = match lang {
            Lang::Ko => (
                "⚠️ 알 수 없는 프로그램이 비밀번호를 요청합니다",
                "sudo·ssh·git이 아닌 프로그램은 값을 출력하거나 외부로 보낼 수 있습니다.",
            ),
            Lang::En => (
                "⚠️ An unknown program is asking for a password",
                "Programs other than sudo, ssh and git can print the value or send it elsewhere.",
            ),
            Lang::Ja => (
                "⚠️ 不明なプログラムがパスワードを要求しています",
                "sudo・ssh・git 以外のプログラムは、値を出力したり外部へ送信したりする可能性があります。",
            ),
            Lang::Zh => (
                "⚠️ 未知程序正在请求密码",
                "除 sudo、ssh、git 以外的程序可能会打印该值或将其发送到别处。",
            ),
        };
        format!(
            "{head}: {caller}\n{body}\n\n{}:\n{}",
            requester_label(lang),
            caller_cmd
        )
    };
    (message, warning, !is_username_question(question))
}

// ───────────── 팝업 ─────────────

pub struct Prompt<'a> {
    /// 입력창 본문.
    pub message: &'a str,
    /// 비어 있지 않으면 입력창 전에 빨간 경고창을 띄운다(기본 버튼 = 거부).
    pub warning: &'a str,
    /// 입력값을 가릴지.
    pub hidden: bool,
}

/// macOS 팝업으로 값을 받는다. 문구·버튼은 argv로 넘겨 AppleScript 주입을 막는다.
pub fn ask(lang: Lang, p: &Prompt) -> Result<String, String> {
    let out = popup_command(lang, p)
        .output()
        .map_err(|e| format!("osascript: {e}"))?;
    popup_result(lang, out)
}

fn popup_command(lang: Lang, p: &Prompt) -> Command {
    popup_for(lang, p, false)
}

fn popup_for(lang: Lang, p: &Prompt, login: bool) -> Command {
    timed_popup(lang, p, login, DIALOG_TIMEOUT_SECS)
}

fn timed_popup(lang: Lang, p: &Prompt, login: bool, t: u32) -> Command {
    let script = format!(
        "on run argv\n\
         set bContinue to item 5 of argv\n\
         set bReject to item 6 of argv\n\
         set bEnter to item 7 of argv\n\
         activate\n\
         if (item 2 of argv) is not \"\" then\n\
         set a to display alert (item 4 of argv) message (item 2 of argv) as critical \
         buttons {{bContinue, bReject}} default button bReject cancel button bReject giving up after {t}\n\
         if gave up of a then error \"timeout\" number 1001\n\
         end if\n\
         if item 8 of argv is not \"\" then\n\
         set u to display dialog ((item 1 of argv) & return & (item 8 of argv)) default answer \"\" buttons {{bReject, bEnter}} default button bEnter cancel button bReject with title \"bestow\" giving up after {t}\n\
         if gave up of u then error \"timeout\" number 1001\n\
         if (text returned of u contains linefeed) or (text returned of u contains return) then error number -128\n\
         end if\n\
         if (item 3 of argv) is \"1\" then\n\
         set r to display dialog ((item 1 of argv) & (item 9 of argv)) default answer \"\" with hidden answer \
         buttons {{bReject, bEnter}} default button bEnter cancel button bReject \
         with title \"bestow\" with icon caution giving up after {t}\n\
         else\n\
         set r to display dialog (item 1 of argv) default answer \"\" \
         buttons {{bReject, bEnter}} default button bEnter cancel button bReject \
         with title \"bestow\" with icon note giving up after {t}\n\
         end if\n\
         if gave up of r then error \"timeout\" number 1001\n\
         if item 8 of argv is not \"\" then return (text returned of u) & linefeed & (text returned of r)\n\
         return text returned of r\n\
         end run"
    );
    let mut cmd = Command::new("/usr/bin/osascript");
    cmd.env_clear().env("PATH", "/usr/bin:/bin");
    cmd.arg("-e")
        .arg(script)
        .arg(p.message)
        .arg(p.warning)
        .arg(if p.hidden { "1" } else { "0" })
        .arg(lang.t(
            "위험: 비밀 값이 노출될 수 있습니다",
            "Danger: the secret may be exposed",
            "危険: シークレットが漏れる可能性があります",
            "危险: 密钥可能会泄露",
        ))
        .arg(lang.t("그래도 계속", "Continue anyway", "それでも続行", "仍然继续"))
        .arg(lang.t("거부", "Deny", "拒否", "拒绝"))
        .arg(lang.t("입력", "Enter", "入力", "输入"))
        .arg(if login {
            lang.t("아이디", "Username", "ユーザー名", "用户名")
        } else {
            ""
        })
        .arg(if login {
            lang.t("\n비밀번호", "\nPassword", "\nパスワード", "\n密码")
        } else {
            ""
        });
    cmd
}

fn popup_result(lang: Lang, out: std::process::Output) -> Result<String, String> {
    timed_popup_result(lang, out, DIALOG_TIMEOUT_SECS)
}

fn timed_popup_result(lang: Lang, out: std::process::Output, t: u32) -> Result<String, String> {
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(if err.contains("(-128)") {
            lang.t(
                "사용자가 거부했습니다",
                "The user denied the request",
                "ユーザーが拒否しました",
                "用户已拒绝",
            )
            .into()
        } else if err.contains("(1001)") {
            match lang {
                Lang::Ko => format!("{t}초 동안 입력이 없어 취소했습니다"),
                Lang::En => format!("No input for {t} seconds; cancelled"),
                Lang::Ja => format!("{t}秒間入力がなかったためキャンセルしました"),
                Lang::Zh => format!("{t} 秒内没有输入，已取消"),
            }
        } else {
            lang.t("팝업 오류", "Popup error", "ポップアップエラー", "弹窗错误")
                .into()
        });
    }
    let mut v = String::from_utf8(out.stdout).map_err(|_| {
        lang.t(
            "UTF-8이 아닌 입력",
            "Input is not UTF-8",
            "UTF-8 ではない入力です",
            "输入不是 UTF-8",
        )
        .to_string()
    })?;
    if v.ends_with('\n') {
        v.pop();
    }
    if v.is_empty() {
        return Err(lang
            .t(
                "빈 값이 입력되었습니다",
                "Empty value entered",
                "空の値が入力されました",
                "输入了空值",
            )
            .into());
    }
    Ok(v)
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "macos")]
    #[ignore = "compile the dialog in a local AppleScript environment"]
    fn dialog_compiles() {
        let cmd = popup_for(
            Lang::En,
            &Prompt {
                message: "test",
                warning: "",
                hidden: true,
            },
            true,
        );
        let dir = std::env::temp_dir().join(format!("bestow-dialog-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let status = std::process::Command::new("/usr/bin/osacompile")
            .arg("-o")
            .arg(dir.join("dialog.scpt"))
            .arg("-e")
            .arg(cmd.get_args().nth(1).unwrap())
            .status()
            .unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        assert!(status.success());
    }

    #[test]
    fn parses_apple_languages() {
        let s = "(\n    \"ko-KR\",\n    \"en-KR\"\n)\n";
        assert_eq!(first_apple_language(s).as_deref(), Some("ko-KR"));
        assert_eq!(
            first_apple_language("(\n    en,\n    ko\n)").as_deref(),
            Some("en")
        );
        assert_eq!(first_apple_language("(\n)"), None);
        assert_eq!(first_apple_language(""), None);
    }

    #[test]
    fn lang_from_tag() {
        assert_eq!(Lang::from_tag("ko-KR"), Lang::Ko);
        assert_eq!(Lang::from_tag("ko_KR.UTF-8"), Lang::Ko);
        assert_eq!(Lang::from_tag("en-US"), Lang::En);
        assert_eq!(Lang::from_tag("ja-JP"), Lang::Ja);
        assert_eq!(Lang::from_tag("ja_JP.UTF-8"), Lang::Ja);
        assert_eq!(Lang::from_tag("zh-Hans-CN"), Lang::Zh);
        assert_eq!(Lang::from_tag("zh-Hant-TW"), Lang::Zh);
        assert_eq!(Lang::from_tag("fr-FR"), Lang::En);
    }

    #[test]
    fn extracts_claude_code_eval() {
        let raw = r#"/bin/zsh -c source /x.sh 2>/dev/null || true && eval 'bestow gh | gh auth login --with-token' < /dev/null && pwd -P >| /tmp/c"#;
        assert_eq!(
            extract_eval(raw).unwrap(),
            "bestow gh | gh auth login --with-token"
        );
    }

    #[test]
    fn unescapes_single_quotes() {
        let raw = r#"zsh -c eval 'echo '"'"'hi'"'"' | bestow x' < /dev/null"#;
        assert_eq!(extract_eval(raw).unwrap(), "echo 'hi' | bestow x");
    }

    #[test]
    fn unescapes_ps_newlines() {
        let raw = r#"zsh -c eval 'echo a\012bestow t | gh auth login --with-token' < /dev/null"#;
        assert_eq!(
            extract_eval(&unescape_ps(raw)).unwrap(),
            "echo a\nbestow t | gh auth login --with-token"
        );
    }

    #[test]
    fn no_eval_returns_none() {
        assert!(extract_eval("/bin/zsh -i").is_none());
    }

    #[test]
    fn warns_on_substitution() {
        assert!(bestow_in_substitution("echo $(bestow t)"));
        assert!(bestow_in_substitution("X=$(bestow t | cat) cmd"));
        assert!(bestow_in_substitution("echo `bestow t`"));
        assert!(bestow_in_substitution("echo $(/usr/local/bin/bestow t)"));
        assert!(bestow_in_substitution("echo $(x $(bestow t))"));
        assert!(!bestow_in_substitution(
            "bestow t | gh auth login --with-token"
        ));
        assert!(!bestow_in_substitution("cmd --password-file <(bestow t)"));
        assert!(!bestow_in_substitution(
            "echo $(date) && bestow t | gh auth login --with-token"
        ));
        assert!(!bestow_in_substitution("echo $(bkx t)"));
    }

    #[test]
    fn warns_on_printer() {
        assert_eq!(
            printer_after_bestow("bestow t | cat").as_deref(),
            Some("cat")
        );
        assert_eq!(
            printer_after_bestow("bestow t --newline | /usr/bin/tee x").as_deref(),
            Some("tee")
        );
        assert_eq!(
            printer_after_bestow("bestow t | base64").as_deref(),
            Some("base64")
        );
        assert_eq!(
            printer_after_bestow("bestow t | gh auth login --with-token"),
            None
        );
        assert_eq!(
            printer_after_bestow("cat a | bestow t | docker login --password-stdin"),
            None
        );
        assert_eq!(printer_after_bestow("bestow t || cat"), None);
    }

    #[test]
    fn warnings_per_language() {
        for lang in [Lang::Ko, Lang::En] {
            assert!(warnings(lang, "bestow github-token | gh auth login --with-token").is_empty());
            assert_eq!(warnings(lang, "echo $(bestow t | cat)").len(), 2);
        }
        assert!(warnings(Lang::En, "bestow t | cat")[0].contains("can print"));
        assert!(warnings(Lang::Ko, "bestow t | cat")[0].contains("출력"));
    }

    #[test]
    fn askpass_dedupes_and_maps_git() {
        let (m, w, hidden) = askpass_texts(
            Lang::Ko,
            "Password:",
            "sudo",
            "sudo -A -k id -u",
            Some("SUDO_ASKPASS=x sudo -A -k id -u"),
        );
        assert!(w.is_empty() && hidden);
        assert!(!m.contains("요청 프로그램"), "중복이면 한 번만: {m}");
        assert_eq!(m.matches("sudo -A -k id -u").count(), 1);

        let (m, _, hidden) = askpass_texts(
            Lang::En,
            "Username for 'https://github.com': ",
            "git-remote-https",
            "git-remote-https origin https://github.com/me/r.git",
            Some("git push"),
        );
        assert!(!hidden);
        assert!(m.starts_with("Requested by: git\n"));
        assert!(m.contains("Requesting program") && m.contains("Command run by the agent"));
    }

    #[test]
    fn askpass_warns_unknown_caller() {
        let (_, w, _) = askpass_texts(Lang::En, "Password:", "python3", "python3 x.py", None);
        assert!(w.contains("unknown program"));
    }

    #[test]
    fn truncates_long() {
        assert_eq!(truncate("abc", 5), "abc");
        assert!(truncate(&"a".repeat(10), 3).starts_with("aaa …"));
    }
}
