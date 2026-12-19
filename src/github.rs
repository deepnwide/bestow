//! Explicit GitHub Actions secret updates. No inferred repository, shell or login override.
use crate::recipient::clean;
use std::path::{Path, PathBuf};
use std::process::Command;

const REQUIREMENT: &str = "-R=anchor apple generic and identifier \"gh\" and certificate leaf[subject.OU] = \"VEKTX9H2N7\" and certificate leaf[field.1.2.840.113635.100.6.1.13] exists";

pub(crate) fn target(args: &[String]) -> bool {
    if matches!(args, [_,group,action,flag] if group=="auth" && action=="login" && flag=="--with-token")
    {
        return true;
    }
    let [_, group, action, name, flag, repo] = args else {
        return false;
    };
    let Some((owner, project)) = repo.split_once('/') else {
        return false;
    };
    let valid = |s: &str| {
        !s.is_empty()
            && !s.starts_with(['-', '.'])
            && !s.ends_with('.')
            && s.len() <= 100
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    group == "secret"
        && action == "set"
        && matches!(flag.as_str(), "--repo" | "-R")
        && name
            .as_bytes()
            .first()
            .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        && name.len() <= 100
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && !name.to_ascii_uppercase().starts_with("GITHUB_")
        && valid(owner)
        && valid(project)
}

#[cfg(target_os = "macos")]
pub(crate) fn home() -> Option<PathBuf> {
    use std::{ffi::CStr, ffi::OsStr, os::unix::ffi::OsStrExt};
    let mut account = std::mem::MaybeUninit::<libc::passwd>::uninit();
    let mut record = std::ptr::null_mut();
    let mut storage = vec![0u8; 16384];
    // Copy the OS account directory while the getpwuid_r buffer is alive.
    unsafe {
        if libc::getuid() != libc::geteuid()
            || libc::getpwuid_r(
                libc::getuid(),
                account.as_mut_ptr(),
                storage.as_mut_ptr().cast(),
                storage.len(),
                &mut record,
            ) != 0
            || record.is_null()
            || (*record).pw_dir.is_null()
        {
            return None;
        }
        let dir = PathBuf::from(OsStr::from_bytes(
            CStr::from_ptr((*record).pw_dir).to_bytes(),
        ));
        dir.is_absolute().then_some(dir)
    }
}
#[cfg(not(target_os = "macos"))]
pub(crate) fn home() -> Option<PathBuf> {
    None
}

pub(crate) fn resolve(s: &str) -> Option<PathBuf> {
    use std::os::unix::fs::MetadataExt;
    let home = home()?;
    let p = Path::new(s);
    let roots = [
        home.join(".local/bin"),
        home.join(".local/share/bestow"),
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
        home.join(".cargo/bin"),
        home.join(".npm-global/bin"),
    ];
    let path = if p.is_absolute() {
        p.to_owned()
    } else {
        if p.components().count() != 1 {
            return None;
        }
        // Never skip a shadowing wrapper to silently select another account.
        std::env::split_paths(&std::env::var_os("PATH")?)
            .map(|d| d.join(s))
            .find(|file| file.is_file())
            .or_else(|| {
                if s == "gh" {
                    Some(home.join(".local/share/bestow/gh"))
                } else {
                    None
                }
            })?
    };
    if !roots
        .iter()
        .any(|root| Some(root.as_path()) == path.parent())
    {
        return None;
    }
    let file = path.canonicalize().ok()?;
    if !roots.iter().any(|root| file.starts_with(root))
        && ![
            "/opt/homebrew/Cellar/gh",
            "/usr/local/Cellar/gh",
            "/opt/homebrew/lib/node_modules/wrangler",
            "/usr/local/lib/node_modules/wrangler",
        ]
        .iter()
        .any(|root| file.starts_with(root))
        && !file.starts_with(home.join(".npm-global/lib/node_modules/wrangler"))
    {
        return None;
    }
    let meta = file.metadata().ok()?;
    #[cfg(target_os = "macos")]
    if ![0, unsafe { libc::geteuid() }].contains(&meta.uid()) {
        return None;
    }
    (meta.is_file() && meta.mode() & 0o022 == 0 && meta.mode() & 0o111 != 0).then_some(path)
}

pub(crate) fn vendor(path: &Path) -> bool {
    clean(Path::new("/usr/bin/codesign"))
        .args(["--verify", "--strict", REQUIREMENT])
        .arg(path)
        .status()
        .is_ok_and(|s| s.success())
}

pub(crate) fn worker(args: &[String]) -> bool {
    matches!(args,[_,op,action,key,flag,name] if op=="secret" && action=="put" && crate::dotenv::key(key)
        && flag=="--name" && name.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && name.len()<=63 && name.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_'))
}

pub(crate) fn running(pid: u32) -> bool {
    clean(Path::new("/usr/bin/codesign"))
        .args(["--verify", "-v", REQUIREMENT, &pid.to_string()])
        .status()
        .is_ok_and(|s| s.success())
}

pub(crate) fn command(args: &[String]) -> Option<Command> {
    let dir = home()?;
    Some(configure(Path::new(&args[0]), &args[1..], &dir))
}
pub(crate) fn configure(path: &Path, args: &[String], dir: &Path) -> Command {
    let mut cmd = Command::new(path);
    cmd.args(args)
        .env("HOME", dir)
        .env("GH_HOST", "github.com")
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("WRANGLER_LOG", "error")
        .env("WRANGLER_LOG_SANITIZE", "true")
        .env("WRANGLER_SEND_METRICS", "false");
    if std::env::var_os("GH_CONFIG_DIR").is_none() && std::env::var_os("XDG_CONFIG_HOME").is_none()
    {
        cmd.env("GH_CONFIG_DIR", dir.join(".config/gh"));
    }
    for (k, _) in std::env::vars_os() {
        let name = k.to_string_lossy();
        if name.starts_with("DYLD_")
            || name.starts_with("BASH_FUNC_")
            || matches!(
                name.as_ref(),
                "GH_DEBUG"
                    | "DEBUG"
                    | "NODE_OPTIONS"
                    | "NODE_PATH"
                    | "BASH_ENV"
                    | "ENV"
                    | "GH_TRACE"
                    | "BASH_XTRACEFD"
                    | "RUST_LOG"
                    | "GH_FORCE_TTY"
                    | "CLOUDFLARE_API_BASE_URL"
                    | "WRANGLER_LOG_PATH"
            )
        {
            cmd.env_remove(k);
        }
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_target_only() {
        let to_vec = |s: &str| s.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        assert!(target(&to_vec("gh auth login --with-token")));
        assert!(!target(&to_vec("gh auth token")));
        assert!(worker(&to_vec(
            "wrangler secret put DEMO_KEY --name test-worker"
        )));
        assert!(!worker(&to_vec(
            "wrangler secret put DEMO_KEY --name ../other"
        )));
        let valid = "gh secret set DEMO_KEY --repo test-owner/test-project";
        for (text, ok) in [
            (valid, true),
            ("gh secret set DEMO_KEY -R owner/repo", true),
            ("gh secret set DEMO_KEY", false),
            ("gh secret set DEMO_KEY -R host/a/b", false),
            ("gh secret set DEMO_KEY -R a/b --body x", false),
            ("gh secret set --help -R a/b", false),
            ("gh secret set DEMO_KEY --repo a/../x", false),
            ("gh secret set DEMO_KEY -R a/b?x", false),
        ] {
            assert_eq!(
                target(
                    &text
                        .split_whitespace()
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                ),
                ok
            );
        }
    }
}
