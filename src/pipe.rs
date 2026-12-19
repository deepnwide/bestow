//! Resolve the immediate stdin reader of a macOS shell pipeline.
use crate::{Lang, recipient, trust};
use std::io::Write;
use std::path::Path;

#[cfg(target_os = "macos")]
fn reader() -> Option<u32> {
    unsafe extern "C" {
        fn bestow_pipe_reader() -> i32;
    }
    // SAFETY: the helper owns its buffers and returns a PID or zero.
    let pid = unsafe { bestow_pipe_reader() };
    (pid > 1).then_some(pid as u32)
}
#[cfg(not(target_os = "macos"))]
fn reader() -> Option<u32> {
    None
}

fn interpreter(name: &str) -> bool {
    matches!(
        name,
        "bash"
            | "sh"
            | "zsh"
            | "dash"
            | "fish"
            | "ksh"
            | "perl"
            | "ruby"
            | "node"
            | "deno"
            | "bun"
            | "php"
            | "osascript"
    ) || name.starts_with("python")
}

fn blocked(name: &str) -> bool {
    crate::PRINTERS.contains(&name)
        || matches!(
            name,
            "sudo"
                | "dd"
                | "cp"
                | "split"
                | "paste"
                | "cut"
                | "sort"
                | "uniq"
                | "xargs"
                | "env"
                | "exec"
                | "printenv"
                | "openssl"
                | "socat"
                | "nc"
                | "ncat"
                | "netcat"
                | "script"
                | "jq"
                | "yq"
                | "iconv"
                | "tar"
                | "gzip"
                | "shasum"
                | "md5"
                | "cksum"
                | "base32"
                | "fold"
                | "fmt"
                | "nl"
                | "pr"
                | "col"
                | "read"
                | "bestow"
        )
}

pub(crate) fn target(exe: &Path, args: &[String]) -> Option<std::path::PathBuf> {
    let name = exe.file_name()?.to_str()?;
    if blocked(name) {
        return None;
    }
    if name == "wc" && !matches!(args,[_,flag] if flag=="-c") {
        return None;
    }
    if !interpreter(name) {
        return Some(exe.to_owned());
    }
    // A CLI wrapper may run under its shebang interpreter. Never accept
    // inline code, stdin scripts, or a shell waiting to exec the reader.
    let script = Path::new(args.get(1)?);
    if !script.is_absolute() || !trust::appropriate(&script.canonicalize().ok()?, true) {
        return None;
    }
    let path = script.canonicalize().ok()?;
    let base = path.file_name()?.to_str()?;
    (!blocked(base) && !interpreter(base)).then_some(path)
}

#[derive(Debug, PartialEq)]
pub struct Peer {
    pid: u32,
    pub display: String,
    hash: String,
    pin: Option<trust::Identity>,
}

impl Peer {
    fn inspect() -> Option<Self> {
        let pid = reader()?;
        let (exe, mut args) = recipient::process(pid)?;
        let exe = Path::new(&exe).canonicalize().ok()?;
        // /bin/sh on supported Macs is a launcher. Wait for the actual
        // interpreter instead of guessing when the launch will have finished.
        if exe == Path::new("/bin/sh") || !trust::appropriate(&exe, true) {
            return None;
        }
        let file = target(&exe, &args)?;
        let mut hash = recipient::digest(&file)?;
        if file != exe {
            hash.push_str(&recipient::digest(&exe)?);
        }
        // macOS /bin/sh can exec its backing shell during startup. Do not
        // present an intermediate image for approval or accept a later swap.
        let (current, argv) = recipient::process(pid)?;
        if Path::new(&current).canonicalize().ok()? != exe || argv != args {
            return None;
        }
        let pin = if file.starts_with("/usr/bin") || file.starts_with("/bin") {
            None
        } else {
            Some(trust::Identity::new("pipe", &file, &hash)?)
        };
        let mut display = String::from("| ");
        let original = args.first()?.clone();
        args[0] = exe.to_str()?.to_owned();
        display.push_str(&recipient::render(&args)?);
        if Path::new(&original).file_name() != exe.file_name() {
            display.push_str(&format!(" [argv0={original:?}]"));
        }
        if file != exe && args.get(1).map(Path::new) != Some(&file) {
            display.push_str(&format!(" [file={file:?}]"));
        }
        let cwd = std::env::current_dir().ok()?;
        display.push_str(&format!(" [cwd={:?}]", cwd.to_str()?));
        if !recipient::safe_text(&display) || reader() != Some(pid) {
            return None;
        }
        Some(Self {
            pid,
            display,
            hash,
            pin,
        })
    }
    pub fn connect() -> Option<Self> {
        if crate::stdout_kind() != crate::StdoutKind::Fifo {
            return None;
        }
        // The shell may still be starting the other half of the pipeline.
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(2) {
            if let Some(peer) = Self::inspect() {
                return Some(peer);
            }
            // Only a still-starting process needs the longer grace period.
            if start.elapsed() >= std::time::Duration::from_millis(200) {
                let pid = reader()?;
                let (exe, _) = recipient::process(pid)?;
                if !matches!(exe.as_str(), "/bin/sh" | "/usr/bin/env") {
                    return None;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        None
    }
    pub fn warning(&self, lang: Lang) -> &'static str {
        if self.pin.as_ref().is_some_and(|p| !p.known()) {
            trust::review(lang)
        } else {
            ""
        }
    }
    pub fn deliver(&self, value: String, newline: bool) -> bool {
        if Self::inspect().as_ref() != Some(self) {
            return false;
        }
        let mut out = std::io::stdout().lock();
        let ok = out.write_all(value.as_bytes()).is_ok()
            && (!newline || out.write_all(b"\n").is_ok())
            && out.flush().is_ok();
        drop(value);
        if ok && let Some(pin) = &self.pin {
            pin.remember();
        }
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordinary_tools_and_obvious_disclosure() {
        for name in [
            "sudo", "cat", "tee", "base64", "xargs", "sh", "python3", "node", "dd", "awk", "pbcopy",
        ] {
            assert!(target(Path::new(name), &[name.into(), "-c".into(), "print".into()]).is_none());
        }
        for name in ["docker", "gh", "wrangler", "custom-cli"] {
            assert!(target(Path::new(name), &[name.into()]).is_some());
        }
    }
}
