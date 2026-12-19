//! Only the launcher chooses the command. The askpass helper reconstructs it
//! from that same live bestow process, never from the sudo password prompt.
use crate::recipient::{protected, render};
use std::path::Path;
use std::process::{Command, Stdio};

unsafe extern "C" {
    fn bw_system_sudo() -> bool;
    fn bw_sudo_launcher() -> i32;
}

const SUDO: &str = "/usr/bin/sudo";
const PROMPT: &str = "Administrator password:";

fn command(args: &[String]) -> Option<Vec<String>> {
    let [id, sep, sudo, rest @ ..] = args else {
        return None;
    };
    if !crate::valid_id(id) || sep != "--" || !matches!(sudo.as_str(), "sudo" | SUDO) {
        return None;
    }
    let mut cmd = vec![SUDO.into(), "-k".into(), "-A".into()];
    let rest = if let [flag, tail @ ..] = rest
        && flag == "-l"
    {
        cmd.push("-l".into());
        tail
    } else {
        rest
    };
    let [program, tail @ ..] = rest else {
        return None;
    };
    if program.starts_with('-') || program.contains('=') {
        return None;
    }
    let path = Path::new(program);
    let target = if path.is_absolute() {
        path.to_owned()
    } else {
        if program.contains('/') {
            return None;
        }
        ["/usr/bin", "/bin", "/usr/sbin", "/sbin"]
            .iter()
            .map(|root| Path::new(root).join(program))
            .find(|p| p.is_file())?
    };
    if !protected(&target, true) || target == Path::new(SUDO) {
        return None;
    }
    cmd.push("--".into());
    cmd.push(target.to_str()?.to_owned());
    cmd.extend_from_slice(tail);
    display(id, &cmd)?;
    Some(cmd)
}

fn display(id: &str, cmd: &[String]) -> Option<String> {
    let cwd = std::env::current_dir().ok()?;
    let text = format!("{} [{} cwd={:?}]", render(cmd)?, id, cwd.to_str()?);
    crate::recipient::safe_text(&text).then_some(text)
}

pub fn launch(args: &[String]) -> Option<bool> {
    let cmd = command(args)?;
    // SAFETY: no arguments, checks only the fixed system sudo path.
    if !unsafe { bw_system_sudo() } {
        return None;
    }
    let helper = std::env::current_exe().ok()?.canonicalize().ok()?;
    // Use an independent askpass channel. Never feed a password to the
    // command's stdin, even if sudo policy requires no authentication.
    let status = Command::new(SUDO)
        .args(["-p", PROMPT])
        .args(&cmd[1..])
        .env("SUDO_ASKPASS", helper)
        .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()?;
    Some(status.success())
}

pub(crate) fn caller() -> Option<String> {
    if std::env::args().nth(1).as_deref() != Some(PROMPT) {
        return None;
    }
    // SAFETY: the native check uses only the current helper's process tree.
    let pid = unsafe { bw_sudo_launcher() };
    if pid <= 1 {
        return None;
    }
    let (exe, args) = crate::recipient::process(pid as u32)?;
    if Path::new(&exe).canonicalize().ok()? != std::env::current_exe().ok()?.canonicalize().ok()? {
        return None;
    }
    let args = args.get(1..)?;
    let cmd = command(args)?;
    display(&args[0], &cmd)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plan(tail: &[&str]) -> Option<Vec<String>> {
        let mut args = vec!["mac-admin".into(), "--".into(), "sudo".into()];
        args.extend(tail.iter().map(|s| s.to_string()));
        command(&args)
    }
    #[test]
    fn fixed_askpass_and_literal_argv() {
        assert_eq!(
            plan(&["mdutil", "-i", "off", "/Volumes/Example"]).unwrap(),
            [
                SUDO,
                "-k",
                "-A",
                "--",
                "/usr/bin/mdutil",
                "-i",
                "off",
                "/Volumes/Example"
            ]
        );
        assert_eq!(
            plan(&["-l", "/usr/bin/true"]).unwrap(),
            [SUDO, "-k", "-A", "-l", "--", "/usr/bin/true"]
        );
        for a in [
            "-S",
            "-p",
            "-E",
            "PATH=/tmp",
            "./tool",
            "sudo",
            "/tmp/no-tool",
        ] {
            assert!(plan(&[a, "/usr/bin/true"]).is_none());
        }
        assert!(plan(&["mdutil", "bad\ncommand"]).is_none());
        assert!(plan(&["mdutil", &"x".repeat(801)]).is_none());
        assert!(caller().is_none());
    }
}
