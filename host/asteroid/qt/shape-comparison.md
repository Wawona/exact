# Watch shape and supported-host comparison

## Native evidence versus geometry fixtures

A square resolution does not identify a circular panel. Physical visibility,
hardware occlusion, system-reserved interaction regions, and safe layout are
separate capabilities. The North Star remains the device-specific acceptance
standard. A masked CPU frame does not prove native AsteroidOS layout, animation,
gesture navigation, accessibility, or performance.

The actual AsteroidOS source is the reference:

- [meta-smartwatch, pinned machine metadata](https://github.com/AsteroidOS/meta-smartwatch/tree/63f080c010180e82546ee2c1c9e88bc1c7953bf4): machine configuration explicitly specifies roundness, flat tire and gesture-width fractions. Smelt/minnow specify 30px flat tires; medaka/koi specify 20px. Lenok explicitly specifies round; the absence of an explicit round field must not be inferred from resolution. Actual panel dimensions still need device evidence.
- [qml-asteroid](https://github.com/AsteroidOS/qml-asteroid): DeviceSpecs reads generated machine configuration (round=false, flat tire=0, border gesture width=.1 defaults). Application's FlatMesh accounts for the flat tire; Dims derives adaptive units; PageHeader and ListItem reserve shape-dependent margins; BorderGestureArea and LayerStack preserve launcher/back gestures. These are real native controls, not a CSS mask.
- [Watchface creation](https://wiki.asteroidos.org/index.php/Creating_a_Watchface) and [community preview source](https://github.com/AsteroidOS/unofficial-watchfaces/tree/9e3098a12e8e1c9d3a75d1d69ecf7bf154b680ca): the preview uses Qt OpacityMask with round/square selection, resolution and ambient modes. Its screenshot mode is transparent-square; this is not an application/device launch. The guide recommends sizing by width on rectangular Beluga.
- [Narwhal](https://wiki.asteroidos.org/index.php/Narwhal) documents an unusual physical central dead spot. The fixture's 18px radius is synthetic, not a measured Narwhal hardware dimension.
- [AsteroidOS emulator](https://wiki.asteroidos.org/index.php/Emulator): QEMU GPU path uses Virgil3D/virtio-vga-gl. The pinned meta-smartwatch emulator configs explicitly default round=false. Native round, flat-tire and odd-screen validation therefore needs calibrated fixtures or real hardware; a square emulator screenshot is insufficient.

Other host conventions must remain platform-specific:

- [Wear OS adaptive design](https://developer.android.com/design/ui/wear/guides/foundations/adaptive-design) and [non-scrolling layouts](https://developer.android.com/design/ui/wear/guides/surfaces/apps/layouts/non-scrolling): use responsive layout, margins and scroll behavior around round screens; actual [Configuration.isScreenRound](https://developer.android.com/reference/android/content/res/Configuration) is a separate runtime property.
- [Android display cutout](https://developer.android.com/develop/ui/views/layout/display-cutout) and [WindowInsets](https://developer.android.com/reference/android/view/WindowInsets): distinguish display geometry, cutout bounding rectangles, safe insets and system gesture reservations. Exact's pinned Android host reads rectangular system bars/cutout/IME insets but has no independently verified watch-specific round renderer. API-dependent shape/rounded corner methods need version gates.
- [Apple watch sizes](https://developer.apple.com/documentation/watchos-apps/supporting-multiple-watch-sizes) and [WatchKit contentSafeAreaInsets](https://developer.apple.com/documentation/watchkit/wkinterfacecontroller/contentsafeareainsets): preserve native safe area and container behavior; no circular inference. Exact's Apple safe area support is not proof of watch-specific rendering. The official [Caltrain watch demo](https://exact.expo.dev/docs/examples/caltrain) is included as an Apple Watch-specific contrast, not an equivalent AsteroidOS UI.

## Reproduce

From the Exact checkout:

```sh
cargo test --locked -p exact-asteroid --lib
EXACT_WATCH_MASK_OUTPUT=/tmp/exact-watch-masks cargo test --locked -p exact-asteroid --lib generate_watch_shape_masks -- --ignored --nocapture
EXACT_WATCH_DEMO_OUTPUT=/tmp/exact-watch-shape cargo test --locked -p exact-linux --lib native_watch_shape_reference_frames -- --ignored --nocapture
```

The third command's actual fixture environment variable is documented in
the test source. The six PGM masks distinguish physical visibility and
app-touch admission. Conservative bands split around hardware occlusion and
reject spans too small for the caller's native control minimum; there is no
universal watch touch target hardcoded here. The ZIP includes original
size-matched CPU frames, masked derivatives, raw masks and manifests. Every
visible pixel is preserved, and only the physically unavailable pixels are
blackened. System-reserved insets stay visible but reject app touches.

The web comparison uses the same pinned Exact3 source and the public
`exact_static_web::build_unmeasured` renderer (not authored HTML).
`web/examples/watch_reference.rs` builds the individual app directories.
The Chromium screenshots are genuine generated DOM at logical 240x240,
plus selected 390x844 touch viewports. This is a supported-host comparator,
not a claim that web or CPU is natively correct for a watch. A static-web
refusal is reported as such, not universal app incompatibility. Initial
routes only; runtime interactions and physical-device appearance are not
proved by these captures. Native QML SDK/image/launch remains blocked.

Actual web result: 95 source directories, 71 genuine static builds, 80
Chromium screenshots, zero page exceptions, 70 size-matched CPU/web pairs.
The first HTTP fixture attempt correctly exposed Web Crypto's secure-context
requirement; the final comparison uses a secure HTTPS interception, no
external requests, no JavaScript modifications. Raw screenshots and per-case
findings are in the supported-web evidence archive. Five contact sheets allow
independent visual comparison without claiming visual parity. Chromium
151.0.7922.34 was the existing official Chrome for Testing headless shell.

```sh
# Requires the Rust wasm32-unknown-unknown target, Python Playwright, and an
# official pinned Chromium headless shell; no remote web server is contacted.
cargo run --locked -p exact-static-web --example watch_reference -- /tmp/exact-web-reference hello apple-gestures
EXACT_CHROMIUM_EXECUTABLE=/path/to/chrome-headless-shell python3 host/asteroid/qt/capture_web_reference.py /tmp/exact-web-reference /tmp/exact-web-captures
```

See `supported-web-matrix.json` for the entire 95-directory list and exact
per-case build findings and screenshot hashes. The other 52 Contract variants
remain tracked in `exact-demo-matrix.json` (147 total); they are not silently
treated as supported web routes.
