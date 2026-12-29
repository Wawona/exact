#!/usr/bin/env bash
# Reproducible native desktop reference gate, suitable for a prepared CI runner.
# Requires verified archives from download-verified.py, Rust, CMake 3.31.6,
# Ninja 1.11.1.4, system C/C++ compiler and actual Linux runtime libraries.
set -euo pipefail
test "$#" -eq 1 || { echo "usage: $0 /fresh/verified-sdk-work" >&2; exit 2; }
work="$(realpath "$1")"
here="$(cd "$(dirname "$0")" && pwd)"
exact="$(cd "$here/../../../../.." && pwd)"
qt="$work/qt-sdk"; dev="$work/debian-dev-prefix"
test -f "$qt/lib/cmake/Qt6/Qt6Config.cmake"
export LD_LIBRARY_PATH="$qt/lib:$qt"
# ICU shipped by the checksum-locked vendor SDK may be nested outside
# Qt's main lib directory. Resolve the actual archive content, never an
# incompatible system ICU or a fabricated SONAME.
icu_file="$(find "$qt" -name 'libicuuc.so.73*' -print -quit)"
if [ -n "$icu_file" ]; then
  icu_dir="$(dirname "$icu_file")"
  export LD_LIBRARY_PATH="$icu_dir:$LD_LIBRARY_PATH"
fi
export PATH="$qt/bin:$dev/usr/bin:$PATH"
export PKG_CONFIG_PATH="$dev/usr/lib/x86_64-linux-gnu/pkgconfig:$dev/usr/share/pkgconfig"
export PKG_CONFIG_SYSROOT_DIR="$dev"
fetch() {
  local repo=$1 sha=$2 dest=$3
  git init -q "$dest"
  git -C "$dest" remote add origin "https://github.com/$repo.git"
  git -C "$dest" fetch --depth 1 origin "$sha"
  git -C "$dest" checkout --detach FETCH_HEAD
  test "$(git -C "$dest" rev-parse HEAD)" = "$sha"
}
fetch KDE/extra-cmake-modules 7dd28cc56c339c3f8fb356f7c53c0e8f61433d81 "$work/ecm"
fetch AsteroidOS/qml-asteroid 63bf89d77c8ab05a5296a32885f520256df65614 "$work/qml-asteroid"
fetch AsteroidOS/asteroid-helloworld 5fd04b5d69ed8ca03c999bc05206f5307b7ba277 "$work/original-hello"
fetch AsteroidOS/asteroid-calculator ca3241af839df6011b8e91d452cdef1e0c64fb98 "$work/original-calculator"
fetch AsteroidOS/asteroid-stopwatch a07d0a6f30bd343c48b1554fdba606873e708c8a "$work/original-stopwatch"
fetch AsteroidOS/asteroid-icons-ion 7941cd491296b79941cbdad0d4b72bd34810c5dc "$work/native-icons"
# Every semantic mapping must resolve to an actual pinned stock SVG.
mkdir -p "$work/captures"
python3 "$here/verify-native-icons.py" "$exact/host/asteroid/src/qt.rs" "$work/native-icons" "$work/captures/native-icons.json"
# The pinned toolkit reads this absolute path. Only a disposable hosted
# machine may install the genuine upstream SVGs, never a user's watch.
if [ "${RUNNER_ENVIRONMENT:-}" = github-hosted ]; then
  test ! -e /usr/share/icons/asteroid && test ! -L /usr/share/icons/asteroid
  sudo install -d /usr/share/icons/asteroid
  trap 'sudo rm -r -- /usr/share/icons/asteroid' EXIT
  sudo install -m 644 "$work/native-icons/src/"*.svg /usr/share/icons/asteroid/
