# AsteroidOS native host bring-up

This is an incremental Exact 3 host, not an AsteroidOS product release.
The [Wawona North Star](https://github.com/Wawona/Wawona/blob/e4e8580027069e77a4d47c0eaff655d4d320cd15/NORTH_STAR.md)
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
