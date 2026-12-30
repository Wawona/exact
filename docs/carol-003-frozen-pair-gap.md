# CAROL-003 frozen pair: stock vs Exact capability gap

Evidence from Exact #11 stock labs + read-only frozen-pair admission on Exact
`a8d484b0`. No schema edits. No `Target::Tvos` weaken. Tip Wayland receipts
preserved on Wawona #297.

## Frozen pair

| Piece | Ref |
|-------|-----|
| Wawona product | `4c0c672e8a97a38c6e808922c1898a8725791df4` |
| Contract path | `apps/wawona-exact3/app.contract` (blob `c8e23f59…`) |
| Exact framework pin | `a8d484b01665148f5dc82fb3311e2a0a872b0b56` |
| Stock lab branch | `cursor/tvos-visionos-stock-lab-0b49` (Exact #11) |
| Tip (historical) | Wawona `carol/tvos-visionos-wayland` @ `6ba7eca6…` |

## What ran

1. **Stock tvOS UIKit lab** rebuilt and recaptured: Machines / Settings / Search /
   Selection, each with AX + focus geometry JSON under
   `host/trials/tvos/stock/evidence/`.
2. **Product Contract admission** (frozen pair, Exact pin worktree
   `/tmp/exact-a8d484b0`):
   - `--target tvos`: **blocked** at local-module admission
     (`contract-module-target-unsupported` for `local/wawona-present`; needs
     `modules/wawona-present/tvos/`). Log:
     `evidence/exact-fixture/product-tvos-admission.txt`.
   - `--target ios` (same Contract, for compiler surface): **blocked** before a
     shippable plan by authoring errors on the frozen Contract
     (`contourChrome`, `listStyle="adaptive-elliptical"`, plus lower warnings).
     Log: `evidence/exact-fixture/product-ios-admission.txt`.
3. **Compiler-lowered framework fixture** (product path closed): Exact scorekeeper
   at `trials/tvos/app.contract` on pin `a8d484b0`, linked against
   `exact-apple-session` for `aarch64-apple-tvos-sim`, installed as `Score.app`.
   Screenshot: `evidence/exact-fixture/exact-scorekeeper-tvos.png` (Home/Away
   score + focused `Home +1`). Plan admission JSON shows empty packages
   (framework-only; no local modules).

visionOS stock: build OK; SurfBoard launch still
`FBSOpenApplicationServiceErrorDomain` 5
(`host/trials/visionos/stock/evidence/visionos-stock-blocked.png`).

## Canonical Machines seed

Stock matches frozen product profiles (`4c0c672e` `profiles.rs`):

1. Apple Container · `Apple Container · bridge` · Container  
2. Desktop Linux · `pairing helper · bridge` · Helper  
3. Travel laptop · `wawona-bridge · socket` · Bridge  
4. Lab box · `ssh · bridge advanced` · SSH  

## Stock vs Exact capability gap

| Capability | Stock UIKit lab (tvOS) | Exact product (frozen pair) | Exact scorekeeper fixture |
|------------|------------------------|-----------------------------|---------------------------|
| Machines list (4 rows) | Proven + AX frames | Contract + Rust seed; **not admitted on tvOS** | N/A (score UI only) |
| Focus / remote | UIKit Focus Engine; focusedId + frames | Needs admitted Swift host pick | Native buttons; Home +1 focused |
| Search | `UISearchContainerViewController` + catalog | Contract search / fuzzy store | Not in fixture |
| Settings grouped | Focusable On/Off rows + AX labels | Contract Settings sections | Not in fixture |
| Selection detail | Push detail + AX `detail.body` | Route push in product Contract | Button press path only |
| Dynamic Type / contrast | Preferred fonts; focus invert handler | Painter/scene + host chrome | System fonts on buttons |
| Local modules / present | N/A (lab) | **tvOS refuses** `local/wawona-present` | No local packages |
| Authoring / lower | N/A | Frozen Contract fails lower on unknown attrs (`contourChrome`, `adaptive-elliptical`) even on iOS | Score Contract lowers clean |
| visionOS window / gaze | Source seeded; **launch blocked** | No `Target::Visionos` yet | N/A |

## Exact gap (honest)

Product Exact chrome cannot be compared pixel-for-pixel on tvOS until:

1. Schema owners greenlight `Target::Tvos` local-module admission (or a tvOS
   `wawona-present` implementation), **and**
2. Frozen Contract authoring is lowered without `contourChrome` /
   `adaptive-elliptical` (or those land as real vocab on the Exact pin).

Until then the only live Exact surface on this Mac is the **framework-only
scorekeeper**: session + scene + UIKit focus work; it does **not** exercise
Machines / Settings / Search / Wawona present.

Stock lab is the grading oracle for TV HIG density, focus geometry, and the
canonical four Machines. Independent Ben grade still required (no self-pass).

## What was not done (by design)

- No edit to `modules/schema/src/local*`
- No new tip / Wayland / Nix jobs after owner steer (pre-steer Nix already exited)
- No merge, no duplicate PRs (Exact #11 + Wawona #297 reused)
- No claim of >=90 grade
