// Remember only a local executable identity. Never store requests, arguments,
// values, or credentials. This is change detection within a trusted account.
use crate::{Lang, github, recipient};
use std::fs;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub(crate) fn appropriate(path: &Path, executable: bool) -> bool {
    let Ok(m) = fs::symlink_metadata(path) else {
        return false;
    };
    #[cfg(target_os = "macos")]
    // SAFETY: geteuid takes no arguments and returns the process user ID.
    if ![0, unsafe { libc::geteuid() }].contains(&m.uid()) {
        return false;
    }
    m.is_file() && m.mode() & 0o022 == 0 && (!executable || m.mode() & 0o111 != 0)
}

#[derive(PartialEq, Debug, Clone)]
pub(crate) struct Identity {
    file: PathBuf,
    stamp: String,
}

impl Identity {
    pub fn new(role: &str, path: &Path, hash: &str) -> Option<Self> {
        let dir = github::home()?.join(".bestow-trust");
        let name = if role == "provider" {
            "input"
        } else {
            path.file_name()?.to_str()?
        };
        let text = path.to_str()?;
        if !recipient::safe_text(text) || name.len() > 220 {
            return None;
        }
        Some(Self {
            file: dir.join(format!("{role}-{name}")),
            stamp: format!("{hash} {text}"),
        })
    }
    fn private_dir(&self) -> bool {
        let dir = self.file.parent().unwrap();
        fs::symlink_metadata(dir).is_ok_and(|m| {
            #[cfg(target_os = "macos")]
            // SAFETY: geteuid has no preconditions.
            if m.uid() != unsafe { libc::geteuid() } {
                return false;
            }
            m.is_dir() && m.mode() & 0o077 == 0
        })
    }
    pub fn known(&self) -> bool {
        self.private_dir()
            && appropriate(&self.file, false)
            && fs::read_to_string(&self.file).is_ok_and(|s| s == self.stamp)
    }
    pub fn remember(&self) {
        use std::io::Write;
        if self.known() {
            return;
        }
        let dir = self.file.parent().unwrap();
        let _ = fs::DirBuilder::new().mode(0o700).create(dir);
        if !self.private_dir() {
            return;
        }
        let tmp = dir.join(format!(".pending-{}", std::process::id()));
        if let Ok(mut file) = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)
        {
            if file.write_all(self.stamp.as_bytes()).is_err()
                || fs::rename(&tmp, &self.file).is_err()
            {
                let _ = fs::remove_file(tmp);
            }
        }
    }
}

pub(crate) fn review(lang: Lang) -> &'static str {
    lang.t("처음 사용하거나 변경된 프로그램입니다. 경로와 설치 출처를 확인한 뒤에만 승인하세요. 수신 프로그램이 값을 기록할 수 있습니다.",
    "New or changed program. Verify its path and origin before approving. It may log what it receives.",
    "初回または変更されたプログラムです。パスと入手元を確認して承認してください。値を記録する可能性があります。",
    "程序首次使用或已更改。请核对路径和来源再批准。程序可能记录收到的值。")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changed_program_needs_new_consent() {
        let dir = std::env::temp_dir().join(format!("bestow-pin-{}", std::process::id()));
        let mut pin = Identity {
            file: dir.join("receiver-tool"),
            stamp: "a /tool".into(),
        };
        assert!(!pin.known());
        pin.remember();
        assert!(pin.known());
        pin.stamp = "b /tool".into();
        assert!(!pin.known());
        pin.stamp = "a /other/tool".into();
        assert!(!pin.known());
        fs::remove_dir_all(dir).unwrap();
    }
}
