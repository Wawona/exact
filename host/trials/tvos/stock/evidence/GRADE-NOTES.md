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
| Receipt | `uitest-receipt.txt` |
| XCResult hash | `33798ae30ee0cc76abcab06663cd7a29e6172ebd504506c9f63c9125c2a14709` |
| XCResult archive | `/opt/cursor/artifacts/StockRemote.xcresult` (outside git) |

## Artifacts

| Shot / dump | Path |
|-------------|------|
| Machines | `tvos-stock-machines.png` |
| Selection / back | `tvos-stock-selection.png`, `tvos-stock-selection-back.png` |
| Add / Sort / Pin | `tvos-stock-machines-tools.png` |
| Settings / persist | `tvos-stock-settings.png`, `tvos-stock-settings-persist.png` |
| Search / filter / back | `tvos-stock-search.png`, `tvos-stock-search-filter.png`, `tvos-stock-search-back.png` |
| Independent AX + focus geometry | `ax-xcui-{machines,machines-down,selection,selection-back,machines-tools,settings,settings-persist,search,search-filter,search-back}.json` |
| Exact scorekeeper fixture | `exact-fixture/exact-scorekeeper-tvos.png` |
| Frozen-pair gap write-up | `docs/carol-003-frozen-pair-gap.md` |

Also under `/opt/cursor/artifacts/`.

In-process `ax-focus-*.json` is not the AX evidence. Independent dumps are the `ax-xcui-*.json` files. The dump records XCUI `focused`, identifier, label, and frame. It does not invent `isAccessibilityElement`.

## Ben grade on `8b07c1e61` (8215507217)

Visual 85 / native 92 / interaction 78. Named gaps: first machine row y273, mismatched insets, duplicate metadata, Settings duplicate title and top gap, search-back whitespace, white focus bleed, blank selection detail, prove did not assert query / post-Menu focus / Add Sort Pin, AX dump hardcoded accessibility.

## What this recapture changed

| Issue | Measured now |
|-------|----------------|
| Machines first row | `machine.apple-container` x240 y247, 1440x84. Toolbar, CONFIGURED, and cards share the 240pt gutter |
| Duplicate metadata | Visible line is subtitle and session. Status, tag, and pin stay in the AX label |
| Settings title / gap | Nav title hidden. `settings.cursor` x240 y193, 1440x105 |
| Selection detail | Thumbnail, one metadata line, Back / Pin / Edit / Open. Back sits in the top action row |
| Post-Back focus | `machine.desk` focused after Back. Edited and pinned labels remain |
| Add / Sort / Pin | Detail Pin marks Desktop Linux. Toolbar Pin toggles the last focused row. Sort Name reorders. Add inserts Guest box |
| Search query / Menu | Query `lab` leaves Lab box. Menu returns with Lab box focused and query `lab` |
| Search-back gap | Lab box y243 after Menu, under the field. Keyboard band stays y390 while keys are showing |
| Focus plate | Search hit uses the system plate only. No second white fill |

## Honest per-dimension self-assessment

Scores are self notes for Ben, not a pass claim.

| Dimension | Self note | Self score |
|-----------|-----------|------------|
| Platform conventions | Tab bar, plain Machines list, grouped Settings, stock search container and linear keyboard. Results stay a sibling table because tvOS fades a real results controller. Dictate hint remains system gray. Settings section headers still read as centered labels. First Machines row is y247, about 23% of 1080. | **86** |
| Native UI components | Public UIKit. Focus engine, `UISearchContainerViewController`, grouped Settings rows, system buttons on detail. Search result labels and the placeholder overlay are contrast fixes. Dynamic color providers invert chrome grays for light style; the lab itself is captured in dark. | **90** |
| UX workflows | Remote prove covers Down, Select, Edit, Pin, Back focus restore, toolbar Sort and Add, Settings persist, keyboard query `lab`, and Menu focus. Tab buttons often omit `hasFocus`, so the walk counts Up presses. Search opens with the keyboard focused. | **86** |
| Exact product parity | Frozen product still admission-blocked on tvOS and fails iOS lower. Scorekeeper fixture only. | **n/a (blocked)** |

visionOS launch remains blocked. Schema and `Target::Tvos` untouched. Do not merge on this self note.

## visionOS

See `host/trials/visionos/stock/evidence/GRADE-NOTES.md`. Source now uses the same subtitle and session line as tvOS. Launch is still blocked, so there is no new interactive capture.
