//! Atomic one-key and login updates for simple, single-line .env files.
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::PathBuf,
};

#[derive(Debug, PartialEq)]
pub(crate) struct Target {
    path: PathBuf,
    key: String,
    stamp: Option<(u64, u64, i64, i64, u64)>,
}

pub(crate) fn key(s: &str) -> bool {
    s.len() <= 128
        && s.as_bytes()
            .first()
            .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn stamp(m: &fs::Metadata) -> Option<(u64, u64, i64, i64, u64)> {
    if !m.is_file() || m.nlink() != 1 || m.len() > 1024 * 1024 || m.mode() & 0o022 != 0 {
        return None;
    }
    #[cfg(target_os = "macos")]
    if m.uid() != unsafe { libc::geteuid() } {
        return None;
    }
    Some((m.dev(), m.ino(), m.ctime(), m.ctime_nsec(), m.len()))
}

impl Target {
    pub(crate) fn inspect(path: &str, name: &str) -> Option<Self> {
        let input = std::env::current_dir().ok()?.join(path);
        let file = input.file_name()?.to_str()?;
        if !key(name) || !(file == ".env" || file.starts_with(".env.")) {
            return None;
        }
        let path = input.parent()?.canonicalize().ok()?.join(file);
        let stamp = match path.symlink_metadata() {
            Ok(m) => Some(stamp(&m)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            _ => return None,
        };
        Some(Self {
            path,
            key: name.into(),
            stamp,
        })
    }
    pub(crate) fn display(&self) -> Option<String> {
        crate::recipient::render(&[
            "env-file".into(),
            self.path.to_str()?.into(),
            self.key.clone(),
        ])
    }
    pub(crate) fn display_login(&self, password_key: &str) -> Option<String> {
        if !key(password_key) || password_key == self.key {
            return None;
        }
        crate::recipient::render(&[
            "env-login".into(),
            self.path.to_str()?.into(),
            self.key.clone(),
            password_key.into(),
        ])
    }
    pub(crate) fn update(&self, value: &str, password_key: Option<&str>) -> Option<()> {
        let path = self.path.to_str()?;
        if Self::inspect(path, &self.key)?.ne(self) {
            return None;
        }
        let mut text = String::new();
        if let Some(expected) = self.stamp {
            let mut options = OpenOptions::new();
            #[cfg(target_os = "macos")]
            options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
            let mut f = options.read(true).open(&self.path).ok()?;
            if stamp(&f.metadata().ok()?)? != expected {
                return None;
            }
            f.read_to_string(&mut text).ok()?;
        }
        let output = if let Some(key) = password_key {
            self.display_login(key)?;
            let (user, password) = value.split_once('\n')?;
            if user.trim().is_empty() || user.len() > 256 || password.len() > 1024 {
                return None;
            }
            let first = replace(&text, &self.key, user)?;
            replace(&first, key, password)?
        } else {
            replace(&text, &self.key, value)?
        };
        let dir = self.path.parent()?;
        let mut random = [0u8; 16];
        File::open("/dev/urandom")
            .ok()?
            .read_exact(&mut random)
            .ok()?;
        let tmp = dir.join(format!(".bestow-{:032x}", u128::from_le_bytes(random)));
        let mut new = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)
            .ok()?;
        let mut commit = || -> Option<()> {
            new.write_all(output.as_bytes()).ok()?;
            new.sync_all().ok()?;
            if Self::inspect(path, &self.key)?.ne(self) {
                return None;
            }
            if self.stamp.is_some() {
                fs::rename(&tmp, &self.path).ok()?
            } else {
                fs::hard_link(&tmp, &self.path).ok()?
            }
            Some(())
        };
        let result = commit();
        let _ = fs::remove_file(tmp);
        result
    }
}

fn replace(text: &str, key_name: &str, value: &str) -> Option<String> {
    if value.is_empty()
        || value.chars().any(char::is_control)
        || value.contains('\'')
        || value.ends_with('\\')
        || text.contains('\0')
        || text.starts_with('\u{feff}')
    {
        return None;
    }
    let encoded = if value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"_-./=:+@%".contains(&b))
    {
        value.to_owned()
    } else {
        format!("'{value}'")
    };
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out = String::new();
    let mut seen = false;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\r', '\n']);
        let trimmed = body.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            out.push_str(line);
            continue;
        }
        let (lhs, rhs) = body.split_once('=')?;
        let name = lhs
            .trim()
            .strip_prefix("export ")
            .unwrap_or(lhs.trim())
            .trim();
        if !key(name) || rhs.trim_end().ends_with('\\') {
            return None;
        }
        let first = rhs.trim_start().chars().next();
        if let Some(q @ ('\'' | '"' | '\x60')) = first {
            let end = rhs.trim_start()[1..].find(q)?;
            let tail = rhs.trim_start()[end + 2..].trim_start();
            if !(tail.is_empty() || tail.starts_with('#')) {
                return None;
            }
        }
        if name == key_name {
            if seen {
                return None;
            }
            seen = true;
            out.push_str(lhs);
            out.push('=');
            out.push_str(&encoded);
            out.push_str(&line[body.len()..]);
        } else {
            out.push_str(line)
        }
    }
    if !seen {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push_str(eol)
        }
        out.push_str(key_name);
        out.push('=');
        out.push_str(&encoded);
        out.push_str(eol);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn updates_only_one_key() {
        assert_eq!(
            replace("# test\r\nKEEP=a\r\nexport TOKEN=b\r\n", "TOKEN", "c #d").unwrap(),
            "# test\r\nKEEP=a\r\nexport TOKEN='c #d'\r\n"
        );
        assert!(replace("TOKEN=a\nTOKEN=b", "TOKEN", "c").is_none());
        assert!(replace("A='start\nTOKEN=old\n'", "TOKEN", "c").is_none());
        assert!(replace("", "TOKEN", "line\nOTHER=x").is_none());
    }
}
