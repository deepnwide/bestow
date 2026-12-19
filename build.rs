use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=src/phone/mac.m");
    println!("cargo:rerun-if-env-changed=BESTOW_BUILD_SHA");
    println!("cargo:rerun-if-env-changed=BESTOW_RELEASE_TAG");
    let version = env::var("CARGO_PKG_VERSION").unwrap();
    let sha = env::var("BESTOW_BUILD_SHA").ok();
    if let Some(ref id) = sha {
        assert!(
            id.len() == 40
                && id
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
    }
    let build = if let Ok(tag) = env::var("BESTOW_RELEASE_TAG") {
        assert_eq!(tag, format!("v{version}"));
        format!(
            "{version}+{}",
            &sha.expect("release needs a pinned commit")[..12]
        )
    } else {
        format!(
            "{version}-dev+{}",
            sha.as_deref().map(|s| &s[..12]).unwrap_or("local")
        )
    };
    println!("cargo:rustc-env=BESTOW_VERSION={build}");
    println!("cargo:rerun-if-changed=src/pipe.c");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let object = out.join("phone.o");
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => "arm64",
        Ok("x86_64") => "x86_64",
        _ => panic!("Unsupported macOS architecture"),
    };
    println!("cargo:rerun-if-changed=src/sudo.m");
    let sudo = out.join("sudo.o");
    assert!(
        Command::new("/usr/bin/xcrun")
            .args([
                "clang",
                "-arch",
                arch,
                "-fobjc-arc",
                "-Wall",
                "-Werror",
                "-c",
                "src/sudo.m",
                "-o"
            ])
            .arg(&sudo)
            .status()
            .unwrap()
            .success()
    );
    for framework in ["Foundation", "Security"] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
    println!("cargo:rustc-link-lib=objc");
    let pipe = out.join("pipe.o");
    assert!(
        Command::new("/usr/bin/xcrun")
            .args([
                "clang",
                "-arch",
                arch,
                "-Wall",
                "-Werror",
                "-c",
                "src/pipe.c",
                "-o"
            ])
            .arg(&pipe)
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("/usr/bin/ar")
            .arg("rcs")
            .arg(out.join("libbestowpipe.a"))
            .arg(pipe)
            .arg(sudo)
            .status()
            .unwrap()
            .success()
    );
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=bestowpipe");
    if env::var_os("CARGO_FEATURE_PHONE").is_none() {
        return;
    }
    assert!(
        Command::new("/usr/bin/xcrun")
            .args([
                "clang",
                "-arch",
                arch,
                "-fobjc-arc",
                "-fblocks",
                "-Wall",
                "-Werror",
                "-c",
                "src/phone/mac.m",
                "-o"
            ])
            .arg(&object)
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("/usr/bin/ar")
            .arg("rcs")
            .arg(out.join("libbestowmac.a"))
            .arg(object)
            .status()
            .unwrap()
            .success()
    );
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=bestowmac");
    for framework in [
        "Foundation",
        "AppKit",
        "Security",
        "CoreImage",
        "CoreGraphics",
    ] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
    println!("cargo:rustc-link-lib=objc");
}
