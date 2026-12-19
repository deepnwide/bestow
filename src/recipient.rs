//! Identity checks shared by local prompts and encrypted phone replies.
use crate::{Lang, MAX_SHOWN, github};
use std::fs;
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::{Command, Stdio};

pub fn denied(lang: Lang) -> &'static str {
    lang.t("수신자 또는 전체 명령을 확인할 수 없습니다. sudo는 bestow <id> -- sudo 명령 형식으로 실행하세요.",
        "Cannot verify recipient or full command. For sudo use bestow <id> -- sudo command.",
        "受信先またはコマンドを確認できません。sudo には bestow <id> -- sudo コマンド を使ってください。",
        "无法验证接收方或完整命令。使用 sudo 时请用 bestow <id> -- sudo 命令。")
}

pub fn safe_text(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= MAX_SHOWN &&
        !text.chars().any(|c| c.is_control() || matches!(c, '\u{061c}'|'\u{200b}'..='\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2060}'..='\u{206f}'|'\u{feff}'))
}

pub fn render(args: &[String]) -> Option<String> {
    if args.is_empty() || !args.iter().all(|arg| safe_text(arg)) {
        return None;
    }
    let full = args
        .iter()
        .map(|s| format!("{s:?}"))
        .collect::<Vec<_>>()
        .join(" ");
    safe_text(&full).then_some(full)
}

// Never use HOME, XDG_CONFIG_HOME or a relative executable as an authority.
// Administrative policy, when installed, must remain under root control.
pub(crate) fn protected(path: &Path, executable: bool) -> bool {
    if !path.is_absolute() || fs::canonicalize(path).ok().as_deref() != Some(path) {
        return false;
    }
    path.ancestors().all(|p| {
        fs::symlink_metadata(p).is_ok_and(|m| {
            m.uid() == 0
                && m.mode() & 0o022 == 0
                && if p == path {
                    m.is_file() && (!executable || m.mode() & 0o111 != 0)
                } else {
                    m.is_dir()
                }
        })
    })
}

