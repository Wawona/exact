# Native Qt checkpoint 022: tap/swipe coexistence and stopwatch defects

Pinned source 641e447f9cd146165fb06b498e70d9f9638f3815.
[Hosted run 51848744579](https://github.com/Wawona/Wawona/actions/runs/51848744579)
completed with nonzero overall status. Artifact 17873127564 ZIP SHA-256
`2a23831962b826c2d5cc927f0411b6fef6cef16736af6ba142320a4a99b88ca8`.

Independent real gates:

- 25 Rust tests passed, three opt-in captures ignored.
- baseline 0: native square Hello, Calculator arithmetic/edit, native action
  and toggle. Calculator shape matrix 0; full manifest retained.
- native swipe 0: actual Qt left/right drag produced shared Motion commits;
  stationary tap after return produced 0 / 1. Actual screenshot retained.
- stock laps 0: actual original QML swipe into lap view and two record taps,
  original native controller timestamps 954 and 652 ms; return and pause
  succeeded. This is original-app reference evidence only.
- stopwatch 5; stopwatch shape matrix 1. The native Stop action actually
  applied after real timer wakes, so earlier stale race resolved. The next
  paused scene refused canonical shared icon `refresh`, not the authored
  alias `arrow.clockwise`. Reset/pause native pixel proof remains incomplete.
- Actual styled readout initial/running captures reveal an additional severe
  defect: stock Label default RightElide displays the main digits as dots.
  These screenshots are failed visual evidence, never a parity claim.

The follow-up maps canonical shared refresh to the pinned native Ion asset,
fits real native label content into measured shared caption bounds without
ellipsis, widens the primary authored cell and checks actual Qt text bounds
plus glyph pixels. Independent stock source remains unmodified. No physical
watch, ARM SDK, launcher, hardware GPU or battery proof.
