# visionOS stock lab grading notes (CAROL-003)

**Not a self-accepted pass.** Launch blocked on this host.

## Capture

| Field | Value |
|-------|-------|
| Exact pin | `26bc873f4128e42d4b4ea964e809fdea25fac940` |
| Branch | `cursor/tvos-visionos-stock-lab-0b49` |
| SDK | XRSimulator 27.2 / Xcode 27.2 |
| Device | Apple Vision Pro `61AE9BD2-D56E-43F2-94E9-613B08E72EA4` |
| Build | Succeeded (`ExactVisionOSStock.app`) |
| Launch | Blocked: `FBSOpenApplicationServiceErrorDomain` code 5 (SurfBoard / system shell crash) |
| Artifact | `visionos-stock-blocked.png` (black / no product UI) |

## Dimensions

| Dimension | Status |
|-----------|--------|
| Platform conventions | Untested (launch blocked) |
| Native UI components | Compile-only proof of UIKit split + hover APIs |
| UX workflows | Untested |

Honest blocker. No production-readiness claim.