pub(crate) fn clean(path: &Path) -> Command {
    let mut cmd = Command::new(path);
    cmd.env_clear()
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

fn apple(path: &Path) -> bool {
    cfg!(target_os = "macos")
        && protected(path, true)
        && clean(Path::new("/usr/bin/codesign"))
            .args(["--verify", "--strict", "-R=anchor apple"])
            .arg(path)
            .status()
            .is_ok_and(|s| s.success())
}

pub(crate) fn digest(path: &Path) -> Option<String> {
    let file = fs::File::open(path).ok()?;
    let out = clean(Path::new("/usr/bin/shasum"))
        .args(["-a", "256"])
        .stdin(file)
        .stdout(Stdio::piped())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let hex = String::from_utf8(out.stdout)
        .ok()?
        .split_whitespace()
        .next()?
        .to_owned();
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then_some(hex)
}

pub(crate) fn approved(path: &Path, role: &str) -> bool {
    if !protected(path, true) {
        return false;
    }
    let policy = Path::new("/private/etc/bestow/allow");
    if !protected(policy, false) {
        return false;
    }
    let Some(hash) = digest(path) else {
        return false;
    };
    let expected = format!("{role} {hash} {}", path.display());
    fs::read_to_string(policy).is_ok_and(|s| s.lines().any(|line| line == expected))
}

#[derive(Debug, PartialEq)]
enum Destination {
    Pipe(crate::pipe::Peer),
    File(crate::dotenv::Target, Option<String>),
    Tool {
        hash: String,
        real: std::path::PathBuf,
        vendor: bool,
    },
    Managed(String),
}

#[derive(Debug, PartialEq)]
pub struct Recipient {
    args: Vec<String>,
    pub display: String,
    destination: Destination,
}
impl Recipient {
    pub fn pipeline() -> Option<Self> {
        let peer = crate::pipe::Peer::connect()?;
        Some(Self {
            args: Vec::new(),
            display: peer.display.clone(),
            destination: Destination::Pipe(peer),
        })
    }
    fn tool_pin(&self) -> Option<crate::trust::Identity> {
        if let Destination::Tool {
            vendor: false,
            real,
            hash,
        } = &self.destination
        {
            return crate::trust::Identity::new("receiver", real, hash);
        }
        None
    }
    pub fn verify(args: &[String]) -> Option<Self> {
        render(args)?;
        let mut args = args.to_vec();
        let destination = match args.as_slice() {
            [action, path, name, pass] if action == "env-login" => {
                let file = crate::dotenv::Target::inspect(path, name)?;
                let display = file.display_login(pass)?;
                let password_key = pass.clone();
                return Some(Self {
                    display,
                    args,
                    destination: Destination::File(file, Some(password_key)),
                });
            }
            [action, path, name] if action == "env-file" => {
                let file = crate::dotenv::Target::inspect(path, name)?;
                return Some(Self {
                    display: file.display()?,
                    args,
                    destination: Destination::File(file, None),
                });
            }
            [program, ..]
                if Path::new(program)
                    .file_name()
                    .is_some_and(|s| s == "gh" || s == "wrangler") =>
            {
                let gh = Path::new(program).file_name()? == "gh";
                if !(if gh {
                    github::target(&args)
                } else {
                    github::worker(&args)
                }) {
                    return None;
                }
                let path = github::resolve(program)?;
                let real = path.canonicalize().ok()?;
                let vendor = gh && github::vendor(&path);
                args[0] = path.to_str()?.to_string();
                Destination::Tool {
                    hash: digest(&real)?,
                    real,
                    vendor,
                }
            }
            _ => {
                let path = Path::new(&args[0]);
                let demo = matches!(args.as_slice(),[cmd,flag] if cmd=="/usr/bin/wc" && flag=="-c");
                if (demo && apple(path)) || approved(path, "receiver") {
                    Destination::Managed(digest(path)?)
                } else {
                    // The user may select a normal installed CLI without an admin policy.
                    // Direct mode still owns stdin and discards both output streams.
                    let path = if path.is_absolute() {
                        path.to_owned()
                    } else {
                        if path.components().count() != 1
                            || matches!(args[0].as_str(), "env-login" | "env-file")
                        {
                            return None;
                        }
                        std::env::split_paths(&std::env::var_os("PATH")?)
                            .map(|dir| dir.join(path))
                            .find(|candidate| candidate.is_file())?
                    };
                    let real = path.canonicalize().ok()?;
                    if !path.is_absolute()
                        || !crate::trust::appropriate(&real, true)
                        || crate::pipe::target(&real, &args)? != real
                        || matches!(real.file_name()?.to_str()?, "gh" | "wrangler")
                    {
                        return None;
                    }
                    args[0] = path.to_str()?.to_owned();
                    Destination::Tool {
                        hash: digest(&real)?,
                        real,
                        vendor: false,
                    }
                }
            }
        };
        let mut display = render(&args)?;
        if let Destination::Tool { real, .. } = &destination {
            let cwd = std::env::current_dir().ok()?;
            let dir = cwd.to_str()?;
            let real = real.to_str()?;
            if !safe_text(dir) || !safe_text(real) {
                return None;
            }
            display.push_str(&format!("  [cwd={dir:?}]"));
            if real != args[0] {
                display.push_str(&format!("  [file={real:?}]"))
            }
            if !safe_text(&display) {
                return None;
            }
        }
        Some(Self {
            args,
            display,
            destination,
        })
    }
    pub fn warning(&self, lang: Lang) -> &'static str {
        match self.destination {
            Destination::File(..) => lang.t(
                "파일에 평문으로 저장합니다. 경로와 키를 확인하세요.",
                "This saves plaintext. Check the file and key.",
                "平文で保存します。ファイルとキーを確認してください。",
                "将以明文保存。请核对文件和键名。",
            ),
            Destination::Pipe(ref peer) => peer.warning(lang),
            Destination::Tool { vendor: false, .. }
                if !self.tool_pin().is_some_and(|p| p.known()) =>
            {
                crate::trust::review(lang)
            }
            _ => "",
        }
    }
    pub fn deliver(&self, value: String, newline: bool) -> bool {
        if let Destination::Pipe(peer) = &self.destination {
            return peer.deliver(value, newline);
        }
        if Self::verify(&self.args).as_ref() != Some(self) {
            return false;
        }
        match &self.destination {
            Destination::Pipe(_) => unreachable!(),
            Destination::File(file, pass) => {
                !newline && file.update(&value, pass.as_deref()).is_some()
            }
            Destination::Tool { real, vendor, .. } => {
                let mut cmd = if matches!(
                    Path::new(&self.args[0])
                        .file_name()
                        .and_then(|v| v.to_str()),
                    Some("gh" | "wrangler")
                ) {
                    let Some(command) = github::command(&self.args) else {
                        return false;
                    };
                    command
                } else {
                    let mut command = Command::new(&self.args[0]);
                    command.args(&self.args[1..]);
                    for key in [
                        "BASH_ENV",
                        "ENV",
                        "BASH_XTRACEFD",
                        "NODE_OPTIONS",
                        "NODE_PATH",
                        "DYLD_INSERT_LIBRARIES",
                        "DYLD_LIBRARY_PATH",
                        "RUST_LOG",
                        "DEBUG",
                    ] {
                        command.env_remove(key);
                    }
                    command
                };
                let sent = deliver(&mut cmd, value, newline, |pid| {
                    if !vendor {
                        return true;
                    }
                    github::running(pid)
                        && process(pid)
                            .is_some_and(|(exe, argv)| Path::new(&exe) == real && argv == self.args)
                });
                if sent && let Some(pin) = self.tool_pin() {
                    pin.remember();
                }
                sent
            }
            Destination::Managed(_) => deliver(
                clean(Path::new(&self.args[0])).args(&self.args[1..]),
                value,
                newline,
                |_| true,
            ),
        }
    }
}

