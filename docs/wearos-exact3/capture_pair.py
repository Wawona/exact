#!/usr/bin/env python3
"""Capture matched stock Wear M3 and Exact apps on an already-booted emulator.

This records device evidence, not a UI parity verdict. Run only on a disposable
emulator with pre-built APKs. The stock source pin is checked before capture.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import struct
import subprocess
import time

STOCK_PIN = "38242717a0b173bf7e1fd562e14277907056da91"
STOCK_COMPONENT = (
    "com.example.android.wearable.composestarter/"
    ".presentation.MainActivity"
)


def command(*args):
    return subprocess.run(args, capture_output=True, check=True).stdout


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--serial", required=True, help="disposable emulator serial")
    p.add_argument("--stock-source", type=Path, required=True)
    p.add_argument("--stock-apk", type=Path, required=True)
    p.add_argument("--exact-apk", type=Path, required=True)
    p.add_argument("--exact-component", required=True)
    p.add_argument("--exact-commit", required=True)
    p.add_argument("--exact-contract", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    a = p.parse_args()
    if not re.fullmatch(r"emulator-\d+", a.serial):
        p.error("an explicit disposable emulator-PORT serial is required")
    if not re.fullmatch(r"[0-9a-f]{40}", a.exact_commit):
        p.error("a full Exact commit SHA is required")
    for file in (a.stock_apk, a.exact_apk, a.exact_contract):
        if not file.is_file():
            p.error(f"missing file: {file}")
    if "/" not in a.exact_component or a.exact_component.split("/")[0] == STOCK_COMPONENT.split("/")[0]:
        p.error("provide the distinct Exact package/activity component")
    if command("git", "-C", str(a.stock_source), "rev-parse", "HEAD").decode().strip() != STOCK_PIN:
        p.error("stock source must be pinned to " + STOCK_PIN)
    if command("git", "-C", str(a.stock_source), "status", "--porcelain", "--untracked-files=no").strip():
        p.error("stock source includes tracked changes")

    def adb(*args):
        return command("adb", "-s", a.serial, *args)

    def shell(*args):
        return adb("shell", *args).decode().strip()

    if shell("getprop", "ro.kernel.qemu") != "1":
        p.error("device does not report emulator identity")
    if "feature:android.hardware.type.watch" not in shell("pm", "list", "features").splitlines():
        p.error("device does not report android.hardware.type.watch")
    if shell("getprop", "sys.boot_completed") != "1":
        p.error("device has not completed boot")

    receipt = {
        "scope": "emulator captures only; no visual, interaction, hardware or shipping verdict",
        "serial": a.serial,
        "fingerprint": shell("getprop", "ro.build.fingerprint"),
        "model": shell("getprop", "ro.product.model"),
        "sdk": shell("getprop", "ro.build.version.sdk"),
        "size": shell("wm", "size"),
        "density": shell("wm", "density"),
        "configuration": shell("am", "get-config"),
        "font_scale": shell("settings", "get", "system", "font_scale"),
        "stock_source": STOCK_PIN,
        "exact_source_declared": a.exact_commit,
        "exact_contract_sha256": sha(a.exact_contract),
        "artifact_source_binding": "caller declares APK provenance; hashes bind captures to supplied APKs",
        "captures": {},
    }
    a.out.mkdir(parents=True, exist_ok=False)
    for label, apk, component in (
        ("stock", a.stock_apk, STOCK_COMPONENT),
        ("exact", a.exact_apk, a.exact_component),
    ):
        install = adb("install", "-r", str(apk)).decode()
        if "Success" not in install:
            raise RuntimeError(install)
        package = component.split("/")[0]
        shell("am", "force-stop", package)
        start = shell("am", "start", "-W", "-n", component)
        if "Status: ok" not in start or "Error" in start:
            raise RuntimeError(start)
        time.sleep(2)
        resumed = shell("dumpsys", "activity", "activities")
        if not any(package in line and ("ResumedActivity" in line or "topResumedActivity" in line) for line in resumed.splitlines()):
            raise RuntimeError("target package is not reported as resumed")
        png = adb("exec-out", "screencap", "-p")
        if len(png) < 24 or png[:8] != b"\x89PNG\r\n\x1a\n":
            raise RuntimeError("missing PNG capture")
        path = a.out / (label + ".png")
        path.write_bytes(png)
        dimensions = struct.unpack(">II", png[16:24])
        dump_path = "/data/local/tmp/exact-wear-reference.xml"
        shell("rm", "-f", dump_path)
        shell("uiautomator", "dump", dump_path)
        xml = adb("exec-out", "cat", dump_path)
        shell("rm", "-f", dump_path)
        hierarchy = a.out / (label + ".xml")
        hierarchy.write_bytes(xml)
        receipt["captures"][label] = {
            "component": component,
            "apk_sha256": sha(apk),
            "png_sha256": sha(path),
            "pixel_dimensions": dimensions,
            "hierarchy_sha256": sha(hierarchy),
            "launch": start,
        }
    if receipt["captures"]["stock"]["pixel_dimensions"] != receipt["captures"]["exact"]["pixel_dimensions"]:
        raise RuntimeError("mismatched capture sizes")
    (a.out / "capture.json").write_text(json.dumps(receipt, indent=2) + "\n")
    print(a.out / "capture.json")


if __name__ == "__main__":
    main()
