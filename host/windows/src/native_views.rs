//! Native provider views in the general Windows host.
//!
//! The binding and the mount lifecycle are the shared `exact_windows_views`
//! [`views::Registry`] and [`views::Mounts`]; this module only connects them to
//! this host's engine thread and window thread, so there is no second registry
//! and no second route state. The engine thread records where each staged
//! `NativeView` was painted, at its node and generation, and publishes the
//! window-pixel placements after a presented frame. The window thread (see
//! `win32/views.rs`) mounts, updates and retires the provider children in
//! host-owned frames and feeds their typed events back as messages. A route
//! replacement or conditional remount is a new generation, so it is a new
//! mount; its predecessor's late events are dropped here and by the engine.
use crate::{views, Display, Host, Sources};
use display::{frame::Grid, Painted, Rect};
use exact_core_plan::vocab::NodeType;
use exact_plan::{NodesId, NodesRow, Plan};

/// Admit one native view for a window whose provider supplies the capability.
pub(crate) fn admit(plan: &Plan, id: NodesId, node: &NodesRow) -> Result<(), String> {
    let tag = views::admit_node(plan, id, node)?;
    let mut at = node.parent;
    while let Some(parent) = at {
        let row = plan.node(parent);
        if row.node_type == NodeType::Control as u8 || row.node_type == NodeType::Pressable as u8 {
            return Err(format!("keep {tag} a leaf outside buttons on Windows"));
        }
        at = row.parent;
    }
    Ok(())
}

/// A staged view in layout coordinates.
#[derive(Clone, Debug, PartialEq)]
struct Staged {
    id: views::ViewId,
    area: Rect,
    payload: String,
}

/// What the last staged frame showed of this window's provider views.
#[derive(Default)]
pub(crate) struct Projection {
    staged: Vec<Staged>,
}

fn contains(outer: Rect, inner: Rect) -> bool {
    inner.w > 0 && inner.h > 0 && outer.intersect(inner) == inner
}

/// Whether a rounded clip cuts into `area`: any part of it in a corner box.
fn rounded_away(clip: display::frame::Clip, area: Rect) -> bool {
    let Some((r, radii)) = clip.round else {
        return false;
    };
    let rx = radii.iter().map(|c| c.0).max().unwrap_or(0).max(0);
    let ry = radii.iter().map(|c| c.1).max().unwrap_or(0).max(0);
    if rx == 0 || ry == 0 {
        return false;
    }
    [
        (r.x, r.y),
        (r.x + r.w - rx, r.y),
        (r.x, r.y + r.h - ry),
        (r.x + r.w - rx, r.y + r.h - ry),
    ]
    .into_iter()
    .any(|(x, y)| !Rect { x, y, w: rx, h: ry }.intersect(area).is_empty())
}

