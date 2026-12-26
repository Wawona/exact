"""Actual native Stopwatch page navigation, two lap records and return."""
import hashlib,json,re,sys
from pathlib import Path
from PIL import Image

directory=Path(sys.argv[1])
laps_log=(directory/"exact-laps.log").read_text()
return_log=(directory/"exact-return.log").read_text()
def rows(log):
    line=next(line for line in log.splitlines() if "native shared capture rows " in line)
    return json.loads(json.loads(line.split("native shared capture rows ",1)[1].strip()))
lap_rows=rows(laps_log); labels={r["label"] for r in lap_rows}
assert {"L1","L2","L3"}.issubset(labels),labels
assert any(re.fullmatch(r"[+-]\d{2}\.\d",label) for label in labels),labels
assert laps_log.count('native target "Record lap"')==2
assert 'native shared swipe result "Applied"' in laps_log
assert 'native page indicator 1 / 2' in laps_log
assert return_log.count('native shared swipe result "Applied"')==2
assert any(r["label"]=="Reset" and r["icon"]=="ios-refresh" for r in rows(return_log))
for f in ("exact-stopwatch-laps.png","exact-stopwatch-return.png"):
    assert Image.open(directory/f).size==(240,240)
receipt={"scope":"actual desktop native Qt stopwatch laps, page switch, two split records and return; no physical watch",
         "lap_labels":sorted(labels),"native_lap_taps":2,"native_swipe_return":True,
         "sha256":{n:hashlib.sha256((directory/n).read_bytes()).hexdigest() for n in
                   ("exact-stopwatch-laps.png","exact-stopwatch-return.png","exact-laps.log","exact-return.log")}}
(directory/"receipt.json").write_text(json.dumps(receipt,indent=2)+"\n")
print(json.dumps(receipt))
