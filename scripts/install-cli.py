"""Install the macOS CLI from a reviewed checkout. Never replace existing paths."""
import argparse
import os
from pathlib import Path
import platform
import re
import runpy
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def install(source, destination):
    destination.mkdir(mode=0o700, parents=True, exist_ok=True)
    if (destination.is_symlink() or destination.stat().st_uid != os.getuid()
            or destination.stat().st_mode & 0o022):
        raise SystemExit("Use a private, user-owned bin directory")
    target = destination / "bestow"
    if os.path.lexists(target):
        raise SystemExit("Existing installation preserved. Choose an empty --bin-dir.")
    src = source / "bestow"
    if src.is_symlink() or not src.is_file():
        raise SystemExit("Missing or invalid program")
    with tempfile.TemporaryDirectory(dir=destination) as stage:
        temp = Path(stage) / "bestow"
        shutil.copyfile(src, temp)
        temp.chmod(0o700)
        os.link(temp, target)  # Fail if a concurrent installer got here first.


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin-dir", type=Path, default=Path.home() / ".local/bin")
    modes = parser.add_subparsers(dest="mode", required=True)
    release = modes.add_parser("release")
    release.add_argument("downloads", type=Path)
    release.add_argument("tag")
    modes.add_parser("source")
    args = parser.parse_args()
    if platform.system() != "Darwin":
        parser.error("macOS only")
    if args.mode == "release":
        verify = runpy.run_path(str(ROOT / "scripts/verify-release.py"))["verify"]
        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp) / "verified"
            verify(args.downloads, args.tag, source)
            install(source, args.bin_dir)
    else:
        def git(*args):
            return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()
        sha = git("rev-parse", "--verify", "HEAD")
        if not re.fullmatch("[a-f0-9]{40}", sha) or git("status", "--porcelain"):
            parser.error("Use a clean reviewed checkout")
        env = os.environ.copy()
        env.pop("BESTOW_RELEASE_TAG", None)
        env["BESTOW_BUILD_SHA"] = sha
        with tempfile.TemporaryDirectory() as tmp:
            subprocess.run(["cargo", "build", "--release", "--locked", "--bins",
                            "--target-dir", tmp], cwd=ROOT, env=env, check=True)
            if git("rev-parse", "HEAD") != sha or git("status", "--porcelain"):
                parser.error("Checkout changed during build")
            install(Path(tmp) / "release", args.bin_dir)
    print(args.bin_dir / "bestow")


if __name__ == "__main__":
    main()
