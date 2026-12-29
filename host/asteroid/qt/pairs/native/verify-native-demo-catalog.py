"""Actual native desktop QML first-frame audit of unchanged Exact demos.

A capture is not visual parity, interaction, physical watch or GPU proof.
"""
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import subprocess
import sys
from PIL import Image
from shape_fixture import native_profile, geometry_mask

if len(sys.argv) != 4:
    raise SystemExit("usage: verify-native-demo-catalog.py RUNNER DRIVER OUTPUT")
runner, driver, out = map(lambda p: Path(p).resolve(), sys.argv[1:])
here = Path(__file__).resolve().parent
exact = here.parents[4]
out.mkdir(exist_ok=True, parents=True)
catalog = json.loads((here.parent.parent / "exact-demo-matrix.json").read_text())
profiles = json.loads((here / "watch-profiles.json").read_text())["profiles"]
profile = next(p for p in profiles if p["shape"] == "round" and p["size"] == [240, 240])
source_sha = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=exact, text=True).strip()

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def try_entry(row, env):
    rel = row["contract"]
    path = exact / rel
    directory = out / "demos" / rel.replace("/", "__").removesuffix(".contract")
    directory.mkdir(exist_ok=True, parents=True)
    result = {"contract": rel, "entry_kind": row["entry_kind"],
              "source_sha256": digest(path) if path.is_file() else None,
              "profile": profile["id"], "scope": "unchanged shared Contract; native Qt/QML desktop only",
              "interaction": "not-run", "visual_parity": "not-reviewed", "physical_watch": "not-run"}
    if row["entry_kind"] not in {"app", "watch"}:
        result.update(status="not-app-entry", reason="auxiliary/test or specialized host entry")
        return result
    for mode in ("--exact-grid", "--exact"):
        label = "shared-geometry" if mode == "--exact-grid" else "limited-native-list"
        log, capture = directory / f"{label}.log", directory / f"{label}.png"
        cmd = [str(runner), mode, str(driver), str(path), str(capture)]
        if mode == "--exact-grid":
            cmd.append("")
        try:
            with log.open("wb") as stream:
                code = subprocess.run(cmd, env=env, stdout=stream, stderr=subprocess.STDOUT,
                                      timeout=10).returncode
        except subprocess.TimeoutExpired:
            code = 124
        attempt = {"mode": label, "exit": code, "log": str(log.relative_to(out)),
                   "log_sha256": digest(log)}
        result.setdefault("attempts", []).append(attempt)
        if code == 0 and capture.is_file():
            frame = Image.open(capture).convert("RGBA")
            if frame.size == tuple(profile["size"]) and len(frame.getcolors(maxcolors=frame.width * frame.height) or []) > 1:
                attempt.update(capture=str(capture.relative_to(out)), capture_sha256=digest(capture))
                frame.putalpha(geometry_mask(profile["size"], profile["shape"]))
                diagnostic = directory / f"{label}.mask-diagnostic.png"
                frame.save(diagnostic)
                attempt["mask_diagnostic_sha256"] = digest(diagnostic)
                result["status"] = "native-shared-geometry-capture" if mode == "--exact-grid" else "native-list-reference-capture"
                return result
            attempt["invalid_capture"] = "uniform or mismatched geometry"
    result["status"] = "native-launch-refused"
    return result

previous = {row["contract"]: row for row in catalog["contract_rows"]}
for path in sorted((exact / "apps").rglob("*.contract")):
    rel = str(path.relative_to(exact))
    kind = "app" if path.name == "app.contract" else "auxiliary-source"
    previous.setdefault(rel, {"contract": rel, "entry_kind": kind})
with native_profile(profile, out / "profile") as env, ThreadPoolExecutor(max_workers=3) as pool:
    rows = list(pool.map(lambda row: try_entry(row, env), previous.values()))
manifest = {"schema": 1, "exact_source": source_sha, "profile": profile,
            "scope": "native desktop QML first-frame acceptance audit; mask diagnostic only",
            "rows": rows, "counts": {status: sum(r["status"] == status for r in rows)
                                      for status in sorted({r["status"] for r in rows})}}
(out / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
print(json.dumps(manifest["counts"], sort_keys=True))
# The audit may complete while unsupported entries remain red.
if any(r["source_sha256"] is None for r in rows):
    raise SystemExit("catalog includes missing source; reconcile inventory")
