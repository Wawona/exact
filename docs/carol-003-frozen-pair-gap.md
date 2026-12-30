# CAROL-003 frozen pair: stock vs Exact capability gap

Evidence from Exact #11 stock labs and a fresh frozen-pair admission on Exact
`a8d484b0`. No schema edits. No `Target::Tvos` weaken. Tip Wayland receipts
stay on Wawona #297.

## Frozen pair

| Piece | Ref |
|-------|-----|
| Wawona product | `4c0c672e8a97a38c6e808922c1898a8725791df4` |
| Contract path | `apps/wawona-exact3/app.contract` (git blob `c8e23f59…`, bytes match `/tmp/carol-frozen-pair`) |
| Exact framework pin | `a8d484b01665148f5dc82fb3311e2a0a872b0b56` |
| Stock lab branch | `cursor/tvos-visionos-stock-lab-0b49` (Exact #11) |
| Tip (historical) | Wawona `carol/tvos-visionos-wayland` @ `6ba7eca6…` |

## What ran

1. **Stock tvOS UIKit lab** rebuilt. `./host/trials/tvos/stock/scripts/prove.sh`
   drove the real remote through XCUITest: Machines focus and Down, Select to
   detail, Back, Settings tab, toggle, relaunch persistence, Search tab, linear
   keyboard filter `lab`, Select, Menu back. Independent AX dumps are
   `ax-xcui-*.json` extracted from the XCUI test log (`source: xcui-independent`).
   In-process `ax-focus-*.json` files are supplemental only.
2. **Product Contract admission** (frozen pair, Exact pin worktree
   `/tmp/exact-a8d484b0`), re-run after the stock recapture:
   - `--target tvos`: **blocked** at local-module admission
     (`contract-module-target-unsupported` for `local/wawona-present`; needs
     `modules/wawona-present/tvos/`). Log:
     `evidence/exact-fixture/product-tvos-admission.txt`.
   - `--target ios` (same Contract, compiler surface only): **blocked** before a
     shippable plan by authoring errors on the frozen Contract
     (`contourChrome`, `listStyle="adaptive-elliptical"`). Log:
     `evidence/exact-fixture/product-ios-admission.txt`.
3. **Compiler-lowered framework fixture** (product path closed): Exact scorekeeper
   at `trials/tvos/app.contract` on pin `a8d484b0`, linked for
   `aarch64-apple-tvos-sim`, relaunched as `org.exact.trial.score`. Screenshot:
   `evidence/exact-fixture/exact-scorekeeper-tvos.png` (Home/Away 0, focused
   `Home +1`). Framework only. No Wawona product credit.

visionOS stock: source seeds the same four machines. Launch still blocked
(`simctl launch` hang / SurfBoard). Screenshot stays black:
`host/trials/visionos/stock/evidence/visionos-stock-blocked.png`.

## Canonical Machines seed

Stock matches frozen product profiles (`4c0c672e` `profiles.rs`):

1. Apple Container · `Apple Container · bridge` · Container · tag lab · session Idle · pinned
2. Desktop Linux · `pairing helper · bridge` · Helper · tag desktop · session Connected
3. Travel laptop · `wawona-bridge · socket` · Bridge · tag travel · session Idle
4. Lab box · `ssh · bridge advanced` · SSH · tag lab · session Offline

## Measured stock geometry and contrast (logical 1920×1080)

| Surface | Focus | Frame | Contrast note |
|---------|-------|-------|---------------|
| Machines first row | `machine.apple-container` | 1440×101 at x240 y273 | Focused subtitle ~11.7:1. Unfocused subtitle ~8.9:1 |
| Settings first row | `settings.cursor` | 1440×105 at x240 y338 | Title and On/Off readable. First row still lower than Machines |
| Search results | Keyboard while typing | hits 1440×92 at x240 y390 | Unfocused titles white, ~21:1 on black |
| Search placeholder | overlay `Machines` | field AX `search.field` / `Search machines` | Overlay readable. System dictate hint stays gray 76 (~2.45:1) |
| Search after Menu | `search.hit.lab-box` | focus plate, black title | Filter left only Lab box |

## Stock vs Exact capability gap

| Capability | Stock UIKit lab (tvOS) | Exact product (frozen pair) | Exact scorekeeper fixture |
|------------|------------------------|-----------------------------|---------------------------|
| Machines list (4 rows) | Proven + XCUI frames, pin/tag/session | Contract + Rust seed; **not admitted on tvOS** | N/A (score UI only) |
| Focus / remote | Real XCUIRemote path; focusedId + frames | Needs admitted Swift host and tvOS provider | Native buttons; Home +1 focused |
| Search | `UISearchContainerViewController` plus sibling results (tvOS fades a real results controller) | Contract search | Not in fixture |
| Settings grouped | Focusable On/Off, persist across relaunch | Contract Settings sections | Not in fixture |
| Selection detail | Push detail, Back, Menu | Route push in product Contract | Button press path only |
| Dynamic Type / contrast | Preferred fonts; focus invert; search titles forced white | Painter/scene + host chrome | System fonts on buttons |
| Local modules / present | N/A (lab) | **tvOS refuses** `local/wawona-present` | No local packages |
| Authoring / lower | N/A | Frozen Contract fails lower on `contourChrome` / `adaptive-elliptical` even on iOS | Score Contract lowers clean |
| visionOS window / gaze | Source seeded; **launch blocked** | No `Target::Visionos` yet | N/A |

## Exact gap (honest)

Product Exact chrome cannot be compared pixel-for-pixel on tvOS until:

1. A real tvOS `wawona-present` provider, host registry, packager, and link exist.
   A schema/`Target::Tvos` split alone does not qualify the product.
2. Frozen Contract authoring lowers without `contourChrome` /
   `adaptive-elliptical`, or those names land as real vocab on the Exact pin.

Until then the only live Exact surface on this Mac is the **framework-only
scorekeeper**: session, scene, and UIKit focus work. It does **not** exercise
Machines, Settings, Search, or Wawona present.

Stock lab is the grading oracle for TV density, focus geometry, and the
canonical four Machines. Independent Ben grade is still required.

## What was not done (by design)

- No edit to `modules/schema/src/local*`
- No new tip / Wayland / Nix jobs (pre-steer Nix already exited)
- No merge, no new PRs (Exact #11 + Wawona #297 reused)
- No claim of a passing grade
