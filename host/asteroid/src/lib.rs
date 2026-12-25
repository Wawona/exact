//! AsteroidOS host scaffolding for Exact 3.
//!
//! Wraps [`exact_linux`] with AsteroidOS reference wearable defaults (round
//! 240x240 viewport, explicit shape and agent host tag). A native Qt6/QML
//! reference adapter is separate from the still-unlinked product presenter
//! (see `qt/README.md`).

#![deny(unsafe_code)]
#![deny(missing_docs)]

mod geometry;
mod region;

pub mod qt;
pub use geometry::{SafeSpan, WatchShape, WatchViewport};
pub use region::{WatchInsets, WatchOcclusion, WatchRegion};

pub use exact_linux::{
    After, Answer, Calls, Direction, Frame, Held, Host, Http, HttpAnswer, Key, Keyboard, Keys,
    Leave, NativeActionKind, NativeActionModel, NativeActionRequest, NativeActionResult,
    NativeActionRow, NativeActionTarget, NativeSceneIdentity, Painted, Picture, Pictures, Rect,
    Search, TOUCH_SLOP, Typed,
};

/// Default headless viewport for AsteroidOS reference round displays.
pub const DEFAULT_VIEWPORT: (u32, u32) = (240, 240);

/// Agent host identifier emitted for AsteroidOS sessions.
pub const AGENT_HOST: &str = "asteroid";

/// Runtime Contract identity, distinct from desktop Linux.
pub const PLATFORM_ID: &str = "asteroidos";

/// Read explicit headless harness geometry. The untouched harness defaults to
/// the round 240x240 reference. Other dimensions require EXACT_WATCH_SHAPE;
/// an invalid configuration fails before opening the session.
pub fn configured_viewport() -> Result<WatchViewport, &'static str> {
    match (
        std::env::var("EXACT_SIZE"),
        std::env::var("EXACT_WATCH_SHAPE"),
    ) {
        (Ok(size), Ok(shape)) => WatchViewport::parse(&size, &shape),
        (Err(std::env::VarError::NotPresent), Err(std::env::VarError::NotPresent)) => {
            Ok(WatchViewport::default())
        }
        (Err(std::env::VarError::NotPresent), Ok(shape)) => WatchViewport::parse("240x240", &shape),
        (Ok(_), Err(std::env::VarError::NotPresent)) => {
            Err("EXACT_WATCH_SHAPE is required with EXACT_SIZE")
        }
        _ => Err("invalid non-UTF8 watch geometry"),
    }
}

/// Actual Exact session using the reference CPU transport; native QML
/// presentation is a separate, still-unlinked acceptance gate.
pub struct WatchSession<C: Calls = (), H: Http = ()> {
    host: Host<C, H>,
    region: WatchRegion,
}

impl<C: Calls, H: Http> WatchSession<C, H> {
    /// Open the shared plan with AsteroidOS identity before its first revision.
    pub fn boot(
        plan: exact_linux::Plan,
        url: &str,
        calls: C,
        http: H,
        viewport: WatchViewport,
    ) -> Result<Self, String> {
        Self::boot_with_region(plan, url, calls, http, WatchRegion::unobstructed(viewport))
    }

    /// Boot from explicit native shape, hardware obstruction and system
    /// inset metadata. The existing reference renderer is still rectangular;
    /// the region governs input admission and gives a native safe layout seam.
    pub fn boot_with_region(
        plan: exact_linux::Plan,
        url: &str,
        calls: C,
        http: H,
        region: WatchRegion,
    ) -> Result<Self, String> {
        let host = Host::boot_on_platform(
            plan,
            url,
            calls,
            http,
            region.viewport().size(),
            PLATFORM_ID,
        )?;
        Ok(Self { host, region })
    }

    /// Most recent shared plan frame (CPU reference, not native QML).
    pub fn frame(&mut self) -> Result<&Frame, String> {
        self.host.frame()
    }

    /// Read the underlying shared session (e.g. for reference tree inspection).
    pub fn host(&self) -> &Host<C, H> {
        &self.host
    }

    /// Project supported native actions and explicitly unsupported controls
    /// from the actual shared scene, not a duplicate product model.
    pub fn native_actions(&self) -> NativeActionModel {
        self.host.project_native_actions()
    }

    /// Forward typed native control intent after the shared frame has been
    /// presented. Stale, disabled and mismatched targets are rejected.
    pub fn native_action(
        &mut self,
        target: NativeActionTarget,
        request: NativeActionRequest,
    ) -> Result<NativeActionResult, String> {
        self.host.dispatch_native_action(target, request)
    }

    /// Forward the platform's back gesture to the shared route handler.
    pub fn native_back(
        &mut self,
        scene: NativeSceneIdentity,
    ) -> Result<NativeActionResult, String> {
        self.host.dispatch_native_back(scene)
    }

    /// Native device region for physical masking and conservative safe layout.
    pub fn region(&self) -> &WatchRegion {
        &self.region
    }

    /// Begin touch only within the actual physical panel, not clipped corners.
    pub fn touch_down(&mut self, id: i32, x: f32, y: f32) -> bool {
        if !self.region.admits_app_touch(f64::from(x), f64::from(y)) {
            return false;
        }
        self.host.touch_down(id, x, y);
        true
    }

    /// Continue a touch, including drags that leave the visible panel.
    pub fn touch_move(&mut self, id: i32, x: f32, y: f32) -> Result<(), String> {
        if !x.is_finite() || !y.is_finite() {
            self.host.touch_cancel();
            return Err("nonfinite touch movement".into());
        }
        self.host.touch_move(id, x, y)
    }

    /// Release a touch even if it ends outside the physical panel.
    pub fn touch_up(&mut self, id: i32) -> Result<(), String> {
        self.host.touch_up(id)
    }

    /// Cancel active touch on native lifecycle interruption.
    pub fn touch_cancel(&mut self) {
        self.host.touch_cancel()
    }
}
