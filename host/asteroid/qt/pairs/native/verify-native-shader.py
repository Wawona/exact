"""Actual stock toolkit FlatMesh gate on Mesa software OpenGL."""
from pathlib import Path
import hashlib
import json
import sys
from PIL import Image, ImageChops, ImageStat

directory = Path(sys.argv[1])
gl = (directory / "glxinfo.log").read_text()
assert "llvmpipe" in gl.lower(), "software OpenGL renderer not established"
frames = [Image.open(directory / name).convert("RGB")
          for name in ("stock-hello.png", "exact-hello.png")]
for frame in frames:
    assert frame.size == (240, 240)
    # Fixed broad upper band, outside centered label and outer edge hints.
    # Do not use a corner-only sample: FlatMesh is polygonal, not a smooth gradient.
    colors = frame.crop((12, 12, 228, 90)).getcolors(maxcolors=240 * 240)
    assert colors and len(colors) > 16, "native FlatMesh shader not visibly active"
for app in ("stock", "exact"):
    log = (directory / f"{app}.log").read_text().lower()
    assert "opengl" in log or "llvmpipe" in log, f"{app}: actual Qt renderer not logged"
difference = ImageChops.difference(*frames)
receipt = {"scope": "actual native Qt Quick software OpenGL via Mesa llvmpipe, not physical GPU/watch",
           "sample_rect": [12, 12, 228, 90], "min_distinct_rgb_exclusive": 16,
           "distinct_rgb": [len(frame.crop((12, 12, 228, 90)).getcolors(maxcolors=240*240)) for frame in frames],
           "rgb_mean_absolute_error": ImageStat.Stat(difference).mean,
           "different_pixels": sum(pixel != (0, 0, 0) for pixel in difference.getdata()),
           "sha256": {n: hashlib.sha256((directory / n).read_bytes()).hexdigest()
                      for n in ("stock-hello.png", "exact-hello.png", "stock.log", "exact.log", "glxinfo.log")}}
(directory / "receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")
print(json.dumps(receipt, sort_keys=True))
