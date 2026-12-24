//! Qt6/QML presenter boundary (not wired into binaries yet).
//!
//! AsteroidOS ships a Qt6/QML Wayland shell. The first runnable path uses the
//! headless CPU presenter from `exact-linux`; the QML shell loads the same
//! painted buffer once the AsteroidOS SDK sysroot is available.

/// Presenter integration status for tooling and docs.
pub const PRESENTER: &str = "planned";
