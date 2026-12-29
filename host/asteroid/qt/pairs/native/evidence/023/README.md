# Native Qt checkpoint 023

Source: 7e9e57095d18be96a3796473a25635a95d685129.
[Hosted run 51904177746](https://github.com/Wawona/Wawona/actions/runs/51904177746).
Full artifact 17895557060, ZIP SHA-256
`7c65e24824949739363d14a4b30797aab6748be71c7aaa1248be0e608b5dea8f`.

Real independent gates:

- 25 Rust tests passed; three opt-in captures ignored.
- Native baseline, horizontal swipe and stationary tap, stock original lap
  recording, and full Calculator shape matrix all pass.
- Native Stopwatch initial, active, paused and reset pass, including actual
  real timer wakes, paused no continued wake, canonical native reset Icon,
  and unelided measured digit/unit/fraction glyphs. All ten native shape
  profiles pass the same gates; 80 raw native screenshots retained in
  `023-all-80-native-stopwatch-frames.zip`. Square/round 240 full-size raw
  PNGs and profile state receipts are also directly accessible.
- Contact sheets use actual native captures with separately labeled
  diagnostic silhouettes. Not physical watch certification.
- The new unchanged Exact demo inventory covers 147 sources: 14 genuine
  limited native-list first-frame captures, 82 launch refusals, 51 auxiliary
  or specialized entries. No strict shared-geometry demo pass yet. Most
  refusals (71) are real unsafe desktop layout on the watch region, not
  evidence of a synthetic fallback. The audit completed, not platform support.
- Mesa llvmpipe OpenGL 4.5 verified but the genuine Qt xcb platform plugin
  could not initialize. Shader gate remains red (134); no hardware GPU claim.

Visual parity is not complete: stock page dots, stock lap page interactions,
pause blink, and exact reset icon/placement remain open. UI proof is native
Qt desktop QPA, not physical device, ARM SDK, launcher, battery, or actual
Wayland frame/transport. No overall score is assigned here.
