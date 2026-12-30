#!/usr/bin/env bash
# Stock TV lab: build, launch Machines/Settings/Search, capture screenshots + AX dumps.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode-27.2.app/Contents/Developer}"
EVIDENCE="$ROOT/evidence"
ARTIFACTS="${ARTIFACTS:-/opt/cursor/artifacts}"
mkdir -p "$EVIDENCE" "$ROOT/build" "$ARTIFACTS"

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
xcrun simctl bootstatus "$UDID" -b >/dev/null 2>&1 || true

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
BUNDLE=dev.exact.trial.tvos.stock
xcrun simctl uninstall "$UDID" "$BUNDLE" || true
xcrun simctl install "$UDID" "$APP"

capture_tab() {
  local tab="$1"
  local shot="$2"
  xcrun simctl terminate "$UDID" "$BUNDLE" 2>/dev/null || true
  sleep 1
  local pid
  pid="$(xcrun simctl launch "$UDID" "$BUNDLE" -StockTab "$tab" | awk '{print $NF}')"
  echo "launched tab=$tab pid=$pid"
  # Wait until AX dump exists (app stayed alive) or timeout.
  local container="" ax=""
  for _ in $(seq 1 20); do
    sleep 0.5
    container="$(xcrun simctl get_app_container "$UDID" "$BUNDLE" data 2>/dev/null || true)"
    ax="$container/Documents/ax-focus-$tab.json"
    if [[ -n "$container" && -f "$ax" ]]; then
      break
    fi
    # Confirm process still alive
    if [[ -n "$pid" ]] && ! xcrun simctl spawn "$UDID" launchctl print "ui/$pid" >/dev/null 2>&1; then
      # soft check: list processes
      if ! xcrun simctl spawn "$UDID" launchctl list 2>/dev/null | rg -q "$BUNDLE|ExactTvOSStock"; then
        echo "app_died_before_ax tab=$tab" >&2
        break
      fi
    fi
  done
  xcrun simctl io "$UDID" screenshot "$EVIDENCE/$shot"
  cp -f "$EVIDENCE/$shot" "$ARTIFACTS/$shot"
  if [[ -n "$container" && -f "$container/Documents/ax-focus-$tab.json" ]]; then
    cp -f "$container/Documents/ax-focus-$tab.json" "$EVIDENCE/ax-focus-$tab.json"
    cp -f "$EVIDENCE/ax-focus-$tab.json" "$ARTIFACTS/ax-focus-$tab.json"
    echo "ax=$EVIDENCE/ax-focus-$tab.json"
  else
    echo "ax_missing tab=$tab container=$container" >&2
  fi
  echo "screenshot=$EVIDENCE/$shot"
}

# Keep prior Machines capture as control if not already archived.
if [[ -f "$EVIDENCE/tvos-stock-machines.png" && ! -f "$EVIDENCE/tvos-stock-machines-control.png" ]]; then
  cp -f "$EVIDENCE/tvos-stock-machines.png" "$EVIDENCE/tvos-stock-machines-control.png"
fi

capture_tab machines tvos-stock-machines.png
capture_tab settings tvos-stock-settings.png
capture_tab search tvos-stock-search.png
capture_tab selection tvos-stock-selection.png

echo "udid=$UDID"
echo "ok"
