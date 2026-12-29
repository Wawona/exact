#!/usr/bin/env python3
"""Exercise Toolbar.contract through the real WatchKit presenter, not a Wawona fixture.
Requires a disposable simulator app with EXACT_WATCH_TEST_RECEIPT enabled.
"""
import argparse
import json
import pathlib
import shlex
import subprocess
import time

parser = argparse.ArgumentParser()
parser.add_argument("--simulator-id", required=True)
parser.add_argument("--bundle-id", required=True)
parser.add_argument("--out", type=pathlib.Path, required=True)
parser.add_argument("--mcp-command", default="xcodebuildmcp")
args = parser.parse_args()
args.out.mkdir(parents=True, exist_ok=True)
container = pathlib.Path(subprocess.check_output(
    ["xcrun", "simctl", "get_app_container", args.simulator_id, args.bundle_id, "data"],
    text=True).strip())
base = shlex.split(args.mcp_command) + ["ui-automation"]

def call(*argv):
    result = subprocess.run(base + list(argv) + ["--simulator-id", args.simulator_id, "--output", "json"],
                            text=True, capture_output=True, check=True)
    value = json.loads(result.stdout)
    assert not value["didError"], value
    return value

def capture(tag):
    ax = call("snapshot-ui")
    scene = json.loads((container / "tmp/watch-projection.json").read_text())
    (args.out / f"{tag}-ax.json").write_text(json.dumps(ax, indent=2))
    (args.out / f"{tag}-rust.json").write_text(json.dumps(scene, indent=2))
    subprocess.run(["xcrun", "simctl", "io", args.simulator_id, "screenshot",
                    str(args.out / f"{tag}.png")], check=True, stdout=subprocess.DEVNULL,
                   stderr=subprocess.DEVNULL)
    targets = ax["data"]["capture"]["targets"]
    print(tag, scene["title"], targets, flush=True)
    return scene, targets

def press(tag, prev, label):
    target, = [x for x in prev[1] if label in x]
    result = call("tap", "--element-ref", target.split("|")[0])
    (args.out / f"{tag}-tap.json").write_text(json.dumps(result, indent=2))
    time.sleep(.45)
    return capture(tag)

def body(scene):
    return [r for group in scene["rows"] for r in group]

def home(frame, count):
    scene, targets = frame
    assert scene["title"] == "Counter"
    assert scene["toolbarRole"] == "toolbar" and scene["toolbarOwner"] > 0
    items = scene["toolbar"]
    assert [r["name"] for r in items] == ["Increment", "Open summary"]
    assert len({r["id"] for r in items + body(scene)}) == len(items + body(scene))
    assert not any(r["layout"]["chromeFallback"] for r in body(scene))
    assert all(r["layout"]["chromeFallback"] and r["layout"]["buttonSize"] == 44
               for r in items)
    assert any(r["title"] == f"Count: {count}" for r in body(scene))
    assert sum("|Increment|" in x for x in targets) == 1
    assert sum("|Open summary|" in x for x in targets) == 1
    assert any("|Increment|" in x and "exact.watch.toolbar.leading" in x for x in targets)
    assert any("|Open summary|" in x and "exact.watch.toolbar.trailing" in x for x in targets)
    assert not any("|BackButton" in x for x in targets)

start = capture("01-home")
home(start, 0)
one = press("02-increment", start, "|Increment|")
home(one, 1)
detail = press("03-summary", one, "|Open summary|")
scene, targets = detail
assert scene["title"] == "Summary"
assert scene["toolbar"] == [] and scene["toolbarOwner"] is None
assert any(r["title"] == "Recorded: 1" for r in body(scene))
assert not any("|Increment|" in x or "|Open summary|" in x or "exact.watch.toolbar." in x for x in targets)
assert sum("|BackButton" in x for x in targets) == 1
returned = press("04-native-back", detail, "|BackButton")
home(returned, 1)
reset = press("05-reset-body", returned, "|Reset counter|")
home(reset, 0)
print("PASS independent toolbar menu/list/action/navigation fixture; exact live target state")
