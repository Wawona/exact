# Experimental Exact 3 WatchKit product carrier
This is an experimental reusable native presenter, not an independent Wawona app,
routing model, WebView, or SwiftUI UI. It uses the actual Contract plan and compiled
Ibex application code; real WKInterfaceTable, WKInterfaceButton, WKInterfaceSwitch
and system WatchKit text input handle interaction.

## Verified scope
- Wawona shared Contract: 4a1836522894c3a298093e9f272d90530ceccec1.
- Exact upstream base: 545a90a843e24a9936dac07cdd1517d0addc7348.
- Apple Watch SE 3 40 mm, watchOS 27.2 ARM64 simulator; Xcode 27.3.
- Native app compiled, signed, installed, launched. Native AX taps traversed
  Machines, machine detail, Back, menu, Settings, Display, Back, Machines,
  Search, WatchKit Scribble input. HDR native switch 1→0, back/reopen showed 0,
  then restored 1. Seed catalog profiles are the actual app.ts seed, not live
  remote sessions. No private user data.
- Direct binary dependency list has WatchKit/UIKit/CoreText, no SwiftUI.
- Static library and app are debug builds; no size/speed release acceptance.

## Build and manual launch
The regular Exact CLI does not yet admit a watchOS host. This experimental Apple
carrier compiles the genuine portable plan for the Apple/iOS plan target, then
runs it on a watchOS-simulator Rust target. The host platform fact is watchos;
viewport and controls are real WatchKit. No watchOS product release is claimed.
With the pinned Exact and Wawona candidate checked out and the existing Rust
nightly watch target and Xcode SDK installed:

    host/trials/watchos/native/build-product.sh /path/to/exact /path/to/Wawona/apps/wawona-exact3 /path/to/isolated-output
    xcrun simctl install <watch-simulator-udid> /path/to/isolated-output/WawonaWatch.app
    xcrun simctl launch <watch-simulator-udid> dev.exact.wawona.watch.product
    xcrun simctl io <watch-simulator-udid> screenshot /path/to/isolated-output/catalog.png

Native title and toolbar semantics are projected from the existing Scene Chrome,
route and accessibility side tables. The exact session remains authoritative.
Controlled dialogs are not rendered as hidden ordinary rows. A requested modal
is refused until a native WatchKit modal carrier exists. Native compositor
surfaces (Wayland) remain unadmitted on this host.

## Remaining gates
Native production CLI/packaging, durable native storage, complete modal/form
controls, native search text commit and filtering (system input opened but
automation could not type into system Scribble), physical Digital Crown and
accessibility validation, complete adaptive safe geometry across real Apple
Watch models, independent visual grade, release size and performance, and
real Wayland presentation. Current navigation uses an explicit native table
Back action; native WatchKit controller-stack navigation needs qualification.
