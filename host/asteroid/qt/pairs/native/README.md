# Genuine native Qt desktop pairing checkpoint

The original Hello World QML is fetched independently at its upstream
immutable commit and executed unmodified. The Exact counterpart is an
independent Contract compiled by the actual Rust engine. The reference Qt
runner uses QProcess only as a bounded test transport; QML receives actual
ordered scene text/actions (not CPU textures), renders real qml-asteroid
stock widgets and acknowledges the revision only after native frameSwapped.
QTest clicks actual visible QQuickItems and their signals dispatch validated
node/generation/scene-token intent to the shared Rust plan. This is a test
runner, not the completed production Exact native ABI or full native layout
projection.

## Reproducible desktop environment

`sdk-lock.json` records the official Qt 6.10 metadata hash, eight archive
vendor SHA1 sidecars and actual local SHA256s; pinned ECM/qml-asteroid
source commits; and the eight verified Debian trixie development packages.
The verified Qt- and Debian-listed mirrors were necessary after the first
redirect timed out. The actual upstream toolkit built 110/110 steps with
`WITH_ASTEROIDAPP=OFF`, `WITH_CMAKE_MODULES=OFF`; its controls, utils and
settings QML modules installed. Qt VirtualKeyboard runtime remained a
configure warning; no keyboard proof. The SDK is desktop x86_64, not the
official ARM watch SDK. PySide Qt runtime was initially helpful for grammar
testing; native C++ compilation and final runtime here use the extracted
official development SDK, not PySide.

On a prepared x86_64 Linux CI test runner with the actual system C/C++
compiler, runtime libraries, Rust stable 1.101.0, Python py7zr 1.1.4, CMake
3.31.6 and Ninja 1.11.1.4:

```sh
python3 host/asteroid/qt/pairs/native/download-verified.py /tmp/exact-native-watch-reference
bash host/asteroid/qt/pairs/native/verify-desktop.sh /tmp/exact-native-watch-reference
```

This records verified archives, actual module builds, native frame/event
logs and images. Directly equivalent commands were executed for this
checkpoint; the consolidated recipe is syntax-checked, not rerun from an
empty cache. No CI run has been claimed.

The [official Qt offscreen configuration](https://github.com/qt/qtbase/blob/v6.10.0/src/plugins/platforms/offscreen/qoffscreenintegration.cpp)
supports screen width/height and DPI. Default 800×800 screen caused
qml-asteroid Dims to scale Label incorrectly, even with a 240×240 window;
the clipped equal pair was refused. Initial uniform frames were also
refused. The current runner rejects wrong actual available screen or DPR
and refuses uniform grabs. It uses a true 240×240 square desktop screen,
DPR 1, DPI 96; actual DeviceSpecs defaults round=false and flat-tire=0 on
this desktop, not simulated watch metadata.

## Verified results and strict remaining gates

See [actual evidence](evidence/evidence-006.json). The corrected native
Hello pair is byte-identical, centered and legible; actual stock label and
geometry proof, not whole-product parity. Qt software scenegraph did not
render FlatMesh or the switch glyph, so native mesh and switch appearance
remain open. Real stock LabeledActionButton pointer click changed Play to
Pause through shared Rust. Real stock LabeledSwitch pointer click changed
Alarm off to Alarm enabled. These are functional Exact cases, not original
Music/Alarm Clock visual equivalents or real media/alarm providers.
[Checkpoint 007](evidence/evidence-007.json) adds a deliberately bounded native grid projection using shared Rust layout rectangles and actual qml-asteroid Labels with Qt pointer actions. Both unmodified original and independent Exact Calculator verified `2 + 3 = 5` through real pointer clicks on a 240×240 square desktop profile; all four Exact actions returned Applied. Hello native capture is unchanged. Exact is a 4×4 grid; the original 5-column geometry, green readout, decimal, backspace and sign remain open. This is behavioral arithmetic proof, not visual parity.

All captures are actual Qt scenegraph frames. No GPU FlatMesh, physical
watch, round/flat-tire rendering, ARM SDK, watch launcher, sensor,
persistent data provider, native back gesture or Wawona compositor support
is inferred. Earlier native CPU references remain separate, including the
full 43-source matrix and 11 bounded independent Contract cases. Remaining
16 pairs, original/native counterpart states and visual/event comparison
remain open.
