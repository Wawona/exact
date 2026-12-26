"""Actual stock vs Exact stopwatch on the same native toolkit shape profiles."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
from PIL import Image
from shape_fixture import native_profile, geometry_mask

if len(sys.argv)!=5:
    raise SystemExit("usage: verify-stopwatch-shapes.py STOCK_PROBE ORIGINAL_QML EXACT_RUNNER DRIVER")
stock, original, runner, driver = map(lambda p: Path(p).resolve(),sys.argv[1:])
here=Path(__file__).resolve().parent
contract=here.parent/"contracts/stopwatch.contract"
out=Path(os.environ["EXACT_STOPWATCH_SHAPE_OUTPUT"]).resolve()
out.mkdir(parents=True,exist_ok=True)
profiles=json.loads((here/"watch-profiles.json").read_text())["profiles"]
manifest={"schema":1,"scope":"actual pinned stock QML/controller + shared Exact Contract QML desktop, native pointer/clock states and diagnostic silhouettes, no physical watch/lap/GPU claim","profiles":[]}
def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()
cases=[("initial","00 s 0",[]),("running","",["Start","wait:1200"]),("paused","",["Start","wait:1200","Stop","wait:300"]),("reset","00 s 0",["Start","wait:1200","Stop","Reset"])]
for profile in profiles:
    directory=out/profile["id"]
    with native_profile(profile,directory) as env:
        with (directory/"stock.log").open("wb") as log:
            subprocess.run([stock,original,directory],env=env,stdout=log,stderr=subprocess.STDOUT,check=True,timeout=20)
        for name,expected,actions in cases:
            with (directory/f"exact-{name}.log").open("wb") as log:
                subprocess.run([runner,"--exact-grid",driver,contract,directory/f"exact-stopwatch-{name}.png",expected,*actions],env=env,stdout=log,stderr=subprocess.STDOUT,check=True,timeout=20)
        subprocess.run([sys.executable,here/"verify-stopwatch.py",directory],check=True)
        entry={**profile,"actual_state_receipt_sha256":sha(directory/"state-receipt.json"),"captures":[]}
        mask=geometry_mask(profile["size"],profile["shape"])
        for name,_,_ in cases:
            for app in ("stock","exact"):
                raw=directory/f"{app}-stopwatch-{name}.png"
                img=Image.open(raw).convert("RGBA")
                assert img.size==tuple(profile["size"]),(profile["id"],img.size)
                img.putalpha(mask)
                diagnostic=directory/f"{app}-stopwatch-{name}.mask-diagnostic.png"
                img.save(diagnostic)
                entry["captures"].append({"app":app,"state":name,"native_sha256":sha(raw),"diagnostic_sha256":sha(diagnostic)})
        manifest["profiles"].append(entry)
        (out/"manifest.json").write_text(json.dumps(manifest,indent=2)+"\n")
