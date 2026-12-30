# tvOS stock lab grading notes (CAROL-003)

**Not a self-accepted pass.** Independent reviewer (Ben) grades.

## Capture

| Field | Value |
|-------|-------|
| Exact stock branch | `cursor/tvos-visionos-stock-lab-0b49` |
| SDK | AppleTVSimulator 27.2 / Xcode 27.2 |
| UDID | `FBAA7EE1-D9E2-40A3-BC99-A20D4CFE33D8` |
| Command | `./host/trials/tvos/stock/scripts/prove.sh` |
| Prove | remote XCUITest `testRemoteFocusSelectionFilterBackAndPersistence`, `uitest_rc=0` |

## Artifacts

| Shot / dump | Path |
|-------------|------|
| Machines | `tvos-stock-machines.png` |
| Selection / back | `tvos-stock-selection.png`, `tvos-stock-selection-back.png` |
| Settings / persist | `tvos-stock-settings.png`, `tvos-stock-settings-persist.png` |
| Search / filter / back | `tvos-stock-search.png`, `tvos-stock-search-filter.png`, `tvos-stock-search-back.png` |
| Independent AX + focus geometry | `ax-xcui-{machines,machines-down,selection,selection-back,settings,settings-persist,search,search-filter,search-back}.json` |
| Exact scorekeeper fixture | `exact-fixture/exact-scorekeeper-tvos.png` |
| Frozen-pair gap write-up | `docs/carol-003-frozen-pair-gap.md` |

Also under `/opt/cursor/artifacts/`.

In-process `ax-focus-*.json` is not the AX evidence. Ben asked for independent dumps. Those are the `ax-xcui-*.json` files.

## Ben grade on `37279e5ff` (8213544221)

Visual 80 / native 90 / interaction 35. Still open then: first Machines row y338, search placeholder ~2.45:1, results ~4.1:1, search AX labels null, no Add/tag/pin/sort/session, prove used `-StockTab` rather than remote navigation.

## What this recapture changed

| Issue | Now |
|-------|-----|
| Machines first row y338 | `machine.apple-container` at y273, 1440×101. Add / Sort / Pin above the list |
| List state | AX labels include subtitle, kind, tag, session, and pinned |
| Search placeholder | Readable `Machines` overlay. Field AX label `Search machines` |
| Search results ~4.1:1 | Sibling results table, unfocused titles white ~21:1. tvOS still requires a results controller, so that slot is a blank controller |
| Search AX labels null | Hits labeled; field identifier `search.field` |
| `-StockTab` prove | Real remote: Down, Select, Back, tab walk, Settings toggle, relaunch persist, keyboard filter `lab`, Menu back |

## Honest per-dimension self-assessment

Scores are self notes for Ben, not a pass claim.

| Dimension | Self note | Self score |
|-----------|-----------|------------|
| Platform conventions | Tab bar, grouped Machines/Settings, stock search container and linear keyboard. Search results are a sibling table because tvOS fades the results controller. Dictate hint remains system gray ~2.45:1. Settings first row still y338. | **84** |
| Native UI components | Public UIKit. Focus engine, `UISearchContainerViewController`, grouped cells. Custom search result labels and placeholder overlay are contrast fixes, not system defaults. | **86** |
| UX workflows | Remote prove covers selection, back, Settings persist, and search filter. Tab buttons often omit `hasFocus`, so the walk counts Up presses. Search capture focus is the keyboard, which is the real state while typing. | **82** |
| Exact product parity | Frozen product still admission-blocked on tvOS and fails iOS lower. Scorekeeper fixture only. | **n/a (blocked)** |

visionOS launch remains blocked. Schema and `Target::Tvos` untouched. Do not merge on this self note.

## visionOS

See `host/trials/visionos/stock/evidence/GRADE-NOTES.md`.
