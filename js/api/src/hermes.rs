//! Wawona Hermes lean-sys pin metadata and local bundle lookup.
//!
//! Exact 3 defaults to the pure-Rust `ibex3` VM (`js/ibex`). This module keeps
//! the Wawona fork's pinned Hermes bundle locations reusable across CLI tools
//! and platform bring-up without reviving the retired `js/hermes-sys` C++ build.

use std::path::PathBuf;

/// Release repository hosting Wawona's pinned Hermes lean-sys archives.
pub const HERMES_RELEASE_HOST: &str = "github.com/Wawona/hermes-lean-sys-pins";

/// Default pinned release tag installed under `$CARGO_HOME/hermes-lean-sys/`.
pub const HERMES_PIN_TAG: &str = "hermes-vanilla-d412d3bd8512-wawona-1";

/// Default archive download base URL (override with [`HERMES_MIRROR_ENV`]).
pub const HERMES_RELEASE_BASE: &str =
    "https://github.com/Wawona/hermes-lean-sys-pins/releases/download";

/// Environment variable overriding [`HERMES_RELEASE_BASE`].
pub const HERMES_MIRROR_ENV: &str = "HERMES_LEAN_SYS_MIRROR";

/// Environment variable pointing directly at a pre-installed Hermes bundle directory.
pub const HERMES_DIR_ENV: &str = "HERMES_LEAN_SYS_DIR";

/// Environment variable keeping builds offline (never download Hermes during build).
pub const HERMES_OFFLINE_ENV: &str = "HERMES_LEAN_SYS_OFFLINE";

/// Platform readiness classification for Wawona's Hermes lean-sys pins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HermesPinSupport {
    /// Pinned archive published for Scope 1.
    Published,
    /// Reuses an existing Scope 1 pin until a dedicated Scope 2 archive is built.
    Alias(&'static str),
    /// Requires a dedicated Scope 2 port (no archive published yet).
    PendingPort,
    /// Host uses browser JavaScript directly and needs no Hermes bundle.
    NotApplicable,
}

/// One Rust target triple entry in Wawona's Hermes lean-sys pin table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HermesTargetPin {
    /// Rust target triple.
    pub triple: &'static str,
    /// Archive asset name under [`HERMES_RELEASE_BASE`]/[`HERMES_PIN_TAG`].
    pub asset: Option<&'static str>,
    /// Current readiness state.
    pub support: HermesPinSupport,
}

/// Canonical Scope 1 + Scope 2 target table matching `docs/hermes-pins-wawona.md`.
pub const SUPPORTED_HERMES_TARGETS: &[HermesTargetPin] = &[
    HermesTargetPin {
        triple: "aarch64-apple-darwin",
        asset: Some("hermes-vanilla-aarch64-apple-darwin.tar.gz"),
        support: HermesPinSupport::Published,
    },
    HermesTargetPin {
        triple: "aarch64-apple-ios-sim",
        asset: Some("hermes-vanilla-universal-apple-ios-simulator.tar.gz"),
        support: HermesPinSupport::Published,
    },
    HermesTargetPin {
        triple: "x86_64-apple-ios",
        asset: Some("hermes-vanilla-universal-apple-ios-simulator.tar.gz"),
        support: HermesPinSupport::Published,
    },
    HermesTargetPin {
        triple: "aarch64-apple-tvos-sim",
        asset: Some("hermes-vanilla-aarch64-apple-tvos-simulator.tar.gz"),
        support: HermesPinSupport::Published,
    },
    HermesTargetPin {
        triple: "aarch64-linux-android",
        asset: Some("hermes-vanilla-aarch64-linux-android.tar.gz"),
        support: HermesPinSupport::Published,
    },
    HermesTargetPin {
        triple: "aarch64-apple-watchos-sim",
        asset: None,
        support: HermesPinSupport::PendingPort,
    },
    HermesTargetPin {
        triple: "aarch64-apple-watchos",
        asset: None,
        support: HermesPinSupport::PendingPort,
    },
    HermesTargetPin {
        triple: "aarch64-apple-visionos-sim",
        asset: None,
        support: HermesPinSupport::Alias("aarch64-apple-ios-sim"),
    },
    HermesTargetPin {
        triple: "aarch64-unknown-linux-gnu",
        asset: None,
        support: HermesPinSupport::PendingPort,
    },
    HermesTargetPin {
        triple: "x86_64-unknown-linux-gnu",
        asset: None,
        support: HermesPinSupport::PendingPort,
    },
    HermesTargetPin {
        triple: "x86_64-pc-windows-msvc",
        asset: None,
        support: HermesPinSupport::PendingPort,
    },
    HermesTargetPin {
        triple: "wasm32-unknown-unknown",
        asset: None,
        support: HermesPinSupport::NotApplicable,
    },
];

/// Return the pin record for `triple`, if listed.
pub fn hermes_target_pin(triple: &str) -> Option<&'static HermesTargetPin> {
    SUPPORTED_HERMES_TARGETS
        .iter()
        .find(|entry| entry.triple == triple)
}

/// Locate a pre-installed Hermes lean-sys bundle directory without touching the network.
///
/// Resolution order:
/// 1. `HERMES_LEAN_SYS_DIR` if set and pointing to an existing directory.
/// 2. `$CARGO_HOME/hermes-lean-sys/<HERMES_PIN_TAG>`.
/// 3. `$HOME/.cargo/hermes-lean-sys/<HERMES_PIN_TAG>`.
pub fn resolve_hermes_bundle_dir() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var(HERMES_DIR_ENV) {
        let path = PathBuf::from(explicit);
        if path.is_dir() {
            return Some(path);
        }
    }
    if let Ok(cargo_home) = std::env::var("CARGO_HOME") {
        let candidate = PathBuf::from(cargo_home)
            .join("hermes-lean-sys")
            .join(HERMES_PIN_TAG);
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let candidate = PathBuf::from(home)
            .join(".cargo")
            .join("hermes-lean-sys")
            .join(HERMES_PIN_TAG);
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    None
}
