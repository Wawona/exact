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

## Checkpoint 008: stock geometry and adaptive editing

The independent calculator Contract now selects a five-column stock-inspired
key arrangement only when measured safe content is large enough; otherwise the
compact keypad exposes a separate Edit row. It keeps digit, decimal,
backspace, sign, pending operation and clear logic in the same shared Contract.
The native projection reads actual scene captions and author-resolved background
colors, preserving a separate accessible action name. [Hostless receipts](evidence/evidence-008.json) record 18 tests passing and all three square, round and flat-tire driver protocols producing -7.2. Native visual/click proof for these changes is still pending; no platform gate is promoted.

The hosted `asteroid-native-reference.yml` is intentionally limited to the
actual 240×240 desktop Qt software profile. Its artifacts include logs and
original/Exact initial, addition and decimal/backspace/sign states. The
round and flat-tire CPU safety tests remain separate. Upstream DeviceSpecs
reads `/etc/asteroid/machine.conf` (`Display/ROUND`, `Display/FLAT_TIRE`);
a future isolated SDK/emulator comparison can set those actual profile facts,
but a desktop offscreen rectangle or visually masked capture is not evidence
of a physical watch. ARM, GPU, real touch, navigation and power are still open.

## Checkpoint 009 candidate: actual toolkit profile shape matrix

`watch-profiles.json` inventories the 34 pinned SDK machine declarations,
including round/non-round, 20/30px flat tires and differing gesture thresholds.
Only the explicitly configured flags are asserted as SDK facts. The desktop
QML screen sizes are lab profile dimensions; `rounded:32` cases are synthetic
corner-radius stress tests, not native SDK radius or device claims.

Set `EXACT_RUN_SHAPE_MATRIX=1` on the isolated GitHub-hosted reference runner
with Pillow installed. `verify-shapes.py` creates the actual toolkit machine
configuration in the ephemeral runner and refuses an existing configuration.
It checks the real `DeviceSpecs` singleton, actual screen dimensions, and
all Exact key rectangles against each acknowledged safe shared layout before
input or capture. The compact editing page now has 2×2 large targets; the
logical key sequence visits it for decimal, backspace and clear. Raw original
and Exact screenshots are paired for initial, addition, decimal/sign and
all-key states. Desktop keyboard and synthesized Qt touch are separate
non-hardware checks. The translucent silhouette image from each raw capture
is only a diagnostic; it is not a substitute for pre-presentation geometry
and input validation. The ARM watch SDK, actual QEMU target, launcher gestures,
GPU shaders and physical battery/rendering proof remain separate gates.

### Shape-aware control bands and native passive paint

The measured watch region is separate from the visible physical silhouette.
A Contract can ask its regular Rust data responder for `watchControlBands(counts,
minimumWidth, minimumHeight, gap)`. The resulting record contains `curved`,
`round` and ordered `bands` (top, bottom, left, right logical pixel bounds).
Each band admits the specified count of full minimum-sized controls. Empty
bands mean that arrangement is not possible; the author must select a smaller
grid, a scrollable layout or a separate screen, never overlap clipped keys.
`WatchSession::boot_banded` installs the responder and delegates other sources.
A change of physical region explicitly refreshes the resource, including when
the viewport dimensions do not change. This is an AsteroidOS reference seam,
not a product-wide or web runtime admission claim.

The calculator uses independent bands for curves and stock five-column
geometry for unobstructed rectangular profiles; the last row has three
buttons. The crown fill is an authored passive solid background and the sign
button has its own safe hit rectangle. A native Qt renderer receives both from
the shared scene, and uses the caption's authored alignment. It does not
calculate calculator coordinates or draw a bitmap. The current passive paint
projection covers opaque solid rectangles only, not arbitrary styling.

The additional native gesture cases opt in to the toolkit's actual
`BorderGestureArea` and explicitly enable the left/rightward and top/downward
directions. They measure the toolkit boundary, pass those reserved strips to
the Rust region, verify no app key intersects them, and use actual Qt pointer
drag events to check both gesture receipts before checking a calculator key.
This is a dedicated hosted Qt reference test of the configured gesture area,
not a claim about system launcher routing or physical hardware. A nominal
`DeviceSpecs.borderGestureWidth` alone does not reserve every edge.

Evidence 009 preserves the first actual ten-shape screenshots, with separate
diagnostic silhouette overlays. Evidence 010 records every one of 110 cases
passing the prior rectangular-inset native comparison. New adaptive captures
must be verified independently; old captures are never used to prove new
layout behavior.
