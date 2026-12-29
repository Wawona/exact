# Native AsteroidOS app reference pairs

The [North Star](https://github.com/Wawona/Wawona/blob/ben/north-star/NORTH_STAR.md)
requires actual stock platform conventions, native controls, workflows and
proof. For each audited QML application we track its upstream **unaltered**
native reference and an independently authored Exact 3 Contract behavioral
pair. We do not copy upstream GPL implementation, layouts line for line,
assets, themes, trademarks, or screenshot material. Original references
remain in upstream repositories at immutable SHA. The matrix covers the
complete earlier pinned inventory and explicitly distinguishes games,
watchfaces, shell, keyboard, build layers, control and sensor tests from apps.
A newly discovered package must be added; no blanket coverage claim.

Each pair is a bounded initial case rather than a completed application clone.
Use standard Contract routes, labels, toggles and actions; native QML
projection should bind to the actual shared plan, not duplicate the app
state in QML. All source/data in these initial cases is intentionally
fictional and deterministic. Actual hardware service capability must be
verified separately. Current QML native action mapping: stock ListItem,
LabeledActionButton and LabeledSwitch from the real qml-asteroid toolkit.
Labels/layout/navigation/scroll projection and actual Qt presenter lifecycle
remain gates. A CPU frame is not proof of a native reference or QML backend.

Native acceptance per pair: build the pinned original reference independently;
run both at the same display geometry, theme and state on the compatible
SDK/image; capture round/square/flat-tire screenshots and raw input/scripted
event logs; compare actual stock control geometry, state changes, gesture back,
scroll endpoint, focus/accessibility, suspended/resume and tested limits. Each
pair must have its own documented actual device limitations and outcome.

## Reproduce the original and the shared-engine pair independently

The eleven original packages were independently re-cloned at their exact
matrix SHA; their actual CMake and desktop Exec entries were inspected.
All use AsteroidApp6; most also require ECM; Settings also requires Qt6 DBus/Network and
Mce, Alarm Clock requires Mapplauncherd_qt6, Weatherfetch uses Qt6 Core/Qml/Network and PkgConfig. Weatherfetch launches via its actual desktop Exec: invoker --single-instance --type=asteroid-qt6 /usr/bin/asteroid-weatherfetch. Source acquisition is not
a native build pass.

```sh
# In an official SDK shell, matching the emulator/watch image.
bash host/asteroid/qt/pairs/build-original.sh settings /tmp/reference-settings /path/to/sdk/toolchain.cmake
# Deploy only staged app artifacts to a disposable matching test image,
# through the normal AsteroidOS packaging flow. Launch stock:
asteroid-settings
# Repeat each case name in build-original.sh. Capture actual launcher/device
# screenshots via the device test harness, not a fake desktop re-render.

# Independently verify the original clean-room Exact contracts and actions:
cargo test --locked -p exact-asteroid --lib reference_pairs_compile_reflow_and_accept_native_semantic_actions
EXACT_ASTEROID_PAIRS_OUTPUT=/tmp/exact-pairs cargo test --locked -p exact-asteroid --lib capture_pairs -- --ignored --nocapture
```

The original source-built native app is not yet admitted by this environment.
The shared native list projection is an ordered text/action subset of the
actual scene and rejects unsupported image/canvas/editor/surface items. Its
presentation handshake requires matching scene identity and blocks stale
input until acknowledged. The new QML list adapter consumes native stock
Label/ListItem/LabeledActionButton/LabeledSwitch components. Connecting
that adapter to a compiled SDK-linked native runner (with real frameSwapped
acknowledgement, native geometry and app navigation lifecycle) is an open
gate. No command here falsely claims a working Exact/QML executable.


## Checkpoint 005 results

11 bounded independent Contract cases, 33 shape/case combinations, 66 actual
CPU reference frames, 16 watch tests, 22 Linux regression tests and one
explicit CPU capture fixture pass. Timer/stopwatch also run against a lent
monotonic clock: one real countdown/elapsed tick and timer disarm on pause
are tested; native notifications, haptics and physical timing remain open.
Native-list actions use the typed shared model and a synthetic test
presentation acknowledgement. The Rust host rejects stale input until
acknowledgement; this is not a real QML frame swap. The official
PySide6-Essentials 6.10.0 wheel's qmlformat accepted ExactReferenceList.qml
(grammar only). It lacks the target SDK/development headers and installed
qml-asteroid plugins. Native toolkit imports, build, launch, input, visual
parity and real native geometry are unverified.

See `evidence-005.json`, `cpu-pairs-round.jpg`, both shape matrix contact
sheets and `cpu-pairs-captures.zip`. No upstream screenshot is represented
as an Exact screenshot. The remaining 16 required distinct pairs are planned.


## Checkpoint 006 native desktop runtime

The [native desktop gate](native/README.md) is now real: official Qt 6.10
SDK and pinned upstream qml-asteroid compiled and installed, original Hello
and actual Rust-driven native QML same-size Label frames are byte-identical,
and stock action/switch pointer events produce updated native frames.
See the [evidence](native/evidence/evidence-006.json). Software FlatMesh
and switch glyphs remain missing, original Calculator grid is demonstrated
but Exact native grid projection is not implemented. This is meaningful
desktop-native proof, not ARM/watch or full original app visual parity.
