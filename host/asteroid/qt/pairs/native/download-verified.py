"""Fetch only the exact verified official Qt archives and Debian packages.

Run in a fresh work directory on a supported x86_64 Linux native-test runner.
No Nix, root, global install, or floating package selection.
"""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import py7zr

lock = json.loads(Path(__file__).with_name("sdk-lock.json").read_text())
root = Path(sys.argv[1]).resolve()
root.mkdir(parents=True, exist_ok=False)
archives = root / "archives"
archives.mkdir()

def acquire(urls, output, sha256, sha1=None):
    for url in urls:
        result = subprocess.run(["curl", "-fLsS", "--connect-timeout", "10", "--max-time", "180", url, "-o", str(output)])
        if result.returncode:
            continue
        data = output.read_bytes()
        if hashlib.sha256(data).hexdigest() != sha256:
            raise RuntimeError(f"unexpected archive digest: {url}")
        if sha1 and hashlib.sha1(data).hexdigest() != sha1:
            raise RuntimeError(f"unexpected vendor SHA1: {url}")
        return
    raise RuntimeError(f"all official source attempts failed: {output.name}")

for item in lock["qt_archives"]:
    target = archives / item["filename"]
    acquire([item["vendor_url"], *item["qt_advertised_mirrors"]], target, item["local_sha256"], item["vendor_sha1"])
    with py7zr.SevenZipFile(target) as archive:
        archive.extractall(root / "qt-sdk")

for item in lock["debian_development_packages"]:
    target = archives / item["filename"]
    relative = item["official_url"].split("/debian/", 1)[1]
    acquire([item["official_url"], "https://ftp.debian.org/debian/" + relative, "https://ftp.fau.de/debian/" + relative], target, item["sha256"])
    subprocess.run(["dpkg-deb", "-x", str(target), str(root / "debian-dev-prefix")], check=True)

# Development package linker symlinks can point to runtime SONAMEs installed by
# the host image. Reuse only actual existing runtime files, never fake libraries.
lib = root / "debian-dev-prefix/usr/lib/x86_64-linux-gnu"
for link in lib.glob("*.so"):
    if link.is_symlink() and not link.exists():
        real = Path("/lib/x86_64-linux-gnu") / link.readlink()
        if real.is_file():
            destination = link.parent / link.readlink()
            if not destination.exists():
                destination.symlink_to(real)
