# Exact 3 Fork PR Review Guide (Platforms, Hermes Pins, and Native UI Fixes)

This document explains how this PR is structured, tracks every target in Wawona's 15-platform matrix, records strict Before/After visual and accessibility grades, and gives LLM reviewers exact rules and a ready-to-use review prompt.

## 1. Repository Boundary and Branch Topology

- **This repo (`Wawona/exact`):** holds **only** reusable Exact UI 3 framework and host support, platform bring-up scaffolding, and documentation. Zero Wawona product code (`apps/wawona/`, machine profiles, `libwawona`) is committed here.
- **Why base branch `exact3-upstream-base`?** `Wawona/exact`'s legacy `development` / `master` tip (`5434f4325d`, tagged `archive/exact2/main`) is Exact 2 and has **no merge base** with Expo Exact 3 (`040fb9ae6c`, `upstream/main`). Targeting `exact3-upstream-base` (`040fb9ae6c`) keeps this PR diff strictly scoped to our reusable framework delta (~600 lines across 26 modified files plus new crates/docs) instead of 9,400+ upstream commits.
- **Companion product repo (`Wawona/Wawona`):** holds Wawona product UI (`app.contract`, `app.ts`), `crates/wawona-bridge` native Rust WebSocket frame streaming, `scripts/capture_ui_matrix.py`, and the Wayland/Smithay compositor core.
- **Excluded / kept local:** `apps/wawona/` (untracked Wawona product staging copy) and `apps/rust-demo/` (learning demo) are intentionally omitted from this PR. Original Exact 2 checkout (`exact`) and `wawona-deps-src` are read-only and untouched.

## 2. Summary of Changes in This PR

1. **Wear OS native runtime identity (`page.platform == "wearos"`):**
   - `engine/core-data/src/host_facts.rs`: `HostFacts::platform_override: Option<&'static str>` checked before `cfg!(target_os = ...)` defaults (`no_std`-compatible, zero allocations).
   - `engine/core-plan/src/state/turns.rs`: `Session::replace_host_facts`.
   - `engine/core-engine/src/data.rs`: `CoreEngine::set_host_platform`.
   - `android/hybrid/src/window.rs` and `android/hybrid/src/jni/page.rs`: `set_platform_watch` / `Java_exact_android_PageNative_setPlatform`.
   - `android/hybrid/app/src/main/java/exact/android/page/ExactPage.kt`: detects `Configuration.UI_MODE_TYPE_WATCH` and `PackageManager.FEATURE_WATCH`.
   - `android/hybrid/build.sh`, `android/tool/src/hybrid_verify.rs`, `android/tool/src/hybrid_verify/package.rs`, `android/tool/src/native_views.rs`: `host.android.wear` manifest support (`android.hardware.type.watch`, `com.google.android.wearable.standalone`, dark watch theme).
2. **Hermes lean-sys pin registry (coexists with default `ibex3`):**
   - `js/api/src/hermes.rs` and `js/api/src/lib.rs`: reusable `SUPPORTED_HERMES_TARGETS` table, `HERMES_PIN_TAG` (`hermes-vanilla-d412d3bd8512-wawona-1`), mirror/dir/offline env constants, and offline `resolve_hermes_bundle_dir()` helper.
   - `docs/hermes-pins-wawona.md`: Scope 1 published archives vs Scope 2 pending ports (`watchos`, `visionos`, `asteroidos`, `linux`, `windows`).
   - Exact 3 keeps `ibex3` (`js/ibex`) as its default VM; the retired `js/hermes-sys` C++ build is not revived.
3. **Unsupported-platform scaffolding and CLI recognition:**
   - `host/asteroid/` (workspace member in `Cargo.toml`): wraps `exact-linux` with round `240x240` `WatchViewport` defaults and `AGENT_HOST = "asteroid"`; Qt/QML shell planned.
   - `host/trials/tvos/Info.plist` and `host/trials/visionos/Info.plist`: simulator metadata manifests for trial bring-up.
   - `cli/src/ops/check.rs`: adds `"windows"` and `"asteroidos"` to `configured()`.
   - `tools/browser/app.schema.json`: adds `host.macos.link` and metadata-only host keys (`visionos`, `wearos`, `asteroid`, `carplay`, `android_auto`, `external_display`).
   - `docs/platforms-matrix.md`: canonical reusable host status matrix.
