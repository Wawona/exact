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

## Frozen-pair admission (ran)

Exact framework `a8d484b0` + Wawona `4c0c672e` `apps/wawona-exact3/app.contract`:

| Probe | Result |
|-------|--------|
| `contract build … --target tvos` | `contract-module-target-unsupported` for `local/wawona-present` |
| `contract build … --target ios` | Lower errors: unknown `contourChrome`, invalid `listStyle="adaptive-elliptical"` |
| Scorekeeper `trials/tvos` on tvOS sim | **Launched**; screenshot + focus on `Home +1` |

Logs and shots: `host/trials/tvos/stock/evidence/exact-fixture/`.
Gap table: `docs/carol-003-frozen-pair-gap.md`.

## Shared compiler / scene primitives to reuse (do not duplicate)

| Primitive | Path (Exact pin) | Stock lab reuse |
|-----------|------------------|-----------------|
| Apple session staticlib | `exact-apple-session` | Scorekeeper fixture |
| Scene / Snapshot | generated `Scene.swift`, `apple/scene/SceneReads.swift`, `apple/swift/Snapshot.swift` | Scorekeeper only |
| Focus / remote | UIKit Focus Engine in stock; product path uses host RemoteTVOS when admitted | Stock lab direct |
| UIKit presenter | Apple host build (`host/apple/build.mjs --tvos`) | Product path; stock is isolated xcodegen |

## Overlap stop lines

| Path | Owner | This lane |
|------|-------|-----------|
| `host/trials/watchos/**` | Ben watch | **Do not edit** |
| `apple/src/watch_projection.rs` | Ben | **Do not edit** |
| `android/hybrid/**`, wear docs | Ben / Eifel | **Do not edit** |
| `modules/schema/src/local*` | Schema owners | **Do not edit** |
| Shared `apple/src` Astra iPhone/iPad/macOS | Astra | Stop + report if change needed |
| Wawona tip `Tests/tvos-visionos-wayland/**` | Carol tip #297 | **Preserved; not extended** |

## Evidence status

| Item | Status |
|------|--------|
| tvOS stock Machines / Settings / Search / Selection | Remote XCUI prove + `ax-xcui-*.json` |
| visionOS stock | Source seeded; SurfBoard / launch blocked |
| Exact product Machines/Settings on tvOS | **Admission blocked** (`local/wawona-present`) |
| Exact scorekeeper fixture on tvOS sim | **Relaunched**; framework only |
| Schema admission | Deferred (locked) |
| Independent grade >=90 | Pending Ben |
