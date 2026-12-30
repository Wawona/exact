# CAROL-003: tvOS / visionOS Exact host admission map

Immutable Exact pin for this lane:
`feat/exact3-wawona-platforms-hermes` @ `26bc873f4128e42d4b4ea964e809fdea25fac940`

North Star pin (Wawona): `55c7a92025b26a741cfb41588fba9160cc2819c8` (`platforms.json`, `NORTH_STAR.md`).

## What this lane does

1. Stock-native UIKit labs under `host/trials/tvos/stock` and `host/trials/visionos/stock`.
2. Preserve existing Contract scorekeeper trial at `trials/tvos/` (unchanged).
3. Map Exact host admission for unsupported targets **without** editing
   `modules/schema/src/local*` or bypassing `Target::Tvos` provider refusal.

## Schema (locked; report only)

`modules/schema/src/local.rs` provider pick (astra/apple-004 lineage, same pattern on this pin):

```rust
Target::Windows | Target::Tvos => false,
```

`Target` on this pin includes `Tvos` and `is_apple` already covers it.
No `Target::Visionos` in the enum yet.

**Do not land** the split (`Windows => false`, `Tvos => .swift`) until schema owners
greenlight. Tip Wayland present and stock labs do not need local-module admission.
Exact Contract chrome on tvOS/visionOS will.

## Shared compiler / scene primitives to reuse (do not duplicate)

| Primitive | Path (Exact pin) | Stock lab reuse |
|-----------|------------------|-----------------|
| Apple session staticlib | `exact-apple-session` | Existing `trials/tvos` scorekeeper |
| Scene / Snapshot | generated `Scene.swift`, `apple/swift/Snapshot.swift` | Scorekeeper only |
| Focus / remote | `host/apple/.../IOS/RemoteTVOS.swift` | Product Exact path; stock lab uses UIKit Focus Engine directly |
| UIKit presenter | Apple host build (`host/apple/build.mjs --tvos`) | Product path; stock lab is isolated xcodegen |

Stock labs intentionally call **public UIKit** only so density / focus / gaze
can be graded against Apple HIG without a second renderer.

## Overlap stop lines

| Path | Owner | This lane |
|------|-------|-----------|
| `host/trials/watchos/**` | Ben watch | **Do not edit** |
| `apple/src/watch_projection.rs` | Ben | **Do not edit** |
| `android/hybrid/**`, wear docs | Ben / Eifel | **Do not edit** |
| `modules/schema/src/local*` | Schema owners | **Do not edit** |
| Shared `apple/src` Astra iPhone/iPad/macOS | Astra | Stop + report if change needed |
| `apps/wawona-exact3/app.contract` watch-row | Ben | **Not present** on this Exact pin |
| Wawona tip `Tests/tvos-visionos-wayland/**` | Carol tip #297 | **Preserved; not extended** |

## Product Contract candidate

Comment named `apps/wawona-exact3/app.contract`. On pin
`26bc873f4128e42d4b4ea964e809fdea25fac940` that path is **absent**.
Legacy M1 chrome lives on Exact PR #1 `platforms/matrix` as `apps/wawona`
(not the Exact 3.x merge base). Product Exact Machines/Settings compare is
**blocked** until the immutable Exact 3 Contract app path exists on the
merge-train base Ben sequences.

## Evidence status

| Item | Status |
|------|--------|
| tvOS stock lab sources | This branch (`host/trials/tvos/stock`) |
| visionOS stock lab sources | This branch (`host/trials/visionos/stock`) |
| tvOS stock screenshot | `host/trials/tvos/stock/evidence/tvos-stock-machines.png` |
| visionOS stock | **Build OK**; launch SurfBoard-blocked (`visionos-stock-blocked.png`) |
| Exact product Machines/Settings compare | Blocked (no `apps/wawona-exact3` on pin) |
| Schema admission | Deferred (locked) |
| Independent grade >=90 | Pending Ben / reviewer (not self-accepted) |