fi
test -s /usr/share/icons/asteroid/ios-refresh.svg
cmake -S "$work/ecm" -B "$work/ecm-build" -DCMAKE_INSTALL_PREFIX="$work/ecm-prefix" -DBUILD_TESTING=OFF -DBUILD_HTML_DOCS=OFF -DBUILD_MAN_DOCS=OFF
cmake --build "$work/ecm-build" --parallel 2
cmake --install "$work/ecm-build"
flags=(-G Ninja -DCMAKE_BUILD_TYPE=Release "-DCMAKE_PREFIX_PATH=$qt;$work/ecm-prefix;$dev/usr" "-DOPENGL_INCLUDE_DIR=$dev/usr/include" -DOPENGL_gl_LIBRARY=/lib/x86_64-linux-gnu/libGL.so.1 -DOpenGL_GL_PREFERENCE=LEGACY)
cmake -S "$work/qml-asteroid" -B "$work/toolkit-build" "${flags[@]}" "-DCMAKE_INSTALL_PREFIX=$work/toolkit-prefix" "-DQT_INSTALL_QML=$work/toolkit-prefix/qml" -DWITH_ASTEROIDAPP=OFF -DWITH_CMAKE_MODULES=OFF
cmake --build "$work/toolkit-build" --parallel 2
cmake --install "$work/toolkit-build"
cmake -S "$here" -B "$work/pair-build" "${flags[@]}" "-DEXACT_STOCK_STOPWATCH_SOURCE=$work/original-stopwatch/src"
cmake --build "$work/pair-build" --parallel 2
mkdir -p "$work/captures"
(cd "$exact" && cargo +1.101.0 test --locked -p exact-asteroid --lib) 2>&1 | tee "$work/captures/rust-tests.log"
(cd "$exact" && cargo +1.101.0 build --locked -p exact-asteroid --example native_pair_driver) 2>&1 | tee "$work/captures/rust-driver-build.log"
export QML_IMPORT_PATH="$work/toolkit-prefix/lib/qml:$qt/qml"
export QT_QPA_PLATFORM="offscreen:configfile=$here/offscreen-square.json"
export QT_QUICK_BACKEND=software
mkdir -p "$work/captures"
runner="$work/pair-build/exact-asteroid-native-pair"
driver="$exact/target/debug/examples/native_pair_driver"
# Each proof gate completes or records its own failure. Compilation/SDK
# setup still fails fast above. A gesture issue cannot hide independent
# stopwatch or calculator evidence.
set +e
gate_status=0
gate_receipt="$work/captures/gate-status.tsv"
: > "$gate_receipt"
run_gate() {
  local name="$1"; shift
  (set -e; "$@")
  local result=$?
  printf '%s\t%s\n' "$name" "$result" | tee -a "$gate_receipt"
  if [ "$result" -ne 0 ]; then gate_status=1; fi
}
baseline_gate() {
python3 "$here/verify-driver-protocol.py" "$driver" "$here/../contracts/calculator.contract" "$work/captures/driver-protocol.jsonl" | tee "$work/captures/driver-protocol.log"
"$runner" --original "$work/original-hello/src/main.qml" "$work/captures/original-square-native.png"
"$runner" --exact "$driver" "$here/hello.contract" "$work/captures/exact-square-native.png"
"$runner" --exact "$driver" "$here/../contracts/music.contract" "$work/captures/exact-music-before.png"
"$runner" --exact "$driver" "$here/../contracts/music.contract" "$work/captures/exact-music-after.png" Play
"$runner" --exact "$driver" "$here/../contracts/alarm.contract" "$work/captures/exact-alarm-before.png"
"$runner" --exact "$driver" "$here/../contracts/alarm.contract" "$work/captures/exact-alarm-after.png" "Alarm enabled"
"$runner" --original-calculator "$work/original-calculator/src/main.qml" "$work/captures/original-calculator-before.png" 0 2>&1 | tee "$work/captures/original-calculator-before.log"
"$runner" --original-calculator "$work/original-calculator/src/main.qml" "$work/captures/original-calculator-after.png" 5 2 + 3 = 2>&1 | tee "$work/captures/original-calculator-after.log"
"$runner" --exact-grid "$driver" "$here/../contracts/calculator.contract" "$work/captures/exact-calculator-before.png" 0 2>&1 | tee "$work/captures/exact-calculator-before.log"
"$runner" --exact-grid "$driver" "$here/../contracts/calculator.contract" "$work/captures/exact-calculator-after.png" 5 2 + 3 = 2>&1 | tee "$work/captures/exact-calculator-after.log"
"$runner" --original-calculator "$work/original-calculator/src/main.qml" "$work/captures/original-calculator-edit.png" -7.2 7 . 5 '<' 2 'Toggle sign' 2>&1 | tee "$work/captures/original-calculator-edit.log"
"$runner" --exact-grid "$driver" "$here/../contracts/calculator.contract" "$work/captures/exact-calculator-edit.png" -7.2 7 . 5 '<' 2 'Toggle sign' 2>&1 | tee "$work/captures/exact-calculator-edit.log"
}
swipe_gate() {
# Verify actual native pointer recognition through shared Motion. The center
# tap must remain a normal action and not fire during either horizontal swipe.
"$runner" --exact-grid "$driver" "$here/swipe-reference.contract" "$work/captures/exact-native-swipe-left.png" "1 / 0" swipe:left 2>&1 | tee "$work/captures/exact-native-swipe-left.log"
"$runner" --exact-grid "$driver" "$here/swipe-reference.contract" "$work/captures/exact-native-swipe-return.png" "0 / 1" swipe:left swipe:right Tap 2>&1 | tee "$work/captures/exact-native-swipe-return.log"
test "$(grep -c 'native shared swipe result "Applied"' "$work/captures/exact-native-swipe-left.log")" = 1
test "$(grep -c 'native shared swipe result "Applied"' "$work/captures/exact-native-swipe-return.log")" = 2
}
stopwatch_gate() {
mkdir -p "$work/captures/stopwatch"
"$work/pair-build/exact-asteroid-stock-stopwatch-probe" "$work/original-stopwatch/src/main.qml" "$work/captures/stopwatch" 2>&1 | tee "$work/captures/stopwatch/stock.log"
"$runner" --exact-grid "$driver" "$here/../contracts/stopwatch.contract" "$work/captures/stopwatch/exact-stopwatch-initial.png" "00 s 0" 2>&1 | tee "$work/captures/stopwatch/exact-initial.log"
"$runner" --exact-grid "$driver" "$here/../contracts/stopwatch.contract" "$work/captures/stopwatch/exact-stopwatch-running.png" "" Start wait:1200 2>&1 | tee "$work/captures/stopwatch/exact-running.log"
"$runner" --exact-grid "$driver" "$here/../contracts/stopwatch.contract" "$work/captures/stopwatch/exact-stopwatch-paused.png" "" Start wait:1200 Stop wait:300 2>&1 | tee "$work/captures/stopwatch/exact-paused.log"
"$runner" --exact-grid "$driver" "$here/../contracts/stopwatch.contract" "$work/captures/stopwatch/exact-stopwatch-reset.png" "00 s 0" Start wait:1200 Stop Reset 2>&1 | tee "$work/captures/stopwatch/exact-reset.log"
grep -q 'native shared clock wake' "$work/captures/stopwatch/exact-running.log"
grep -q 'native shared clock wake' "$work/captures/stopwatch/exact-paused.log"
grep -q 'native shared clock wake' "$work/captures/stopwatch/exact-reset.log"
python3 "$here/verify-stopwatch.py" "$work/captures/stopwatch"
sha256sum "$work/captures/stopwatch/"*.png | tee "$work/captures/stopwatch/sha256.txt"
}
stock_lap_gate() {
  mkdir -p "$work/captures/stock-stopwatch-laps"
  EXACT_STOCK_LAP_PROBE=1 "$work/pair-build/exact-asteroid-stock-stopwatch-probe" "$work/original-stopwatch/src/main.qml" "$work/captures/stock-stopwatch-laps" 2>&1 | tee "$work/captures/stock-stopwatch-laps/stock.log"
  grep -q 'stock native lap records' "$work/captures/stock-stopwatch-laps/stock.log"
}
native_laps_gate() {
  mkdir -p "$work/captures/exact-stopwatch-laps"
  "$runner" --exact-adaptive "$driver" "$here/../contracts/stopwatch.contract" "$work/captures/exact-stopwatch-laps/exact-stopwatch-laps.png" L3 Start wait:800 swipe:left "Record lap" wait:300 "Record lap" 2>&1 | tee "$work/captures/exact-stopwatch-laps/exact-laps.log"
  "$runner" --exact-adaptive "$driver" "$here/../contracts/stopwatch.contract" "$work/captures/exact-stopwatch-laps/exact-stopwatch-return.png" "" Start wait:800 swipe:left "Record lap" wait:300 "Record lap" swipe:right Stop 2>&1 | tee "$work/captures/exact-stopwatch-laps/exact-return.log"
  python3 "$here/verify-native-laps.py" "$work/captures/exact-stopwatch-laps"
}
stopwatch_shapes_gate() {
  EXACT_STOPWATCH_SHAPE_OUTPUT="$work/captures/watch-stopwatch-shapes" python3 "$here/verify-stopwatch-shapes.py" "$work/pair-build/exact-asteroid-stock-stopwatch-probe" "$work/original-stopwatch/src/main.qml" "$runner" "$driver"
}
calculator_shapes_gate() {
  python3 "$here/verify-shapes.py" "$runner" "$driver" "$work/original-calculator/src/main.qml" "$work/captures/watch-shapes"
}
run_gate baseline baseline_gate
run_gate native_swipe swipe_gate
run_gate stopwatch stopwatch_gate
run_gate stock_laps stock_lap_gate
run_gate native_laps native_laps_gate
# Preserve independent calculator matrix even if one of the new stopwatch
# or gesture gates fails. A nonzero gate still fails the overall job.
if [ "${EXACT_RUN_SHAPE_MATRIX:-0}" = 1 ]; then
  run_gate calculator_shapes calculator_shapes_gate
  run_gate stopwatch_shapes stopwatch_shapes_gate
  run_gate native_scroll python3 "$here/verify-native-scroll.py" "$runner" "$driver" "$work/captures/watch-native-scroll"