impl Projection {
    /// Record the views painted in this frame. A provider child is an opaque
    /// window over the frame, so a view is presented only where the frame
    /// would have shown it whole and nothing else over it:
    /// - inside the window, inside the actual render clip its clipping
    ///   ancestors left it (outside any rounded corner), and inside the port of
    ///   every ancestor scroller, not only the nearest one;
    /// - fully opaque (an invisible or translucent view is hidden);
    /// - not covered by anything painted after it, and inside the topmost
    ///   open modal when one is open.
    ///
    /// Anything else is not presented: its mount retires rather than drawing
    /// over other content or taking input meant for it. Overlap with a control
    /// or another view, or a missing payload, fails the frame.
    pub(crate) fn stage<C: Sources>(
        &mut self,
        host: &Host<C>,
        painted: &Painted,
        seen: Vec<crate::Seen>,
    ) -> Result<(), String> {
        let snap = host.snapshot();
        let (w, h) = host.size();
        let window = Rect {
            x: 0,
            y: 0,
            w: w as i32,
            h: h as i32,
        };
        let companion = host.companion();
        let modal = companion.open_modals.last().map(|open| {
            companion
                .nodes
                .iter()
                .find_map(|(&node, m)| (m.id.as_deref() == Some(open.as_str())).then_some(node))
        });
        let mut staged: Vec<Staged> = Vec::with_capacity(seen.len());
        for (index, s) in seen.iter().enumerate().filter(|(_, s)| s.view) {
            let (node, area) = (s.node, s.rect);
            let item = snap
                .item(node)
                .ok_or("a staged Windows native view left the scene")?;
            let ancestors: Vec<u32> =
                std::iter::successors(snap.parent(node), |&p| snap.parent(p)).collect();
            let ports = ancestors
                .iter()
                .filter_map(|&a| painted.scrollers.iter().find(|s| s.node == a));
            let shown = contains(window, area)
                && contains(s.clip.rect, area)
                && !rounded_away(s.clip, area)
                && ports.clone().all(|p| contains(p.port, area))
                && s.alpha >= 255
                && modal.is_none_or(|m| m.is_some_and(|m| ancestors.contains(&m)));
            if !shown {
                continue;
            }
            #[cfg(exact_native)]
            let payload = snap
                .row::<exact_scene::NativeViewData>(node)
                .map(|(_, data)| data.clone())
                .unwrap_or_default();
            #[cfg(not(exact_native))]
            let payload = String::new();
            if payload.is_empty() {
                return Err("a Windows native view was staged without its typed payload".into());
            }
            if painted
                .controls
                .iter()
                .any(|c| !c.rect.intersect(c.clip).intersect(area).is_empty())
                || staged.iter().any(|o| !o.area.intersect(area).is_empty())
            {
                return Err("give each native view room inside the window without overlap".into());
            }
            if staged.iter().any(|o| o.id.node == node) {
                return Err("a Windows view was staged twice".into());
            }
            // Anything painted after the view over its area covers it.
            let covered = seen[index + 1..].iter().any(|later| {
                !later.view
                    && !later
                        .rect
                        .intersect(later.clip.rect)
                        .intersect(area)
                        .is_empty()
            });
            if covered {
                continue;
            }
            staged.push(Staged {
                id: views::ViewId {
                    session: snap.header.session,
                    generation: item.node.generation,
                    node,
                },
                area,
                payload,
            });
        }
        self.staged = staged;
        Ok(())
    }

    /// The staged views at the displayed scale, in window pixels.
    pub(crate) fn physical(&self, grid: Grid) -> Vec<views::NativeView> {
        self.staged
            .iter()
            .map(|s| views::NativeView {
                id: s.id,
                area: grid.rect(s.area),
                payload: s.payload.clone(),
            })
            .collect()
    }

    pub(crate) fn live(&self, id: views::ViewId) -> bool {
        self.staged.iter().any(|s| s.id == id)
    }

    /// The presented view the keyboard reaches first going from `from` toward
    /// `to` (the next stop Tab chose) in the page's reading order, around the
    /// end if Tab wrapped. With no other stop, any presented view is between.
    fn between<C: Sources>(
        &self,
        host: &Host<C>,
        from: Option<u32>,
        to: Option<u32>,
        back: bool,
    ) -> Option<u32> {
        let order = host.snapshot().all_reading_order();
        let n = order.len();
        let place = |node: u32| order.iter().position(|&other| other == node);
        let from = from.and_then(place);
        // How far along the cycle from `from` a place is, in Tab's direction.
        let along = |at: usize| match (from, back) {
            (None, false) => at + 1,
            (None, true) => n - at,
            (Some(f), false) => (at + n - f) % n,
            (Some(f), true) => (f + n - at) % n,
        };
        let limit = match to.and_then(place) {
            Some(t) if Some(t) != from => along(t),
            _ => n + 1,
        };
        self.staged
            .iter()
            .filter_map(|s| {
                let d = along(place(s.id.node)?);
                (d > 0 && d < limit).then_some((d, s.id.node))
            })
            .min()
            .map(|(_, node)| node)
    }

    /// The presented view the engine's focus rests on.
    fn focused(&self, focus: Option<u32>) -> Option<views::ViewId> {
        let node = focus?;
        self.staged.iter().find(|s| s.id.node == node).map(|s| s.id)
    }
}