pub(crate) fn deliver(
    cmd: &mut Command,
    value: String,
    newline: bool,
    verify: impl FnOnce(u32) -> bool,
) -> bool {
    let Ok(mut child) = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    if !verify(child.id()) {
        let _ = child.kill();
        let _ = child.wait();
        return false;
    }
    let written = child.stdin.take().is_some_and(|mut stream| {
        stream.write_all(value.as_bytes()).is_ok() && (!newline || stream.write_all(b"\n").is_ok())
    });
    drop(value);
    child.wait().is_ok_and(|s| s.success()) && written
}

#[derive(PartialEq)]
pub struct Caller {
    pub name: String,
    pub command: String,
    pid: u32,
}

#[cfg(target_os = "macos")]
fn executable(pid: u32) -> Option<String> {
    use std::ffi::{c_int, c_void};
    unsafe extern "C" {
        fn proc_pidpath(pid: c_int, buf: *mut c_void, len: u32) -> c_int;
    }
    let mut path = [0_u8; 4096];
    // SAFETY: proc_pidpath writes at most the length of the supplied buffer.
    let n = unsafe { proc_pidpath(pid as i32, path.as_mut_ptr().cast(), path.len() as u32) };
    if n <= 0 {
        return None;
    }
    Some(
        std::str::from_utf8(path.split(|b| *b == 0).next()?)
            .ok()?
            .to_owned(),
    )
}

