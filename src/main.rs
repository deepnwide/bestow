//! bestow <id> | command  or  bestow <id> -- receiver [args]
mod askpass;
use bestow::*;

const PROG: &str = "bestow";

fn main() {
    // An askpass prompt is untrusted text, never a CLI option or subcommand.
    if recipient::askpass_parent() {
        return askpass::run();
    }
    let lang = detect_lang();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if matches!(args.as_slice(),[flag] if flag=="--version" || flag=="-V") {
        println!("bestow {CLI_VERSION} ({})", std::env::consts::ARCH);
        return;
    }
    #[cfg(all(feature = "phone", target_os = "macos"))]
    if let [command, selector] = args.as_slice()
        && command == "phone"
    {
        if let Err(message) = phone::phone_status(lang, selector) {
            fail(PROG, message);
        }
        return;
    }
    #[cfg(all(feature = "phone", target_os = "macos"))]
    if let [action] = args.as_slice()
        && matches!(action.as_str(), "pair" | "unpair")
    {
        match phone::manage(lang, action == "pair") {
            Ok(message) => eprintln!("{message}"),
            Err(message) => fail(PROG, message),
        }
        return;
    }
    if args
        .iter()
        .take_while(|s| s.as_str() != "--")
        .any(|s| s == "--help" || s == "-h")
    {
        print_help(lang);
        return;
    }
    let split = args.iter().position(|v| v == "--").unwrap_or(args.len());
    let mut newline = false;
    let mut id: Option<String> = None;
    for a in &args[..split] {
        match a.as_str() {
            "-h" | "--help" => {
                print_help(lang);
                return;
            }
            "--newline" => newline = true,
            s if s.starts_with('-') => fail(
                PROG,
                &format!(
                    "{}: {s}",
                    lang.t(
                        "알 수 없는 옵션",
                        "unknown option",
                        "不明なオプション",
                        "未知选项"
                    )
                ),
            ),
            s => {
                if id.is_some() {
                    fail(
                        PROG,
                        lang.t(
                            "id는 하나만 받습니다",
                            "only one id is allowed",
                            "id は1つだけ指定できます",
                            "只能指定一个 id",
                        ),
                    );
                }
                id = Some(s.to_string());
            }
        }
    }
    let id = id.unwrap_or_else(|| fail(PROG, recipient::denied(lang)));
    if !valid_id(&id) {
        fail(
            PROG,
            lang.t(
                "id는 영문·숫자·-·_·. 만, 64자 이내",
                "id must be letters, digits, '-', '_' or '.', up to 64 chars",
                "id は英数字・-・_・. のみ、64文字以内です",
                "id 只能包含字母、数字、-、_、.，最多 64 个字符",
            ),
        );
    }

    #[cfg(target_os = "macos")]
    if args
        .get(split + 1)
        .is_some_and(|s| matches!(s.as_str(), "sudo" | "/usr/bin/sudo"))
    {
        match admin::launch(&args) {
            Some(true) => return,
            Some(false) => fail(
                PROG,
                lang.t(
                    "sudo 인증 취소 또는 명령 실행 실패",
                    "sudo authentication cancelled or command failed",
                    "sudo の認証をキャンセルしたか、実行に失敗しました",
                    "sudo 验证已取消或命令执行失败",
                ),
            ),
            None => fail(PROG, recipient::denied(lang)),
        }
    }
    let receiver = if split == args.len() {
        recipient::Recipient::pipeline()
    } else {
        recipient::Recipient::verify(&args[split + 1..])
    }
    .unwrap_or_else(|| fail(PROG, recipient::denied(lang)));
    if newline
        && args
            .get(split + 1)
            .is_some_and(|s| matches!(s.as_str(), "env-file" | "env-login"))
    {
        fail(PROG, recipient::denied(lang))
    }
    let pipeline = receiver.display.clone();
    let (message, mut warning) = bestow_texts(lang, &id, &pipeline);
    let extra = receiver.warning(lang);
    let mut risks = warnings(lang, &pipeline);
    if !extra.is_empty() {
        risks.push(extra.to_owned());
        warning = format!("{extra}\n{pipeline}\n{warning}");
    }
    let req = provider::Request {
        kind: provider::Kind::Pipe,
        id: Some(id.clone()),
        question: None,
        warnings: risks,
        command: pipeline,
        caller: None,
        hidden: true,
        lang,
        message,
        warning,
        host: provider::host_name(),
    };
    let value = provider::obtain(&req).unwrap_or_else(|e| fail(PROG, &e));

    if !receiver.deliver(value, newline) {
        fail(
            PROG,
            lang.t(
                "수신 프로그램 실행 또는 전달 실패",
                "Recipient or delivery failed",
                "受信先への引き渡しに失敗しました",
                "接收程序运行或传递失败",
            ),
        );
    }
}

fn print_help(lang: Lang) {
    #[cfg(all(feature = "phone", target_os = "macos"))]
    eprintln!(
        "bestow pair / bestow unpair    {}\nbestow phone list / bestow phone reset",
        lang.t(
            "폰 한 대 연결·교체 / 해제",
            "Pair or replace one phone / disconnect",
            "スマホ1台の接続・変更 / 解除",
            "配对或更换一部手机 / 解除配对"
        )
    );
    eprintln!(
        "bestow --version\nbestow <id> [--newline] | command [args]\nbestow <id> -- sudo /usr/bin/command [args]\nbestow <id> -- env-login .env USERNAME PASSWORD\nbestow <id> -- gh secret set KEY --repo OWNER/REPO\nbestow <id> -- gh auth login --with-token\nbestow <id> -- wrangler secret put KEY --name WORKER\nbestow <id> -- env-file .env KEY\nbestow <id> [--newline] -- command [args]\n{}",
        lang.t(
            "확인한 명령에 파이프로 전달합니다. 수신 명령의 출력을 숨기려면 -- 형식을 쓰세요.",
            "Pipe to a reviewed command. Use -- to suppress receiver output.",
            "確認したコマンドにパイプで渡します。受信先の出力を隠すには -- を使います。",
            "通过管道传给已确认的命令。使用 -- 可隐藏接收程序的输出。"
        )
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_validation() {
        assert!(valid_id("github-token"));
        assert!(valid_id("a.b_c"));
        assert!(!valid_id(""));
        assert!(!valid_id("a b"));
        assert!(!valid_id("x;rm"));
        assert!(!valid_id(&"a".repeat(65)));
    }
}
