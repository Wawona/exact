//! Opt-in, bounded geometry-only witness. Never log user text or input values.
//! This does not change layout, event admission or the native rendering path.
use super::*;
use std::sync::{atomic::{AtomicUsize, Ordering}, OnceLock};
use std::time::Instant;

const MAX_FRAME_ID: u64 = 512;
const MAX_CONTROLS: usize = 512;
const MAX_LINES: usize = 120_000;
static LINES: AtomicUsize = AtomicUsize::new(0);
static START: OnceLock<Instant> = OnceLock::new();

fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("EXACT_GTK_LAYOUT_TRACE").is_some_and(|v| v == "1"))
}
fn active(id: u64) -> bool { enabled() && id <= MAX_FRAME_ID }
fn log(args: std::fmt::Arguments<'_>) {
    if !enabled() { return; }
    let n = LINES.fetch_add(1, Ordering::Relaxed);
    if n < MAX_LINES {
        eprintln!("exact-gtk-geometry t_us={} {args}", START.get_or_init(Instant::now).elapsed().as_micros());
    } else if n == MAX_LINES {
        eprintln!("exact-gtk-geometry truncated max_lines={MAX_LINES}");
    }
}
pub(super) fn size_edge(stage: &str, w: i32, h: i32) {
    if enabled() { log(format_args!("stage={stage} size={w},{h}")); }
}
fn rect(r: crate::Rect) -> (i32,i32,i32,i32) { (r.x, r.y, r.w, r.h) }
fn key(t: Target) -> (u64,u32,u32) { (t.visit,t.node,t.generation) }
// Scene values are parent-relative; worker rectangles are native-parent-relative.
pub(super) fn scene(id: u64, size: (u32,u32), s: &exact_scene::Snapshot, controls: &[Control]) {
    if !active(id) { return; }
    log(format_args!("stage=worker-scene id={id} revision={} viewport={size:?} controls={} truncated={}",s.header.revision,controls.len(),controls.len()>MAX_CONTROLS));
    // Include omitted scene nodes as well as projected controls. A heading that
    // never gets a native Control must remain visible to this diagnostic.
    let mut stack:Vec<_>=s.roots().iter().rev().take(MAX_CONTROLS).copied().collect();
    let mut visited=0;
    let mut truncated=s.roots().len()>MAX_CONTROLS;
    while let Some(node)=stack.pop() {
        if visited==MAX_CONTROLS {truncated=true;break;}
        visited+=1;
        if let Some(item)=s.item(node) {
            let n=&item.node;
            log(format_args!("stage=scene-node id={id} node={node} generation={} parent={:?} local_rect={:?} kind={:?} role={:?} flags={}",n.generation,s.parent(node),(n.x,n.y,n.width,n.height),Kind::of(n.kind),s.role(node),n.flags));
            let room=MAX_CONTROLS.saturating_sub(visited+stack.len());
            truncated|=item.children.len()>room;
            stack.extend(item.children.iter().rev().take(room).copied());
        }
    }
    log(format_args!("stage=scene-end id={id} visited={visited} truncated={truncated}"));
    for c in controls.iter().take(MAX_CONTROLS) {
        if let Some(item) = s.item(c.target.node) {
            let n = &item.node;
            log(format_args!("stage=worker-scene-node id={id} target={:?} scene_parent={:?} scene_rect={:?} control_parent={:?} control_rect={:?} kind={:?} role={:?} hidden={} port_extent={:?}",key(c.target),s.parent(c.target.node),(n.x,n.y,n.width,n.height),c.parent.map(key),rect(c.rect),c.kind,c.role,c.hidden,c.port.as_ref().map(|p|p.extent)));
        } else {
            log(format_args!("stage=worker-scene-node id={id} target={:?} absent_scene_node=true control_rect={:?}",key(c.target),rect(c.rect)));
        }
    }
}
pub(super) fn controls(stage: &str, id: u64, size: (u32,u32), items: &[Control]) {
    if !active(id) { return; }
    log(format_args!("stage={stage} id={id} viewport={size:?} controls={} truncated={}",items.len(),items.len()>MAX_CONTROLS));
    for c in items.iter().take(MAX_CONTROLS) {
        log(format_args!("stage={stage}-node id={id} target={:?} parent={:?} rect={:?} kind={:?} role={:?} hidden={} group={} passive={} port_extent={:?}",key(c.target),c.parent.map(key),rect(c.rect),c.kind,c.role,c.hidden,c.group,c.passive,c.port.as_ref().map(|p|p.extent)));
    }
}
fn bounds(w: &Widget, root: &Window) -> Option<(f32,f32,f32,f32)> {
    w.compute_bounds(root).map(|r|(r.x(),r.y(),r.width(),r.height()))
}
fn scroll_bounds(w: &gtk4::ScrolledWindow) -> ((f64,f64,f64),(f64,f64,f64)) {
    let a=w.hadjustment();let b=w.vadjustment();
    ((a.value(),a.page_size(),a.upper()),(b.value(),b.page_size(),b.upper()))
}
pub(super) struct Pending {
    id:u64,
    root:glib::WeakRef<Window>,
    body:glib::WeakRef<gtk4::ScrolledWindow>,
    widgets:Vec<(Target,glib::WeakRef<Widget>)>,
}
pub(super) fn capture<'a>(id:u64, root:&Window, body:&gtk4::ScrolledWindow, items:impl Iterator<Item=(Target,&'a Widget)>) -> Option<Box<Pending>> {
    if !active(id) { return None; }
    let mut widgets:Vec<_>=items.take(MAX_CONTROLS+1).collect();
    widgets.sort_unstable_by_key(|(t,_)|key(*t));
    log(format_args!("stage=gtk-pending id={id} window={},{} body={},{} adjustments={:?} sampled_widgets={} truncated={}",root.width(),root.height(),body.width(),body.height(),scroll_bounds(body),widgets.len(),widgets.len()>MAX_CONTROLS));
    Some(Box::new(Pending{id,root:root.downgrade(),body:body.downgrade(),widgets:widgets.into_iter().take(MAX_CONTROLS).map(|(t,w)|(t,w.downgrade())).collect()}))
}
impl Pending {
    pub(super) fn painted(self, id:u64) {
        if self.id!=id {
            log(format_args!("stage=gtk-after-paint stale=true pending={} painted={id}",self.id));
            return;
        }
        let (Some(root),Some(body))=(self.root.upgrade(),self.body.upgrade()) else {
            log(format_args!("stage=gtk-after-paint id={id} rendered=false reason=retired-root-or-body"));
            return;
        };
        let rendered=root.is_mapped() && body.is_mapped() && root.is_visible() && body.is_visible() && root.width()>0 && root.height()>0 && body.width()>0 && body.height()>0;
        log(format_args!("stage=gtk-after-paint id={id} rendered={rendered} window={},{} body={},{} adjustments={:?}",root.width(),root.height(),body.width(),body.height(),scroll_bounds(&body)));
        if !rendered {return;}
        for (target,weak) in self.widgets {
            let Some(widget)=weak.upgrade() else {
                log(format_args!("stage=gtk-after-paint-node id={id} target={:?} allocated=false reason=retired-widget",key(target)));
                continue;
            };
            let parent=widget.parent();
            let port=widget.downcast_ref::<gtk4::ScrolledWindow>().map(scroll_bounds);
            // Report the physical clipping chain, not just the accessibility showing bit.
            let mut clips=Vec::new();
            let mut ancestor=parent.clone();
            let mut reached_root=false;
            let mut ancestors_showing=true;
            for _ in 0..32 {
                let Some(w)=ancestor else {break};
                ancestors_showing &= w.is_mapped() && w.is_visible();
                if w.overflow()==gtk4::Overflow::Hidden || w.is::<gtk4::ScrolledWindow>() || w.is::<gtk4::Viewport>() {
                    clips.push((bounds(&w,&root),w.is_mapped(),w.is_visible()));
                }
                if w==root.clone().upcast::<Widget>() {reached_root=true;break;}
                ancestor=w.parent();
            }
            let actual=bounds(&widget,&root);
            let valid=actual.is_some_and(|(x,y,w,h)|x.is_finite()&&y.is_finite()&&w.is_finite()&&h.is_finite()&&w>0.&&h>0.);
            let allocated=valid && widget.width()>0 && widget.height()>0 && widget.is_mapped() && widget.is_visible() && reached_root && ancestors_showing;
            log(format_args!("stage=gtk-after-paint-node id={id} target={:?} allocated={allocated} bounds={actual:?} allocation={},{} parent_bounds={:?} mapped={} visible={} reached_root={reached_root} ancestors_showing={ancestors_showing} overflow={:?} adjustments={port:?} clips={clips:?}",key(target),widget.width(),widget.height(),parent.as_ref().and_then(|w|bounds(w,&root)),widget.is_mapped(),widget.is_visible(),widget.overflow()));
        }
    }
}