// The parent path only routes the invocation. caller() separately verifies
// the running process, its signature, full command and output channel.
pub fn askpass_parent() -> bool {
    #[cfg(target_os = "macos")]
    {
        executable(std::os::unix::process::parent_id()).is_some_and(|p| caller_path(&p))
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn process(pid: u32) -> Option<(String, Vec<String>)> {
    use std::ffi::{c_int, c_void};
    unsafe extern "C" {
        fn sysctl(
            name: *mut c_int,
            n: u32,
            old: *mut c_void,
            len: *mut usize,
            new: *mut c_void,
            size: usize,
        ) -> c_int;
    }
    let exe = executable(pid)?;
    let mut data = vec![0u8; 1024 * 1024];
    let mut len = data.len();
    let mut mib = [1, 49, pid as i32]; // CTL_KERN, KERN_PROCARGS2
    if unsafe {
        sysctl(
            mib.as_mut_ptr(),
            3,
            data.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    } != 0
    {
        return None;
    }
    data.truncate(len);
    let argc = i32::from_ne_bytes(data.get(..4)?.try_into().ok()?);
    if !(1..=256).contains(&argc) {
        return None;
    }
    let buf = &data[4..];
    let end = buf.iter().position(|b| *b == 0)?;
    let start = end + buf[end..].iter().position(|b| *b != 0)?;
    let mut fields = buf[start..].split(|b| *b == 0);
    let mut argv = Vec::new();
    for _ in 0..argc {
        argv.push(std::str::from_utf8(fields.next()?).ok()?.to_owned());
    }
    Some((exe, argv))
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn process(_: u32) -> Option<(String, Vec<String>)> {
    None
}

fn caller_path(path: &str) -> bool {
    let p = Path::new(path);
    let Some(name) = p.file_name().and_then(|s| s.to_str()) else {
        return false;
    };
    let Some(dir) = p.parent().and_then(|s| s.to_str()) else {
        return false;
    };
    match dir {
        "/usr/bin" => matches!(name, "sudo" | "ssh" | "ssh-add" | "scp" | "sftp" | "git"),
        "/Library/Developer/CommandLineTools/usr/bin"
        | "/Applications/Xcode.app/Contents/Developer/usr/bin" => name == "git",
        "/Library/Developer/CommandLineTools/usr/libexec/git-core"
        | "/Applications/Xcode.app/Contents/Developer/usr/libexec/git-core" => {
            matches!(name, "git-remote-https" | "git-remote-http" | "git")
        }
        _ => false,
    }
}

pub fn caller() -> Option<Caller> {
    let pid = std::os::unix::process::parent_id();
    if pid <= 1 || crate::stdout_kind() != crate::StdoutKind::Fifo {
        return None;
    }
    #[cfg(target_os = "macos")]
    if executable(pid).as_deref() == Some("/usr/bin/sudo") {
        let command = crate::admin::caller()?;
        return (std::os::unix::process::parent_id() == pid).then_some(Caller {
            pid,
            name: "sudo".into(),
            command,
        });
    }
    let (exe, mut args) = process(pid)?;
    let path = Path::new(&exe);
    if !clean(Path::new("/usr/bin/codesign"))
        .args(["--verify", "-v", "-R=anchor apple", &pid.to_string()])
        .status()
        .is_ok_and(|s| s.success())
    {
        return None;
    }
    if !caller_path(&exe) || !apple(path) || std::os::unix::process::parent_id() != pid {
        return None;
    }
    let name = path.file_name()?.to_str()?.to_owned();
    if Path::new(args.first()?).file_name() != path.file_name() {
        return None;
    }
    args[0] = exe;
    Some(Caller {
        pid,
        name,
        command: render(&args)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_command_or_no_prompt() {
        assert_eq!(
            render(&["/tool".into(), "a b".into()]).unwrap(),
            r#""/tool" "a b""#
        );
        for s in [
            "".into(),
            "a".repeat(801),
            "x\ny".into(),
            "x\u{202e}y".into(),
        ] {
            assert!(render(&[s]).is_none());
        }
        assert!(
            render(&["a".repeat(500)])
                .unwrap()
                .contains(&"a".repeat(500))
        );
    }
    #[test]
    fn names_do_not_grant_trust() {
        assert!(caller_path("/usr/bin/ssh"));
        assert!(!caller_path("/tmp/ssh"));
        assert!(!caller_path("git"));
        assert!(!approved(Path::new("/tmp/receiver"), "receiver"));
        assert!(!protected(Path::new("relative"), true));
        assert!(Recipient::verify(&["/bin/sh".into(), "-c".into(), "echo".into()]).is_none());
    }
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "requires macOS trust services"]
    fn system_receiver() {
        let target = Recipient::verify(&["/usr/bin/wc".into(), "-c".into()]).unwrap();
        assert!(target.deliver("fixture".into(), false));
        let (exe, argv) = process(std::process::id()).unwrap();
        assert!(
            exe.ends_with(
                std::env::current_exe()
                    .unwrap()
                    .file_name()
                    .unwrap()
                    .to_str()
                    .unwrap()
            )
        );
        assert!(!argv.is_empty());
    }
    #[test]
    fn private_stdin_and_no_output() {
        let mut cmd = clean(Path::new("/bin/sh"));
        cmd.args([
            "-c",
            r#"read -r s && test "$s" = fixture && echo "$s" && echo "$s" >&2"#,
        ]);
        assert!(deliver(&mut cmd, "fixture".into(), true, |_| true));
        assert!(!deliver(
            &mut clean(Path::new("/usr/bin/false")),
            "fixture".into(),
            true,
            |_| true
        ));
    }
}
