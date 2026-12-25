# Native stopwatch candidate 020: timer/press race

Source: c50f6df214ca824f5bfe01a26278e96a97753789.
[Hosted run 51845994796](https://github.com/Wawona/Wawona/actions/runs/51845994796) failed.
Artifact 17870869830, ZIP SHA-256
`67a84c7830a56575d0da3c1bd0d97f3067e5b5db227358f1f8a18f9c109d26b3`.

* 24 Rust tests passed, 3 opt-in captures ignored, including safe-region center
  action and paused-only reset sizing across shape profiles.
* Native Qt/QML SDK and original toolkit built. Native initial and running
  Exact stopwatch captures succeeded; the center label showed 01s 2.
* A timer wake occurred between the native Stop target acquisition and action
  transfer. Rust rejected the stale presented scene. This is a genuine
  synchronization failure; do not relax the shared stale-action guard.
* Native paused/reset and stopwatch shape matrix did not complete. No
  visual/physical watch proof follows from these partial captures.

The next candidate preserves delegates across caption refreshes, stops clock
wakes on native contact, serializes actions after real frame acknowledgment,
and only retries a pending transfer when the exact enabled action identity,
node generation, accessible name, role and measured rectangle still match.
Separately, an independent native shared swipe fixture exercises the existing
Motion DSL rather than adding application-only QML state. Both are candidates
until the hosted execution passes.