4. **macOS host bundling and typography:**
   - `host/macos/src/lib.rs` and `host/macos/src/build.rs`: `host.macos.link` validation, `swiftc` pass-through, and recursive `Contents/Frameworks/` dylib bundling with `install_name_tool` `@rpath` rewriting.
   - `host/macos/swift/Text.swift`: `macParagraphStyle` floor prevents clamping `minimumLineHeight`/`maximumLineHeight` below natural font `ascender - descender + leading`. (Note: footer descender clip still observed in AppKit frame height; tracked as open `F05`.)
5. **Android M3 Expressive rendering and toggle input:**
   - `android/hybrid/app/src/main/java/exact/android/ExactCanvasView.kt`: skips unrounded canvas background under non-bare editable fields, eliminating lavender-grey corner slivers.
   - `android/hybrid/app/src/main/java/exact/android/ExactFieldHost.kt`: enforces minimum `12dp`/`10dp` inner padding on non-bare `textarea` (`Summary`) and `12dp`/`8dp` on single-line inputs.
   - `android/hybrid/app/src/main/java/exact/android/CanvasPrimitives.kt` and `Scene.kt`: visual checked-flag invalidation and switch/combobox drawing polish.
   - `engine/core-engine/src/input.rs` and `engine/core-engine/src/input/controls.rs`: enables toggle press flipping on `exact_android_canvas` hosts.
   - `kernel/tables/schema.json`: refreshed `settings` gear symbol vector paths (`gearshape` and Material `settings`).
6. **Web WCAG `:focus-visible` fix:**
   - `web/src/output.rs`: suppresses programmatic focus outline on `header[tabindex='-1']:focus`, `div[tabindex='-1']:focus`, and `[data-route-frame]:focus` while keeping `:focus-visible` outlines on interactive controls.

## 3. Complete 15-Target Platform Matrix

Tracks every ID in `Wawona/platforms.json`. Framework status, UI grade, and product/compositor status are kept strictly distinct.

