# tvOS stock lab grading notes (CAROL-003)

**Not a self-accepted pass.** Independent reviewer must score.

## Capture

| Field | Value |
|-------|-------|
| Exact stock branch | `cursor/tvos-visionos-stock-lab-0b49` |
| Prior control SHA | `bfcbe0c56f09128a93b5ffb26faad719be936186` |
| SDK | AppleTVSimulator 27.2 / Xcode 27.2 |
| Artifact (control, pre-seed) | `tvos-stock-machines-control.png` |
| Artifact (corrected) | `tvos-stock-machines.png` |
| Command | `./host/trials/tvos/stock/scripts/prove.sh` |

## Ben visual review (8212064277) applied

- Seeded **canonical four** product machines: Apple Container, Desktop Linux, Travel laptop, Lab box (from Wawona `4c0c672e` profiles).
- Removed Native Shell / Relay VM / fastfetch / Weston from stock catalog and Search.
- Dynamic colors: `.label` / `.secondaryLabel` / `.systemBackground` / `.secondarySystemBackground` / `.tintColor` (no hardcoded gray-on-black).
- Subtitles include bridge role + status; two-line secondary text; larger estimated row height for TV reading distance.
- Prior screenshot kept as control.

## Observed (Machines tab, corrected)

- Stock `UITabBarController` + `UINavigationController` + `.grouped` table.
- Focus highlight + system disclosure.
- Section header CONFIGURED.
- Four product-aligned rows with readable secondary lines (pending independent grade).

## Dimensions (pending independent review)

| Dimension | Self note | Score |
|-----------|-----------|-------|
| Platform conventions | Tab + focus list matches TV HIG direction | pending |
| Native UI components | UIKit table / tab / search container only | pending |
| UX workflows | Selection push + Menu-to-Home not yet automated in prove.sh | pending |

Target: >=90 each. Do not merge on self-grade.

## visionOS

SurfBoard launch still blocked on this cloud Mac (`FBSOpenApplicationServiceErrorDomain` 5). Source seed updated to the same four machines; interactive screenshot deferred until system shell is healthy.
