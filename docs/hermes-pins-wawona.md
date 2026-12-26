# Wawona Hermes lean-sys pins (Exact 3 fork)

Exact 3 uses the pure-Rust `ibex3` VM (`js/ibex`) as its default JavaScript runtime behind `js/api`.
This document tracks Wawona's optional `BytecodeFormat::Hermes` (`js/api/src/hermes.rs`) pin registry for legacy or interoperability targets.

## Pin source

- **Host:** `github.com/Wawona/hermes-lean-sys-pins`
- **Tag:** `hermes-vanilla-d412d3bd8512-wawona-1`
- **Default URL:** `https://github.com/Wawona/hermes-lean-sys-pins/releases/download`
- **Mirror override:** `HERMES_LEAN_SYS_MIRROR`
- **Local directory override:** `HERMES_LEAN_SYS_DIR`
- **Offline flag:** `HERMES_LEAN_SYS_OFFLINE=1`
- **Local cache:** `$CARGO_HOME/hermes-lean-sys/hermes-vanilla-d412d3bd8512-wawona-1`

## Scope 1 (published archives)

| Rust target | Asset | Platform family |
| --- | --- | --- |
| `aarch64-apple-darwin` | `hermes-vanilla-aarch64-apple-darwin.tar.gz` | macOS (Apple Silicon) |
| `aarch64-apple-ios-sim` / `x86_64-apple-ios` | `hermes-vanilla-universal-apple-ios-simulator.tar.gz` | iOS / iPadOS Simulator |
| `aarch64-apple-tvos-sim` | `hermes-vanilla-aarch64-apple-tvos-simulator.tar.gz` | tvOS Simulator |
| `aarch64-linux-android` | `hermes-vanilla-aarch64-linux-android.tar.gz` | Android and Wear OS (`arm64`) |
| `wasm32-unknown-unknown` | N/A | Web uses browser JS directly |

## Scope 2 (required ports, pending archives)

- **watchOS** (`aarch64-apple-watchos`, `aarch64-apple-watchos-sim`): dedicated watchOS Hermes build or keep `ibex3` once Exact 3 watchOS host links.
- **visionOS** (`aarch64-apple-visionos-sim`): currently aliased to the iOS simulator bake path until dedicated visionOS archives are published.
- **AsteroidOS / Linux** (`aarch64-unknown-linux-gnu`, `x86_64-unknown-linux-gnu`): embedded Linux lean archive plus `host/asteroid` Qt/QML shell link.
- **Windows** (`x86_64-pc-windows-msvc`): MSVC archive to pair with `host/windows`.

Do not revive the retired `js/hermes-sys` C++ build inside Exact 3 core builds; prefer `ibex3` by default and consult `exact_js_api::hermes` only when Hermes bytecode compatibility is explicitly needed.