fi
shader_gate() {
  mkdir -p "$work/captures/native-shader"
  ulimit -c 0
  ldd "$qt/plugins/platforms/libqxcb.so" | tee "$work/captures/native-shader/xcb-ldd.log"
  if grep -q 'not found' "$work/captures/native-shader/xcb-ldd.log"; then
    echo "actual Qt xcb runtime dependency unresolved" >&2; return 28
  fi
  # Actual native Qt RHI OpenGL through llvmpipe in an isolated virtual desktop.
  xvfb-run -a -s "-screen 0 240x240x24 -dpi 96" env -u QT_QUICK_BACKEND QT_QPA_PLATFORM=xcb QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1 QSG_INFO=1 glxinfo -B 2>&1 | tee "$work/captures/native-shader/glxinfo.log"
  xvfb-run -a -s "-screen 0 240x240x24 -dpi 96" env -u QT_QUICK_BACKEND QT_QPA_PLATFORM=xcb QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1 QSG_INFO=1 QT_DEBUG_PLUGINS=1 "$runner" --original "$work/original-hello/src/main.qml" "$work/captures/native-shader/stock-hello.png" 2>&1 | tee "$work/captures/native-shader/stock.log"
  xvfb-run -a -s "-screen 0 240x240x24 -dpi 96" env -u QT_QUICK_BACKEND QT_QPA_PLATFORM=xcb QSG_RHI_BACKEND=opengl LIBGL_ALWAYS_SOFTWARE=1 QSG_INFO=1 QT_DEBUG_PLUGINS=1 "$runner" --exact "$driver" "$here/hello.contract" "$work/captures/native-shader/exact-hello.png" 2>&1 | tee "$work/captures/native-shader/exact.log"
  python3 "$here/verify-native-shader.py" "$work/captures/native-shader"
}
if [ "${EXACT_RUN_NATIVE_SHADER:-0}" = 1 ]; then
  run_gate native_shader shader_gate
