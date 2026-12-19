"""Check a downloaded release without executing it or following archive links."""
import hashlib
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tarfile


SIGNING_ID = "com.simhong.bestow.cli"


def require(ok):
    if not ok:
        raise SystemExit("Release verification failed")


def verify(folder, version, output):
    require(re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", version))
    arch = platform.machine()
    require(platform.system() == "Darwin" and arch in ("arm64", "x86_64"))
    name = f"bestow-{version}-macos-{arch}.tar.gz"
    sums = (folder / "SHA256SUMS").read_text().splitlines()
    expected = [line.split("  ")[0] for line in sums if line.endswith("  " + name)]
    archive = folder / name
    require(expected == [hashlib.sha256(archive.read_bytes()).hexdigest()])
    output.mkdir(mode=0o700)
    with tarfile.open(archive, "r:gz") as tar:
        seen = set()
        allowed = {"bestow", "LICENSE", "NOTICE"}
        for entry in tar:
            require(entry.name in allowed - seen and entry.isfile() and 0 < entry.size < 32 << 20)
            seen.add(entry.name)
            target = output / entry.name
            with target.open("xb") as dest, tar.extractfile(entry) as source:
                shutil.copyfileobj(source, dest)
            target.chmod(0o600)
        require(seen == allowed)
    path = output / "bestow"
    require(subprocess.check_output(["/usr/bin/lipo", "-archs", path], text=True).strip() == arch)
    rule = (f'identifier "{SIGNING_ID}" and anchor apple generic and '
            'certificate leaf[subject.OU] = "H763AHD8CH" and '
            'certificate 1[field.1.2.840.113635.100.6.2.6] exists and '
            'certificate leaf[field.1.2.840.113635.100.6.1.13] exists')
    subprocess.run(["/usr/bin/codesign", "--verify", "--strict", "--check-notarization",
                    "-R=" + rule, path], check=True)
    path.chmod(0o700)


if __name__ == "__main__":
    verify(Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3]))
