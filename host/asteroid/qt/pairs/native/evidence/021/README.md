# Native shared-swipe candidate 021: partial proof

Source 04dab40f60e2e4aa27e1d0ec4c6b3ed1e40e720b.
[Hosted run 51847219058](https://github.com/Wawona/Wawona/actions/runs/51847219058) failed.
Artifact 17872713295 ZIP SHA-256
`4a8a3d873af08b2352bd78b3ccbcf0fefe1cad7db86f965082f38f3a0ea20ba0`.

- 25 Rust tests passed, 3 opt-in capture tests ignored; actual shared Motion
  recognizer accepted native sample sequences and refused stale/out-of-region
  input.
- Native square Calculator 0, 2+3=5, typed editing -7.2 and 19 accessible key
  names passed with stable Qt delegates.
- Real native Qt pointer left swipe committed shared state 1 / 0, captured
  in `exact-native-swipe-left.png`. The real right swipe then committed.
- A stationary native tap after the return swipe did not arrive. The
  runner timed out. The gesture overlay must not own the child's tap.
- Native stopwatch and full shape matrix did not execute in this run.
  Prior verified Calculator shape matrix remains distinct.

Next candidate moves one admitted passive horizontal gesture handler onto the
shared ancestor, preserving child button contacts. Independent gate statuses
will preserve successful native artifacts even if another gate fails. The
next stopwatch typography uses measured shared multi-label caption runs,
not QML-authored application text. A separate stock-only lap probe is a
reference, not Exact lap support.
