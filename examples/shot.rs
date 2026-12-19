//! README 스크린샷용: 실제 팝업을 띄운다.
//! `cargo run --example shot -- <ko|en|ja|zh> <ok|sudo|git-user>`

use bestow::{Lang, Prompt, ask, askpass_texts, bestow_texts};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let lang = Lang::from_tag(a.first().map(String::as_str).unwrap_or("en"));
    let case = a.get(1).map(String::as_str).unwrap_or("ok");
    let (message, warning, hidden) = match case {
        "sudo" => askpass_texts(
            lang,
            "Password:",
            "sudo",
            r#""/usr/bin/sudo" "-k" "-A" "--" "/usr/bin/id" "-u" [mac-admin cwd="/"]"#,
            None,
        ),
        "git-user" => askpass_texts(
            lang,
            "Username for 'https://github.com': ",
            "git-remote-https",
            "git-remote-https origin https://github.com/acme/private-repo.git",
            Some("GIT_ASKPASS=$(command -v bestow) git push"),
        ),
        _ => {
            let (m, w) = bestow_texts(
                lang,
                "github-token",
                "/opt/homebrew/bin/gh auth login --with-token",
            );
            (m, w, true)
        }
    };
    let r = ask(
        lang,
        &Prompt {
            message: &message,
            warning: &warning,
            hidden,
        },
    );
    eprintln!(
        "{}",
        if r.is_ok() {
            "entered"
        } else {
            "denied/timeout"
        }
    );
}
