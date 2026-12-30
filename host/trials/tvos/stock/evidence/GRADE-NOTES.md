# tvOS stock lab grading notes (CAROL-003)

**Not a self-accepted pass.** Independent reviewer must score.

## Capture

| Field | Value |
|-------|-------|
| Exact pin | `26bc873f4128e42d4b4ea964e809fdea25fac940` |
| Branch | `cursor/tvos-visionos-stock-lab-0b49` |
| SDK | AppleTVSimulator 27.2 / Xcode 27.2 |
| Device | Apple TV 4K (4th generation) `FBAA7EE1-D9E2-40A3-BC99-A20D4CFE33D8` |
| Artifact | `tvos-stock-machines.png` |
| Command | `./host/trials/tvos/stock/scripts/prove.sh` |

## Observed (Machines tab)

- Stock `UITabBarController` + `UINavigationController` + `.grouped` table.
- Focus highlight on first row (Native Shell) with system disclosure.
- SF Symbols for row icons.
- Section header CONFIGURED.
- Secondary subtitles may be clipped / not visible at TV density in this capture; treat as open UI density item before any >=90 claim.

## Dimensions (pending independent review)

| Dimension | Self note | Score |
|-----------|-----------|-------|
| Platform conventions | Tab + focus list matches TV HIG direction | pending |
| Native UI components | UIKit table / tab / search container only | pending |
| UX workflows | Selection push + Menu-to-Home not yet automated in prove.sh | pending |

Target: >=90 each. Do not merge on self-grade.
