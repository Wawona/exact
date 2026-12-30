# visionOS stock-native reference lab (CAROL-003)

Genuine UIKit / visionOS window + gaze/pinch lab. Not Exact Contract product UI.
Compare later against Exact Machines / Settings when SurfBoard / scene launch is healthy.

## Scope

| Surface | Stock API |
|---------|-----------|
| Window / scene | `UIWindowScene`, multi-scene manifest |
| Gaze / pinch | `UIHoverGestureRecognizer` + tap |
| Selection | inset-grouped `UITableView` |
| Ornaments | `UIHosting`-free UIKit ornament bar via `ornaments` when available |
| Safe area | `safeAreaLayoutGuide` + glass system background |
| Adaptive list | split-style primary list |

## Pin

- Exact base: `feat/exact3-wawona-platforms-hermes` @ `26bc873f4128e42d4b4ea964e809fdea25fac940`
- SDK: visionOS Simulator 27.2
- Device: Apple Vision Pro

## Build / prove

```sh
export DEVELOPER_DIR=/Applications/Xcode-27.2.app/Contents/Developer
./host/trials/visionos/stock/scripts/prove.sh
```

Honest blocker: if SurfBoard exits -9, record build success and launch failure.
Do not invent product screenshots.

## Non-goals

Same freeze as tvOS stock: no schema weaken, no tip compositor, no watch/wear.
