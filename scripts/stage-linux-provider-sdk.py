#!/usr/bin/env python3
"""Stage the native provider SDK for a source-built, pinned Exact Linux CLI.

This uses the same manifest template and standalone lock selection as
cli/src/ops/linux/providers.rs. No dependency version updates are allowed.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile
import tomllib


def packages(lock):
    return {
        (p["name"], p["version"], p.get("source"), p.get("checksum"))
        for p in tomllib.loads(lock.read_text())["package"]
    }


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def tree_digest(root):
    h = hashlib.sha256()
    for path in sorted(root.rglob("*"), key=lambda p: p.relative_to(root).as_posix()):
        if path.is_symlink():
            raise RuntimeError("SDK must not contain a symlink")
        if path.is_file():
            h.update(path.relative_to(root).as_posix().encode() + b"\0")
            h.update((path.stat().st_mode & 0o777).to_bytes(2, "little"))
            h.update(bytes.fromhex(digest(path)))
    return h.hexdigest()


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--source", type=Path, required=True)
    p.add_argument("--exact-bin", type=Path, required=True)
    p.add_argument("--transport", choices=["desktop", "reads", "sends"], default="desktop")
    p.add_argument("--script", action="store_true")
    p.add_argument("--camera", action="store_true")
    p.add_argument("--clipboard", action="store_true")
    p.add_argument("--target")
    a = p.parse_args()
    source = a.source.resolve(strict=True)
    binary = a.exact_bin.resolve(strict=True)
    if a.target is None:
        rustc = subprocess.check_output(["rustc", "-vV"], cwd=source, text=True)
        a.target = next(line.removeprefix("host: ") for line in rustc.splitlines() if line.startswith("host: "))
    if not a.target.endswith("-linux-gnu"):
        raise RuntimeError("source SDK requires a native GNU/Linux target")
    if not binary.is_file():
        raise RuntimeError("expected a source-built Exact CLI")
    if subprocess.check_output(["git", "-C", source, "status", "--porcelain", "--untracked-files=no"]).strip():
        raise RuntimeError("build the SDK from a clean immutable framework checkout")
    commit = subprocess.check_output(["git", "-C", source, "rev-parse", "HEAD"], text=True).strip()
    lock_name = {"desktop": "Provider.lock", "reads": "reads.lock", "sends": "sends.lock"}[a.transport]
    features = [a.transport]
    for name, enabled in [("script", a.script), ("camera", a.camera), ("clipboard", a.clipboard)]:
        if enabled:
            features.append(name)
            lock_name = name + "-" + lock_name
    sdk = binary.with_name("linux-sdk")
    receipt_path = binary.with_name("linux-sdk-receipt.json")
    requested = {"source": commit, "binarySha256": digest(binary),
                 "features": features, "target": a.target, "lock": lock_name}
    if sdk.exists():
        if receipt_path.is_file():
            receipt = json.loads(receipt_path.read_text())
            if all(receipt.get(key) == value for key, value in requested.items()) and receipt.get("treeSha256") == tree_digest(sdk):
                print(json.dumps({**receipt, "reused": True}))
                return
        raise RuntimeError("existing SDK is not this verified source/feature closure; use a new candidate CLI directory")
    with tempfile.TemporaryDirectory(prefix=".linux-sdk-", dir=binary.parent) as work:
        work = Path(work)
        staged = work / "sdk"
        staged.mkdir()
        archive = subprocess.Popen(["git", "-C", source, "archive", "--format=tar", commit], stdout=subprocess.PIPE)
        try:
            with tarfile.open(fileobj=archive.stdout, mode="r|") as tar:
                tar.extractall(staged, filter="data")
        finally:
            archive.stdout.close()
        if archive.wait() != 0:
            raise RuntimeError("immutable SDK source archive failed")
        links = 0
        for path in staged.rglob("*"):
            if not path.is_symlink():
                continue
            target = path.resolve(strict=True)
            if not target.is_relative_to(staged) or not target.is_file():
                raise RuntimeError(f"refuse external/nonfile SDK symlink: {path.relative_to(staged)}")
            data = target.read_bytes()
            mode = target.stat().st_mode & 0o777
            path.unlink()
            path.write_bytes(data)
            path.chmod(mode)
            links += 1
        recipe = (staged / "cli/src/ops/linux/providers.rs").read_text()
        match = re.search(r'const MANIFEST: &str = r#"(.*?)"#;', recipe, re.S)
        if not match:
            raise RuntimeError("standalone native provider manifest template missing")
        lock_workspace = work / "standalone"
        lock_workspace.mkdir()
        (lock_workspace / "src").mkdir()
        (lock_workspace / "src/main.rs").write_text("fn main() {}\n")
        manifest = match.group(1).replace("TRANSPORT", '", "'.join(features))
        manifest = manifest.replace("HOSTPATH", json.dumps(str(staged / "host/linux")))
        (lock_workspace / "Cargo.toml").write_text(manifest)
        shutil.copyfile(staged / "Cargo.lock", lock_workspace / "Cargo.lock")
        shutil.copyfile(staged / "rust-toolchain.toml", lock_workspace / "rust-toolchain.toml")
        command = ["cargo", "metadata", "--offline", "--format-version", "1", "--filter-platform", a.target]
        subprocess.run(command, cwd=lock_workspace, stdout=subprocess.DEVNULL, check=True)
        subprocess.run(command + ["--locked"], cwd=lock_workspace,
                       stdout=subprocess.DEVNULL, check=True)
        generated = packages(lock_workspace / "Cargo.lock")
        original = packages(staged / "Cargo.lock")
        extra = generated - original
        if extra != {("exact-linux-provider", "0.1.0", None, None)}:
            raise RuntimeError(f"standalone SDK dependency identity drift: {extra}")
        shutil.copyfile(lock_workspace / "Cargo.lock", staged / lock_name)
        receipt = {**requested, "materializedLinks": links, "workspacePackages": len(original),
                   "standalonePackages": len(generated), "lockSha256": digest(staged / lock_name),
                   "treeSha256": tree_digest(staged)}
        os.replace(staged, sdk)
        receipt_path.write_text(json.dumps(receipt, indent=2) + "\n")
        print(json.dumps({**receipt, "reused": False}))


if __name__ == "__main__":
    main()
