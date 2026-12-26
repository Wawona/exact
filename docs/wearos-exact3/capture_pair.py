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
import xml.etree.ElementTree as ET

STOCK_PIN = "38242717a0b173bf7e1fd562e14277907056da91"
STOCK_COMPONENT = (
    "com.example.android.wearable.composestarter/"
    ".presentation.MainActivity"
)


def command(*args):
    return subprocess.run(args, capture_output=True, check=True, timeout=90).stdout


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def visible_nodes(xml, package):
    def has_area(node):
        box = [int(x) for x in re.findall(r"-?\d+", node.get("bounds", ""))]
        return len(box) == 4 and box[2] > box[0] and box[3] > box[1]
    return [node for node in ET.fromstring(xml).iter("node")
            if node.get("package") == package and has_area(node)
            and node.get("visible-to-user", "true") != "false"]


def words(node):
    return " ".join((node.get("text", "") + " " + node.get("content-desc", "")).split())


def has_visible_content(xml, package, expected):
    return any(any(text in words(node) for text in expected)
               for node in visible_nodes(xml, package))


def clickable_label_center(xml, package, label):
    root = ET.fromstring(xml)
    parents = {child: node for node in root.iter() for child in node}
    def box(node):
        values = [int(x) for x in re.findall(r"-?\d+", node.get("bounds", ""))]
        return values if len(values) == 4 and values[2] > values[0] and values[3] > values[1] else None
    matches = []
    for node in root.iter("node"):
        if (node.get("package") != package or words(node) != label or
                node.get("visible-to-user", "true") == "false"):
            continue
        bounds = box(node)
        if bounds is None:
            continue
        x, y = (bounds[0] + bounds[2]) // 2, (bounds[1] + bounds[3]) // 2
        current = node
        while current.get("package") == package:
            owner = box(current)
            if (owner and owner[0] <= x < owner[2] and owner[1] <= y < owner[3] and
                    current.get("enabled") == "true" and current.get("clickable") == "true" and
                    current.get("visible-to-user", "true") != "false"):
                matches.append((x, y, bounds, owner))
                break
            current = parents.get(current)
            if current is None:
                break
    return matches[0] if len(matches) == 1 else None


