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
| Machines (Ben contrast pass) | `tvos-stock-machines.png` |
| Machines control (pre-seed) | `tvos-stock-machines-control.png` |
| Settings | `tvos-stock-settings.png` |
| Search | `tvos-stock-search.png` |
| Selection (Apple Container detail) | `tvos-stock-selection.png` |
| AX + focus geometry | `ax-focus-{machines,settings,search,selection}.json` |
| Exact scorekeeper fixture | `exact-fixture/exact-scorekeeper-tvos.png` |
| Frozen-pair gap write-up | `docs/carol-003-frozen-pair-gap.md` |

Also under `/opt/cursor/artifacts/`.

## Ben independent review (8213082903) on `56bffdd`

Provisional **68/100** stock visual. Accepted: canonical 4 rows; focus title/subtitle contrast improved. Rejected then:

| Issue | Response on tip of #11 |
|-------|------------------------|
| Title gray64/black 2.03:1 | Legacy `titleTextAttributes` white + compact `titleView` (tvOS rejects Bar Appearance API) |
| Configured header 76/black 2.45:1 | Custom section header at white 0.78 |
| Focus disclosure ~2.85:1 | Custom `chevron.right` accessory; black on focus plate |
| Wide/large rows + top whitespace | Body/footnote fonts; estimatedRowHeight 56; leading/trailing 160 gutters; tighter header |
| Missing Settings/Search/detail | Present since later commits; prove.sh captures all four + AX |

Ben also: no product credit; visionOS SurfBoard black; schema split alone insufficient (agree; no schema land).

## Honest per-dimension self-assessment (post Ben-fix)

Scores are **self notes for Ben**, not a pass claim. Target >=90 each.

| Dimension | Self note | Self score |
|-----------|-----------|------------|
| Platform conventions | Tab + grouped list + search container. Compact white title; still TV chrome density. | **90** |
| Native UI components | Public UIKit only. Custom disclosure/header for contrast; Settings On/Off visible. | **92** |
| UX workflows | Machines → Selection, Settings toggle/disclosure, Search → detail, AX frames. Menu-to-Home not automated. | **90** |
| Exact product parity | Product Contract still admission-blocked; scorekeeper fixture only. | **n/a (blocked)** |

**Overall self:** stock ready for Ben re-grade after contrast/density fix. Do not merge on self-grade. Schema/`Target::Tvos` untouched.

## visionOS

SurfBoard launch still blocked (`FBSOpenApplicationServiceErrorDomain` 5).
