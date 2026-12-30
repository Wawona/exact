# tvOS stock-native reference lab (CAROL-003)

Genuine UIKit / tvOS Focus Engine lab. Not Exact Contract product UI.
Compare later against Exact Machines / Settings on the same simulator.

## Scope

| Surface | Stock API |
|---------|-----------|
| Focus navigation | `UIFocusEnvironment`, directional presses |
| Search | `UISearchController` + results table |
| List / selection | `UITableView` inset-grouped rows |
| Grouped controls | sectioned table with detail disclosure |
| Native back / Menu | `UIPressType.menu` at root |
| Chrome | `UINavigationController` + large titles off (TV HIG) |

## Pin

- Exact base: `feat/exact3-wawona-platforms-hermes` @ `26bc873f4128e42d4b4ea964e809fdea25fac940`
- SDK: Apple TV Simulator 27.2 (`DEVELOPER_DIR` Xcode 27.2)
- Device: Apple TV 4K (4th generation)

## Build / prove

```sh
export DEVELOPER_DIR=/Applications/Xcode-27.2.app/Contents/Developer
./host/trials/tvos/stock/scripts/prove.sh
```

Screenshots land in `evidence/`. Grade conventions / UI / UX separately
(North Star >=90 each). No self-accepted pass.

## Non-goals

- No schema / `Target::Tvos` admission change
- No tip compositor / Wayland protocol work
- No watchOS / wear / Windows host edits
- No SwiftUI product screen; UIKit only
