"""Native QML desktop shape matrix; real toolkit profile, not actual watch.

Run only in an isolated GitHub-hosted runner: the upstream DeviceSpecs reads
/etc/asteroid/machine.conf. Raw native screenshots remain authoritative. The
transparent silhouette overlays are separately labelled diagnostics, never a
substitute for the Rust safe region + native key geometry gate.
"""
import hashlib
import json
import math
import os
from pathlib import Path
import resource
import subprocess
import sys
import time
from PIL import Image

if len(sys.argv) != 5:
    raise SystemExit("usage: verify-shapes.py NATIVE_RUNNER RUST_DRIVER ORIGINAL_QML CAPTURE_DIR")
if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
    raise SystemExit("must run on isolated GitHub-hosted runner; never edit a real watch configuration")
machine = Path("/etc/asteroid/machine.conf")
if machine.exists() or machine.is_symlink():
    raise SystemExit("existing machine configuration refused; no host settings will be overwritten")
runner, driver, original, out = map(lambda p: Path(p).resolve(), sys.argv[1:])
here = Path(__file__).resolve().parent
contract = here.parent / "contracts/calculator.contract"
profiles = json.loads((here / "watch-profiles.json").read_text())["profiles"]
out.mkdir(parents=True, exist_ok=True)

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def geometry_mask(size, shape):
    w, h = size
    round_display = shape == "round" or shape.startswith("flat-tire:")
    radius = w / 2 if round_display else (int(shape.split(":")[1]) if shape.startswith("rounded:") else 0)
    alpha = bytearray(w * h)
    for y in range(h):
        for x in range(w):
            if round_display:
                visible = (x + .5 - radius) ** 2 + (y + .5 - radius) ** 2 <= radius ** 2
            else:
                dx = max(radius - (x + .5), x + .5 - (w - radius), 0)
                dy = max(radius - (y + .5), y + .5 - (h - radius), 0)
                visible = dx * dx + dy * dy <= radius ** 2
            alpha[y * w + x] = 255 if visible else 0
    return Image.frombytes("L", (w, h), bytes(alpha))

states = [
    ("initial", "0", []),
    ("addition", "5", ["2", "+", "3", "="]),
    ("decimal-sign", "-7.2", ["7", ".", "5", "<", "2", "Toggle sign"]),
    ("all-keys", "3", ["C", *"1234567890", "C", "8", "÷", "2", "=", "×", "3", "=", "-", "9", "="]),
]

manifest = {"schema": 1, "scope": "actual native desktop Qt QML with independently measured shared key rectangles; not actual watch/ARM/QEMU/GPU/power proof", "profiles": []}
installed_machine = False
try:
    for p in profiles:
        directory = out / p["id"]
        directory.mkdir(exist_ok=True)
        w, h = p["size"]
        meta = p["toolkit"]
        config = directory / "machine.conf"
        config.write_text("[Display]\nROUND=" + str(meta["round"]).lower() + f"\nFLAT_TIRE={meta['flat_tire']}\nBORDER_GESTURE_WIDTH={meta['gesture_fraction']}\n")
        subprocess.run(["sudo", "install", "-D", "-m", "644", str(config), str(machine)], check=True)
        installed_machine = True
        screen = directory / "offscreen.json"
        screen.write_text(json.dumps({"synchronousWindowSystemEvents": False, "windowFrameMargins": False, "screens": [{"name": p["id"], "x": 0, "y": 0, "width": w, "height": h, "logicalDpi": 96, "logicalBaseDpi": 96, "dpr": 1.0}]}, indent=2))
        env = dict(os.environ, QT_QPA_PLATFORM=f"offscreen:configfile={screen}", QT_QUICK_BACKEND="software", EXACT_WATCH_REFERENCE_SIZE=f"{w}x{h}", EXACT_WATCH_REFERENCE_SHAPE=p["shape"])
        mask = geometry_mask((w, h), p["shape"])
        mask.save(directory / "physical-mask-diagnostic.png")
        row = {**p, "raw_native_scope": "Qt software scenegraph on desktop; actual toolkit profile values verified by runner", "physical_mask_diagnostic": {"sha256": sha(directory / "physical-mask-diagnostic.png"), "visible_pixels": mask.histogram()[255]}, "cases": []}
        cases = [(app, name, expected, actions) for name, expected, actions in states for app in ["original", "exact"]]
        cases += [("exact", "noop", "0", ["C", "C"]), ("exact", "keyboard", "7", ["keyboard:7"]), ("exact", "synthetic-touch", "7", ["touch:7"])]
        if p["id"] in {"round-400", "flat-tire-30-wide-gesture"}:
            cases.append(("exact", "reserved-gestures", "7", ["7"]))
        for app, name, expected, actions in cases:
            prefix = f"{app}-{name}"
            image = directory / f"{prefix}.native.png"
            log = directory / f"{prefix}.log"
            cmd = [str(runner), "--original-calculator", str(original), str(image), expected, *actions] if app == "original" else [str(runner), "--exact-grid", str(driver), str(contract), str(image), expected, *actions]
            start = time.monotonic()
            cpu_start = resource.getrusage(resource.RUSAGE_CHILDREN)
            with log.open("wb") as f:
                try:
                    case_env = env | ({"EXACT_WATCH_LAB_GESTURES": "1"} if name == "reserved-gestures" else {})
                    result = subprocess.run(cmd, env=case_env, stdout=f, stderr=subprocess.STDOUT, timeout=40)
                    code = result.returncode
                except subprocess.TimeoutExpired:
                    code = 124
            cpu_end = resource.getrusage(resource.RUSAGE_CHILDREN)
            case = {"app": app, "state": name, "expected": expected, "actions": actions, "exit": code, "log_sha256": sha(log), "elapsed_ms": round((time.monotonic()-start)*1000), "child_cpu_ms": round(((cpu_end.ru_utime+cpu_end.ru_stime)-(cpu_start.ru_utime+cpu_start.ru_stime))*1000)}
            if code == 0 and image.is_file():
                raw = Image.open(image).convert("RGBA")
                assert raw.size == (w, h), (image, raw.size)
                case["raw_native_png"] = {"file": image.name, "sha256": sha(image), "size": [w, h]}
                raw.putalpha(mask)
                diagnostic = directory / f"{prefix}.mask-diagnostic.png"
                raw.save(diagnostic)
                case["silhouette_composite_diagnostic"] = {"file": diagnostic.name, "sha256": sha(diagnostic), "scope": "after-capture visibility overlay only; not a native clipping or layout test"}
            else:
                case["failure"] = "native runner rejected state, input or geometry; no screenshot promoted"
            row["cases"].append(case)
            print(p["id"], prefix, "exit", code, flush=True)
        manifest["profiles"].append(row)
        (out / "manifest.json").write_text(json.dumps(manifest, indent=2)+"\n")
        subprocess.run(["sudo", "rm", "--", str(machine)], check=True)
        installed_machine = False
finally:
    if installed_machine:
        subprocess.run(["sudo", "rm", "--", str(machine)], check=True)

# Interactive Qt pointer + exact shared geometry and capture gates required.
# Stock failures and desktop simulated keyboard/touch are recorded separately;
# do not fabricate parity or hide unsupported input capabilities.
failed = [(p["id"], c["state"], c["exit"]) for p in manifest["profiles"] for c in p["cases"] if c["app"] == "exact" and c["state"] in ({name for name, _, _ in states} | {"noop", "reserved-gestures"}) and c["exit"] != 0]
if failed:
    raise SystemExit(f"Exact native shape gates failed: {failed}")
