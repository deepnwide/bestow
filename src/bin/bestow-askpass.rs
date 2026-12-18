//! bestow-askpass — sudo / ssh / git 의 askpass 프로그램.
//!
//! 설정 예:
//!   SUDO_ASKPASS=$(which bestow-askpass) sudo -A <명령>
//!   SSH_ASKPASS=$(which bestow-askpass) SSH_ASKPASS_REQUIRE=force ssh <호스트>
//!   GIT_ASKPASS=$(which bestow-askpass) git push
//!
//! 호출자는 argv[1]에 묻는 문구(예: "Password:")를 주고, stdout(파이프)으로 답을 읽는다.
//! - 부모가 셸이면(에이전트가 직접 실행) 거부한다.
//! - 부모가 알려진 호출자가 아니면 빨간 경고창을 먼저 띄운다.
//! - "Username"을 묻는 경우는 입력값을 가리지 않는다.

use bestow::*;
use std::io::Write;

const PROG: &str = "bestow-askpass";

const SHELLS: &[&str] = &[
    "sh", "bash", "zsh", "fish", "dash", "ksh", "tcsh", "csh", "nu",
];

fn main() {
    let lang = detect_lang();
    let question = std::env::args().nth(1).unwrap_or_default();

    let ppid = std::os::unix::process::parent_id();
    let caller = exe_name(ppid).unwrap_or_default();
    let caller_base = caller.trim_start_matches('-'); // 로그인 셸은 "-zsh"

    if is_shell(caller_base) {
        fail(
            PROG,
            lang.t(
                "셸에서 직접 실행할 수 없습니다. SUDO_ASKPASS 등으로 지정해 sudo/ssh/git이 부르게 하세요",
                "cannot be run from a shell. Set it as SUDO_ASKPASS (etc.) so sudo/ssh/git call it",
                "シェルから直接実行できません。SUDO_ASKPASS などに設定し、sudo/ssh/git から呼び出させてください",
                "不能从 shell 直接运行。请将其设为 SUDO_ASKPASS 等，由 sudo/ssh/git 调用",
            ),
        );
    }
    match stdout_kind() {
        StdoutKind::Fifo => {}
        other => fail(
            PROG,
            &format!(
                "{} ({other:?})",
                lang.t(
                    "stdout이 파이프가 아닙니다",
                    "stdout is not a pipe",
                    "stdout がパイプではありません",
                    "stdout 不是管道"
                )
            ),
        ),
    }

    let caller_cmd = cmdline(ppid).unwrap_or_else(|| caller.clone());
    let outer = outer_command(ppid);
    let (message, warning, hidden) =
        askpass_texts(lang, &question, caller_base, &caller_cmd, outer.as_deref());

    let req = provider::Request {
        kind: provider::Kind::Askpass,
        id: None,
        question: Some(question.trim().to_string()),
        command: outer.unwrap_or_else(|| caller_cmd.clone()),
        caller: Some(display_caller(caller_base).to_string()),
        hidden,
        lang,
        warnings: if warning.is_empty() {
            vec![]
        } else {
            vec![warning.clone()]
        },
        message,
        warning,
        host: provider::host_name(),
    };
    let value = provider::obtain(&req).unwrap_or_else(|e| fail(PROG, &e));

    let mut out = std::io::stdout().lock();
    let res = out
        .write_all(value.as_bytes())
        .and_then(|_| out.write_all(b"\n"))
        .and_then(|_| out.flush());
    drop(value);
    if res.is_err() {
        fail(
            PROG,
            lang.t(
                "호출자에게 값을 넘기지 못했습니다",
                "could not pass the value to the caller",
                "呼び出し元に値を渡せませんでした",
                "无法将值传给调用方",
            ),
        );
    }
}

fn is_shell(name: &str) -> bool {
    SHELLS.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn username_detection() {
        assert!(is_username_question("Username for 'https://github.com': "));
        assert!(!is_username_question(
            "Password for 'https://me@github.com': "
        ));
        assert!(!is_username_question("Password:"));
        assert!(!is_username_question(
            "Enter passphrase for key '/Users/x/.ssh/id_ed25519':"
        ));
        assert!(!is_username_question(""));
    }

    #[test]
    fn callers() {
        assert!(is_shell("zsh"));
        assert!(is_shell("bash"));
        assert!(!is_shell("sudo"));
        assert!(is_known_caller("sudo"));
        assert!(is_known_caller("git-remote-https"));
        assert!(!is_known_caller("python3"));
    }
}
