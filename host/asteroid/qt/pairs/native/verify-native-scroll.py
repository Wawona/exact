"""Real desktop native Qt kinetic scrolling through shared Exact offset."""
from pathlib import Path
import hashlib,json,subprocess,sys
from PIL import Image
from shape_fixture import native_profile,geometry_mask
runner,driver,out=map(lambda p:Path(p).resolve(),sys.argv[1:])
here=Path(__file__).resolve().parent
contract=here/"scroll-reference.contract"
profiles=json.loads((here/"watch-profiles.json").read_text())["profiles"]
out.mkdir(exist_ok=True,parents=True)
manifest={"scope":"actual native desktop Qt Flickable + shared position/action; not physical watch","profiles":[]}
for profile in profiles:
    directory=out/profile["id"]
    with native_profile(profile,directory) as env:
        log=directory/"scroll.log"; frame=directory/"native-scroll-bottom.png"
        with log.open("wb") as stream:
            subprocess.run([runner,"--exact-scroll",driver,contract,frame,"9","scroll:bottom","Choose 9"],
                           env=env,stdout=stream,stderr=subprocess.STDOUT,check=True,timeout=35)
        trace=log.read_text()
        for expected in ("actual native scroll drag","native shared scroll result","native scroll reached bottom",'native pair result "Applied"','verified result "9"'):
            assert expected in trace,(profile["id"],expected)
        image=Image.open(frame).convert("RGBA")
        assert image.size==tuple(profile["size"])
        image.putalpha(geometry_mask(profile["size"],profile["shape"]))
        mask=directory/"scroll.mask-diagnostic.png";image.save(mask)
        manifest["profiles"].append({**profile,"status":"pass","native_sha256":hashlib.sha256(frame.read_bytes()).hexdigest(),
            "diagnostic_sha256":hashlib.sha256(mask.read_bytes()).hexdigest(),"log_sha256":hashlib.sha256(log.read_bytes()).hexdigest()})
        (out/"manifest.json").write_text(json.dumps(manifest,indent=2)+"\n")
print(f"{len(manifest['profiles'])} real native scroll profiles passed")
