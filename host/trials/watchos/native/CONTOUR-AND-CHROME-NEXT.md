# WatchKit stock adaptive list contour

Generic native host checkpoint atop `ec5d3130f4943d53942e52ba319332b317375263`.
Simulator-qualified only; no product Contract, product pin, release or
cross-host acceptance is changed by this checkpoint.

The public WatchKit `WKInterfaceTable.curvesAtTop` and `curvesAtBottom`
properties (watchOS 5.1+) supply stock edge curving. Apple owns actual
paint, row geometry and scrolling; no alternate scale formula, private API,
or SwiftUI layer is introduced. See [Apple's API reference](https://developer.apple.com/documentation/watchkit/wkinterfacetable/curvesatbottom).

Rust admits a common nearest list owner only when all emitted table items
belong to that same mounted list, its applied session/revision/generation
matches the live Scene, and the declaration has exactly one literal
`listStyle="adaptive-elliptical"`. Empty, ordinary, hidden, mixed, ambiguous
and unrelated controls do not enable curving. The C projection ABI passes
the live session alongside the applied snapshot; Swift consumes the owner
and native Reduce Motion setting on render and controller appearance.
No geometry or application state is inferred by the host.

## Actual qualification (2026-12-29)

Xcode 27.3 (27C47), SDK 27.3, Rust nightly 2026-10-23, arm64 WatchSimulator,
deployment 26.0. Same unsigned host, independent fixture plans differing
only in the home list's literal style; physically separate signatures cover
each plan's bundle resources.

* SE 40mm, watchOS 27.2: same stock row Three grows from 98.84 x 27.52pt near
  bottom to 158 x 44pt at center, measured by actual native AX. Visible
  screenshot-fill width changes 196 to 314px. Ordinary control stays
  158 x 44pt at matching scroll offsets.
* Series 46mm, watchOS 26.5: same stock row Four grows from 142.28 x 30.69pt
  to 204 x 44pt. Ordinary stays 204 x 44pt.
* Both sizes: actual twelve-row scroll, last-row native tap and Rust
  selection, transition to ordinary route (curves disabled) and system
  Back (owner and selection restored). Native getters confirm both curve
  flags only for the admitted owner.
* Negative native fixture launches (46mm): outside control, hidden list,
  two lists, nested mixed list, all 4/4 owner absent and flags false.
  Computed listStyle is refused by the compiler.
* Earlier Wawona native regression carrier: 12/12 route states on each
  size; actual 46mm Machines scrolling increased Travel laptop width
  from 194.57 to 204pt. This was an unchanged earlier diagnostic plan,
  not the current production product. Mixed routes remain ordinary.
* Actual 40mm stock Settings Reduce Motion toggle: fresh launch disables
  both curves with the owner still admitted; restoring Off and relaunching
  restores curving. Background return without a new controller appearance
  was stale; live preference-change behavior is **not qualified**.

Top-edge stock behavior may be obscured by native status-bar blur. These
are real geometry samples, not continuous temporal frame/Crown/VoiceOver
measurements. Edge hit geometry shrinks with the row; the native center
44pt target and actual last-row touch were verified.

## Reproduction

Compile `host/trials/watchos/Contour.contract` and
`host/trials/watchos/contour-controls/*.contract` with Exact
`build FILE --target ios -o OUTPUT/app.plan --json` using the existing
watchOS plan-carrier trial convention. Build the generic host with the
existing native build recipe and the simulator-only
`EXACT_WATCH_TEST_RECEIPT` define. Package the compiled plan as
`watch.plan`; use the same unsigned host for ordinary and adaptive
controls; ad-hoc sign each bundle. The native receipt reads back public
table curve flags. Use real simulator gestures and AX, then compare
stable-row measurements against the ordinary control.

The archived external reproducibility scripts are named
`verify-contour-live.py`, `verify-contour-negatives.sh`, and
`measure-contour-pixels.py`; they are test-evidence tools, not runtime or
framework dependencies. Sealed qualification archive SHA256:
`e0f6b0a346957a49211a59dcc5a5e6b3d79018290b4f951fb80991bbd116f7c1`.
Original tested full patch, including external scripts and planning document,
SHA256 `8d5c37d912b7af240fdb99b1d3544d01d7aaa834a9fd019ecd453c293d81ae70`.
Unsigned host SHA256
`24eebf5cfce70cea5f97b46e165e9390d407baba79f25ab243c9f31f025c2388`.

## Remaining gates

Fixed native system toolbar with Liquid Glass is not implemented by this
change; earlier scrollable content chrome is not an accepted substitute.
There are no bottom-search or product changes here. Live Reduce Motion
notification/activation, detached/stale revision injection, actual legacy
runtime, physical Watch, Crown, VoiceOver, long localization, canonical
watchOS packaging, real Wayland and App Store release remain unqualified.
