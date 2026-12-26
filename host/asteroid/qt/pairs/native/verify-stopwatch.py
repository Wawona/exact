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
    action = next(row for row in rows if row["label"] in {"Start","Stop"})
    caption = action["caption"]
    runs=action["runs"]
    assert len(runs)==3 and runs[1]["text"]=="s" and runs[2]["ink"]=="#ffccccf3", runs
    assert runs[0]["font_size"]>runs[2]["font_size"]>runs[1]["font_size"], runs
    frame=Image.open(directory/f"exact-stopwatch-{name}.png").convert("RGB")
    origin_x,origin_y=map(int,action["rect"][:2])
    glyph_heights=[]
    for i,run in enumerate(runs):
        x,y,w,h=map(int,run["rect"])
        crop=frame.crop((origin_x+x,origin_y+y,origin_x+x+w,origin_y+y+h))
        seen=[(px,py) for py in range(h) for px in range(w)
              if ((lambda rgb: min(rgb)>170)(crop.getpixel((px,py))) if i<2
                  else (lambda rgb: rgb[2]>150 and rgb[2]-rgb[0]>12 and rgb[0]>75)(crop.getpixel((px,py))))]
        assert len(seen)>=8, (name,i,"native glyph missing from its shared caption box")
        glyph_heights.append(max(p[1] for p in seen)-min(p[1] for p in seen)+1)
    assert glyph_heights[0]>glyph_heights[2]>glyph_heights[1], (name,glyph_heights)
    match = re.fullmatch(r"([0-9]+) s ([0-9])", caption)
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
    if name=="paused":
        stopped=log.rsplit('native pair result "Applied"',1)[-1]
        assert "native shared clock wake" not in stopped, "native paused stopwatch kept scheduling clock wake"

    receipt["exact"].append({"state": name, "elapsed_tenths": elapsed, "actual_native_clock_wakes": wakes, "labels": sorted(labels), "caption":caption,"reset_icon":reset["icon"] if reset else None,"native_caption_glyph_heights":glyph_heights})
(directory / "state-receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")
print(receipt)
