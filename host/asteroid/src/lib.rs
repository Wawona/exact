//! AsteroidOS host scaffolding for Exact 3.
//!
//! Wraps [`exact_linux`] with AsteroidOS reference wearable defaults (round
//! 240x240 viewport, agent host tag). A Qt6/QML shell that embeds the same
//! painted frame is planned and not linked yet (see `qt/README.md`).

#![deny(unsafe_code)]
#![deny(missing_docs)]

pub mod qt;

pub use exact_linux::{
    After, Answer, Calls, Direction, Frame, Held, Host, Http, HttpAnswer, Key, Keyboard, Keys,
    Leave, Painted, Picture, Pictures, Rect, Search, Typed, TOUCH_SLOP,
};

/// Default headless viewport for AsteroidOS reference round displays.
pub const DEFAULT_VIEWPORT: (u32, u32) = (240, 240);

/// Agent host identifier emitted for AsteroidOS sessions.
pub const AGENT_HOST: &str = "asteroid";

/// Display geometry configuration for an AsteroidOS watch target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WatchViewport {
    /// Width in logical pixels.
    pub width: u32,
    /// Height in logical pixels.
    pub height: u32,
    /// Whether the physical panel is circular (insets/clip safe area apply).
    pub round: bool,
}

impl Default for WatchViewport {
    fn default() -> Self {
        Self {
            width: DEFAULT_VIEWPORT.0,
            height: DEFAULT_VIEWPORT.1,
            round: true,
        }
    }
}

/// Read the requested viewport from `EXACT_SIZE` (`WxH`) or fall back to [`DEFAULT_VIEWPORT`].
pub fn configured_viewport() -> WatchViewport {
    let parsed = std::env::var("EXACT_SIZE").ok().and_then(|raw| {
        let (w, h) = raw.split_once('x')?;
        Some((w.trim().parse::<u32>().ok()?, h.trim().parse::<u32>().ok()?))
    });
    match parsed {
        Some((width, height)) if width > 0 && height > 0 => WatchViewport {
            width,
            height,
            round: width == height,
        },
        _ => WatchViewport::default(),
    }
}
