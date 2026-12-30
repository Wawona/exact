# CAROL-003 frozen pair: stock vs Exact capability gap

Read-only analysis against Ben's handoff (Wawona #297 comment 8212017244).
No schema edits. No `Target::Tvos` weaken. Tip Wayland receipts preserved.

## Frozen pair

| Piece | Ref |
|-------|-----|
| Wawona product | `4c0c672e8a97a38c6e808922c1898a8725791df4` |
| Contract path | `apps/wawona-exact3/app.contract` (Git blob `c8e23f59dda412a67acdc8bbf0907da875ae9800`) |
| Exact framework pin | `a8d484b01665148f5dc82fb3311e2a0a872b0b56` |
| Stock lab branch | `cursor/tvos-visionos-stock-lab-0b49` (Exact #11) |
| Tip (historical) | Wawona `carol/tvos-visionos-wayland` @ `6ba7eca68699c830920dc29ea6d2f9146e915606` |

## Canonical Machines seed (product)

From `apps/wawona-exact3/data/src/profiles.rs` at the frozen Wawona commit:

1. Apple Container · `Apple Container · bridge` · CONTAINER
2. Desktop Linux · `pairing helper · bridge` · HELPER
3. Travel laptop · `wawona-bridge · socket` · BRIDGE
4. Lab box · `ssh · bridge advanced` · SSH

Stock labs now seed the same four (Ben visual review). Control screenshot kept as
`tvos-stock-machines-control.png`.

## Admission error (expected; not bypassed)

On Exact pin lineage used by stock labs, provider pick still refuses:

```text
Target::Windows | Target::Tvos => false
```

Product Exact chrome on tvOS therefore fails closed at local-module admission.
visionOS: no `Target::Visionos` in enum yet; SurfBoard launch also blocked on
this cloud Mac (`FBSOpenApplicationServiceErrorDomain` 5).

## Stock vs Exact gap (capability)

| Capability | Stock UIKit lab | Exact product (frozen pair) |
|------------|-----------------|-----------------------------|
| Machines list (4 rows) | Proven tvOS screenshot | Contract + Rust profiles seed |
| Focus / remote | UIKit Focus Engine | Needs admitted Swift host pick |
| Search | `UISearchContainerViewController` | Contract search / fuzzy store |
| Settings grouped | Focusable On/Off rows | Contract Settings sections |
| Dynamic density / a11y labels | Present in stock cells | Painter/scene + host chrome |
| Split / window (visionOS) | Source updated; launch blocked | Same SurfBoard blocker |
| Schema admission | N/A (lab) | **Blocked** until owners greenlight |

## What was not done (by design)

- No edit to `modules/schema/src/local*`
- No new tip / Wayland / Nix jobs after owner steer
- No merge, no duplicate PRs (Exact #11 + Wawona #297 reused)
- No claim of >=90 grade (pending independent Ben review)