def onboarding_progress(xml):
    return any(node.get("package") == "com.google.android.wearable.sysui"
               and node.get("resource-id", "").endswith("/starting_screen")
               for node in ET.fromstring(xml).iter("node"))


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
    p.add_argument("--matched-material", action="store_true", help="Exact Contract authors the same greeting/list flow")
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
        "scope": "native emulator app visibility and scoped stock action; not physical hardware, full interaction parity or shipping",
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
        "interactions": {},
        "onboarding": {"mode": "normal UI only, no system setting or authentication bypass"},
    }
    a.out.mkdir(parents=True, exist_ok=False)
    dump_path = "/data/local/tmp/exact-wear-reference.xml"

    def hierarchy():
        shell("rm", "-f", dump_path)
        shell("uiautomator", "dump", dump_path)
        xml = adb("exec-out", "cat", dump_path)
        shell("rm", "-f", dump_path)
        ET.fromstring(xml)
        return xml

    def snapshot(label, xml):
        png = adb("exec-out", "screencap", "-p")
        if len(png) < 24 or png[:8] != b"\x89PNG\r\n\x1a\n":
            raise RuntimeError("missing PNG capture")
        path = a.out / (label + ".png")
        path.write_bytes(png)
        hierarchy_path = a.out / (label + ".xml")
        hierarchy_path.write_bytes(xml)
        return {
            "png_sha256": sha(path),
            "pixel_dimensions": struct.unpack(">II", png[16:24]),
            "hierarchy_sha256": sha(hierarchy_path),
            "foreground_packages": sorted({node.get("package") for node in ET.fromstring(xml).iter("node") if node.get("package")}),
        }

    def wait_visible(package, expected, seconds):
        deadline = time.monotonic() + seconds
        last = None
        while time.monotonic() < deadline:
            try:
                last = hierarchy()
                if has_visible_content(last, package, expected):
                    return last, True
            except (subprocess.CalledProcessError, subprocess.TimeoutExpired, ET.ParseError):
                pass
            time.sleep(3)
        return last, False

    def capture_visible(label, package, expected, timeout):
        before, ok = wait_visible(package, expected, timeout)
        if before is None:
            raise RuntimeError("no valid foreground hierarchy captured")
        if not ok:
            result = snapshot(label + "-blocked", before)
            result["visible_app"] = False
            result["blocked_reason"] = "Expected application package and application-specific content not visible"
            return result, before
        # A resumed Activity can be obscured by SysUI. Check the hierarchy
        # on both sides of actual screen capture; keep blocked captures apart.
        result = snapshot(label, before)
        after = hierarchy()
        (a.out / (label + "-after.xml")).write_bytes(after)
        result["after_hierarchy_sha256"] = sha(a.out / (label + "-after.xml"))
        result["visible_app"] = has_visible_content(after, package, expected)
        if not result["visible_app"]:
            (a.out / (label + ".png")).rename(a.out / (label + "-blocked.png"))
            (a.out / (label + ".xml")).rename(a.out / (label + "-blocked.xml"))
            result["blocked_reason"] = "Foreground changed across capture"
        return result, after

    try:
        # The signed image's initial Hello progress screen has no clickable
        # control. Allow it to finish naturally (bounded). Do not alter setup
        # settings, system packages, account state or permissions.
        begin = time.monotonic()
        last = None
        deadline = begin + 210
        while time.monotonic() < deadline:
            try:
                last = hierarchy()
                if not onboarding_progress(last):
                    break
            except (subprocess.CalledProcessError, subprocess.TimeoutExpired, ET.ParseError):
                pass
            time.sleep(5)
        receipt["onboarding"]["wait_seconds"] = round(time.monotonic() - begin, 1)
        if last is not None:
            receipt["onboarding"]["initial_observation"] = snapshot("onboarding-observation", last)
            receipt["onboarding"]["progress_still_visible"] = onboarding_progress(last)
        # Normal Android documented standalone app launch. Any system overlay
        # remains a blocked UI gate, not permission to dismiss or bypass it.
        for label, apk, component, expected in (
            ("stock", a.stock_apk, STOCK_COMPONENT, ("Hello, Android!", "From the Round world", "Show list")),
            ("exact", a.exact_apk, a.exact_component, ("Show list",) if a.matched_material else ("Hello world",)),
        ):
            package = component.split("/")[0]
            result = {"component": component, "apk_sha256": sha(apk), "visible_app": False}
            receipt["captures"][label] = result
            try:
                install = adb("install", "-r", str(apk)).decode()
                if "Success" not in install:
                    raise RuntimeError(install)
                shell("am", "force-stop", package)
                start = shell("am", "start", "-W", "-n", component)
                result["launch"] = start
                if "Status: ok" not in start or "Error" in start:
                    raise RuntimeError(start)
                visible, after = capture_visible(label, package, expected, 45)
                result.update(visible)
                resumed = shell("dumpsys", "activity", "activities")
                result["reported_resumed"] = any(package in line and ("ResumedActivity" in line or "topResumedActivity" in line) for line in resumed.splitlines())
                if not result["reported_resumed"]:
                    result["visible_app"] = False
                    result["blocked_reason"] = "Expected activity not reported resumed after capture"
                if (label == "stock" or a.matched_material) and result["visible_app"]:
                    target = clickable_label_center(after, package, "Show list")
                    interaction = {"status": "not-run", "reason": "No unique visible enabled clickable label or ancestor"}
                    receipt["interactions"][label + "_show_list"] = interaction
                    if target is not None:
                        x, y, bounds, owner = target
                        interaction.update({"input": "tap", "bounds": bounds, "clickable_bounds": owner, "status": "attempted"})
                        interaction.pop("reason")
                        shell("input", "tap", str(x), str(y))
                        action, list_xml = capture_visible(label + "-list", package, ("Header", "Example Title", "Example Content"), 25)
                        interaction["capture"] = action
                        interaction["status"] = ("verified" if action["visible_app"] and
                            not has_visible_content(list_xml, package, ("Show list",)) else "blocked")
                        if interaction["status"] == "verified":
                            shell("input", "keyevent", "KEYCODE_BACK")
                            back_result, _ = capture_visible(label + "-back", package, ("Show list",), 25)
                            receipt["interactions"][label + "_back"] = {
                                "input": "KEYCODE_BACK", "capture": back_result,
                                "status": "verified" if back_result["visible_app"] else "blocked",
                            }
                if label == "exact" and not a.matched_material:
                    receipt["interactions"]["exact_hello"] = {"status": "not-applicable", "reason": "Pinned Hello Contract is static text only"}
            except (RuntimeError, subprocess.CalledProcessError, subprocess.TimeoutExpired, ET.ParseError) as error:
                result["blocked_reason"] = str(error)
                result["visible_app"] = False
        both = all(receipt["captures"].get(label, {}).get("visible_app") for label in ("stock", "exact"))
        if both:
            both = (receipt["captures"]["stock"]["pixel_dimensions"] == receipt["captures"]["exact"]["pixel_dimensions"]
                    and (a.matched_material or receipt["captures"]["stock"]["png_sha256"] != receipt["captures"]["exact"]["png_sha256"]))
        receipt["matched_app_capture"] = bool(both)
        receipt["matched_material_navigation"] = bool(a.matched_material and both and all(
            receipt["interactions"].get(label + suffix, {}).get("status") == "verified"
            for label in ("stock", "exact") for suffix in ("_show_list", "_back")
        ))
    finally:
        (a.out / "capture.json").write_text(json.dumps(receipt, indent=2) + "\n")
        print(a.out / "capture.json")
    if not receipt.get("matched_app_capture"):
        raise RuntimeError("Expected app foreground/pixel proof not established; inspect blocked capture receipts")
    if a.matched_material and not receipt["matched_material_navigation"]:
        raise RuntimeError("Matched Material3 list/back interaction proof not established")


if __name__ == "__main__":
    main()
