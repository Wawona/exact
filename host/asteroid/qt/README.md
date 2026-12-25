# AsteroidOS native host bring-up

This is an incremental Exact 3 host, not an AsteroidOS product release.
The [Wawona North Star](https://github.com/Wawona/Wawona/blob/ben/north-star/NORTH_STAR.md)
requires native appearance and device-level evidence. The older Exact 2
`platforms/matrix` checkpoint
[`ca79a375`](https://github.com/Wawona/exact/tree/ca79a375356318afcd7a8e3ceeb7db81085aa9e0)
provided headless CPU smoke tests and historical cross compilation, not native
QML or a device launch. Do not reuse its obsolete Nix SDK scripts.
Wawona's current `xtask` calls a removed `scripts/build-asteroid.mjs`
entry point; a new Exact 3 product integration must replace it separately.

## Framework boundaries

- Contract defines the application structure, state, routes and actions.
  Rust Exact executes the plan; `Host::boot_measured_on_platform` accepts
  native typography measurements and sets `page.platform = "asteroidos"`
  before opening the first route. It does not use Linux as the platform identity.
- `WatchViewport` explicitly models round, flat-tire, square, rectangular
  and rounded-rectangle screens. `safe_span` computes conservative safe
  control bounds; `contains` tests panel coordinates. Use actual device
  dimensions and DeviceSpecs; no assumption that a square resolution is round.
  The new `WatchSession` filters new touches in the headless transport and
  forwards movement, release and cancellation. Native QML input projection
  and clipping still need wiring.
- `ExactActionRow.qml` maps navigation to native ListItem, `ExactCommandRow.qml`
  maps commands to LabeledActionButton with right-hand glyph, and
  `ExactSwitchRow.qml` maps boolean preferences to LabeledSwitch with the
  Rust plan as authoritative state. They emit node identity/generation and
  accessibility actions (including toggle intent). The native bridge must
  validate identifiers and stale generations before dispatch. No duplicate
  application state or navigation. They are not yet built on a native image.
- `lab/` is only a native reference fixture with a real Qt Quick window and
  official qml-asteroid controls. It deliberately contains no Wawona machine
  data, remote compositor, or simulated product controls. It emits only fixture
  events. It is NOT the Exact scene projection or evidence of product support.

## Reproducible SDK gate (no Nix)

Upstream sources:

- [AsteroidOS source build](https://github.com/AsteroidOS/asteroid/tree/63c74974af00cbcab670340afd37a614c2600c9e)
- [Installing the SDK](https://wiki.asteroidos.org/index.php/Installing_the_SDK)
- [Building the SDK](https://wiki.asteroidos.org/index.php/Building_the_SDK)
- [Graphic stack](https://wiki.asteroidos.org/index.php/Graphic_Stack)
- [Licenses](https://wiki.asteroidos.org/index.php/Licenses)

The official OpenEmbedded recipe
[`meta-asteroid@dfa7d858`](https://github.com/AsteroidOS/meta-asteroid/blob/dfa7d8588297c941f32fc532bc93c4b63a53f29b/recipes-asteroid/qml-asteroid/qml-asteroid_git.bb)
pins qml-asteroid to `63bf89d77c8ab05a5296a32885f520256df65614`
(package version `2.0+67+git`); that source declares project version 2.1.0
with Qt 6.10 and CMake 3.27 minimum. Obtain the SDK matching the actual
AsteroidOS image and machine: qemux86 for the emulator versus the watch's
supported ARM architecture. Pin the exact installer digest and image,
not a floating nightly or host distro Qt package. The official wiki
documents [ARM SDK installer](https://release.asteroidos.org/nightlies/sdk/oecore-meta-toolchain-qt6-x86_64-armv7vehf-neon-sturgeon-toolchain-nodistro.0.sh)
and [qemux86 SDK installer](https://release.asteroidos.org/nightlies/sdk/oecore-meta-toolchain-qt6-x86_64-core2-32-qemux86-toolchain-nodistro.0.sh).
Checked 2026-12-25 UTC: ARM HEAD HTTP 200, 1,901,287,456 bytes,
Last-Modified 2026-10-30, ETag `6ae41983-71535820`. A 45-second download
received 717,078,198 bytes and stopped with curl exit 28; the partial download
was removed. A second attempt with a 180-second overall budget failed
at connection setup after 10.005 seconds (curl exit 28, zero bytes). All
three companion probes (`.sha256`, `.sha256sum`, `.manifest`) returned HTTP
404. No full checksum can be asserted. The documented qemux86 URL
returned HTTP 404. Only 12 GB remained on the 20 GB workspace; no multi-hour
Yocto source build was attempted.

```sh
# In the Exact checkout; host must have a trusted official SDK installer.
# RECORD the real image/SDK source URI and digest in the evidence manifest.
bash host/asteroid/qt/build-sdk.sh /absolute/pinned-installer.sh \
  <actual-sha256> /absolute/fresh-sdk /absolute/fresh-build
# On a matching AsteroidOS image (launch as the normal user, not root):
./exact-asteroid-native-lab
# Native frame capture, exits nonzero if no real frame or image save fails:
./exact-asteroid-native-lab --capture native-lab.png
```

This script installs into an explicit fresh user-owned directory and refuses
a hash mismatch. It requires the SDK's own target sysroot and CMake toolchain.
It prints target architecture and ELF file information. This is an SDK build
gate, not a verified cross-build: no complete compatible SDK installer was available
on this host. The installed Debian Qt libraries are 6.8.2, below the upstream 6.10 minimum.
Native configure was attempted and stopped at
`cmake: command not found` (127); the proper Qt6 development tools, QML
modules, emulator and physical watch are also not provisioned. No screenshot,
first-pixel timing, device UI grade or Wawona support claim.

For a desktop reference of the real toolkit, upstream
[qml-asteroid](https://github.com/AsteroidOS/qml-asteroid/tree/63bf89d77c8ab05a5296a32885f520256df65614)
supports a non-watch build with
`-DWITH_ASTEROIDAPP=OFF -DWITH_CMAKE_MODULES=OFF`. A desktop capture proves
only native toolkit reference drawing, not watch hardware, launcher or app
lifecycle. Do not globally install or modify system device metadata to run it.

## Next acceptance gates (all open)

1. Install verified SDK and image; boot matching QEMU with the native
   Wayland launcher and supported GPU or explicitly identify software fallback.
   Run native oracle samples and reference fixture on each real shape.
2. Build a Qt native adapter for the Rust Exact snapshot/control projection,
   consuming shared node/route semantics (native ListItem, PageHeader,
   LayerStack, labels, toggles, text input, scrolling) with actual events,
   lifetime and generation guards. Do not embed a webview or paint phone UI
   into a generic QML texture. Only compositor client surfaces may be painted.
3. Launch one Contract fixture, then Wawona Machines/Settings from the
   existing product Contract. Verify route changes, invalidation, back
   gestures, focus, scrolling, touch bounds, screen-off/resume and power use.
   Rotary, speaker, Wi-Fi, vibration, GPU and keyboards are capability gates;
   do not infer them from a watch label. Respect native launcher and avoid root.
4. Wawona Rust compositor and bridge stay in the product repo, with remote
   session negotiation and actual Wayland client surface proof; original
   toolkit ports (e.g. GTK) are tested separately when supported. Native
   application UI is qml-asteroid, not GTK desktop chrome. Protocol support
   requires registry/runtime proof by device, not a compile or UI screenshot.
5. Independently compare matched stock screenshots with native QML reference,
   verify interaction on round, flat-tire and rectangular devices and record
   source/image/SDK SHAs, dimensions, scale, input capabilities, elapsed time,
   commands/status, memory/frame pacing and actual screenshots. No self-grade.

The host Qt grammar check used an isolated, pinned wheel installation:
`python3 -m pip install --target <private-dir> PySide6-Essentials==6.10.0 shiboken6==6.10.0`.
Its real `PySide6/qmlformat` 6.10.0 accepted all four adapter and lab QML
files. This is syntax validation only. Real `qmllint` cannot import
`org.asteroid.controls` on this computer because the native C++ toolkit
module is not installed; these wheels do not provide the complete Qt C++
SDK. Do not substitute fake component definitions to make the lint pass.

The actual Rust gates passed with rustc 1.101.0 (isolated stable toolchain;
the repository's 1.100.1 pinned compiler was not installed): Exact watch
crate 5 tests, shared Linux host 19 tests including the compiled Contract
first-frame platform identity regression. See [verification record](evidence-001.json).
These are separate from native Qt SDK/device acceptance. The native action
row is unbuilt and ungraded.

See [official source inventory](source-audit.md) and [community reference audit](community-audit.md)
for official/demo/third-party native UX, exact source pins, actual inspected
upstream reference screenshots and concrete control mappings.


## Shared control projection checkpoint

The opt-in `native-actions` feature in the shared Linux session transport
provides a sparse, toolkit-independent `NativeActionModel` read from Exact's
actual scene. It classifies Navigation, Command, Toggle and explicitly
Unsupported controls; no parallel product state. A native event carries
the session/generation/revision token as a string (never a JavaScript
u64 number), and the node ID and generation. The session rejects stale,
pending, hidden, disabled, mismatched or unavailable targets; toggle intent
uses the shared engine form-control transition and native back uses the
existing shared route handler. Exact's existing presentation acknowledgement
must correspond to the genuinely displayed native frame before dispatch.
The current reference tests acknowledge actual CPU frames. Native QML
renderer acknowledgement and complete tree/layout projection remain open.

## Full Exact demo matrix (new North Star gate)

All 40 pinned app roots and all 147 Contract files beneath `apps/` are
inventoried and exercised by the separate `native_watch_demo_catalog`
harness, including the nested app fixtures, terminal entrypoints, test
sources and auxiliary modules. This intentionally records when a generic
compile isn't appropriate for a specialized or imported source, rather
than silently dropping it from the catalog.

- 117 generic Contract compile passes, four terminal-specific compile passes.
- 26 generic compile refusals; seven actual CPU boot failures.
- 87 actual 240×240 CPU reference frames, of which three are uniform.
  The remaining 23 successfully compiled auxiliary/specialized sources and
  four terminal-specific sources were not launched as watch apps.
- **No native QML visual or interaction case passed.** Every row is
  explicitly blocked/unverified. The CPU references exhibit missing native
  controls and severe small-screen layout issues; many are web/demo
  fixtures, not finished watch applications. This is useful gap evidence,
  not a visual grade.

[Complete per-source matrix](exact-demo-matrix.json) |
[All 87 real CPU frames and manifest (ZIP)](cpu-reference-captures.zip) |
[Representative CPU reference overview](cpu-reference-overview.jpg) |
[Checkpoint evidence](evidence-002.json)

Reproduce with the repository's Rust toolchain once installed:
```sh
cargo test --locked -p exact-linux --lib --features native-actions
cargo test --locked -p exact-asteroid --lib
EXACT_WATCH_DEMO_OUTPUT=/absolute/fresh-output cargo test --locked -p exact-linux   --lib --features native-actions native_watch_demo_catalog -- --ignored --nocapture
```

Desktop SDK continuation: CMake 3.31.6, Ninja 1.11.1.4 and KDE ECM 6.10.0
were installed in isolated cloud directories; ECM built/installed from the
exact source pinned in evidence-002. The official Qt 6.10.0 Linux desktop
metadata and four published archive SHA-256 companion files were retrieved.
The standard aqtinstall 3.3.0 operation failed before download because its
multiprocessing manager requires an AF_UNIX socket denied by this cloud
environment. Ordinary direct archive transfers from download.qt.io then
timed out at connection setup with zero archive bytes; no complete Qt C++
SDK installed. Reattempt the verified archive URLs with ordinary download
tools in a suitable environment, compare published hashes, then build the
unchanged upstream qml-asteroid desktop target with CMake/ECM
(WITH_ASTEROIDAPP=OFF, WITH_CMAKE_MODULES=OFF). Native icon/theme resources
and actual display remain separate verified requirements. Do not permit a
generic theme, neutral renderer, or CPU reference capture to close the
native demo matrix gate.

## Shape and supported-host reference checkpoint

See [shape comparison](shape-comparison.md) for stock AsteroidOS, Android/Wear
OS, and Apple watch geometry; independent physical visibility and touch-safe
masks; 12 actual CPU frames and 18 derived masked captures; and 70 matched CPU
versus actual web DOM cases. The 10 watch-region tests plus one explicit mask
fixture passed. Native AsteroidOS screenshot and interactive device gates
remain open. See `evidence-003.json` and its individual manifests.


## Shared safe-area reflow checkpoint

`Host::boot_on_platform_safe` and `Host::resize_with_safe_area` opt into the
existing atomic CoreEngine ViewportSample safe-area seam, with actual
measurements before the initial route opens. Other hosts continue using the
existing rectangular entry point. `WatchRegion::rectangular_content_insets`
computes conservative safe content bounds from measured silhouette, reserved
insets and hardware obstructions. It is not an optimal adaptive watch layout;
native containers may eventually use the more precise per-band spans.

`WatchSession::boot_safe` and `resize_safe` use that measurement. The
explicit `frame_safe` gate checks painted visible hit targets against the
native region and refuses unsafe ones. It is not proof that passive labels,
icons, animations or presentation are correct. An unsafe adapted resize
reports refusal; it is not a transactional rollback of the whole app.
Existing rectangular demos continue to be recorded as reference-only.
The differentiating test uses a real Contract which consumes standard
`env(safe-area-inset-*)` values and receives an actual touch action. State
retains Connected during round, flat-tire, central-hole and square reflows.
A separate unadapted full-width round control is refused.

```sh
cargo test --locked -p exact-asteroid --lib
EXACT_WATCH_SAFE_OUTPUT=/tmp/exact-watch-safe cargo test --locked -p exact-asteroid --lib capture_safe_contract_reflow -- --ignored --nocapture
cargo test --locked -p exact-linux --lib --features native-actions
```

See `evidence-004.json`, `watch-safe-layout-comparison.jpg`, and the raw
`watch-safe-layout-captures.zip`. Four genuine CPU renders and four synthetic
physical-mask derivatives; no AsteroidOS native screenshots or support claim.
