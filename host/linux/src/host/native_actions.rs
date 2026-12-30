//! Native action projection from the shared scene and session, independently
//! of any particular widget toolkit. Geometry and route presentation still
//! belong to the full native scene host, not this sparse interaction model.

use super::*;
use exact_core_engine::forms::{ControlEdit, FormState};
use exact_scene::{Authored, Role, state};

/// Identity of the actual scene revision a native presentation represents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeSceneIdentity {
    pub session: u64,
    pub generation: u32,
    pub revision: u64,
    /// Host-local menu stack incarnation; menus can change without a plan revision.
    pub overlay_serial: u64,
}

impl NativeSceneIdentity {
    /// Lossless wire representation for QML/C++ (JavaScript numbers cannot
    /// represent arbitrary u64 revisions or session identifiers).
    pub fn token(self) -> String {
        format!("{}:{}:{}:{}", self.session, self.generation, self.revision, self.overlay_serial)
    }

    /// Parse only the canonical unsigned integer wire form. This token
    /// names a scene; it is not an authorization or authentication secret.
    pub fn from_token(value: &str) -> Option<Self> {
        let mut parts = value.split(':');
        let mut next = || {
            let part = parts.next()?;
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            part.parse::<u64>().ok()
        };
        let session = next()?;
        let generation = u32::try_from(next()?).ok()?;
        let revision = next()?;
        let overlay_serial = next()?;
        if parts.next().is_some() {
            return None;
        }
        let identity = Self {
            session,
            generation,
            revision,
            overlay_serial,
        };
        (identity.token() == value).then_some(identity)
    }
}

/// An interaction target bound to one scene revision and node incarnation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeActionTarget {
    pub scene: NativeSceneIdentity,
    pub node: u32,
    pub generation: u32,
}

/// Supported stock action projections and explicitly unsupported controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeActionKind {
    Navigation,
    Command,
    Toggle { checked: bool },
    Unsupported { kind: &'static str },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeActionRow {
    pub target: NativeActionTarget,
    pub label: String,
    pub enabled: bool,
    pub kind: NativeActionKind,
}

/// Ordered native list presentation for simple watch-style reference apps.
/// This is intentionally narrower than a complete native layout tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NativeListItem {
    Text { node: u32, label: String },
    Action(NativeActionRow),
    Unsupported { node: u32, kind: &'static str },
}

/// A stock label/action list with the actual committed scene identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeListModel {
    pub scene: NativeSceneIdentity,
    pub route: String,
    pub items: Vec<NativeListItem>,
}

