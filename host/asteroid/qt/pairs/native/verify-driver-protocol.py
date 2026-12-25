"""Exercise the real Rust native-grid protocol without claiming Qt rendering."""
import json
import subprocess
import sys
from pathlib import Path

if len(sys.argv) != 4:
    raise SystemExit("usage: verify-driver-protocol.py DRIVER CONTRACT LOG.jsonl")

driver, src, output = sys.argv[1:]
with Path(output).open("w") as log:
    for profile, size, expected_rows in [("square", "240x240", 19), ("round", "240x240", 19), ("flat-tire:30", "320x290", 19)]:
        with subprocess.Popen([driver, src, size, profile, "grid"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1) as proc:
            def receive():
                row = json.loads(proc.stdout.readline())
                log.write(json.dumps({"profile": profile, "receive": row}, ensure_ascii=False) + "\n")
                assert row["type"] != "error", row
                return row

            def send(row):
                log.write(json.dumps({"profile": profile, "send": row}, ensure_ascii=False) + "\n")
                proc.stdin.write(json.dumps(row) + "\n")
                proc.stdin.flush()

            def caption(scene):
                readout = next(r for r in scene["rows"] if r["label"] == "Toggle sign")
                assert readout.get("background") == "#ff142919" or any(b["color"] == "#ff142919" for b in scene["backgrounds"]), scene
                assert readout["wide"]
                return readout["caption"]

            scene = receive()
            assert scene["grid"] and len(scene["rows"]) == expected_rows
            assert caption(scene) == "0"
            for key in ["7", ".", "5", "<", "2", "Toggle sign"]:
                targets = [key] if any(r["label"] == key for r in scene["rows"]) else ["Edit", key]
                for target in targets:
                    send({"type": "ack", "token": scene["token"]})
                    assert receive()["type"] == "acked"
                    row = next(r for r in scene["rows"] if r["label"] == target)
                    send({"type": "press", "token": scene["token"], "node": row["node"], "generation": row["generation"]})
                    assert receive()["status"] == "Applied"
                    scene = receive()
            assert caption(scene) == "-7.2", scene
            send({"type": "quit"})
            assert proc.wait(timeout=5) == 0
            print(profile, len(scene["rows"]), caption(scene), "verified")