fi
native_view_gate() {
  local target="$work/native-view-target"
  local out="$work/captures/native-views"
  mkdir -p "$out"
  (cd "$exact" && RUSTFLAGS="--cfg exact_native" CARGO_TARGET_DIR="$target" cargo +1.101.0 test --locked -p exact-asteroid --features native-views --lib native_views::tests) 2>&1 | tee "$out/rust-view-tests.log"
  (cd "$exact" && RUSTFLAGS="--cfg exact_native" CARGO_TARGET_DIR="$target" cargo +1.101.0 build --locked -p exact-asteroid --features native-views --example native_view_driver) 2>&1 | tee "$out/rust-view-driver.log"
  (cd "$exact" && RUSTFLAGS="--cfg exact_native" CARGO_TARGET_DIR="$target" cargo +1.101.0 build --locked -p exact-asteroid --features native-views --example native_adaptive_view_driver) 2>&1 | tee "$out/rust-adaptive-driver.log"
  local view_driver="$target/debug/examples/native_view_driver"
  local fixture="$here/view-fixture/app.contract"
  "$runner" --exact-grid "$view_driver" "$fixture" "$out/initial.png" Ready 2>&1 | tee "$out/initial.log"
  "$runner" --exact-grid "$view_driver" "$fixture" "$out/changed.png" Tapped "Native status" 2>&1 | tee "$out/changed.log"
  "$runner" --exact-grid "$view_driver" "$fixture" "$out/retired.png" Tapped "Native status" Retire 2>&1 | tee "$out/retired.log"
  "$runner" --exact-grid "$view_driver" "$fixture" "$out/remounted.png" Tapped "Native status" Retire Restore 2>&1 | tee "$out/remounted.log"
  test "$(grep -c 'native pair result "Applied"' "$out/changed.log")" = 1
  test "$(grep -c 'native pair result "Applied"' "$out/retired.log")" = 2
  test "$(grep -c 'native pair result "Applied"' "$out/remounted.log")" = 3
  test "$(grep -c 'native registered fixture mounted' "$out/changed.log")" = 1
  test "$(grep -c 'native registered fixture mounted' "$out/remounted.log")" = 2
  grep -q 'native registered fixture retired' "$out/retired.log"
  local refused=0
  EXACT_VIEW_FIXTURE_DISABLE_PROVIDER=1 "$runner" --exact-grid "$view_driver" "$fixture" "$out/unregistered.png" Ready >"$out/unregistered.log" 2>&1 || refused=$?
  test "$refused" = 5
  test ! -f "$out/unregistered.png"
  grep -q 'unregistered native view' "$out/unregistered.log"
  local adaptive="$target/debug/examples/native_adaptive_view_driver"
  local adaptive_fixture="$here/view-fixture/adaptive.contract"
  "$runner" --exact-adaptive "$adaptive" "$adaptive_fixture" "$out/adaptive-retired.png" Tapped "Native status" Retire 2>&1 | tee "$out/adaptive-retired.log"
  "$runner" --exact-adaptive "$adaptive" "$adaptive_fixture" "$out/adaptive-remounted.png" Tapped "Native status" Retire Restore 2>&1 | tee "$out/adaptive-remounted.log"
  test "$(grep -c 'native pair result "Applied"' "$out/adaptive-retired.log")" = 2
  test "$(grep -c 'native pair result "Applied"' "$out/adaptive-remounted.log")" = 3
  test "$(grep -c 'native registered fixture mounted' "$out/adaptive-remounted.log")" = 2
  grep -q 'native registered fixture retired' "$out/adaptive-retired.log"
  sha256sum "$out/"*.png "$out/"*.log | tee "$out/sha256.txt"
}
if [ "${EXACT_RUN_NATIVE_VIEW:-0}" = 1 ]; then
  run_gate native_view native_view_gate
fi
if [ -n "${EXACT_PRODUCT_SOURCE:-}" ]; then
  run_gate actual_product bash "$here/verify-wawona-product.sh" "$EXACT_PRODUCT_SOURCE" "$work/captures/actual-product" "$runner" square-240
fi
if [ "${EXACT_RUN_NATIVE_DEMO_MATRIX:-0}" = 1 ]; then
  run_gate native_demo_catalog python3 "$here/verify-native-demo-catalog.py" "$runner" "$driver" "$work/captures/native-demo-catalog"
fi
sha256sum "$work/captures/"*.png | tee "$work/captures/sha256.txt"
exit "$gate_status"
