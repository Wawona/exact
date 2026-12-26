"""Headless actual Contract diagnostic; no native screen or real DataSource."""
import subprocess,json,os,sys,hashlib
from pathlib import Path
driver,product=map(Path,sys.argv[1:3])
size,shape=sys.argv[3:] or ["240x240","square"]
print("profile",size,shape)
print("scope", "actual shared product route only; empty Calls, no native toolkit or real DataSource")
for path in [driver,product]: print("sha256",hashlib.sha256(path.read_bytes()).hexdigest(),path.name)
p=subprocess.Popen([str(driver),str(product),size,shape,"adaptive"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,env={**os.environ,"EXACT_WATCH_NATIVE_APPEARANCE":"dark"})
def read():
    ob=json.loads(p.stdout.readline())
    print(json.dumps({k:ob[k] for k in ["type","route","token","message","status","scroll"] if k in ob}))
    if "rows" in ob: print("rows",[(r["label"],r.get("rect"),r.get("scrolling")) for r in ob["rows"]])
    assert ob["type"]!="error",ob
    return ob
def send(x):
    p.stdin.write(json.dumps(x)+"\n");p.stdin.flush()
scene=read()
assert scene["route"]=="/"
for label,route in [("Settings","/settings"),("Close Settings","/")]:
    row=next(r for r in scene["rows"] if r["label"]==label)
    assert row["rect"][2]>=40 and row["rect"][3]>=32
    send({"type":"ack","token":scene["token"]});assert read()["type"]=="acked"
    send({"type":"press","token":scene["token"],"node":row["node"],"generation":row["generation"]});assert read()["status"]=="Applied"
    scene=read()
    assert scene["route"]==route and scene.get("scroll")
    if route=="/settings":
        done=next(r for r in scene["rows"] if r["label"]=="Close Settings")
        caption=next(r for r in done["runs"] if r["text"]=="Done")
        print("actual Done control / caption",done["rect"],caption["rect"],caption["font_size"])
        assert caption["rect"][2]>=48 and caption["rect"][3]>=18
        assert caption["alignment"]==2
        for name in ["Display","Input","About"]:
            item=next(r for r in scene["rows"] if r["label"]==name)
            assert item["scrolling"] and item["rect"][2]>=40 and item["rect"][3]>=32
send({"type":"quit"});p.stdin.close()
code=p.wait(timeout=3);print("exit",code,"stderr",p.stderr.read());assert code==0

