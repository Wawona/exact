# Experimental Exact 3 WatchKit product carrier
This is an experimental reusable native presenter, not an independent Wawona app,
routing model, WebView, or SwiftUI UI. The Rust applied Exact scene owns row
admission, native chrome, live targets, values, grouping and selected state.
WatchKit binds that bounded Rust projection; it does not read product routes,
test IDs, or catalog data independently. It uses the actual Contract plan and compiled
Ibex application code; real WKInterfaceTable, WKInterfaceButton, WKInterfaceSwitch
and system WatchKit text input handle interaction.

## Verified scope
- Wawona shared Contract: 4c0c672e8a97a38c6e808922c1898a8725791df4.
- Exact upstream base: 545a90a843e24a9936dac07cdd1517d0addc7348.
- Apple Watch SE 3 40 mm/watchOS 27.2 and Series 11 46 mm/watchOS 26.5 ARM64 simulators; Xcode 27.3.
- Native app compiled, signed, installed, launched. Native AX taps traversed
  Machines, machine detail, Back, menu, Settings, Display, Back, Machines,
  Search, WatchKit Scribble input. HDR native switch 1→0, back/reopen showed 0,
  then restored 1 in the earlier product carrier. The current native navigation
  regression passes ten real states: Machines → first detail → system Back →
  second detail → system Back → Options → Settings → Display → system Back →
  system Back. Read-only actual shared seed catalog; no remote session or personal data.
- Plan-only causal test: the original capability plan produces the body Back
  row; the shared id="back" plan-only correction produces the system
  BackButton. The compiled unsigned Mach-O SHA256 is identical
  `4922315ac6e27f4e9a84f5e8375a43d507bc179bf167b2de304ba7a26b98ce5d`
  and app.ibc is unchanged. Both bundles were signed and installed separately.
- Rust actual shared contract semantic matrix: four tests pass, including
  typed Chrome.back equality for watchos, wearos, asteroidos and compact Web,
  capability revocation and nonwatch behavior. Synthetic readiness tests do
  not imply real native presenter support.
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

Native title and toolbar semantics are projected in Rust from the existing
Scene Chrome, route and accessibility side tables. The exact session remains
authoritative. Stock `WKInterfaceController` push/pop presents the native
system Back button only for a live typed Chrome.back action. The native
controller stack retains only view identities; popping dispatches the
authoritative live Exact target, then projects the resulting scene. Back is
not identified by a string or icon. A same-node Chrome.back/ChromeItem is
deduplicated; duplicate projected identities refuse the turn. The body Back
row remains a fallback if no native stack exists (e.g. an initial deep link).
Controlled dialogs are not rendered as hidden ordinary rows. A requested modal
is refused until a native WatchKit modal carrier exists. Native compositor
surfaces (Wayland) remain unadmitted on this host.

## Remaining gates
Native production CLI/packaging, durable native storage, complete modal/form
controls, native search text commit and filtering (system input opened but
automation could not type into system Scribble), physical Digital Crown and
accessibility validation, complete adaptive safe geometry across real Apple
Watch models, independent visual grade, release size and performance, and
real Wayland presentation. The public WatchKit controller API owns its title/clock and Back;
no arbitrary custom system-toolbar item API exists in the documented native
interface. The native carrier projects an admitted leading/trailing symbolic
Scene ChromeItem pair into a dedicated controller-owned WKInterfaceGroup
*before* the table, not into a table row. A semantic role="toolbar" travels
with its actual Scene header owner. The narrow WatchKit reader admits that
candidate role only on builds with this presenter; the applied scene refuses
any visible toolbar lacking that native owner and bounded controls. UIKit's
role catalogue is unchanged. This content toolbar scrolls with WatchKit's
controller; do not claim a fixed system toolbar. Unsupported combinations
remain unqualified. The stock table provides
native scrolling and OS edge behavior, but WatchKit offers scroll-top/bottom
notifications, not continuous row offsets; continuous contour morph cannot
be claimed from this implementation. Do not intercept Crown focus or use
private APIs to mimic it. Additional watch sizes, older runtime captures, physical Crown,
swipe-back, interruption/recovery, form and durable state gates remain open.
Rust now receives the real WatchKit content width and reported native
margins and font sizes. It uses the same native CoreText measurement callback
as the Exact session to produce row dimensions. Native action targets are
at least 44pt (Apple HIG recommended). A 2pt minimum logical edge inset
matches measured stock Settings rows on the two simulator sizes when
reported native margins are zero. Machines and Settings share the exact same
width policy. Rust resolves colors from the canonical Exact schema role
table, ButtonFace prominence, and explicit Scene Paint/ColourRoles. Swift
binds the projected sizes, role colors and live targets to WatchKit controls.
Grouped icon buttons use a native WKInterfaceImage foreground inside the
documented grouped WKInterfaceButton, not a custom bitmap background.
Add and Save prominence are actual authored scene roles, not matched by name.
The current final simulator proof: 40mm safe width 158pt, native action font
15pt/caption 13pt; 46mm safe width 204pt, native action font 17pt/caption
14pt. Actual Add disabled grey and prefilled Edit enabled blue Save each
span the same full safe width and both cancel without saving. The real HDR
switch was toggled off, returned to Settings, reopened and remained off,
then restored on in the isolated test session. Native system Back passed
repeatedly; simulated left-edge swipe did not pop and remains unqualified.
The 46mm system keyboard was genuinely displayed, but AX did not expose its
keys and hardware key injection did not commit text. Full input/edit
persistence remains unqualified. Debug projection/diagnostic receipt logging
is compiled only when explicitly
enabled with EXACT_WATCH_TEST_RECEIPT on a simulator. Do not enable it for
private catalog data. Use the dedicated disposable simulator product and seed
catalog for evidence. The native controller transition watchdog refuses a
stalled projection rather than waiting forever; an exact native Back target
is dispatched only once after actual controller appearance.

Official API references:
- https://developer.apple.com/documentation/watchkit/navigating-between-scenes
- https://developer.apple.com/documentation/watchkit/wkinterfacecontroller
- https://developer.apple.com/documentation/watchos-apps/supporting-multiple-watch-sizes
- https://developer.apple.com/documentation/watchkit/wkinterfacebutton
- https://developer.apple.com/design/human-interface-guidelines/accessibility

## Independent toolbar regression
`host/trials/watchos/Toolbar.contract` is a minimal, non-product Contract
containing an explicit toolbar group, native list, counter and navigation.
Compile it for the same Apple plan target, package that plan into the native
WatchKit test carrier (no app-specific Swift), and launch a dedicated test
simulator. With `EXACT_WATCH_TEST_RECEIPT=1`, run
`host/trials/watchos/native/verify-toolbar-fixture.py --simulator-id ... --bundle-id ... --out ...`.
The test verifies native toolbar targets are unique, disjoint from body rows,
actual state updates, native Back, and withdrawal of controls on the next
route. A genuine unsupported semantic toolbar without a corresponding
native Chrome owner must fail closed instead of painting as a body row.
The scene admission test separately verifies UIKit still refuses toolbar
and WatchKit does not inherit unsupported Feed or Canvas roles/kinds.
An authored Back inside a native-covered direct header is not a ChromeItem:
the Scene's typed Chrome.back owns it. Shared target admission crosses only
that unique closest route's actual header cover; disabled, stale/ahead,
foreign/duplicate ownership, authored inert, pointer-none, other cover and
modal negatives remain refused. This is not a guessed route pop. WatchKit's
system Back dispatches the exact authoritative live authored action once
after the native parent reappears.
