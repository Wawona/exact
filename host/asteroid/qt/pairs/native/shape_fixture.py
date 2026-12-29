"""Reusable actual QPA geometry and isolated native toolkit device configuration.

Silhouette masks are diagnostic overlays only; interaction geometry must
come from the shared measured Rust region and actual native key rectangles.
"""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import subprocess
from PIL import Image

@contextmanager
def native_profile(profile, directory):
    if os.environ.get("RUNNER_ENVIRONMENT") != "github-hosted":
        raise RuntimeError("isolated GitHub-hosted runner required; never edit a real watch configuration")
    machine = Path("/etc/asteroid/machine.conf")
    if machine.exists() or machine.is_symlink():
        raise RuntimeError("existing native machine configuration refused")
    directory.mkdir(exist_ok=True, parents=True)
    w, h = profile["size"]
    meta = profile["toolkit"]
    config = directory / "machine.conf"
    config.write_text("[Display]\nROUND="+str(meta["round"]).lower()+f"\nFLAT_TIRE={meta['flat_tire']}\nBORDER_GESTURE_WIDTH={meta['gesture_fraction']}\n")
    screen = directory / "offscreen.json"
    screen.write_text(json.dumps({"synchronousWindowSystemEvents":False,"windowFrameMargins":False,"screens":[{"name":profile["id"],"x":0,"y":0,"width":w,"height":h,"logicalDpi":96,"logicalBaseDpi":96,"dpr":1.0}]},indent=2))
    subprocess.run(["sudo","install","-D","-m","644",str(config),str(machine)],check=True)
    try:
        yield dict(os.environ, QT_QPA_PLATFORM=f"offscreen:configfile={screen}", QT_QUICK_BACKEND="software", EXACT_WATCH_REFERENCE_SIZE=f"{w}x{h}", EXACT_WATCH_REFERENCE_SHAPE=profile["shape"])
    finally:
        subprocess.run(["sudo","rm","--",str(machine)],check=True)

def geometry_mask(size, shape):
    w,h=size
    round_display=shape=="round" or shape.startswith("flat-tire:")
    radius=w/2 if round_display else (int(shape.split(":")[1]) if shape.startswith("rounded:") else 0)
    alpha=bytearray(w*h)
    for y in range(h):
        for x in range(w):
            if round_display:
                visible=(x+.5-radius)**2+(y+.5-radius)**2<=radius**2
            else:
                dx=max(radius-(x+.5),x+.5-(w-radius),0)
                dy=max(radius-(y+.5),y+.5-(h-radius),0)
                visible=dx*dx+dy*dy<=radius*radius
            alpha[y*w+x]=255 if visible else 0
    return Image.frombytes("L",(w,h),bytes(alpha))