/// A key stroke. Tab and Shift+Tab also stop at each presented provider view
/// between the focus and the next stop in the page's reading order, in both
/// directions. The engine's focus then rests on the view's node, which is no
/// stop of its own, so the next Tab goes on from the view's place: there is no
/// trap, and the window thread moves the keyboard into (and back out of) the
/// provider's child (see `win32/views.rs`).
pub(crate) fn stroke<C: Sources>(
    host: &mut Host<C>,
    projection: Option<&Projection>,
    key: &'static str,
    held: crate::Held,
    repeat: bool,
) -> Result<display::After, String> {
    let from = host.focus();
    let after = host.stroke(key, held, repeat)?;
    if key == "Tab" && held.types() && after == display::After::Stay {
        if let Some(node) = projection.and_then(|p| p.between(host, from, host.focus(), held.shift))
        {
            host.set_focus(Some(node));
        }
    }
    Ok(after)
}

/// Tab (or Shift+Tab with `back`) pressed in a live view's child: the keyboard
/// goes on from the view's place in the page, to the next stop or view. A
/// stale, retired or foreign view's key is dropped.
pub(crate) fn leave<C: Sources>(
    host: &mut Host<C>,
    projection: Option<&Projection>,
    id: views::ViewId,
    back: bool,
) -> Result<display::After, String> {
    let Some(projection) =
        projection.filter(|p| p.live(id) && id.session == host.snapshot().header.session)
    else {
        return Ok(display::After::Stay);
    };
    host.set_focus(Some(id.node));
    let held = crate::Held {
        shift: back,
        ..Default::default()
    };
    stroke(host, Some(projection), "Tab", held, false)
}

/// Records each painted `NativeView` (and what is painted after it) and
/// leaves painting to `inner`.
#[cfg(all(windows, feature = "directwrite"))]
pub(crate) struct Capture<'a, N: display::paint::Native> {
    pub inner: &'a mut N,
    pub seen: &'a mut Vec<crate::Seen>,
}

#[cfg(all(windows, feature = "directwrite"))]
impl<N: display::paint::Native> display::paint::Native for Capture<'_, N> {
    fn focus(
        &self,
        frame: &mut display::Frame,
        rect: Rect,
        radii: display::frame::Radii,
        clip: display::frame::Clip,
        palette: display::paint::Palette,
    ) {
        self.inner.focus(frame, rect, radii, clip, palette)
    }
    fn grid(&self) -> Grid {
        self.inner.grid()
    }
    fn delegate(&mut self, id: u32, kind: exact_scene::Kind, rect: Rect) -> bool {
        self.inner.delegate(id, kind, rect)
    }
    fn delegate_scoped(
        &mut self,
        id: u32,
        kind: exact_scene::Kind,
        rect: Rect,
        palette: display::paint::Palette,
    ) -> bool {
        self.inner.delegate_scoped(id, kind, rect, palette)
    }
    fn delegate_clipped(
        &mut self,
        id: u32,
        kind: exact_scene::Kind,
        rect: Rect,
        clip: display::frame::Clip,
        alpha: u32,
        palette: display::paint::Palette,
    ) -> bool {
        crate::note(self.seen, id, kind, rect, clip, alpha);
        self.inner
            .delegate_clipped(id, kind, rect, clip, alpha, palette)
    }
    fn label(
        &mut self,
        view: &display::paint::View<'_>,
        frame: &mut display::Frame,
        label: display::paint::Label<'_>,
        batch: &mut Option<&mut Vec<crate::Quad>>,
    ) -> bool {
        self.inner.label(view, frame, label, batch)
    }
    fn pending(&self) -> bool {
        self.inner.pending()
    }
    fn replay(&mut self, frame: &mut display::Frame, quads: &[crate::Quad]) {
        self.inner.replay(frame, quads)
    }
}

impl crate::Targets {
    /// Address a typed event a mounted provider view raised to this window's engine.
    pub fn view_event(&self, event: views::Message) -> crate::Message {
        let mut message = self.capture(crate::Input::Tick);
        message.view = Some(event);
        message
    }
}

