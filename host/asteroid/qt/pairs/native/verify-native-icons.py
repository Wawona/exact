"""Check all canonical mappings against the pinned actual Ion theme sources."""
import hashlib,json,re,sys
from pathlib import Path
source,theme,out=map(Path,sys.argv[1:])
pairs=re.findall(r'\("([a-z0-9-]+)","(ios-[a-z0-9-]+)"\)',source.read_text().split("pub fn native_symbol")[0])
assert len(pairs)==len({name for name,_ in pairs}) and len(pairs)>=30
result={}
for role,asset in pairs:
    path=theme/"src"/(asset+".svg")
    assert path.is_file(), (role,asset,"stock asset missing")
    raw=path.read_bytes()
    assert b"<svg" in raw
    result[role]={"stock_asset":asset,"sha256":hashlib.sha256(raw).hexdigest()}
out.write_text(json.dumps({"scope":"pinned native SVG source availability; visual and interaction proof separate",
                           "stock_theme":"7941cd491296b79941cbdad0d4b72bd34810c5dc",
                           "mapped_roles":result,"unadmitted_roles":["pin-slash","hashtag"]},indent=2)+"\n")
print(f"{len(result)} canonical stock SVG roles verified")
