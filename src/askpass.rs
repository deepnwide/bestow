//! Askpass accepts only verified system callers and rechecks before replying.
use bestow::*;
use std::io::Write;

const PROG: &str = "bestow";

pub(crate) fn run() {
    let lang = detect_lang();
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [question] = args.as_slice() else {
        fail(PROG, recipient::denied(lang))
    };
    if !recipient::safe_text(question) || question.len() > 256 {
        fail(PROG, recipient::denied(lang))
    }
    let verified = recipient::caller().unwrap_or_else(|| fail(PROG, recipient::denied(lang)));
    let caller_base = &verified.name;
    let (message, warning, hidden) =
        askpass_texts(lang, question, caller_base, &verified.command, None);
    let req = provider::Request {
        kind: provider::Kind::Askpass,
        id: None,
        question: Some(question.trim().to_string()),
        command: verified.command.clone(),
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

    if recipient::caller().as_ref() != Some(&verified) || value.contains(['\n', '\r', '\0']) {
        fail(PROG, recipient::denied(lang))
    }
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
        assert!(is_known_caller("sudo"));
        assert!(is_known_caller("git-remote-https"));
        assert!(!is_known_caller("python3"));
    }
}