impl<C: Sources> Display<C> {
    /// The provider views of the last staged frame, in displayed window pixels.
    /// Empty for a window without native views.
    pub fn native_views(&self) -> Vec<views::NativeView> {
        match &self.view.views {
            Some(projection) => projection.physical(Grid::new(self.host.size(), self.view.shown)),
            None => Vec::new(),
        }
    }

    /// The presented provider view the keyboard is in, by the engine's focus.
    pub fn native_focus(&self) -> Option<views::ViewId> {
        self.view.views.as_ref()?.focused(self.host.focus())
    }

    /// Deliver a typed event a mounted provider view raised. An event for a
    /// view that is no longer staged, or for another session or generation,
    /// is stale and dropped; the engine also checks the node, the generation
    /// and the declared event and payload types.
    pub fn view_message(&mut self, message: views::Message) -> Result<(), String> {
        let live = self.view.views.as_ref().is_some_and(|p| p.live(message.id));
        if !live || message.id.session != self.host.snapshot().header.session {
            return Ok(());
        }
        #[cfg(exact_native)]
        return self
            .host
            .message(message.id.node, message.id.generation, message.value);
        #[cfg(not(exact_native))]
        Err("Windows native views need the native scene (--cfg exact_native)".into())
    }
}

/// What the window thread applies after a presented frame: the placements,
/// the view the keyboard should be in, and a view it should leave.
#[cfg(windows)]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Placement {
    pub(crate) views: Vec<views::NativeView>,
    pub(crate) focus: Option<views::ViewId>,
    pub(crate) blur: Option<views::ViewId>,
}

/// Window placements waiting for the window thread.
#[cfg(windows)]
#[derive(Default)]
pub(crate) struct Pending {
    last: Option<(Vec<views::NativeView>, Option<views::ViewId>)>,
    pub(crate) next: Option<Placement>,
}

/// The engine thread hands placements to the window thread.
#[cfg(windows)]
pub(crate) const VIEWS: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 11;
/// A provider frame forwards its child's `WM_COMMAND` to the window as this.
#[cfg(windows)]
pub(crate) const NATIVE_COMMAND: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 12;

/// Publish the presented placements when they changed.
#[cfg(windows)]
pub(crate) fn publish<C: Sources>(handle: usize, display: &Display<C>) -> Result<(), String> {
    if display.view.views.is_none() {
        return Ok(());
    }
    let placed = display.native_views();
    let focus = display.native_focus();
    let notify = {
        let mut pending = display.view.targets.views.lock().unwrap();
        let shown = (placed, focus);
        if pending.last.as_ref() == Some(&shown) {
            return Ok(());
        }
        let was = pending.last.replace(shown.clone()).and_then(|(_, f)| f);
        let left = was.filter(|&w| Some(w) != focus);
        let earlier = pending.next.take();
        let blur = left.or(earlier
            .as_ref()
            .and_then(|p| p.blur)
            .filter(|&b| Some(b) != focus));
        pending.next = Some(Placement {
            views: shown.0,
            focus,
            blur,
        });
        earlier.is_none()
    };
    if notify
        && unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(handle as _, VIEWS, 0, 0)
        } == 0
    {
        return Err("posting native view placements".into());
    }
    Ok(())
}

/// Built-in window configuration: mounted fields, an optional field settings
/// store, and the providers this build compiled in.
#[cfg(feature = "fields")]
#[derive(Clone)]
pub struct ViewFields {
    pub settings: Option<std::sync::Arc<dyn crate::field::Backing>>,
    pub package: Option<views::Package>,
}

#[cfg(feature = "fields")]
impl crate::Calls for ViewFields {
    fn call(&mut self, source: &str, arguments: &[exact_plan::Value], answer: crate::Answer) {
        ().call(source, arguments, answer);
    }
}

#[cfg(feature = "fields")]
impl Sources for ViewFields {
    const NAMES: &'static [&'static str] = &[];
    const FIELDS: crate::field::Configuration = crate::field::Configuration::Mounted;
    fn field_settings(&self) -> Option<std::sync::Arc<dyn crate::field::Backing>> {
        self.settings.clone()
    }
    fn native_views(&self) -> Option<views::Package> {
        self.package
    }
}
