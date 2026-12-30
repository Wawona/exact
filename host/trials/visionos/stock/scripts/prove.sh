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
pat = re.compile(r"Apple Vision Pro \(([0-9A-F-]{36})\)")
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
UDID="${VISION_UDID:-$(pick_udid booted)}"
if [[ -z "${UDID}" ]]; then
  UDID="$(pick_udid any)"
  xcrun simctl boot "$UDID" || true
fi
test -n "$UDID"

DEST="platform=visionOS Simulator,id=$UDID"
set +e
xcodebuild \
  -project ExactVisionOSStock.xcodeproj \
  -scheme ExactVisionOSStock \
  -destination "$DEST" \
  -derivedDataPath "$ROOT/build/DerivedData" \
  -configuration Debug \
  CODE_SIGNING_ALLOWED=NO \
  build
BUILD_RC=$?
set -e
if [[ $BUILD_RC -ne 0 ]]; then
  echo "build_failed=$BUILD_RC" | tee "$EVIDENCE/visionos-stock-status.txt"
  exit "$BUILD_RC"
fi

APP="$(find "$ROOT/build/DerivedData" -name 'ExactVisionOSStock.app' -type d | head -1)"
test -n "$APP"
echo "build_ok app=$APP" | tee "$EVIDENCE/visionos-stock-status.txt"

xcrun simctl uninstall "$UDID" dev.exact.trial.visionos.stock || true
xcrun simctl install "$UDID" "$APP" || true
set +e
xcrun simctl launch "$UDID" dev.exact.trial.visionos.stock
LAUNCH_RC=$?
set -e
if [[ $LAUNCH_RC -ne 0 ]]; then
  echo "launch_blocked rc=$LAUNCH_RC (SurfBoard / scene)" | tee -a "$EVIDENCE/visionos-stock-status.txt"
  xcrun simctl io "$UDID" screenshot "$EVIDENCE/visionos-stock-blocked.png" || true
  exit 0
fi
sleep 2
xcrun simctl io "$UDID" screenshot "$EVIDENCE/visionos-stock-machines.png"
echo "screenshot=$EVIDENCE/visionos-stock-machines.png" | tee -a "$EVIDENCE/visionos-stock-status.txt"
echo "ok"
