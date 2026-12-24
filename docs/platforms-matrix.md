# Exact 3 Fork Platform Support Matrix (Reusable Hosts)

Tracks reusable framework host support inside Wawona's Exact 3 fork. Product code (for example Wawona Machines/Settings and `libwawona`) stays in its own repository.

| Platform ID | Exact 3 Crate / Host | Runtime JS | Status | Notes |
| --- | --- | --- | --- | --- |
| `macos` | `host/macos` | `ibex3` (Hermes pin published) | Implemented | AppKit native host, `host.macos.link` dylib/framework bundling, `Text.swift` descender clearance fix. |
| `ios` | `apple/` | `ibex3` (Hermes pin published) | Partial | Check passes; `exact build ios --sdk simulator` currently gated by `apple/stamp/src/classify.rs` (`module_link`). |
| `ipados` | `apple/` | `ibex3` (Hermes pin published) | Partial | Shares `apple/` host with `ios`. |
| `android` | `android/` | `ibex3` (Hermes pin published) | Implemented | Hybrid Canvas + native `EditText` with M3 Expressive padding/surface fixes. |
| `wearos` | `android/` (`host.android.wear`) | `ibex3` (reuses Android `arm64` Hermes pin) | Implemented (runtime detection wired) | `HostFacts::platform_override` + Android `UI_MODE_TYPE_WATCH` / `FEATURE_WATCH` emit `page.platform == "wearos"`. |
| `web` | `web/` | Browser JS | Implemented | Static web builder with `:focus-visible`-safe focus rules. |
| `linux` | `host/linux` | `ibex3` (Hermes port pending) | Partial | Headless host exists; combining `local/*` module packages with `app.ts`/`app.ibc` still gated in `cli/src/ops/linux/providers.rs:142`. |
| `windows` | `host/windows` | `ibex3` (Hermes port pending) | Partial | Workspace crate exists and recognized by `cli/src/ops/check.rs`; full MSVC packaging requires Windows host. |
| `asteroidos` | `host/asteroid` | `ibex3` (Hermes port pending) | Scaffolded | Wraps `exact-linux` with round `240x240` `WatchViewport` defaults and `AGENT_HOST = "asteroid"`; Qt/QML shell planned. |
| `watchos` | Planned (`apple/watchos`) | Pending Scope 2 | Planned | Schema metadata accepted; dedicated watchOS presenter/CLI wiring pending. |
| `tvos` | Planned (`apple/tvos`) | Hermes sim pin published | Planned | Schema metadata accepted; Focus Engine presenter/CLI wiring pending. |
| `visionos` | Planned (`apple/visionos`) | Aliased to iOS sim | Planned | Schema metadata accepted; spatial presenter/CLI wiring pending. |
| `carplay` | Planned (`apple/carplay`) | N/A (template) | Planned | Template-only (`CPListTemplate`); gated by `EXACT_CARPLAY=1`. |
| `android_auto` | Planned (`android/auto`) | N/A (template) | Planned | Car App Library templates only; gated by `EXACT_ANDROID_AUTO=1`. |
| `external_display` | Planned (`apple/external`) | Shared with primary | Planned | Paint-only secondary scene delegate; primary owns input. |

See [hermes-pins-wawona.md](hermes-pins-wawona.md) for Hermes lean-sys pin details.
