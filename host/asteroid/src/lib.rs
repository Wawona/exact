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
mod chrome;
mod adaptive_metrics;
mod band_calls;
mod swipe;
mod scroll;
mod native_scroll_epoch;
mod pager;
#[cfg(all(feature = "native-views", exact_native))]
mod native_views;
#[cfg(all(feature = "native-views", exact_native))]
pub use native_views::{NativeViewRegistry,NativeViewMount};
pub use pager::NativePageIndicator;
pub use scroll::{NativeScrollRow, NativeScrollScene, NativeScrollTarget};
pub use native_scroll_epoch::{NativeScrollPresentation,NativeScrollMotion,NativeScrollOrigin,NativeScrollMotionStats};
pub use swipe::{NativeSwipePoint, NativeSwipeTarget};
pub use band_calls::WatchBandCalls;

pub mod qt;
pub use geometry::{SafeSpan, WatchShape, WatchViewport};
pub use region::{BandPreference, ControlBand, WatchInsets, WatchOcclusion, WatchRegion};
pub use chrome::{NativeChromeBands,NativeChromeRect,NativeChromeRequest};
pub use adaptive_metrics::NativeStockAdaptiveMetrics;

/// Reusable native host text-measurement input and result vocabulary.
pub use exact_linux::{NativeAxisOffer,NativeTextMeasurement,NativeResolvedTextStyle,NativeTextPlatform,NativeTextMetrics};

/// Shared reference paint semantics used to project native Qt captions.
pub use exact_linux::paint as reference_paint;

