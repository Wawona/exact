"""Validate actual native stock and Exact stopwatch state receipts, not pixels alone."""
import json
from pathlib import Path
import re
import sys
from PIL import Image

directory = Path(sys.argv[1])
stock = (directory / "stock.log").read_text()
assert re.search(r'stock stopwatch state "stock-stopwatch-initial" "zero" elapsed milliseconds -1 running false', stock)
assert re.search(r'stock stopwatch state "stock-stopwatch-running" "running" elapsed milliseconds [1-9][0-9]{3,} running true', stock)
assert re.search(r'stock stopwatch state "stock-stopwatch-paused" "paused".* running false', stock)
assert re.search(r'stock stopwatch state "stock-stopwatch-reset" "zero" elapsed milliseconds -1 running false', stock)

receipt = {"scope": "actual native Qt desktop stock controller and independent shared Rust stopwatch reference; native controls and timing, no physical watch/lap/visual parity claim", "exact": []}
for name in ("initial", "running", "paused", "reset"):
    log = (directory / f"exact-{name}.log").read_text()
    line = next(x for x in log.splitlines() if "native shared capture rows " in x)
    encoded = line.split("native shared capture rows ", 1)[1].strip()
    rows = json.loads(json.loads(encoded))
    labels = {row["label"] for row in rows}
    caption = next(row["caption"] for row in rows if row["label"] in {"Start","Stop"})
    match = re.fullmatch(r"([0-9]+)s ([0-9])", caption)
    assert match, (name, caption)
    elapsed = int(match[1])*10+int(match[2])
    reset = next((row for row in rows if row["label"]=="Reset"),None)
    assert (reset is not None)==(name=="paused"), (name,labels)
    if reset is not None:
        assert reset.get("icon")=="ios-refresh", reset
        x,y,w,h=map(int,reset["rect"])
        image=Image.open(directory/"exact-stopwatch-paused.png").convert("RGB")
        icon=image.crop((x,y,x+w,y+h))
        assert sum(min(pixel)>180 for pixel in icon.getdata())>=30, "native reset glyph not visibly rendered"
    wakes = len(re.findall(r"native shared clock wake", log))
    assert ("Stop" in labels) == (name == "running"), (name, labels)
    assert ("Start" in labels) == (name != "running"), (name, labels)
    assert (elapsed == 0) == (name in {"initial", "reset"}), (name, elapsed)
    if name in {"running","paused"}:
        assert 10 <= elapsed <= 25, (name,elapsed)
    if name != "initial":
        assert wakes >= 1, (name, wakes)
    receipt["exact"].append({"state": name, "elapsed_tenths": elapsed, "actual_native_clock_wakes": wakes, "labels": sorted(labels), "caption":caption,"reset_icon":reset["icon"] if reset else None})
(directory / "state-receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")
print(receipt)
