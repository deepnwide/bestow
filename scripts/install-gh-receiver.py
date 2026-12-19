"""Install a separately verified GitHub CLI for the narrow secret-set operation."""
from io import BytesIO
import hashlib
import os
from pathlib import Path
import platform
import pwd
import subprocess
import tempfile
from urllib.request import urlopen
from zipfile import ZipFile

DIGEST = {
    "arm64": "1d64e18a3b08c9c22109179b4c7e71efee59851afdcf36a67f0dbedbb77dc509",
    "amd64": "6cbee34b495083414c5d24539741b1cd0628ac96f8ee1007ca205f1a4a3f50c4",
}


def install():
    if platform.system() != "Darwin" or os.getuid() != os.geteuid() or os.getuid() == 0:
        raise SystemExit("Run as a regular macOS user")
    arch = {"arm64": "arm64", "x86_64": "amd64"}[platform.machine()]
    prefix = f"gh_2.108.0_macOS_{arch}"
    url = f"https://github.com/cli/cli/releases/download/v2.108.0/{prefix}.zip"
    with urlopen(url, timeout=90) as response:
        archive = response.read(32 << 20)
    if hashlib.sha256(archive).hexdigest() != DIGEST[arch]:
        raise SystemExit("Unexpected GitHub CLI checksum")
    directory = Path(pwd.getpwuid(os.getuid()).pw_dir) / ".local/share/bestow"
    directory.mkdir(parents=True, mode=0o700, exist_ok=True)
    if directory.resolve() != directory or directory.stat().st_uid != os.getuid():
        raise SystemExit("Unexpected destination")
    with tempfile.TemporaryDirectory(dir=directory) as temp, ZipFile(BytesIO(archive)) as z:
        source = Path(temp) / "gh"
        source.write_bytes(z.read(prefix + "/bin/gh"))
        source.chmod(0o700)
        rule = ('anchor apple generic and identifier "gh" and '
                'certificate leaf[subject.OU] = "VEKTX9H2N7" and '
                'certificate leaf[field.1.2.840.113635.100.6.1.13] exists')
        subprocess.run(["/usr/bin/codesign", "--verify", "--strict", "-R=" + rule, source], check=True)
        # Refuse any replacement. This does not touch PATH, login or other installations.
        os.link(source, directory / "gh")


if __name__ == "__main__":
    install()
