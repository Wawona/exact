# tvOS stock lab grading notes (CAROL-003)

**Not a self-accepted pass.** Independent reviewer (Ben) grades.

## Capture

| Field | Value |
|-------|-------|
| Exact stock branch | `cursor/tvos-visionos-stock-lab-0b49` |
| SDK | AppleTVSimulator 27.2 / Xcode 27.2 |
| UDID | `FBAA7EE1-D9E2-40A3-BC99-A20D4CFE33D8` |
| Command | `./host/trials/tvos/stock/scripts/prove.sh` |

## Artifacts

| Shot / dump | Path |
|-------------|------|
| Machines (corrected seed) | `tvos-stock-machines.png` |
| Machines control (pre-seed) | `tvos-stock-machines-control.png` |
| Settings | `tvos-stock-settings.png` |
| Search | `tvos-stock-search.png` |
| Selection (Apple Container detail) | `tvos-stock-selection.png` |
| AX + focus geometry | `ax-focus-{machines,settings,search,selection}.json` |
| Exact scorekeeper fixture | `exact-fixture/exact-scorekeeper-tvos.png` |
| Frozen-pair gap write-up | `docs/carol-003-frozen-pair-gap.md` |

Also copied under `/opt/cursor/artifacts/` for the agent run.

## Ben visual review applied

- Canonical four product machines (no Native Shell / Relay / fastfetch / Weston).
- Dynamic colors via focus `configurationUpdateHandler` (no fixed `.label` on focus plate).
- Readable subtitles: bridge role + status; subheadline; estimated row height 88.
- Real Settings (On/Off focusable rows), Search container, Selection push.
- AX dumps use scene `focusSystem` (tvOS 27 has no `UIScreen.focusedView`).

## Honest per-dimension self-assessment

Scores are **self notes for Ben**, not a pass claim. Target >=90 each.

| Dimension | Self note | Self score |
|-----------|-----------|------------|
| Platform conventions | Tab + grouped list + search container + Menu-to-Home match TV HIG direction. Large title chrome is system. | **88** |
| Native UI components | Public UIKit only (`UITableViewController`, `UITabBarController`, `UISearchContainerViewController`). No Exact painter. Settings On/Off is secondary text (AX confirms); trailing value chrome could be stronger visually on the focus plate. | **90** |
| UX workflows | Machines → Selection detail proven. Settings toggle + disclosure proven in code; Search lists canonical four. Menu-to-Home not automated in prove.sh. Focus geometry recorded. | **86** |
| Exact product parity | Product Contract **not** running on tvOS (module admission + lower errors). Scorekeeper fixture proves framework focus only. Gap is structural, not a stock miss. | **n/a (blocked)** |

**Overall self:** stock lab is ready for Ben's independent visual grade. Do not merge on self-grade. Exact product chrome remains admission-blocked; fixture comparison is framework-only.

## visionOS

SurfBoard launch still blocked on this cloud Mac (`FBSOpenApplicationServiceErrorDomain` 5). Same four-machine seed in source; interactive screenshot deferred.
