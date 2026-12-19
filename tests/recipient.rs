use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};

#[test]
fn captured_stdout_is_never_a_consumer() {
    // Command::output supplies a real anonymous pipe, as an agent can do.
    for args in [
        vec!["fixture"],
        vec!["fixture", "--", "/bin/cat"],
        vec!["fixture", "--", "/bin/sh", "-c", "cat"],
        vec!["fixture", "--", "/tmp/unverified"],
        vec!["fixture", "--", "/usr/bin/wc", "-c", "extra"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_bestow"))
            .args(args)
            .env("BESTOW_LANG", "en")
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
        assert!(String::from_utf8_lossy(&out.stderr).contains("Cannot verify"));
    }
}

#[test]
fn unsafe_provider_and_spoofed_caller_are_refused() {
    let dir = std::env::temp_dir().join(format!("bestow-hostile-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let fake = dir.join("ssh");
    std::fs::write(&fake, "#!/bin/sh\necho injected >&2\necho fake-value\n").unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o777)).unwrap();
    std::fs::create_dir(dir.join("bestow")).unwrap();
    std::fs::write(
        dir.join("bestow/config"),
        format!("provider = {}", fake.display()),
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_bestow"))
        .args(["fixture", "--", "/usr/bin/wc", "-c"])
        .env("BESTOW_PROVIDER", &fake)
        .env("XDG_CONFIG_HOME", &dir)
        .env("BESTOW_LANG", "en")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&out.stderr).contains("injected"));
    // Execute a copy of this test runner under an allowlisted name.
    std::fs::copy(std::env::current_exe().unwrap(), &fake).unwrap();
    let status = Command::new(&fake)
        .args(["--exact", "spoofed_parent"])
        .env("BESTOW_SPOOF", "1")
        .stdin(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn spoofed_parent() {
    if std::env::var_os("BESTOW_SPOOF").is_none() {
        return;
    }
    let out = Command::new(env!("CARGO_BIN_EXE_bestow"))
        .arg("prompt")
        .env("BESTOW_LANG", "en")
        .env("BESTOW_PROVIDER", "/missing")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("Cannot verify"),
        "{out:?}"
    );
}

#[cfg(target_os = "macos")]
mod pipeline {
    use super::*;
    use std::os::fd::OwnedFd;

    // Run only in a fresh test process. Keep harness output off the test pipe.
    #[test]
    fn writer() {
        let Ok(mode) = std::env::var("BESTOW_TEST_PIPE_WRITER") else {
            return;
        };
        // SAFETY: this isolated helper inherits the write end on fd 0 and
        // exits without running any more tests or printing harness output.
        assert_eq!(unsafe { libc::dup2(0, 1) }, 1);
        let peer = bestow::pipe::Peer::connect().unwrap();
        if mode == "wrapper" {
            assert!(
                peer.display.contains("fixture-cli") && peer.display.contains("--password-stdin")
            );
            assert!(!peer.warning(bestow::Lang::En).is_empty());
            let path = std::env::current_dir().unwrap().join("fixture-cli");
            // Only touch the temporary script created by this test.
            assert_eq!(std::fs::read_to_string(&path).unwrap(), WRAPPER);
            let replacement = path.with_extension("replacement");
            std::fs::write(&replacement, "#!/bin/sh\nexit 9\n").unwrap();
            std::fs::set_permissions(&replacement, std::fs::Permissions::from_mode(0o700)).unwrap();
            std::fs::rename(replacement, &path).unwrap();
            assert!(!peer.deliver("must-not-arrive".into(), false));
            std::process::exit(0)
        }
        assert!(peer.display.contains("/usr/bin/wc"));
        if mode == "deny" {
            std::process::exit(0)
        }
        assert!(peer.deliver("dummy-123".into(), mode == "newline"));
        std::process::exit(0)
    }

    #[test]
    fn real_reader_sees_only_approved_bytes() {
        for (mode, count) in [("approve", "9"), ("newline", "10"), ("deny", "0")] {
            let mut counter = Command::new("/usr/bin/wc")
                .arg("-c")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let write = OwnedFd::from(counter.stdin.take().unwrap());
            let result = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "pipeline::writer", "--nocapture"])
                .env("BESTOW_TEST_PIPE_WRITER", mode)
                .stdin(write)
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{:?}",
                String::from_utf8_lossy(&result.stderr)
            );
            let output = counter.wait_with_output().unwrap();
            assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), count);
            assert!(!String::from_utf8_lossy(&result.stdout).contains("dummy-123"));
        }
    }
    const WRAPPER: &str = "#!/bin/sh\nprintf ready\nvalue=$(cat)\ntest -z \"$value\"\n";

    #[test]
    fn wrapper_change_during_approval_stops_delivery() {
        let dir = std::env::temp_dir().join(format!("bestow-wrapper-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("fixture-cli");
        std::fs::write(&path, WRAPPER).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
        let mut sink = Command::new(&path)
            .arg("--password-stdin")
            .stdout(Stdio::piped())
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        // Replace the file during approval, after the shell has opened it.
        let mut ready = [0; 5];
        std::io::Read::read_exact(&mut sink.stdout.take().unwrap(), &mut ready).unwrap();
        assert_eq!(&ready, b"ready");
        let write = OwnedFd::from(sink.stdin.take().unwrap());
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "pipeline::writer", "--nocapture"])
            .env("BESTOW_TEST_PIPE_WRITER", "wrapper")
            .current_dir(&dir)
            .stdin(write)
            .output()
            .unwrap();
        let status = sink.wait().unwrap();
        std::fs::remove_dir_all(dir).unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(status.success(), "{status:?}");
    }

    #[test]
    fn shell_reader_is_checked_before_any_prompt() {
        for shell in ["/bin/zsh", "/bin/bash"] {
            for (command, reason) in [
                ("/usr/bin/wc -c", "Untrusted input provider"),
                ("/bin/cat", "Cannot verify"),
                ("/usr/bin/tee", "Cannot verify"),
                ("/bin/sh -c 'cat'", "Cannot verify"),
            ] {
                let out = Command::new(shell)
                    .args([
                        "-f",
                        "-c",
                        &format!(r#"set -o pipefail; "$1" fixture | {command}"#),
                        "test",
                        env!("CARGO_BIN_EXE_bestow"),
                    ])
                    .env("BESTOW_PROVIDER", "/missing")
                    .env("BESTOW_LANG", "en")
                    .output()
                    .unwrap();
                assert!(!out.status.success());
                assert!(
                    String::from_utf8_lossy(&out.stderr).contains(reason),
                    "{shell} {command}: {out:?}"
                );
                assert!(
                    out.stdout.is_empty() || String::from_utf8_lossy(&out.stdout).trim() == "0"
                );
            }
        }
    }
}
