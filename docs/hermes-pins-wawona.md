# Wawona Hermes lean-sys pins

## Scope 1 (current)

- **Host:** [Wawona/hermes-lean-sys-pins](https://github.com/Wawona/hermes-lean-sys-pins)
- **Tag:** `hermes-vanilla-d412d3bd8512-wawona-1`
- **Default URL:** `https://github.com/Wawona/hermes-lean-sys-pins/releases/download`
- **Trust root:** `vendor/ibex/crates/hermes-lean-sys/build_support.rs` (`RELEASE_TAG`, `PINNED_BUNDLES`)
- **Override:** `HERMES_LEAN_SYS_MIRROR`

### Published targets (scope 1)

| Rust target | Asset |
|-------------|-------|
| `aarch64-apple-darwin` | `hermes-vanilla-aarch64-apple-darwin.tar.gz` |
| `aarch64-apple-ios-sim` / `x86_64-apple-ios` | `hermes-vanilla-universal-apple-ios-simulator.tar.gz` |
| `aarch64-apple-tvos-sim` | `hermes-vanilla-aarch64-apple-tvos-simulator.tar.gz` |
| `aarch64-linux-android` | `hermes-vanilla-aarch64-linux-android.tar.gz` |

### Product-family mapping

| Family | Behavior |
|--------|----------|
| Desktop macOS (arm64) | Host pin above |
| Desktop Linux / Windows / Intel macOS | Publish asset + pin row together (not yet) |
| iOS / iPadOS | Simulator pin above; device when `aarch64-apple-ios` is published |
| tvOS | Simulator pin above; device when published |
| WearOS | Reuse Android aarch64 |
| watchOS | Stub engine (`target_os=watchos`); no pin until scope 2 |
| visionOS | Reuse iOS bake path until scope 2 |
| AsteroidOS | Linux arm when available; else gap |
| Web | N/A (browser JS) |

### Remaining fills (same tag or `wawona-N`)

Produce with Ibex/Hermes producer recipes (not in Exact’s vendored consumer tree), then:

1. Upload asset to `Wawona/hermes-lean-sys-pins`
2. Add `BundlePin` digest in the same Exact commit

Queue: `aarch64-apple-ios`, `aarch64-apple-tvos`, `x86_64-apple-darwin`, `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`, `x86_64-linux-android`.

## Scope 2 (required later)

Real Hermes ports, not pin aliases:

1. **watchOS** — lift stub in `hermes-lean-sys/build.rs` / ibex2; `aarch64-apple-watchos` (+ sim); Watch TypeScript bake (LLP 1126).
2. **visionOS** — dedicated `…-apple-visionos` pins if iOS ABI is insufficient; wire `--visionos` bake.
3. **AsteroidOS** — embedded Linux lean bundle + asteroid host link, or prove Linux pin suffices.

Acceptance per target: `hermes-lean-sys-installer --check --target <triple>` and one TypeScript Exact app bake on that host.