/// A sparse action model, in shared scene structural order. It is not a
/// complete layout tree and must not be treated as product admission when
/// fields, other controls or native surfaces are unsupported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeActionModel {
    pub scene: NativeSceneIdentity,
    pub route: String,
    pub rows: Vec<NativeActionRow>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeActionRequest {
    Press,
    SetToggle(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeActionResult {
    Applied,
    NoChange,
    RejectedStale,
    RejectedUnavailable,
    RejectedKind,
}

impl<C: Calls, H: Http, const DATA: bool, const EDITS: bool, const ROUTES: bool, const SELECT: u32>
    Host<C, H, DATA, EDITS, ROUTES, SELECT>
where
    CoreEngine<DATA, EDITS, ROUTES, SELECT>: DataPath,
{
    fn native_scene_identity(&self) -> NativeSceneIdentity {
        let h = self.snapshot.header;
        NativeSceneIdentity {
            session: h.session,
            generation: h.generation,
            revision: h.revision,
            overlay_serial: self.menus.serial,
        }
    }

    // Match the actual painter's mounted overlay roots and its input ownership.
    // Closed dialog/menu definitions stay in the scene for future activation,
    // but are not part of the native presentation. The top modal owns the
    // screen; menus are raised from the actual mounted host stack.
    fn native_projection_stack(&self) -> Vec<(u32,bool)> {
        let mut roots: Vec<_> = if self.companion.open_modals.is_empty() {
            self.snapshot.roots().iter().map(|&id|(id,false)).collect()
        } else {
            crate::paint::open_dialogs(&self.companion).last()
                .map(|id|vec![(id,true)]).unwrap_or_default()
        };
        roots.extend(self.menus.stack.iter().filter_map(|binding| {
            self.companion.mounted(&self.snapshot,binding.root.node)
                .map(|_|(binding.root.node,true))
        }));
        roots.reverse();
        roots
    }

    fn native_projection_visible(&self,id:u32,raised_root:bool)->bool {
        let overlay=self.companion.menu_root(id)
            || self.companion.nodes.get(&id)
                .is_some_and(|m|m.semantic_tag.as_deref()==Some("dialog"));
        if overlay && !raised_root {return false;}
        let authored=self.snapshot.row::<Authored>(id).map(|(r,_)|r.state).unwrap_or(0);
        !self.inert(id) && self.companion.mounted(&self.snapshot,id).is_some()
            && authored & (state::HIDDEN | state::DISPLAYNONE) == 0
    }

    /// A passive descendant must belong to the active native surface and not
    /// be hidden or inert. Native composite controls use this same visibility
    /// predicate for their captions.
    pub fn native_caption_visible(&self,node:u32)->bool {
        self.native_projection_visible(node,false)
    }

    /// Actual semantic heading, independent of toolkit text style.
    pub fn native_heading(&self,node:u32)->bool{self.snapshot.role(node)==Some(Role::Heading)}

    pub fn native_page_heading(&self,node:u32)->bool{self.native_projection_visible(node,false)
        && self.engine.terminal_native_page_heading(&self.snapshot,&self.companion,node)}

    /// Whether this owner is a native role-drawn button, rather than a
    /// composite pressable. Only such an owner may delegate an atomic single
    /// icon with no child layout to its stock toolkit control.
    pub fn native_role_button(&self, node:u32)->bool {
        self.native_projection_visible(node,false)
            && self.snapshot.item(node).is_some_and(|item| Kind::of(item.node.kind)==Some(Kind::Button))
    }

    /// A dormant authored hidden/display-none owner (or ancestor) cannot
    /// claim an independent scroll port or hit region even if its paint record
    /// has not yet retired. Do not infer hidden state from empty geometry.
    pub fn native_authored_hidden(&self,node:u32)->bool {
        let mut current=Some(node);
        while let Some(id)=current {
            if self.snapshot.row::<Authored>(id).is_some_and(|(r,_)|r.state & (state::HIDDEN|state::DISPLAYNONE)!=0){return true;}
            current=self.snapshot.parent(id);
        }
        false
    }

    /// True for an actual authored semantic list occurrence, independent of
    /// whether its clip is a passive intrinsic list or a live scroll owner.
    pub fn native_semantic_list(&self,node:u32)->bool {
        self.snapshot.role(node)==Some(Role::List)
            || self.companion.nodes.get(&node).is_some_and(|m|m.semantic_tag.as_deref()==Some("list"))
    }

    /// True for an actual visible button under an authored semantic list.
    /// A presenter may use the platform's stock list-row control while retaining
    /// the exact owner, caption, accessory and scroll geometry.
    pub fn native_list_row(&self, node:u32)->bool {
        if !self.native_projection_visible(node,false){return false;}
        let mut parent=self.snapshot.parent(node);
        while let Some(id)=parent {
            if self.native_semantic_list(id)
            {return true;}
            parent=self.snapshot.parent(id);
        }
        false
    }

    /// Selection is the shared authored accessibility value, not a toolkit
    /// view-local highlight or remembered click.
    pub fn native_row_selected(&self,node:u32)->bool {
        self.snapshot.row::<Authored>(node).is_some_and(|(r,_)| r.state & state::SELECTED != 0)
    }

    /// Extract native action semantics without rendering a CPU texture or
    /// manufacturing another application state tree. Hidden and inert
    /// subtrees are skipped; unsupported interactive nodes remain explicit.
    pub fn project_native_actions(&self) -> NativeActionModel {
        let scene = self.native_scene_identity();
        let mut model = NativeActionModel {
            scene,
            route: self.url(),
            rows: Vec::new(),
        };
        let mut stack = self.native_projection_stack();
        while let Some((id,raised_root)) = stack.pop() {
            let Some(item) = self.snapshot.item(id) else {
                continue;
            };
            if !self.native_projection_visible(id,raised_root) {continue;}
            stack.extend(item.children.iter().rev().map(|&child|(child,false)));
            let Some(kind) = Kind::of(item.node.kind) else {
                continue;
            };
            let role = self.snapshot.role(id);
            let nav = role == Some(Role::Link)
                || self
                    .companion
                    .nodes
                    .get(&id)
                    .is_some_and(|m| m.href.is_some());
            let kind = match kind {
                Kind::Checkbox | Kind::Switch => match self.engine.form_state(id) {
                    Some(FormState::Toggle { checked, .. }) => NativeActionKind::Toggle { checked },
                    _ => NativeActionKind::Unsupported { kind: kind.name() },
                },
                Kind::Button | Kind::Pressable => {
                    if nav {
                        NativeActionKind::Navigation
                    } else {
                        NativeActionKind::Command
                    }
                }
                Kind::Field
                | Kind::Radio
                | Kind::Select
                | Kind::Range
                | Kind::File
                | Kind::Date
                | Kind::Time
                | Kind::DateTimeLocal
                | Kind::NativeView
                | Kind::Canvas
                | Kind::WebView
                | Kind::Video => NativeActionKind::Unsupported { kind: kind.name() },
                _ if nav => NativeActionKind::Navigation,
                _ if self.pressable(id) => NativeActionKind::Command,
                _ if item.node.flags & (flag::EDITABLE | flag::FOCUSABLE) != 0 => {
                    NativeActionKind::Unsupported { kind: kind.name() }
                }
                _ => continue,
            };
            let label = self
                .snapshot
                .name(id)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| {
                    // Unsupported editors and secure controls must not leak their
                    // incidental field contents through an action-only model.
                    if matches!(kind, NativeActionKind::Unsupported { .. })
                        || self.companion.nodes.get(&id).is_some_and(|m| m.secure)
                    {
                        String::new()
                    } else {
                        crate::paint::label(&self.snapshot, id)
                    }
                });
            model.rows.push(NativeActionRow {
                target: NativeActionTarget {
                    scene,
                    node: id,
                    generation: item.node.generation,
                },
                label,
                enabled: self.enabled(id),
                kind,
            });
        }
        model
    }

    /// Project an ordered list of real passive text and native action
    /// semantics. Control captions are represented once by the action itself.
    /// Unknown visual surfaces are reported rather than silently flattened.
    pub fn project_native_list(&self) -> NativeListModel {
        let actions = self.project_native_actions();
        let mut items = Vec::new();
        let mut stack = self.native_projection_stack();
        while let Some((id,raised_root)) = stack.pop() {
            let Some(item) = self.snapshot.item(id) else { continue; };
            if !self.native_projection_visible(id,raised_root) {continue;}
            if let Some(action) = actions.rows.iter().find(|row| row.target.node == id) {
                items.push(NativeListItem::Action(action.clone()));
                continue;
            }
            if let Some((_, label)) = self.snapshot.row::<exact_scene::Text>(id) {
                if !label.is_empty() { items.push(NativeListItem::Text { node:id,label:label.clone() });}
                continue;
            }
            if let Some(kind)=Kind::of(item.node.kind) {
                if self.companion.nodes.get(&id).is_some_and(|m|m.image_source.is_some()) || matches!(kind,Kind::Canvas|Kind::NativeView|Kind::Video|Kind::WebView) {
                    items.push(NativeListItem::Unsupported {node:id,kind:kind.name()});
                    continue;
                }
            }
            stack.extend(item.children.iter().rev().map(|&child|(child,false)));
        }
        NativeListModel {scene:actions.scene,route:actions.route,items}
    }

    /// A renderer must acknowledge the scene it actually displayed via
    /// the existing Host presentation handshake. Pending revisions never
    /// receive actions from a previous frame.
    fn native_action_presented(&self, scene: NativeSceneIdentity) -> bool {
        scene == self.native_scene_identity()
            && self.presented.is_some()
            && self.unshown.is_none()
            && !self.awaiting_display
            && !self.stale
    }

    /// Whether the acknowledged native scene is still the current actual
    /// host presentation. Independent native frame epochs must also match
    /// at the toolkit handoff; this is only the core scene authority.
    pub fn native_presentation_is_current(&self,scene:NativeSceneIdentity)->bool{
        self.native_action_presented(scene)
    }

    /// Real logical vertical scroll limit for a live acknowledged owner.
    /// A displayed port and current node generation are required.
    pub fn native_scroll_maximum(&self,scene:NativeSceneIdentity,node:u32,generation:u32)->Option<f32>{
        if !self.native_action_presented(scene)||self.live_generation(node)!=Some(generation){return None;}
        self.presented.as_ref()?.scrollers.iter().find(|s|s.node==node)?;
        self.port(node).map(|(_,most)|most)
    }

    /// Dispatch stock control intent through the shared engine. The toolkit
    /// cannot write a second preference state or invoke a retired node.
    pub fn dispatch_native_action(
        &mut self,
        target: NativeActionTarget,
        request: NativeActionRequest,
    ) -> Result<NativeActionResult, String> {
        use NativeActionResult::*;
        if !self.native_action_presented(target.scene)
            || self.live_generation(target.node) != Some(target.generation)
        {
            return Ok(RejectedStale);
        }
        let Some(row) = self
            .project_native_actions()
            .rows
            .into_iter()
            .find(|r| r.target == target)
        else {
            return Ok(RejectedUnavailable);
        };
        if !row.enabled {
            return Ok(RejectedUnavailable);
        }
        match (row.kind, request) {
            (
                NativeActionKind::Command | NativeActionKind::Navigation,
                NativeActionRequest::Press,
            ) => {
                self.press(target.node)?;
                Ok(Applied)
            }
            (NativeActionKind::Toggle { checked }, NativeActionRequest::SetToggle(value)) => {
                if checked == value {
                    return Ok(NoChange);
                }
                if self.engine.edit_control(target.node, ControlEdit::Toggle)? {
                    self.settle()?;
                    Ok(Applied)
                } else {
                    Ok(RejectedUnavailable)
                }
            }
            _ => Ok(RejectedKind),
        }
    }

    /// Actual visible stock-symbol toolbar actions and their current logical
    /// sizes; no app labels, no arbitrary editor/row resizing.
    pub fn native_symbol_button_minima(&self)->Vec<(crate::NativeMinimumBinding,[f32;2])>{
        self.project_native_actions().rows.iter().filter(|r|matches!(r.kind,NativeActionKind::Command|NativeActionKind::Navigation))
            .filter_map(|r|{
                let node=r.target.node;
                let item=self.snapshot.item(node)?;
                let w=item.node.width;let h=item.node.height;
                if !w.is_finite()||!h.is_finite()||w<=0.||h<=0.{return None;}
                let binding=self.engine.terminal_native_symbol_button(&self.snapshot,&self.companion,node)?;
                Some((binding,[w,h]))
            }).collect()
    }

    pub fn native_present_symbol_minima(&mut self,samples:&[(crate::NativeMinimumBinding,Option<[f32;2]>)])->Result<(),String>{
        if samples.is_empty(){return Ok(());}
        if self.awaiting_display{return Err("native minimum cannot alter a frame already handed to the display".into());}
        if self.engine.terminal_present_native_minima(&self.snapshot,&self.companion,samples)?{
            // A newly pushed route may already have an applied-but-unshown
            // revision. Never acknowledge an unsafe provisional geometry as
            // displayed. Refuse that unshown revision explicitly, keep the
            // previous actual presented frame, and ask for the corrected
            // full scene before staging any native control/action identity.
            if let Some(revision)=self.unshown.take(){
                if self.engine.refuse(self.acknowledgement(revision))!=Verdict::Accepted{
                    self.unshown=Some(revision);return Err("unable to retire unshown native minimum revision".into());
                }
            }
            self.settle()?;
        }
        Ok(())
    }

    /// Collect only live generated native adaptive-list row/card owners,
    /// not ordinary lists or authored explicit box properties.
    pub fn native_adaptive_metric_owners(&self)->Vec<crate::NativeAdaptiveMetricBinding>{
        let mut stack=self.snapshot.roots().to_vec();
        let mut out=Vec::new();
        while let Some(node)=stack.pop(){
            let Some(item)=self.snapshot.item(node)else{continue};
            if !self.native_projection_visible(node,false){continue;}
            if let Some(binding)=self.engine.terminal_adaptive_metric_binding(&self.snapshot,&self.companion,node){out.push(binding);}
            stack.extend(item.children.iter().copied());
        }
        out
    }

    /// Resolve the native stock metric offer in the actual Rust scene.
    pub fn native_present_adaptive_metrics(&mut self,samples:&[(crate::NativeAdaptiveMetricBinding,Option<crate::NativeAdaptiveMetricOffer>)])->Result<(),String>{
        if samples.is_empty(){return Ok(());}
        if self.awaiting_display{return Err("native adaptive metrics cannot change staged display revision".into());}
        if self.engine.terminal_present_adaptive_metrics(&self.snapshot,&self.companion,samples)?{
            if let Some(revision)=self.unshown.take(){
                if self.engine.refuse(self.acknowledgement(revision))!=Verdict::Accepted{
                    self.unshown=Some(revision);return Err("unable to retire unshown native adaptive metrics revision".into());
                }
            }
            self.settle()?;
        }
        Ok(())
    }

    /// Publish a complete host adaptive composition from a single resolved
    /// occurrence generation. Retire any provisional unshown revision before
    /// staging new native controls, exactly as other certified native turns.
    pub fn native_present_adaptive_presentation(
        &mut self,
        metrics:&[(crate::NativeAdaptiveMetricBinding,Option<crate::NativeAdaptiveMetricOffer>)],
        minima:&[(crate::NativeMinimumBinding,Option<[f32;2]>)],
        contours:&[(crate::NativeContourBinding,Option<[f32;3]>)],
    )->Result<(),String>{
        self.native_present_adaptive_inline_spans(metrics,minima,contours,&[])
    }

    /// Apply actual shape-safe parent-relative inline spans as part of the
    /// same complete composed native style transaction. This is a real
    /// solver geometry update, not a scaled native hit/paint transform.
    pub fn native_present_adaptive_inline_spans(
        &mut self,
        metrics:&[(crate::NativeAdaptiveMetricBinding,Option<crate::NativeAdaptiveMetricOffer>)],
        minima:&[(crate::NativeMinimumBinding,Option<[f32;2]>)],
        contours:&[(crate::NativeContourBinding,Option<[f32;3]>)],
        spans:&[(crate::NativeContourBinding,Option<crate::NativeAdaptiveInlineSpan>)],
    )->Result<(),String>{
        self.native_present_adaptive_shape(metrics,minima,contours,spans,&[])
    }

    /// Complete certified native adaptive shape presentation: optional
    /// passive scroll shell and independently validated actual rows.
    pub fn native_present_adaptive_shape(
        &mut self,
        metrics:&[(crate::NativeAdaptiveMetricBinding,Option<crate::NativeAdaptiveMetricOffer>)],
        minima:&[(crate::NativeMinimumBinding,Option<[f32;2]>)],
        contours:&[(crate::NativeContourBinding,Option<[f32;3]>)],
        spans:&[(crate::NativeContourBinding,Option<crate::NativeAdaptiveInlineSpan>)],
        viewports:&[(crate::NativeAdaptiveViewportBinding,Option<crate::NativeAdaptiveViewportShell>)],
    )->Result<(),String>{
        if metrics.is_empty()&&minima.is_empty()&&contours.is_empty()&&spans.is_empty()&&viewports.is_empty(){return Ok(());}
        if self.awaiting_display{return Err("native adaptive composition cannot change staged display revision".into());}
        if self.engine.terminal_present_adaptive_shape(&self.snapshot,&self.companion,metrics,minima,contours,spans,viewports)?{
            if let Some(revision)=self.unshown.take(){
                if self.engine.refuse(self.acknowledgement(revision))!=Verdict::Accepted{
                    self.unshown=Some(revision);return Err("unable to retire unshown adaptive composition revision".into());
                }
            }
            self.settle()?;
        }
        Ok(())
    }

    /// Exact live passive adaptive-only root scroll occurrence, not an
    /// independently scrollable nested list or mixed ordinary controls.
    pub fn native_adaptive_viewport_binding(&self,node:u32)->Option<crate::NativeAdaptiveViewportBinding>{
        self.engine.terminal_adaptive_viewport_binding(&self.snapshot,&self.companion,node)
    }

    /// Actual measured safe-area parent content bounds for a passive shell.
    pub fn native_adaptive_viewport_parent(&self,binding:&crate::NativeAdaptiveViewportBinding)->Option<[f32;2]>{
        self.engine.terminal_adaptive_viewport_parent(&self.snapshot,&self.companion,binding)
    }

    /// Real measured parent content bounds (physical-left, inline extent)
    /// for a certified live row, before the next shape span is admitted.
    pub fn native_contour_inline_parent(&self,binding:&crate::NativeContourBinding)->Option<[f32;2]>{
        self.engine.terminal_contour_inline_parent(&self.snapshot,&self.companion,binding)
    }

    pub fn native_contour_rows(&self,port:u32)->Vec<(crate::NativeContourBinding,Rect,Rect)>{
        self.project_native_actions().rows.iter().filter(|r|r.kind==NativeActionKind::Command).filter_map(|r|{
            let node=r.target.node;
            if !std::iter::successors(self.snapshot.parent(node),|&id|self.snapshot.parent(id)).any(|id|id==port){return None;}
            let binding=self.engine.terminal_contour_row(&self.snapshot,&self.companion,node)?;
            let (x,y,w,h)=self.snapshot.window_frame(node)?;
            let (px,py,pw,ph)=self.snapshot.window_frame(self.snapshot.parent(node)?)?;
            let row=Rect::snap(x,y,w,h);let parent=Rect::snap(px,py,pw,ph);
            if row.is_empty()||parent.is_empty(){return None;}
            Some((binding,row,parent))
        }).collect()
    }

    pub fn native_present_contour_rows(&mut self,samples:&[(crate::NativeContourBinding,Option<[f32;3]>)])->Result<(),String>{
        if samples.is_empty(){return Ok(());}
        if self.awaiting_display{return Err("contour cannot alter a staged display revision".into());}
        if self.engine.terminal_present_contour_rows(&self.snapshot,&self.companion,samples)?{
            if let Some(revision)=self.unshown.take(){
                if self.engine.refuse(self.acknowledgement(revision))!=Verdict::Accepted{
                    self.unshown=Some(revision);return Err("unable to retire unshown contour revision".into());
                }
            }
            self.settle()?;
        }
        Ok(())
    }

    pub fn native_passive_nested_list(&self,node:u32)->bool{
        self.native_semantic_list(node)&&self.engine.terminal_passive_nested_list(&self.snapshot,&self.companion,node)
    }

    /// Count currently visible declared scroll ports, without rasterizing a
    /// second frame. Adaptive native presenters use this when routes change.
    pub fn native_scroll_count(&self)->usize {
        let mut count=0;
        let mut stack=self.native_projection_stack();
        while let Some((id,raised_root))=stack.pop(){
            if !self.native_projection_visible(id,raised_root){continue;}
            if self.port(id).is_some(){count+=1;}
            if let Some(item)=self.snapshot.item(id){
                stack.extend(item.children.iter().rev().map(|&child|(child,false)));
            }
        }
        count
    }

    /// Settle a real native vertical scroll offset against the acknowledged
    /// shared scene and actual admitted scroll port. The native presenter
    /// owns kinetic motion; shared state/layout observes the final offset.
    pub fn dispatch_native_scroll(
        &mut self, scene:NativeSceneIdentity, node:u32, generation:u32, offset:f64,
    )->Result<NativeActionResult,String>{
        use NativeActionResult::*;
        if !self.native_action_presented(scene) || self.live_generation(node)!=Some(generation){
            return Ok(RejectedStale);
        }
        if !offset.is_finite() || offset<0. { return Ok(RejectedUnavailable); }
        let Some(shown)=self.presented.as_ref().and_then(|f|f.scrollers.iter().find(|s|s.node==node)).copied() else{
            return Ok(RejectedUnavailable);
        };
        let Some((_,most))=self.port(node) else{return Ok(RejectedUnavailable)};
        if offset>f64::from(most)+0.5{return Ok(RejectedUnavailable);}
        let wanted=(offset as f32).min(most);
        if wanted==shown.offset {return Ok(NoChange);}
        self.scroll_to(node,wanted,most);
        self.settle()?;
        Ok(Applied)
    }

    /// Native back gesture enters the shared route/session handling only for
    /// the displayed scene. Top-edge app close remains the launcher concern.
    pub fn dispatch_native_back(
        &mut self,
        scene: NativeSceneIdentity,
    ) -> Result<NativeActionResult, String> {
        if !self.native_action_presented(scene) {
            return Ok(NativeActionResult::RejectedStale);
        }
        self.key(Key::Back)?;
        Ok(NativeActionResult::Applied)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(model: &NativeActionModel, label: &str) -> NativeActionRow {
        model
            .rows
            .iter()
            .find(|r| r.label == label)
            .unwrap()
            .clone()
    }

    #[test]
    fn wire_scene_identity_never_loses_u64_precision() {
        let full = NativeSceneIdentity {
            session: u64::MAX,
            generation: u32::MAX,
            revision: (1u64 << 53) + 1,
            overlay_serial:u64::MAX,
        };
        assert_eq!(NativeSceneIdentity::from_token(&full.token()), Some(full));
        for invalid in [
            "",
            "1:2",
            "1:2:3",
            "1:2:3:4:5",
            "01:2:3",
            "1:4294967296:3",
            "1:2:+3",
            "1:2:18446744073709551616",
        ] {
            assert_eq!(NativeSceneIdentity::from_token(invalid), None);
        }
    }

    #[test]
    fn native_actions_are_plan_owned_generation_guarded_and_fail_closed() {
        let source = r#"component App:
  state shared = false
  state updated = false
  action toggle(next: bool):
    shared = next
  action start:
    updated = true
  view:
    column:
      button "Start" press=start testId="start"
      button "Disabled" disabled=true press=start
      button "Hidden" display="none" press=start
      input type="checkbox" switch aria-label="Share" checked=shared change=toggle testId="toggle"
      input aria-label="Host" value=""
      text (updated ? "started" : "idle") testId="state"
"#;
        let mut host = Host::boot_on_platform(
            contract::compile(source).unwrap(),
            "/",
            (),
            (),
            (240, 240),
            "asteroidos",
        )
        .unwrap();
        let pending = host.project_native_actions();
        assert_eq!(
            host.dispatch_native_action(row(&pending, "Start").target, NativeActionRequest::Press)
                .unwrap(),
            NativeActionResult::RejectedStale
        );
        host.frame().unwrap();
        let first = host.project_native_actions();
        assert_eq!(
            row(&first, "Share").kind,
            NativeActionKind::Toggle { checked: false }
        );
        assert_eq!(
            row(&first, "Host").kind,
            NativeActionKind::Unsupported { kind: "Field" }
        );
        assert_eq!(
            host.dispatch_native_action(row(&first, "Disabled").target, NativeActionRequest::Press)
                .unwrap(),
            NativeActionResult::RejectedUnavailable
        );
        assert!(first.rows.iter().all(|r| r.label != "Hidden"));
        let mut tampered = row(&first, "Start").target;
        tampered.generation = tampered.generation.wrapping_add(1);
        assert_eq!(
            host.dispatch_native_action(tampered, NativeActionRequest::Press)
                .unwrap(),
            NativeActionResult::RejectedStale
        );
        let toggle = row(&first, "Share").target;
        assert_eq!(
            host.dispatch_native_action(toggle, NativeActionRequest::Press)
                .unwrap(),
            NativeActionResult::RejectedKind
        );
        assert_eq!(
            host.dispatch_native_action(toggle, NativeActionRequest::SetToggle(true))
                .unwrap(),
            NativeActionResult::Applied
        );
        host.frame().unwrap();
        let next = host.project_native_actions();
        assert_eq!(
            row(&next, "Share").kind,
            NativeActionKind::Toggle { checked: true }
        );
        assert_eq!(
            host.dispatch_native_action(toggle, NativeActionRequest::SetToggle(false))
                .unwrap(),
            NativeActionResult::RejectedStale
        );
        assert_eq!(
            host.dispatch_native_action(
                row(&next, "Share").target,
                NativeActionRequest::SetToggle(true)
            )
            .unwrap(),
            NativeActionResult::NoChange
        );
        assert_eq!(
            host.dispatch_native_action(row(&next, "Start").target, NativeActionRequest::Press)
                .unwrap(),
            NativeActionResult::Applied
        );
        host.frame().unwrap();
        assert_eq!(host.text("state").as_deref(), Some("started"));
    }

    #[test]
    fn native_route_back_reuses_shared_navigation_and_rejects_retired_targets() {
        let source = r#"routes nav:
  home "/" Home:
    detail "/detail" Detail
component App:
  view:
    main width="100%" height="100%":
      outlet
component Home:
  action open:
    nav = push(nav, "/detail")
  view:
    button "Open" press=open
component Detail:
  view:
    button "Detail"
"#;
        let mut host = Host::boot_on_platform(
            contract::compile(source).unwrap(),
            "/",
            (),
            (),
            (240, 240),
            "asteroidos",
        )
        .unwrap();
        host.frame().unwrap();
        let home = host.project_native_actions();
        assert_eq!(
            host.dispatch_native_action(row(&home, "Open").target, NativeActionRequest::Press)
                .unwrap(),
            NativeActionResult::Applied
        );
        host.frame().unwrap();
        let detail = host.project_native_actions();
        assert_eq!(detail.route, "/detail");
        assert_eq!(
            host.dispatch_native_back(home.scene).unwrap(),
            NativeActionResult::RejectedStale
        );
        assert_eq!(
            host.dispatch_native_back(detail.scene).unwrap(),
            NativeActionResult::Applied
        );
        host.frame().unwrap();
        assert_eq!(host.project_native_actions().route, "/");
    }
}

#[cfg(test)]
mod demo_matrix;

/// One app-declared native child. Props are shared plan values, not host UI state.
#[cfg(all(feature = "native-view-actions", exact_native))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeViewBinding {
    pub target: NativeActionTarget,
    pub package: String,
    pub tag: String,
    pub props: std::collections::BTreeMap<String,String>,
}

#[cfg(all(feature = "native-view-actions", exact_native))]
impl<C: Calls,H: Http> Host<C,H> {
    /// Resolve a visible native child against the actual plan declaration and
    /// current scene payload. No toolkit provider is inferred from this row.
    pub fn native_view_binding(&self, target:NativeActionTarget)->Result<NativeViewBinding,String>{
        if target.scene!=self.native_scene_identity() || self.live_generation(target.node)!=Some(target.generation)
            || !self.native_projection_visible(target.node,false) {
            return Err("native view target no longer mounted".into());
        }
        let item=self.snapshot.item(target.node).ok_or("missing native view")?;
        if Kind::of(item.node.kind)!=Some(Kind::NativeView){return Err("target is not a native view".into());}
        let (_,data)=self.snapshot.row::<exact_scene::NativeViewData>(target.node).ok_or("missing native view payload")?;
        let (tag,props)=data.split_once('\0').ok_or("invalid native view payload")?;
        let plan=self.engine.plan();
        let mut declarations=plan.views.iter().filter(|row|plan.str(row.tag)==tag);
        let declaration=declarations.next().ok_or("undeclared native view")?;
        if declarations.next().is_some(){return Err("ambiguous native view declaration".into());}
        let props=serde_json::from_str(props).map_err(|e|format!("invalid native view props: {e}"))?;
        Ok(NativeViewBinding{target,package:plan.str(declaration.package).to_owned(),tag:tag.to_owned(),props})
    }

    /// Native child events only from the shown current incarnation.
    /// Exact validates the app-declared event name and typed payload.
    pub fn dispatch_native_view_event(&mut self,target:NativeActionTarget,name:&str,args:Vec<serde_json::Value>)
        ->Result<NativeActionResult,String>{
        use NativeActionResult::*;
        if !self.native_action_presented(target.scene) || self.live_generation(target.node)!=Some(target.generation){
            return Ok(RejectedStale);
        }
        if self.native_view_binding(target).is_err() || !self.enabled(target.node) {
            return Ok(RejectedUnavailable);
        }
        if name.is_empty() || name.len()>128 || args.len()>16 {return Ok(RejectedKind);}
        let value=serde_json::json!({"exact:event":name,"args":args}).to_string();
        if value.len()>65536 {return Ok(RejectedKind);}
        let target=exact_scene::Target::new(self.snapshot.header.revision,target.node,target.generation);
        if self.engine.post(Event::Native{target,kind:exact_scene::NativeEvent::Message,request:0,value})!=Verdict::Queued {
            return Ok(RejectedKind);
        }
        match self.engine.run() {
            Verdict::Accepted=>{self.settle()?;Ok(Applied)},
            Verdict::Dropped=>{self.settle()?;Ok(RejectedStale)},
            Verdict::CommitRefused=>{self.settle()?;Ok(RejectedKind)},
            other=>Err(format!("unexpected native view event verdict {other:?}")),
        }
    }
}
