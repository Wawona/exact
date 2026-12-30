# visionOS stock lab grading notes (CAROL-003)

**Not a self-accepted pass.** Launch blocked on this host.

## Capture

| Field | Value |
|-------|-------|
| Branch | `cursor/tvos-visionos-stock-lab-0b49` |
| SDK | XRSimulator 27.2 / Xcode 27.2 |
| Device | Apple Vision Pro `61AE9BD2-D56E-43F2-94E9-613B08E72EA4` |
| Source | Same four catalog machines as tvOS stock. Visible line is subtitle and session; status, tag, and pin stay in the AX label |
| Build | Succeeded earlier (`ExactVisionOSStock.app`) |
| Launch | Blocked. Latest attempt: `simctl launch` hung. Earlier: `FBSOpenApplicationServiceErrorDomain` code 5 (SurfBoard / scene) |
| Artifact | `visionos-stock-blocked.png` (black / no product UI) |

## Dimensions

| Dimension | Status |
|-----------|--------|
| Platform conventions | Untested (launch blocked) |
| Native UI components | Source only. No interactive capture |
| UX workflows | Untested |

Honest blocker. No production-readiness claim. No gaze or window proof.
