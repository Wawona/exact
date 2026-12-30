#!/usr/bin/env bash
# Stock TV lab: build, drive real remote via XCUITest, capture screenshots + independent AX.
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

# Device Hub / Simulator window so XCUIRemote can target the TV.
if [[ -d /Applications/Xcode-27.2.app/Contents/Applications/DeviceHub.app ]]; then
  open /Applications/Xcode-27.2.app/Contents/Applications/DeviceHub.app || true
elif [[ -d /Applications/Xcode-27.2.app/Contents/Developer/Applications/Simulator.app ]]; then
  open /Applications/Xcode-27.2.app/Contents/Developer/Applications/Simulator.app || true
fi

DEST="platform=tvOS Simulator,id=$UDID"
xcodebuild \
  -project ExactTvOSStock.xcodeproj \
  -scheme ExactTvOSStock \
  -destination "$DEST" \
  -derivedDataPath "$ROOT/build/DerivedData" \
  -configuration Debug \
  CODE_SIGNING_ALLOWED=NO \
  build-for-testing

APP="$(find "$ROOT/build/DerivedData" -name 'ExactTvOSStock.app' -type d | head -1)"
test -n "$APP"
BUNDLE=dev.exact.trial.tvos.stock
xcrun simctl uninstall "$UDID" "$BUNDLE" || true
xcrun simctl install "$UDID" "$APP"

shot_for() {
  local step="$1"
  local name
  case "$step" in
    machines) name=tvos-stock-machines.png ;;
    machines-tools) name=tvos-stock-machines-tools.png ;;
    selection) name=tvos-stock-selection.png ;;
    settings) name=tvos-stock-settings.png ;;
    search) name=tvos-stock-search.png ;;
    search-filter) name=tvos-stock-search-filter.png ;;
    settings-persist) name=tvos-stock-settings-persist.png ;;
    selection-back) name=tvos-stock-selection-back.png ;;
    search-back) name=tvos-stock-search-back.png ;;
    *) name="tvos-stock-$step.png" ;;
  esac
  xcrun simctl io "$UDID" screenshot "$EVIDENCE/$name"
  cp -f "$EVIDENCE/$name" "$ARTIFACTS/$name"
  echo "screenshot=$EVIDENCE/$name step=$step"
}

TEST_LOG="$ROOT/build/uitest.log"
: > "$TEST_LOG"

# Host watcher: screenshot when the UI test prints STOCK_STEP.
(
  seen=""
  for _ in $(seq 1 1600); do
    if [[ -f "$TEST_LOG" ]]; then
      while IFS= read -r step; do
        [[ -z "$step" ]] && continue
        case " $seen " in
          *" $step "*) continue ;;
        esac
        shot_for "$step"
        seen="$seen $step"
      done < <(rg -o 'STOCK_STEP [A-Za-z0-9_-]+' "$TEST_LOG" | awk '{print $2}')
    fi
    sleep 0.35
  done
) &
WATCH_PID=$!

set +e
RESULT_BUNDLE="$ROOT/build/StockRemote.xcresult"
rm -rf "$RESULT_BUNDLE"
xcodebuild \
  -project ExactTvOSStock.xcodeproj \
  -scheme ExactTvOSStock \
  -destination "$DEST" \
  -derivedDataPath "$ROOT/build/DerivedData" \
  -configuration Debug \
  -resultBundlePath "$RESULT_BUNDLE" \
  CODE_SIGNING_ALLOWED=NO \
  test-without-building \
  -only-testing:ExactTvOSStockUITests/StockRemoteTests/testRemoteFocusSelectionFilterBackAndPersistence \
  | tee "$TEST_LOG"
TEST_RC=${PIPESTATUS[0]}
set -e

kill "$WATCH_PID" 2>/dev/null || true
wait "$WATCH_PID" 2>/dev/null || true

# Extract independent XCUI AX dumps from the test log.
python3 - "$TEST_LOG" "$EVIDENCE" "$ARTIFACTS" <<'PY'
import pathlib, re, sys
log, evidence, artifacts = map(pathlib.Path, sys.argv[1:])
text = log.read_text(errors="replace")
for m in re.finditer(r"STOCK_AX_BEGIN (\S+)\n(.*?)\nSTOCK_AX_END \1", text, re.S):
    name, body = m.group(1), m.group(2).strip() + "\n"
    dest = evidence / f"ax-xcui-{name}.json"
    dest.write_text(body)
    (artifacts / dest.name).write_text(body)
    print(f"ax={dest}")
PY

# Supplemental in-process dump (not used as AX evidence).
container="$(xcrun simctl get_app_container "$UDID" "$BUNDLE" data 2>/dev/null || true)"
if [[ -n "$container" && -f "$container/Documents/ax-focus-launch.json" ]]; then
  cp -f "$container/Documents/ax-focus-launch.json" "$EVIDENCE/ax-focus-launch.json"
fi

# Receipt: hash the test log and the xcresult. Keep the bundle outside git.
RECEIPT="$EVIDENCE/uitest-receipt.txt"
{
  echo "udid=$UDID"
  echo "uitest_rc=$TEST_RC"
  echo "log_sha256=$(shasum -a 256 "$TEST_LOG" | awk '{print $1}')"
  if [[ -d "$RESULT_BUNDLE" ]]; then
    echo "xcresult=$RESULT_BUNDLE"
    echo "xcresult_sha256=$(find "$RESULT_BUNDLE" -type f -print0 | sort -z | xargs -0 shasum -a 256 | shasum -a 256 | awk '{print $1}')"
    mkdir -p "$ARTIFACTS"
    rm -rf "$ARTIFACTS/StockRemote.xcresult"
    cp -R "$RESULT_BUNDLE" "$ARTIFACTS/StockRemote.xcresult"
  fi
} | tee "$RECEIPT"
cp -f "$RECEIPT" "$ARTIFACTS/uitest-receipt.txt"

echo "udid=$UDID"
echo "uitest_rc=$TEST_RC"
if [[ "$TEST_RC" -ne 0 ]]; then
  echo "remote UI test failed" >&2
  exit "$TEST_RC"
fi
echo "ok"
