#!/usr/bin/env bash
# Experimental native WatchKit product carrier. Not canonical watchOS admission.
set -euo pipefail
[[ $# == 3 ]] || { echo "usage: $0 EXACT_ROOT WAWONA_APP_DIR OUTPUT_DIR" >&2; exit 2; }
EXACT_ROOT=$(cd "$1" && pwd)
WAWONA_APP_DIR=$(cd "$2" && pwd)
mkdir -p "$3"
OUT=$(cd "$3" && pwd)
NATIVE="$EXACT_ROOT/host/trials/watchos/native"
APP="$OUT/WawonaWatch.app"
PLAN="$OUT/plan"
TARGET="$OUT/rust-target"
mkdir -p "$APP" "$PLAN" "$OUT/headers"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
(
 cd "$EXACT_ROOT"
 cargo build --locked --offline -j1 -p contract
)
(
 cd "$WAWONA_APP_DIR"
 EXACT_ROOT="$EXACT_ROOT" "$EXACT_ROOT/target/debug/contract" build app.contract --target ios -o "$PLAN/watch.plan" --json
) > "$OUT/plan-receipt.json"
test -s "$PLAN/watch.plan"
test -s "$PLAN/app.ibc"
(
 cd "$EXACT_ROOT"
 export WATCHOS_DEPLOYMENT_TARGET=26.0
 export RUSTFLAGS='--cfg exact_native --cfg exact_canvas_images --cfg exact_typography --cfg exact_root_settings --cfg exact_scene_admission'
 cargo +nightly-2026-10-23 rustc --locked --offline -j1 --lib --crate-type staticlib --target-dir "$TARGET" --target aarch64-apple-watchos-sim -p exact-apple-session --features ibex-carrier --message-format=json-render-diagnostics
) > "$OUT/rust-build.jsonl"
SCENE=$(python3 - "$OUT/rust-build.jsonl" <<'PY'
import json,sys
rows=[json.loads(s) for s in open(sys.argv[1])]
print(next(r['out_dir'] for r in rows if r['reason']=='build-script-executed' and '#exact-scene@' in r['package_id']))
PY
)
cp "$SCENE/Scene-images-typography.h" "$OUT/headers/Scene.h"
cp "$SCENE/Scene-images-typography.swift" "$OUT/headers/Scene.swift"
# WatchKit owns accessibility traits. Keep generated shared state values,
# not UIKit-only presentation helpers.
awk '/^\/\/\/ A role/{exit} {print}' "$SCENE/SceneAccessibility-images-typography.swift" > "$OUT/headers/SceneAccessibility.swift"
cp "$EXACT_ROOT/apple/include/Session.h" "$OUT/headers/Session.h"
cp "$NATIVE/WatchSession.h" "$OUT/headers/WatchSession.h"
xcrun --sdk watchsimulator ibtool --compile "$APP/WatchKit.storyboardc" "$NATIVE/WatchKit.storyboard" --target-device watch --minimum-deployment-target 26.0
cp "$APP/WatchKit.storyboardc/Interface.plist" "$APP/Interface.plist"
SWIFT_FLAGS=()
if [[ "${EXACT_WATCH_TEST_RECEIPT:-0}" == 1 ]]; then SWIFT_FLAGS+=(-D EXACT_WATCH_TEST_RECEIPT); fi
xcrun --sdk watchsimulator swiftc "${SWIFT_FLAGS[@]}" -target arm64-apple-watchos26.0-simulator -module-name ExactWatchKit -I "$OUT/headers" -import-objc-header "$OUT/headers/WatchSession.h" "$OUT/headers/Scene.swift" "$OUT/headers/SceneAccessibility.swift" "$NATIVE/WatchDriver.swift" "$NATIVE/WatchKitApp.swift" "$NATIVE/WatchSymbolInk.swift" "$TARGET/aarch64-apple-watchos-sim/debug/libexact_apple_session.a" -framework WatchKit -o "$APP/ExactWatchKit"
cp "$NATIVE/WatchKitInfo.plist" "$APP/Info.plist"
/usr/libexec/PlistBuddy -c 'Set :CFBundleIdentifier dev.exact.wawona.watch.product' -c 'Set :CFBundleName Wawona' "$APP/Info.plist"
cp "$PLAN/watch.plan" "$PLAN/app.ibc" "$APP/"
xcrun strip -S "$APP/ExactWatchKit"
codesign --force --sign - "$APP"
codesign --verify --strict "$APP"
otool -L "$APP/ExactWatchKit" > "$OUT/link-dependencies.txt"
if grep -q '/SwiftUI.framework/' "$OUT/link-dependencies.txt"; then
 echo 'unexpected direct SwiftUI dependency' >&2; exit 1
fi
shasum -a 256 "$APP/ExactWatchKit" "$APP/watch.plan" "$APP/app.ibc" "$APP/Interface.plist" > "$OUT/SHA256SUMS.txt"
echo "Signed experimental native WatchKit bundle: $APP"
