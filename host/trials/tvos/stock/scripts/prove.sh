#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode-27.2.app/Contents/Developer}"
EVIDENCE="$ROOT/evidence"
mkdir -p "$EVIDENCE" "$ROOT/build"

command -v xcodegen >/dev/null || {
  echo "xcodegen required" >&2
  exit 1
}

cd "$ROOT"
xcodegen generate
pick_udid() {
  xcrun simctl list devices available | python3 -c '
import re, sys
prefer_booted = sys.argv[1] == "booted"
pat = re.compile(r"Apple TV 4K \(4th generation\)(?! \(at ).*\(([0-9A-F-]{36})\)")
booted = None
any_dev = None
for line in sys.stdin:
    m = pat.search(line)
    if not m:
        continue
    any_dev = m.group(1)
    if "Booted" in line:
        booted = m.group(1)
        break
print(booted or ("" if prefer_booted else (any_dev or "")))
' "$1"
}
UDID="${TV_UDID:-$(pick_udid booted)}"
if [[ -z "${UDID}" ]]; then
  UDID="$(pick_udid any)"
  xcrun simctl boot "$UDID" || true
fi
test -n "$UDID"

DEST="platform=tvOS Simulator,id=$UDID"
xcodebuild \
  -project ExactTvOSStock.xcodeproj \
  -scheme ExactTvOSStock \
  -destination "$DEST" \
  -derivedDataPath "$ROOT/build/DerivedData" \
  -configuration Debug \
  CODE_SIGNING_ALLOWED=NO \
  build

APP="$(find "$ROOT/build/DerivedData" -name 'ExactTvOSStock.app' -type d | head -1)"
test -n "$APP"
xcrun simctl uninstall "$UDID" dev.exact.trial.tvos.stock || true
xcrun simctl install "$UDID" "$APP"
xcrun simctl launch "$UDID" dev.exact.trial.tvos.stock
sleep 2
xcrun simctl io "$UDID" screenshot "$EVIDENCE/tvos-stock-machines.png"
echo "screenshot=$EVIDENCE/tvos-stock-machines.png"
echo "udid=$UDID"
echo "ok"