| Target ID | Label | Exact 3 Host | Exact 3 Status | Hermes Pin Status | Audited UI Grade | Product / Compositor Gap |
| --- | --- | --- | --- | --- | --- | --- |
| `macos` | macOS | `host/macos` | Implemented | Published (`aarch64-apple-darwin`) | `C+` (`detail`/`edit`), `B+` (`settings_input`), `D` (`display`/`tags` footer clip) | Builds, signs, bundles `libwawona.framework`. Open: `F05` footer clip, `F09` launch split sidebar. |
| `ios` | iOS | `apple/` | Partial (`check` pass) | Published (`aarch64-apple-ios-sim`) | `D` (Dec 21 Exact 2 sim only) | Exact 3 sim build blocked by `module_link: false` (`apple/stamp/src/classify.rs:450,578,801`). |
| `ipados` | iPadOS | `apple/` | Partial (`check` pass) | Published (`aarch64-apple-ios-sim`) | `D` (Dec 21 Exact 2 sim only) | Same `module_link: false` blocker as `ios`. |
| `android` | Android | `android/` | Implemented | Published (`aarch64-linux-android`) | `A-` (`settings`), `C-` (`edit`), `D` (`input`/`tags`), `C` (tablet) | Open: `F03` `unnamedButtons`, `F04` raw `<select>` values, `F07` tablet 2-pane split, real `libwawona.so` JNI slice. |
| `wearos` | Wear OS | `android/` (`host.android.wear`) | Implemented (runtime watch detection) | Reuses Android `arm64` pin | **A- (9.0/10)** (`454x454`) | Pure black canvas, single-line header + gear, 3 rounded cards above fold. Rotary crown/tiles still open. |
| `web` | Web | `web/` | Implemented | N/A (browser JS) | **A-** (`mobile` detail/settings/input/present, `desktop` edit/present) | `unnamed=0` on all 14 screens; 0 console/HTTP errors; native Rust WS bridge verified E2E. Open: desktop 2-pane split. |
| `windows` | Windows | `host/windows` | Partial (CLI `check` recognizes) | Pending Scope 2 (`x86_64-pc-windows-msvc`) | NOT RUN | Needs Windows host MSVC packaging (tested separately via PR #256 on `Wawona/Wawona`). |
| `linux` | Linux | `host/linux` | Partial | Pending Scope 2 (`x86_64`/`aarch64-unknown-linux-gnu`) | NOT RUN | `cli/src/ops/linux/providers.rs:142` refuses `local/*` modules combined with `app.ts`/`app.ibc`. |
| `asteroidos` | AsteroidOS | `host/asteroid` | Scaffolded (`cargo check` pass) | Pending Scope 2 | NOT RUN | Wraps `exact-linux` (`240x240` round viewport); Qt6/QML shell planned. |
| `watchos` | watchOS | Planned (`apple/watchos`) | Trial metadata (`host/trials/watchos`) | Pending Scope 2 (`aarch64-apple-watchos*`) | NOT RUN | Needs dedicated watchOS presenter and CLI wiring. |
| `tvos` | tvOS | Planned (`apple/tvos`) | Trial metadata (`host/trials/tvos/Info.plist`) | Published (`aarch64-apple-tvos-sim`) | NOT RUN | Needs Focus Engine presenter and CLI wiring. |
| `visionos` | visionOS | Planned (`apple/visionos`) | Trial metadata (`host/trials/visionos/Info.plist`) | Aliased to iOS sim | NOT RUN | Needs spatial presenter, ornaments, and CLI wiring. |
| `carplay` | CarPlay | Planned (`apple/carplay`) | Schema metadata only | N/A (template) | NOT RUN | Template-only (`CPListTemplate`), gated by `EXACT_CARPLAY=1`. |
| `android_auto` | Android Auto | Planned (`android/auto`) | Schema metadata only | N/A (template) | NOT RUN | Car App Library templates only, gated by `EXACT_ANDROID_AUTO=1`. |
| `external_display` | External display | Planned (`apple/external`) | Schema metadata only | Shared with primary | NOT RUN | Paint-only secondary scene delegate; primary owns input. |

## 4. Before vs After Strict Audit Summary

All scores follow the zero-inflation rubric (HIGH escalation trigger caps a screen at `D` max).

| Platform / Screen | Before | After | Key Change |
| --- | --- | --- | --- |
| Wear OS (`454x454`) | F (1.0) | **A- (9.0)** | `page.platform == "wearos"` via `UI_MODE_TYPE_WATCH` / `FEATURE_WATCH` eliminated `"Machi / nes"` wrap and showed 3 machine cards. |
| Web Mobile `detail` | B+ (8.0) | **A- (9.0)** | Removed programmatic blue outline on `div[tabindex='-1']`. |
| Web Mobile `settings` | C+ (6.5) | **A- (9.0)** | Compact `openSettings` opens catalog hub (`unnamed=0`). |
| Web Mobile `settings_input` | D (4.0) | **A- (8.8)** | `unnamedButtons: 10 -> 0`; switches unified to system blue; Apple-only switch hidden. |
| Web Mobile `settings_tags` | D (3.8) | **B+ (8.4)** | `unnamedButtons: 10 -> 0`; `symbol:forward-chevron` replaces raw `↑`/`↓`; pill `Create Tag`. |
| Web Desktop `detail` / `edit` | C+ / C | **B+ / A- (8.8)** | Outline removed; `Remove Machine...` matches `48rem` form width. Split sidebar still open. |
| Android `edit` | D- (2.5) | **C- (4.0)** | Corner slivers removed, `Summary` padding fixed. Still capped `D` by `unnamedButtons=2` + raw `container`. |
| Android `settings` | B (7.8) | **A- (9.0)** | `Desktop` Mode B row removed on Android. |
| Android `settings_input` | D (4.0) | **D (4.0)** | `Swap Command and Option` removed; still capped `D` by raw `multi-touch`. |
| Android `settings_tags` | C+ (6.0) | **D (4.0)** | Chevrons + pill `Create Tag` landed; template `aria-label` on image buttons caused `unnamedButtons=8`. |
| Android Tablet (`2560x1600`) | D- (2.0) | **C (5.2)** | Visible rounded search pill; 2-pane split still open. |
| macOS `machines` / `detail` / `edit` | D+ / NOT RUN | **C+ / C** | `"Local container"` + `shippingbox` icon fixed contradiction; `detail`/`edit` capture cleanly. |
| macOS `settings_input` | C (5.2) | **B+ (8.5)** | Only Mac-relevant toggles displayed. |
| macOS `settings_display` / `tags` | D / D | **D (4.0)** | Chevrons + pill `Create Tag` landed; AppKit footer descender clip still open (`F05`). |

## 5. Finding Closure Table

| ID | Severity | Status | Evidence / Remaining Work |
| --- | --- | --- | --- |
| F01 (Wear OS identity) | HIGH | **FIXED** | `host_facts.rs`, `turns.rs`, `data.rs`, `window.rs`, `jni/page.rs`, `ExactPage.kt` |
| F06 (Web `unnamedButtons=10`) | HIGH | **FIXED** | `SettingsCatalogList` `aria-label`; `unnamed=0` on all 14 Web screens |
| F08 (Android `Summary` padding & corner slivers) | HIGH | **FIXED** | `ExactCanvasView.kt:982`, `ExactFieldHost.kt:1006-1030` |
| F10 (Web blue outline & `/settings` hub) | MEDIUM | **FIXED** | `web/src/output.rs:123` + compact `openSettings` |
| F11 (Platform capability filtering) | MEDIUM | **FIXED** | `Desktop` macOS-only, `Swap Command and Option` Apple-only, touch toggles hidden on macOS |
| F12 (Switch accent consistency) | MEDIUM | **FIXED** | Unified Settings sections to `-exact-system-blue` |
| F13 (`↑`/`↓` & `Create Tag` pill) | MEDIUM | **FIXED** | `symbol:forward-chevron` + rounded pill `Create Tag` |
| F14 (macOS `"Remote machine"` vs `"• Local"`) | MEDIUM | **FIXED** | `Organization.swift` shows `"Local container"` + `shippingbox` |
| F07 (Android Tablet search & split) | HIGH | **PARTIAL** | Search pill visible; 2-pane split still open |
| F09 (macOS/Web 2-pane split) | MEDIUM | **PARTIAL** | `Remove Machine...` width fixed; `navigationSplit="split"` still open |
| F03 (Android `unnamedButtons`) | HIGH | **OPEN** | `machines`/`edit`: 2; `settings_tags`: 8 (template `aria-label` on image buttons) |
| F04 (Android raw `<select>` values) | HIGH | **OPEN** | Core scene writer sends `<option>` `value` instead of caption text |
| F05 (macOS footer descender clip) | HIGH | **OPEN** | `macParagraphStyle` updated; AppKit footer frame height still clips 2-3px |
| F02 (iOS/iPadOS Exact 3 `module_link`) | HIGH | **BLOCKED** | `apple/stamp/src/classify.rs:450,578,801` (`ibex_runtime_unlinked`, `app_data_source`, `local/wawona-present`) |

## 6. Verification Commands Executed

```bash
cargo check --locked -p exact-js-api -p exact-asteroid -p exact-core-data -p exact-core-engine  # exit 0 (3.35s)
cargo build --locked -p exact-cli                                                              # exit 0 (12.25s incremental)
exact check macos|web|android|ios apps/wawona/app.contract --json                              # pass, err=0, warn=2 each
exact --static-web build apps/wawona --out /tmp/exact3-wawona-web-v16 --json                   # pass, exit 0
exact build android --out /tmp/exact3-wawona-android-v14 --json                                # pass, exit 0, findings=2
exact build macos --out /tmp/exact3-wawona-macos-v11 --json                                    # pass, exit 0, findings=0
```

Note: `exact` (Exact 2) and `wawona-deps-src` were kept read-only and untouched. No unit tests were added or run.

## 7. Mandatory LLM Reviewer Rules

1. **Repo boundary:** Reject any Wawona product code (`apps/wawona`, machine profiles, `libwawona`, `ports-gtk`, `apple-container`) inside `Wawona/exact`.
2. **Hygiene:** Reject em dashes (U+2014), word-joining en dashes, and any Nix store path references or comments.
3. **Runtime honesty:** Keep `ibex3` as Exact 3's default JS VM. `js/api/src/hermes.rs` is strictly offline pin metadata and bundle lookup; reject reviving `js/hermes-sys` C++ builds.
4. **No fake status:** Every target in the 15-platform matrix must separate `implemented`, `verified`, `partial`, `scaffolded`, `planned`, and `blocked`. Do not approve claims that Exact 3 iOS/iPadOS builds pass until `module_link` succeeds.
5. **Platform-native standards:**
   - Apple platforms: Apple HIG + Accessibility (`44pt` targets, `NavigationSplitView`, SF Symbols, Dynamic Type, VoiceOver, descender clearance).
   - Android / Wear OS: Material Design 3 Expressive + Accessibility (`48dp` targets, `contentDescription` on every clickable icon, Material icons only, `12dp+` rounded fields, human-readable labels, pure black round watch UI).
   - Web: WCAG 2.2 AA (`:focus-visible` on interactive controls, no programmatic `div[tabindex='-1']` outlines, 0 unnamed buttons, 0 console/HTTP errors).
6. **Memory / safety:** Verify `HostFacts::platform_override` remains `no_std`-compatible and allocation-free, `js/api/src/hermes.rs` keeps `#![forbid(unsafe_code)]`, and `host/macos/src/build.rs` validates inputs without shell interpolation.

## 8. Copy-Pasteable LLM Reviewer Prompt

```text
Review this PR on Wawona/exact (base: exact3-upstream-base at 040fb9ae6c) as a strict principal cross-platform UI and runtime engineer.

Read docs/pr-review-guide.md, docs/platforms-matrix.md, and docs/hermes-pins-wawona.md first.

Verify:
1. Repository boundary: zero Wawona product code leaked into Exact 3 (only reusable framework, host, schema, Hermes pin metadata, and docs).
2. Wear OS identity path: trace HostFacts::platform_override -> Session::replace_host_facts -> CoreEngine::set_host_platform -> Session::set_platform_watch -> Java_exact_android_PageNative_setPlatform -> ExactPage.kt (UI_MODE_TYPE_WATCH / FEATURE_WATCH). Flag any race on initial render, no_std breakage, or JNI handle/safety issue.
3. Hermes pin registry: confirm js/api/src/hermes.rs stays pure std with #![forbid(unsafe_code)], never performs network I/O during builds, keeps ibex3 as default, and matches docs/hermes-pins-wawona.md.
4. macOS host bundling: audit host/macos/src/build.rs (otool -L parsing, recursive dylib copying, install_name_tool rewriting, codesigning order, path traversal/argument injection safety) and host/macos/swift/Text.swift (why footer descenders may still clip in AppKit frame height).
5. Android M3 Expressive edits: audit ExactCanvasView.kt (skipping unrounded background behind non-bare editable fields), ExactFieldHost.kt (padding floor on multiline textareas), CanvasPrimitives.kt (toggle/combobox drawing), and engine/core-engine/src/input/controls.rs (toggle press under exact_android_canvas).
6. Web focus fix: confirm web/src/output.rs suppresses only programmatic container outlines (div[tabindex='-1'], header[tabindex='-1'], [data-route-frame]) while preserving WCAG 2.2 AA :focus-visible rings on all interactive controls.
7. Hygiene: zero em dashes (U+2014), zero word-joining en dashes, zero /nix/store references, and truthful tracking of open items (F02 iOS module_link, F03 Android unnamedButtons, F04 Android raw select labels, F05 macOS footer clip, F07/F09 wide 2-pane split).

Output: prioritized findings (HIGH/MEDIUM/LOW) with exact file:line references, concrete minimal fixes, and a clear APPROVE / REQUEST CHANGES verdict.
```