pub use exact_linux::{
    After, Answer, Calls, Direction, Frame, Held, Host, Http, HttpAnswer, Key, Keyboard, Keys,
    Leave, NativeActionKind, NativeActionModel, NativeActionRequest, NativeActionResult,
    NativeActionRow, NativeActionTarget, NativeListItem, NativeListModel, NativeSceneIdentity,
    Painted, Picture, Pictures, Rect, Search, Typed, TOUCH_SLOP,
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

/// One passive authored label inside a native action. Geometry is supplied
/// by the shared layout walk; the native control retains one semantic action.
#[derive(Clone, Debug)]
pub struct NativeCaptionRun {
    /// Shared stable label node.
    pub node: u32,
    /// Label's actual shared layout rectangle (absolute logical coordinates).
    pub rect: Rect,
    /// Authored text.
    pub text: String,
    /// Authored font size, or native toolkit default when absent.
    pub font_size: Option<f32>,
    /// Actual resolved text ink in RGBA order, if authored.
    pub ink: Option<u32>,
    /// Authored alignment, when present.
    pub alignment: Option<u32>,
}

/// Actual Exact session using the reference CPU transport; native QML
/// presentation is a separate, still-unlinked acceptance gate.
pub struct WatchSession<C: Calls = (), H: Http = ()> {
    host: Host<C, H>,
    region: WatchRegion,
    pending_native_list: Option<(NativeSceneIdentity, Painted)>,
    #[cfg(all(feature = "native-views", exact_native))]
    pending_native_view_receipts: bool,
    pending_scroll_guard: Option<scroll::ScrollGuard>,
    presented_scroll_guard: Option<scroll::ScrollGuard>,
    native_symbol_minima:Vec<exact_linux::NativeMinimumBinding>,
    native_adaptive_metrics:Option<NativeStockAdaptiveMetrics>,
    native_adaptive_metric_generation:u64,
    native_adaptive_metric_applied:u64,
    native_adaptive_metric_scene:Option<NativeSceneIdentity>,
    native_adaptive_metric_leases:Vec<exact_linux::NativeAdaptiveMetricBinding>,
    native_contour_enabled:bool,
    native_contour_prepared:bool,
    native_contour_leases:Vec<scroll::ContourLease>,
    native_passive_shape:Option<scroll::NativePassiveShapeState>,
    native_scroll_epoch:Option<native_scroll_epoch::NativeScrollEpochState>,
    band_region: Option<std::rc::Rc<std::cell::RefCell<WatchRegion>>>,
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
        Ok(Self {
            host,
            region,
            pending_native_list: None,
            #[cfg(all(feature = "native-views", exact_native))]
            pending_native_view_receipts: false,
            pending_scroll_guard: None,
            presented_scroll_guard: None,
            native_symbol_minima:Vec::new(),
            native_adaptive_metrics:None,
            native_adaptive_metric_generation:0,
            native_adaptive_metric_applied:0,
            native_adaptive_metric_scene:None,
            native_adaptive_metric_leases:Vec::new(),
            native_contour_enabled:false,
            native_contour_prepared:false,
            native_contour_leases:Vec::new(),
            native_passive_shape:None,
            native_scroll_epoch:None,
            band_region: None,
        })
    }

    /// Boot an explicitly safe-area-aware Contract. The host receives the
    /// actual viewport and conservative content insets before its first
    /// presented frame. Contracts must consume the standard safe-area env
    /// values; a rectangular reference app is not implicitly watch-compatible.
    pub fn boot_safe(
        plan: exact_linux::Plan,
        url: &str,
        calls: C,
        http: H,
        region: WatchRegion,
        min_control_size: (u32, u32),
    ) -> Result<Self, String> {
        Self::boot_safe_with_drawn_bars(plan, url, calls, http, region, min_control_size, false)
    }

    fn boot_safe_with_drawn_bars(
        plan: exact_linux::Plan,
        url: &str,
        calls: C,
        http: H,
        region: WatchRegion,
        min_control_size: (u32, u32),
        drawn_bars: bool,
    ) -> Result<Self, String> {
        Self::boot_safe_with_measure(plan,url,calls,http,region,min_control_size,drawn_bars,
            Box::new(exact_linux::font::Measurer))
    }

    fn boot_safe_with_measure(
        plan: exact_linux::Plan, url:&str,calls:C,http:H,region:WatchRegion,
        min_control_size:(u32,u32),drawn_bars:bool,platform:Box<dyn NativeTextPlatform>,
    )->Result<Self,String>{
        let insets = region
            .rectangular_content_insets(min_control_size.0, min_control_size.1)
            .ok_or("no content region admits the native control size")?;
        let host = Host::boot_on_platform_safe_with_measure(
            plan,
            url,
            calls,
            http,
            region.viewport().size(),
            PLATFORM_ID,
            [
                insets.top as f32,
                insets.right as f32,
                insets.bottom as f32,
                insets.left as f32,
            ],
            drawn_bars, platform,
        )?;
        let mut session = Self {
            host,
            region,
            pending_native_list: None,
            #[cfg(all(feature = "native-views", exact_native))]
            pending_native_view_receipts: false,
            pending_scroll_guard: None,
            presented_scroll_guard: None,
            native_symbol_minima:Vec::new(),
            native_adaptive_metrics:None,
            native_adaptive_metric_generation:0,
            native_adaptive_metric_applied:0,
            native_adaptive_metric_scene:None,
            native_adaptive_metric_leases:Vec::new(),
            native_contour_enabled:false,
            native_contour_prepared:false,
            native_contour_leases:Vec::new(),
            native_passive_shape:None,
            native_scroll_epoch:None,
            band_region: None,
        };
        session.frame_safe()?;
        Ok(session)
    }

    /// Boot a Contract whose Rust sources consume native control bands.
    pub fn boot_banded(
        plan: exact_linux::Plan, url: &str, calls: C, http: H,
        region: WatchRegion, min_control_size: (u32, u32),
    ) -> Result<WatchSession<WatchBandCalls<C>, H>, String> {
        Self::boot_banded_with_bars(plan, url, calls, http, region, min_control_size, false)
    }

    /// Native QML mounts the authored header controls itself; there is no
    /// second native toolbar covering them. Keep those rows in shared layout
    /// and their actual measured geometry in the projected native scene.
    pub fn boot_native_banded(
        plan: exact_linux::Plan, url: &str, calls: C, http: H,
        region: WatchRegion, min_control_size: (u32, u32),
    ) -> Result<WatchSession<WatchBandCalls<C>, H>, String> {
        Self::boot_banded_with_bars(plan, url, calls, http, region, min_control_size, true)
    }

    /// Native QML session with stock toolkit typography measured before the
    /// first shared Rust layout. The caller must refuse failed native receipts;
    /// ordinary headless references retain their independent bitmap metrics.
    pub fn boot_native_banded_measured(
        plan:exact_linux::Plan,url:&str,calls:C,http:H,region:WatchRegion,
        min_control_size:(u32,u32),platform:Box<dyn NativeTextPlatform>,
    )->Result<WatchSession<WatchBandCalls<C>,H>,String>{
        let shared=std::rc::Rc::new(std::cell::RefCell::new(region.clone()));
        let calls=WatchBandCalls::new(calls,shared.clone());
        let mut session=WatchSession::boot_safe_with_measure(plan,url,calls,http,region,min_control_size,true,platform)?;
        session.band_region=Some(shared);
        Ok(session)
    }

    fn boot_banded_with_bars(
        plan: exact_linux::Plan, url: &str, calls: C, http: H,
        region: WatchRegion, min_control_size: (u32, u32), drawn_bars: bool,
    ) -> Result<WatchSession<WatchBandCalls<C>, H>, String> {
        let shared = std::rc::Rc::new(std::cell::RefCell::new(region.clone()));
        let mut session = WatchSession::boot_safe_with_drawn_bars(plan, url, WatchBandCalls::new(calls, shared.clone()), http, region, min_control_size, drawn_bars)?;
        session.band_region = Some(shared);
        Ok(session)
    }

    /// Update actual watch geometry and layout in place, preserving the
    /// shared plan's state. Refuse if no usable safe rectangle exists.
    pub fn resize_safe(
        &mut self,
        region: WatchRegion,
        min_control_size: (u32, u32),
    ) -> Result<(), String> {
        if self.pending_native_list.is_some()&&self.native_scroll_epoch.is_none() {
            return Err("native list frame pending".into());
        }
        let insets = region
            .rectangular_content_insets(min_control_size.0, min_control_size.1)
            .ok_or("no content region admits the native control size")?;
        self.retire_native_scroll_context()?;
        self.clear_native_stock_adaptive_metrics()?;
        if let Some(shared) = &self.band_region { *shared.borrow_mut() = region.clone(); }
        self.host.resize_with_safe_area(
            region.viewport().size(),
            [
                insets.top as f32,
                insets.right as f32,
                insets.bottom as f32,
                insets.left as f32,
            ],
        )?;
        self.region = region;
        if self.band_region.is_some() { self.host.refresh_native_sources(&["watchControlBands", "watchPreferredControlBands", "watchNativeChromeBands"])?; }
        self.frame_safe()?;
        Ok(())
    }

    /// Most recent shared plan frame (CPU reference, not native QML).
    pub fn frame(&mut self) -> Result<&Frame, String> {
        self.retire_native_scroll_context()?;
        if self.pending_native_list.is_some() {
            return Err("native list frame pending".into());
        }
        self.revoke_native_passive_shape()?;
        self.presented_scroll_guard=None;
        self.host.frame()
    }

    /// Present the shared CPU reference only if every visible hit target is
    /// contained in the native touch-safe region. Passive text/vector fidelity
    /// remains a separate visual gate. This is deliberately opt-in: unchanged
    /// rectangular demos can be captured as stress references without promotion.
    pub fn frame_safe(&mut self) -> Result<&Frame, String> {
        self.retire_native_scroll_context()?;
        if self.pending_native_list.is_some() {
            return Err("native list frame pending".into());
        }
        self.revoke_native_passive_shape()?;
        self.presented_scroll_guard=None;
        self.host.frame()?;
        let painted = self.host.presented().ok_or("no reference frame")?;
        for control in &painted.controls {
            if control.pointer_ignored {
                continue;
            }
            let rect = control.rect.intersect(control.clip);
            if rect.is_empty() {
                continue;
            }
            let (w, h) = self.region.viewport().size();
            if rect.x < 0 || rect.y < 0 || rect.x + rect.w > w as i32 || rect.y + rect.h > h as i32
            {
                return Err(format!("control {} outside watch bounds", control.node));
            }
            let safe = self
                .region
                .safe_spans(rect.y as u32, (rect.y + rect.h) as u32, 0);
            if !safe
                .iter()
                .any(|span| span.left <= rect.x as u32 && span.right >= (rect.x + rect.w) as u32)
            {
                return Err(format!(
                    "control {} outside native safe region",
                    control.node
                ));
            }
        }
        Ok(&painted.frame)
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

    /// Ordered stock label/action projection for the paired-app native list
    /// reference. No second app model or copied label state.
    pub fn native_list(&self) -> NativeListModel {
        self.host.project_native_list()
    }

    /// Stage a simple stock-list native presentation. Keep the existing
    /// shared reference geometry for interaction guards but do not deliver
    /// a CPU texture to QML. Native frame-swapped acknowledgement is required
    /// before control intent from this scene can be dispatched.
    pub fn stage_native_list(&mut self) -> Result<NativeListModel, String> {
        if self.native_scroll_epoch.is_some(){
            return Err("native scroll epoch trial does not admit unversioned list routes".into());
        }
        if self.pending_native_list.is_some() {
            return Err("native list frame already pending".into());
        }
        self.revoke_native_passive_shape()?;
        self.clear_native_contour()?;
        self.clear_adaptive_metric_layout()?;
        let model = self.host.project_native_list();
        if model.items.iter().any(|item| {
            matches!(
                item,
                NativeListItem::Unsupported { .. }
                    | NativeListItem::Action(NativeActionRow {
                        kind: NativeActionKind::Unsupported { .. },
                        ..
                    })
            )
        }) {
            return Err("unsupported native list content".into());
        }
        let staged = self.host.stage();
        self.host.hold_presentation();
        self.pending_scroll_guard = None;
        self.pending_native_list = Some((model.scene, staged));
        Ok(model)
    }

    /// Stage a finite, static grid of native command keys and passive labels.
    /// Rectangles come from the actual shared layout walk, not a second UI
    /// model. Refuse clipped, overlapping, inaccessible or unsupported cells.
    pub fn stage_native_grid(&mut self) -> Result<(NativeListModel, Vec<Rect>), String> {
        self.stage_native_grid_with_paint().map(|(model, rects, _)| (model, rects))
    }

    /// Native grid geometry plus passive solid authored background rectangles.
    /// Visual paint remains distinct from interaction hit targets.
    pub fn stage_native_grid_with_paint(&mut self)
        -> Result<(NativeListModel, Vec<Rect>, Vec<(Rect, u32)>), String> {
        self.stage_native_grid_scene().map(|(model, rects, paint, _)| (model, rects, paint))
    }

    /// Stage native actions, background geometry and multi-label captions in
    /// one shared layout walk. Single-label actions continue to use the
    /// normal platform-native caption style.
    pub fn stage_native_grid_scene(&mut self)
        -> Result<(NativeListModel, Vec<Rect>, Vec<(Rect, u32)>,
            std::collections::HashMap<u32, Vec<NativeCaptionRun>>), String> {
        self.stage_native_grid_internal(
            #[cfg(all(feature = "native-views", exact_native))]
            None)
    }
    /// Explicit configured native view provider admission. Unregistered
    /// children remain refusals; actual toolkit mounted receipts are required.
    #[cfg(all(feature = "native-views", exact_native))]
    pub fn stage_native_grid_with_views(&mut self,registry:&mut NativeViewRegistry)
        -> Result<(NativeListModel, Vec<Rect>, Vec<(Rect,u32)>,
            std::collections::HashMap<u32,Vec<NativeCaptionRun>>),String>{
        self.stage_native_grid_internal(Some(registry))
    }
    fn stage_native_grid_internal(&mut self,
        #[cfg(all(feature = "native-views", exact_native))]
        mut registry:Option<&mut NativeViewRegistry>)
        -> Result<(NativeListModel, Vec<Rect>, Vec<(Rect,u32)>,
            std::collections::HashMap<u32,Vec<NativeCaptionRun>>),String>{
        #[cfg(all(feature = "native-views", exact_native))]
        let mut mounts=Vec::new();
        if self.native_scroll_epoch.is_some(){
            return Err("native scroll epoch trial does not admit unversioned grid routes".into());
        }
        if self.pending_native_list.is_some() {
            return Err("native grid frame already pending".into());
        }
        self.revoke_native_passive_shape()?;
        self.clear_native_contour()?;
        self.clear_adaptive_metric_layout()?;
        let model = self.host.project_native_list();
        let mut boxes = std::collections::HashMap::new();
        let mut visual_boxes = Vec::new();
        let staged = self.host.stage_with(|node, _, rect| {
            boxes.insert(node, rect);
            visual_boxes.push((node, rect));
            false
        });
        if !staged.scrollers.is_empty() {
            return Err("native grid does not admit a scrolling layout".into());
        }
        let (width, height) = self.region.viewport().size();
        let mut rects: Vec<Rect> = Vec::with_capacity(model.items.len());
        for item in &model.items {
            let (node, is_action) = match item {
                NativeListItem::Text { node, .. } => (*node, false),
                NativeListItem::Action(row) if matches!(row.kind, NativeActionKind::Command) => {
                    (row.target.node, true)
                }
                #[cfg(all(feature = "native-views", exact_native))]
                NativeListItem::Action(row) if registry.is_some() && matches!(row.kind,NativeActionKind::Unsupported{..}) => {
                    let provider=registry.as_ref().ok_or("native view provider not registered")?;
                    let binding=self.host.native_view_binding(row.target)?;
                    if !provider.admits(&binding){return Err(format!("unregistered native view {}",binding.tag));}
                    let rect=*boxes.get(&row.target.node).ok_or("missing native view layout")?;
                    mounts.push(NativeViewMount{binding,rect});
                    (row.target.node,false)
                }
                _ => return Err("unsupported native grid content".into()),
            };
            let rect = *boxes.get(&node).ok_or("missing native layout cell")?;
            if rect.is_empty()
                || rect.x < 0
                || rect.y < 0
                || rect.x + rect.w > width as i32
                || rect.y + rect.h > height as i32
                || !self
                    .region
                    .safe_spans(rect.y as u32, (rect.y + rect.h) as u32, 0)
                    .iter()
                    .any(|s| s.left <= rect.x as u32 && s.right >= (rect.x + rect.w) as u32)
            {
                return Err(format!("native grid cell {node} outside safe region"));
            }
            if is_action
                && (rect.w < 40
                    || rect.h < 32
                    || !staged.controls.iter().any(|control| {
                        control.node == node
                            && control.rect == rect
                            && !control.pointer_ignored
                            && control.rect.intersect(control.clip) == rect
                    }))
            {
                return Err(format!("native grid key {node} is undersized or clipped"));
            }
            if rects
                .iter()
                .any(|previous| !rect.intersect(*previous).is_empty())
            {
                return Err(format!("native grid cell {node} overlaps earlier cell"));
            }
            rects.push(rect);
        }
        if !model
            .items
            .iter()
            .any(|item| matches!(item, NativeListItem::Action(_)))
        {
            return Err("native grid requires command keys".into());
        }
        let mut caption_runs = std::collections::HashMap::new();
        let snapshot = self.host.snapshot();
        for (item, owner_rect) in model.items.iter().zip(&rects) {
            let NativeListItem::Action(action) = item else { continue };
            let Some(owner) = snapshot.item(action.target.node) else { continue };
            let mut stack = owner.children.iter().rev().copied().collect::<Vec<_>>();
            let mut labels = Vec::new();
            let mut has_image=false;
            while let Some(node) = stack.pop() {
                has_image |= self.host.companion().nodes.get(&node).is_some_and(|m|m.image_source.is_some());
                let Some(part) = snapshot.item(node) else { continue };
                if !part.children.is_empty() {
                    stack.extend(part.children.iter().rev().copied());
                    continue;
                }
                let text = exact_linux::paint::label(snapshot, node);
                if !text.is_empty() {
                    labels.push((node, text));
                }
            }
            if labels.is_empty() || (labels.len()<2 && !has_image) { continue; }
            let mut runs = Vec::with_capacity(labels.len());
            for (node, text) in labels {
                let rect = if let Some(r)=boxes.get(&node){*r}else{
                    let (ox,oy,_,_)=snapshot.window_frame(action.target.node).ok_or("missing shared caption owner geometry")?;
                    let (x,y,w,h)=snapshot.window_frame(node).ok_or("missing shared caption geometry")?;
                    let local=Rect::snap(x-ox,y-oy,w,h);
                    Rect{x:owner_rect.x+local.x,y:owner_rect.y+local.y,w:local.w,h:local.h}
                };
                if rect.is_empty() || rect.intersect(*owner_rect) != rect {
                    return Err(format!("composite native caption {node} outside its control"));
                }
                runs.push(NativeCaptionRun {
                    node, rect, text,
                    font_size: exact_linux::paint::label_font_size(snapshot,node),
                    ink: self.host.palette_at(node).text_ink(snapshot,node),
                    alignment: exact_linux::paint::label_alignment(snapshot,node),
                });
            }
            caption_runs.insert(action.target.node, runs);
        }
        let paint = visual_boxes.into_iter().filter_map(|(node, rect)| {
            if rect.is_empty() || model.items.iter().any(|item| match item {
                NativeListItem::Text { node: id, .. } => *id == node,
                NativeListItem::Action(row) => row.target.node == node,
                _ => false,
            }) { return None; }
            let background = self.host.palette_at(node)
                .box_paint(self.host.snapshot(), node)?.background_light;
            (background & 255 == 255).then_some((rect, background))
        }).collect();
        #[cfg(all(feature = "native-views", exact_native))]
        if let Some(registry)=registry.as_mut(){registry.stage(model.scene,mounts)?;self.pending_native_view_receipts=true;}
        self.host.hold_presentation();
        self.pending_scroll_guard = None;
        self.pending_native_list = Some((model.scene, staged));
        Ok((model, rects, paint, caption_runs))
    }

    /// Complete the native reference presentation only for its exact scene.
    /// Stale tokens leave the current pending native frame untouched.
    pub fn acknowledge_native_list(&mut self, token: NativeSceneIdentity) -> Result<(), String> {
        if self.native_scroll_epoch.is_some(){return Err("native scroll presentation epoch required".into());}
        #[cfg(all(feature = "native-views", exact_native))]
        if self.pending_native_view_receipts{return Err("native view receipts required".into());}
        self.finish_native_presentation(token)
    }
    fn finish_native_presentation(&mut self,token:NativeSceneIdentity)->Result<(),String>{
        if !self
            .pending_native_list
            .as_ref()
            .is_some_and(|(scene, _)| *scene == token)
        {
            return Err("stale native list presentation".into());
        }
        let (_, staged) = self
            .pending_native_list
            .take()
            .expect("validated pending native list");
        self.host.present(staged)?;
        #[cfg(all(feature = "native-views", exact_native))]
        {self.pending_native_view_receipts=false;}
        self.presented_scroll_guard=self.pending_scroll_guard.take();
        Ok(())
    }

    /// Acknowledge a native child scene only after each actual toolkit mount.
    #[cfg(all(feature = "native-views", exact_native))]
    pub fn acknowledge_native_views(&mut self,registry:&mut NativeViewRegistry,scene:NativeSceneIdentity,actual:&[(u32,u32)])->Result<(),String>{
        if self.native_scroll_epoch.is_some(){return Err("native child epoch receipts not admitted by scroll trial".into());}
        if !self.pending_native_view_receipts{return Err("no native view frame pending".into());}
        registry.validate_mounts(scene,actual)?;
        self.finish_native_presentation(scene)?;
        registry.acknowledge(scene,actual)
    }

    /// Deliver an app-owned native child event through the actual shown lease.
    #[cfg(all(feature = "native-views", exact_native))]
    pub fn native_view_event(&mut self,registry:&NativeViewRegistry,target:NativeActionTarget,name:&str,args:Vec<serde_json::Value>)->Result<NativeActionResult,String>{
        if self.native_scroll_epoch.is_some()||self.pending_native_list.is_some(){return Ok(NativeActionResult::RejectedStale);}
        let verdict=registry.authorize(target);
        if verdict!=NativeActionResult::Applied{return Ok(verdict);}
        self.host.dispatch_native_view_event(target,name,args)
    }

    /// Apply the actual toolkit appearance before staging a native frame.
    /// The core palette resolves semantic text/fill roles for all apps.
    pub fn set_native_dark(&mut self,dark:bool)->Result<(),String>{
        self.retire_native_scroll_context()?;
        if self.pending_native_list.is_some(){return Err("native frame already pending".into());}
        self.host.set_dark(dark);
        Ok(())
    }

    /// Lend the native host's monotonic millisecond clock exactly once.
    pub fn lend_clock(&mut self, now_ms: Box<dyn FnMut() -> f64>) -> Result<(), String> {
        self.host.lend_clock(now_ms)
    }

    /// Next shared plan timer deadline, or None when the app needs no wake.
    /// The native host may sleep until this deadline rather than polling.
    pub fn deadline(&mut self) -> Option<f64> {
        self.host.deadline()
    }

    /// Deliver a due shared plan timer from the host's clock.
    pub fn wake(&mut self, now_ms: f64) -> Result<(), String> {
        if !now_ms.is_finite() {
            return Err("nonfinite native clock".into());
        }
        self.host.wake(now_ms)?;
        if self.native_scroll_epoch.is_some()&&self.host.stale(){self.retire_native_scroll_context()?;}
        Ok(())
    }

    /// Forward typed native control intent after the shared frame has been
    /// presented. Stale, disabled and mismatched targets are rejected.
    pub fn native_action(
        &mut self,
        target: NativeActionTarget,
        request: NativeActionRequest,
    ) -> Result<NativeActionResult, String> {
        if self.native_scroll_epoch.is_some()||self.pending_native_list.is_some(){return Ok(NativeActionResult::RejectedStale);}
        if let Some(guard)=&self.presented_scroll_guard {
            if target.scene==guard.scene && !guard.visible.contains(&target.node) {
                return Ok(NativeActionResult::RejectedUnavailable);
            }
        }
        self.host.dispatch_native_action(target, request)
    }

    /// Forward the platform's back gesture to the shared route handler.
    pub fn native_back(
        &mut self,
        scene: NativeSceneIdentity,
    ) -> Result<NativeActionResult, String> {
        if self.native_scroll_epoch.is_some(){return Ok(NativeActionResult::RejectedStale);}
        self.host.dispatch_native_back(scene)
    }

    /// Native device region for physical masking and conservative safe layout.
    pub fn region(&self) -> &WatchRegion {
        &self.region
    }

    /// Begin touch only within the actual physical panel, not clipped corners.
    pub fn touch_down(&mut self, id: i32, x: f32, y: f32) -> bool {
        if self.native_scroll_epoch.is_some()||!self.region.admits_app_touch(f64::from(x), f64::from(y)) {
            return false;
        }
        self.host.touch_down(id, x, y);
        true
    }

    /// Continue a touch, including drags that leave the visible panel.
    pub fn touch_move(&mut self, id: i32, x: f32, y: f32) -> Result<(), String> {
        if self.native_scroll_epoch.is_some(){return Err("unversioned native touch refused".into());}
        if !x.is_finite() || !y.is_finite() {
            self.host.touch_cancel();
            return Err("nonfinite touch movement".into());
        }
        self.host.touch_move(id, x, y)
    }

    /// Release a touch even if it ends outside the physical panel.
    pub fn touch_up(&mut self, id: i32) -> Result<(), String> {
        if self.native_scroll_epoch.is_some(){return Err("unversioned native touch refused".into());}
        self.host.touch_up(id)
    }

    /// Cancel active touch on native lifecycle interruption.
    pub fn touch_cancel(&mut self) {
        if self.native_scroll_epoch.is_some(){return;}
        self.host.touch_cancel()
    }
}

#[cfg(test)]
mod safe_layout_tests {
    use super::*;

    // This fixture deliberately consumes the existing standard safe-area
    // environment. Unchanged desktop demos remain separate stress tests.
    const FIXTURE: &str = r##"component App:
  state status = "Ready"
  action activate:
    status = "Connected"
  view:
    column width="100%" height="100%" box-sizing="border-box" padding-top="env(safe-area-inset-top)" padding-right="env(safe-area-inset-right)" padding-bottom="env(safe-area-inset-bottom)" padding-left="env(safe-area-inset-left)" background-color="#101820":
      column gap=4 width="100%":
        text status testId="status" color="#ffffff" font-size=14
        button press=activate testId="activate" width="100%" height=38 background-color="#3276a8":
          text "Connect" color="#ffffff"
"##;

    fn fixture_regions() -> Vec<(&'static str, WatchRegion)> {
        vec![
            ("round", WatchRegion::unobstructed(WatchViewport::default())),
            (
                "flat-tire",
                WatchRegion::unobstructed(WatchViewport::parse("320x290", "flat-tire:30").unwrap()),
            ),
            (
                "central-hole",
                WatchRegion::new(
                    WatchViewport::parse("320x320", "round").unwrap(),
                    WatchInsets::default(),
                    vec![WatchOcclusion::Circle {
                        x: 160,
                        y: 160,
                        radius: 18,
                    }],
                )
                .unwrap(),
            ),
            (
                "square",
                WatchRegion::unobstructed(WatchViewport::parse("240x240", "square").unwrap()),
            ),
        ]
    }

    fn check_control(session: &mut WatchSession) -> (f32, f32) {
        session.frame_safe().unwrap();
        let host = session.host();
        let id = host.find("activate").unwrap();
        let control = host
            .presented()
            .unwrap()
            .controls
            .iter()
            .find(|c| c.node == id)
            .unwrap();
        let rect = control.rect;
        assert!(rect.w >= 40 && rect.h >= 32, "control shrunk: {rect:?}");
        for y in rect.y..rect.y + rect.h {
            for x in rect.x..rect.x + rect.w {
                assert!(
                    session
                        .region()
                        .admits_app_touch(x as f64 + 0.5, y as f64 + 0.5),
                    "unsafe hit target {rect:?} at {x},{y}"
                );
            }
        }
        ((rect.x + rect.w / 2) as f32, (rect.y + rect.h / 2) as f32)
    }
    #[test]
    fn safe_contract_reflows_and_retains_state_across_shapes() {
        let mut regions = fixture_regions().into_iter();
        let (_, first) = regions.next().unwrap();
        let mut session = WatchSession::boot_safe(
            contract::compile(FIXTURE).unwrap(),
            "/",
            (),
            (),
            first,
            (40, 32),
        )
        .unwrap();
        let center = check_control(&mut session);
        assert!(!session.touch_down(1, 0., 0.));
        assert!(session.touch_down(2, center.0, center.1));
        session.touch_up(2).unwrap();
        session.frame().unwrap();
        assert_eq!(session.host().text("status").as_deref(), Some("Connected"));
        for (_, region) in regions {
            session.resize_safe(region, (40, 32)).unwrap();
            check_control(&mut session);
            assert_eq!(session.host().text("status").as_deref(), Some("Connected"));
        }
    }

    #[test]
    fn unsafe_unadapted_contract_refuses_safe_boot() {
        let source = r#"component App:
  state count = 0
  action add:
    count = count + 1
  view:
    column width="100%" height="100%":
      button press=add width="100%" height=40:
        text count
"#;
        let result = WatchSession::boot_safe(
            contract::compile(source).unwrap(),
            "/",
            (),
            (),
            WatchRegion::unobstructed(WatchViewport::default()),
            (40, 32),
        );
        assert!(matches!(result, Err(e) if e.contains("outside native safe region")));
    }

    #[test]
    fn all_rectangular_safe_contents_are_touch_safe_and_refuse_too_large_controls() {
        for (_, region) in fixture_regions() {
            let rect = region.rectangular_content_insets(40, 32).unwrap();
            let (w, h) = region.viewport().size();
            for y in rect.top..h - rect.bottom {
                for x in rect.left..w - rect.right {
                    assert!(region.admits_app_touch(f64::from(x) + 0.5, f64::from(y) + 0.5));
                }
            }
            assert!(region.rectangular_content_insets(w + 1, h + 1).is_none());
        }
    }

    #[test]
    #[ignore = "actual CPU safe-layout reference captures; supply EXACT_WATCH_SAFE_OUTPUT"]
    fn capture_safe_contract_reflow() {
        use std::{fs, io::Write, path::PathBuf};
        let out = PathBuf::from(std::env::var_os("EXACT_WATCH_SAFE_OUTPUT").unwrap());
        fs::create_dir_all(&out).unwrap();
        let plan = contract::compile(FIXTURE).unwrap();
        let mut regions = fixture_regions().into_iter();
        let (name, first) = regions.next().unwrap();
        let mut session = WatchSession::boot_safe(plan, "/", (), (), first, (40, 32)).unwrap();
        let center = check_control(&mut session);
        assert!(session.touch_down(1, center.0, center.1));
        session.touch_up(1).unwrap();
        for (name, region) in [(name, session.region().clone())]
            .into_iter()
            .chain(regions)
        {
            session.resize_safe(region, (40, 32)).unwrap();
            check_control(&mut session);
            let frame = session.frame().unwrap();
            let mut file = fs::File::create(out.join(format!("{name}.ppm"))).unwrap();
            writeln!(file, "P6\n{} {}\n255", frame.width, frame.height).unwrap();
            for y in 0..frame.height as i32 {
                for x in 0..frame.width as i32 {
                    let p = frame.pixel(x, y).unwrap();
                    file.write_all(&[(p >> 16) as u8, (p >> 8) as u8, p as u8])
                        .unwrap();
                }
            }
        }
    }
}

#[cfg(test)]
mod pairs;
