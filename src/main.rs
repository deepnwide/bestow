//! bestow — 비밀 값을 사용자에게 입력받아 파이프로만 내보낸다.
//!
//! 사용: `bestow <id> | <소비자 명령>`
//! - stdout이 파이프(FIFO)가 아니면 거부한다. 에이전트가 단독 실행하면
//!   출력이 일반 파일로 캡처되므로(Claude Code에서 확인) 값이 컨텍스트로 가지 않는다.
//! - 부모 셸의 명령줄을 읽어 파이프라인 전체를 팝업에 보여준다.
//! - 문구는 시스템 언어(한국어/영어/일본어/중국어)를 따른다. `BESTOW_LANG=ko|en|ja|zh`로 강제 가능.

use bestow::*;
use std::io::Write;

const PROG: &str = "bestow";

fn main() {
    let lang = detect_lang();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut newline = false;
    let mut id: Option<String> = None;
    for a in &args {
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
    let id = id.unwrap_or_else(|| {
        fail(
            PROG,
            lang.t(
                "사용: bestow <id> | <명령>",
                "usage: bestow <id> | <command>",
                "使い方: bestow <id> | <コマンド>",
                "用法: bestow <id> | <命令>",
            ),
        )
    });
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

    match stdout_kind() {
        StdoutKind::Fifo => {}
        other => fail(
            PROG,
            &match lang {
                Lang::Ko => format!(
                    "stdout이 파이프가 아닙니다({other:?}). `bestow {id} | <명령>` 형태로만 쓸 수 있습니다"
                ),
                Lang::En => format!(
                    "stdout is not a pipe ({other:?}). Use it only as `bestow {id} | <command>`"
                ),
                Lang::Ja => format!(
                    "stdout がパイプではありません({other:?})。`bestow {id} | <コマンド>` の形でのみ使えます"
                ),
                Lang::Zh => {
                    format!("stdout 不是管道({other:?})。只能以 `bestow {id} | <命令>` 的形式使用")
                }
            },
        ),
    }

    let ppid = std::os::unix::process::parent_id();
    let pipeline = outer_command(ppid)
        .or_else(|| cmdline(ppid))
        .unwrap_or_else(|| {
            lang.t(
                "(명령을 읽지 못함)",
                "(could not read the command)",
                "(コマンドを読み取れませんでした)",
                "(无法读取命令)",
            )
            .into()
        });
    let (message, warning) = bestow_texts(lang, &id, &pipeline);
    let req = provider::Request {
        kind: provider::Kind::Pipe,
        id: Some(id.clone()),
        question: None,
        warnings: warnings(lang, &pipeline),
        command: pipeline,
        caller: None,
        hidden: true,
        lang,
        message,
        warning,
        host: provider::host_name(),
    };
    let value = provider::obtain(&req).unwrap_or_else(|e| fail(PROG, &e));

    let mut out = std::io::stdout().lock();
    let res = out
        .write_all(value.as_bytes())
        .and_then(|_| {
            if newline {
                out.write_all(b"\n")
            } else {
                Ok(())
            }
        })
        .and_then(|_| out.flush());
    drop(value);
    if res.is_err() {
        fail(
            PROG,
            lang.t(
                "파이프에 쓰지 못했습니다",
                "could not write to the pipe",
                "パイプに書き込めませんでした",
                "无法写入管道",
            ),
        );
    }
}

fn print_help(lang: Lang) {
    eprintln!(
        "{}",
        lang.t(
            "bestow <id> [--newline] | <명령>\n\n\
             팝업으로 비밀 값을 입력받아 파이프로만 넘깁니다.\n\
             stdout이 파이프가 아니면 거부합니다.\n\n\
             예: bestow github-token | gh auth login --with-token",
            "bestow <id> [--newline] | <command>\n\n\
             Asks for a secret in a popup and passes it only through a pipe.\n\
             Refuses when stdout is not a pipe.\n\n\
             Example: bestow github-token | gh auth login --with-token",
            "bestow <id> [--newline] | <コマンド>\n\n\
             ポップアップでシークレットを入力させ、パイプにだけ渡します。\n\
             stdout がパイプでなければ拒否します。\n\n\
             例: bestow github-token | gh auth login --with-token",
            "bestow <id> [--newline] | <命令>\n\n\
             通过弹窗输入密钥，并且只通过管道传递。\n\
             stdout 不是管道时拒绝执行。\n\n\
             示例: bestow github-token | gh auth login --with-token",
        )
    );
}

fn valid_id(id: &str) -> bool {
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
    fn id_validation() {
        assert!(valid_id("github-token"));
        assert!(valid_id("a.b_c"));
        assert!(!valid_id(""));
        assert!(!valid_id("a b"));
        assert!(!valid_id("x;rm"));
        assert!(!valid_id(&"a".repeat(65)));
    }
}
