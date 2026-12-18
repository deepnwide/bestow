//! 팝업 문구 미리보기: `cargo run --example preview [ko|en|ja|zh]`
//! 실제 bestow / bestow-askpass 와 같은 함수로 문구를 만든다. 인자가 없으면 시스템 언어.

use bestow::{Lang, askpass_texts, bestow_texts, detect_lang};

fn show(title: &str, message: &str, warning: &str, hidden: bool) {
    println!("════════ {title} ════════");
    if !warning.is_empty() {
        println!("[1: warning alert, default = deny]\n{warning}\n");
        print!("[2: ");
    } else {
        print!("[");
    }
    println!("input, {}]", if hidden { "masked" } else { "visible" });
    println!("{message}\n");
}

fn main() {
    let lang = std::env::args()
        .nth(1)
        .map(|s| Lang::from_tag(&s))
        .unwrap_or_else(detect_lang);
    let git_cmd = "/usr/libexec/git-core/git-remote-https origin https://github.com/me/repo.git";

    let (m, w) = bestow_texts(
        lang,
        "github-token",
        "bestow github-token | gh auth login --with-token",
    );
    show("bestow — ok", &m, &w, true);

    let (m, w) = bestow_texts(lang, "api-key", "bestow api-key | cat");
    show("bestow — | cat", &m, &w, true);

    let (m, w) = bestow_texts(lang, "api-key", "echo $(bestow api-key)");
    show("bestow — $(…)", &m, &w, true);

    let (m, w, h) = askpass_texts(
        lang,
        "Password:",
        "sudo",
        "sudo -A -k id -u",
        Some("SUDO_ASKPASS=… sudo -A -k id -u"),
    );
    show("askpass — sudo", &m, &w, h);

    let (m, w, h) = askpass_texts(
        lang,
        "Username for 'https://github.com': ",
        "git-remote-https",
        git_cmd,
        Some("GIT_ASKPASS=… git push"),
    );
    show("askpass — git username", &m, &w, h);

    let (m, w, h) = askpass_texts(
        lang,
        "Password:",
        "python3",
        "python3 steal.py",
        Some("SUDO_ASKPASS=… python3 steal.py"),
    );
    show("askpass — unknown", &m, &w, h);
}
