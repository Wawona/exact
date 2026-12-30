//! Single vertical watch scroll-port admission. No duplicate native state:
//! coordinates, content extent, visible targets and offset come from Exact.
use crate::{Calls,Http,NativeActionKind,NativeActionResult,NativeListItem,NativeListModel,
    NativeSceneIdentity,NativeCaptionRun,Rect,WatchSession};
use std::collections::BTreeSet;

/// Actual shared vertical scroll port and its measured content extent.
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct NativeScrollTarget {
    /// Current shared scroll node.
    pub node:u32,
    /// Node incarnation.
    pub generation:u32,
    /// Native viewport in absolute logical screen coordinates.
    pub port:Rect,
    /// Actual content height from shared layout.
    pub content_height:f32,
    /// Acknowledged shared scroll offset in logical pixels.
    pub offset:f32,
}

/// One actual model item inside the native scroll port or a fixed header.
#[derive(Clone,Debug)]
pub struct NativeScrollRow {
    /// Shared item (action with scene identity, or passive label).
    pub item:NativeListItem,
    /// Content-relative rectangle if scrolling, otherwise screen rectangle.
    pub rect:Rect,
    /// Whether to mount the item inside the native scrolling content.
    pub scrolling:bool,
}

/// Admitted native vertical scene; the native toolkit owns kinetic movement.
#[derive(Clone,Debug)]
pub struct NativeScrollScene {
    /// Shared scene and ordered semantic model.
    pub model:NativeListModel,
    /// Independent actual native frame epoch, present only in opt-in mode.
    pub presentation:Option<crate::NativeScrollPresentation>,
    /// The single admitted vertical port.
    pub target:NativeScrollTarget,
    /// Actual layout rows, including off-screen content.
    pub rows:Vec<NativeScrollRow>,
    /// Authored descendant captions and their real shared row-local geometry.
    pub captions:std::collections::HashMap<u32,Vec<NativeCaptionRun>>,
    /// Opaque authored backdrop geometry, with scroll-content or screen coordinates.
    pub paint:Vec<(Rect,u32,bool)>,
}

pub(crate) struct ScrollGuard {
    pub scene:NativeSceneIdentity,
    pub presentation:Option<crate::NativeScrollPresentation>,
    pub target:NativeScrollTarget,
    pub visible:BTreeSet<u32>,
}

#[derive(Default)]
pub(crate) struct NativePassiveShapeState {
    generation:u64,
    metrics:Vec<exact_linux::NativeAdaptiveMetricBinding>,
    minima:Vec<exact_linux::NativeMinimumBinding>,
    spans:Vec<exact_linux::NativeContourBinding>,
    shell:Option<(exact_linux::NativeAdaptiveViewportBinding,exact_linux::NativeAdaptiveViewportShell)>,
    blocked:Option<exact_linux::NativeAdaptiveViewportBinding>,
    refusal:Option<String>,
}

pub(crate) struct ContourLease {
    binding:exact_linux::NativeContourBinding,
    baseline:i32,
    parent_width:i32,
    height:i32,
    floor:i32,
    width:i32,
}

impl<C:Calls,H:Http> WatchSession<C,H>{
    fn safe_native_rect(&self,rect:Rect)->bool {
        let (w,h)=self.region.viewport().size();
        !rect.is_empty() && rect.x>=0 && rect.y>=0
            && rect.x+rect.w<=w as i32 && rect.y+rect.h<=h as i32
            && self.region.safe_spans(rect.y as u32,(rect.y+rect.h) as u32,0).iter()
                .any(|s|s.left<=rect.x as u32 && s.right>=(rect.x+rect.w) as u32)
    }

    /// Admit exactly one measured vertical port, with real unscrolled layout
    /// rows from the shared snapshot. Off-screen rows may be mounted but
    /// cannot dispatch until fully visible in an acknowledged safe frame.
    pub fn stage_native_scroll_scene(&mut self)->Result<NativeScrollScene,String>{
        if self.native_scroll_epoch.as_ref().is_some_and(|state|state.active()){
            return Err("native movement stages only through its coalesced drain".into());
        }
        self.stage_native_scroll_scene_inner()
    }

    pub(crate) fn stage_native_scroll_scene_inner(&mut self)->Result<NativeScrollScene,String>{
        if self.pending_native_list.is_some(){return Err("native frame already pending".into());}
        if let Some(state)=self.native_scroll_epoch.as_mut(){state.ensure_can_stage()?;}
        if self.native_scroll_epoch.is_some()&&self.native_contour_enabled{
            return Err("native movement cannot compose legacy contour mode".into());
        }
        if self.native_passive_shape.is_some(){self.prepare_native_passive_shape()?;}
        let result=self.stage_native_scroll_internal(
            #[cfg(all(feature = "native-views", exact_native))]
            None
        );
        if let Err(error)=&result{
            if self.native_passive_shape_active()&&self.pending_native_list.is_none(){
                let provider=self.native_adaptive_metrics.ok_or("native shape has no actual stock metric provider")?;
                let binding=self.native_passive_shape.as_ref().and_then(|s|s.shell.as_ref()).map(|(b,_)|b.clone());
                self.passive_shape_conservative(provider,binding,format!("native scene refused passive shape: {error}"))?;
                return self.stage_native_scroll_internal(
                    #[cfg(all(feature = "native-views", exact_native))]
                    None
                );
            }
        }
        result
    }

    /// Stage a normal shared scroll scene under the native-child registry.
    /// No embedded children are admitted in the scroll port yet. An empty
    /// mount receipt retires previous-grid views rather than leaking their
    /// authority when an adaptive route returns to its list.
    #[cfg(all(feature = "native-views", exact_native))]
    pub fn stage_native_scroll_with_views(&mut self, registry:&mut crate::NativeViewRegistry)
        -> Result<NativeScrollScene,String>{
        if self.native_scroll_epoch.is_some(){return Err("native child epoch receipts not admitted by scroll trial".into());}
        if self.native_passive_shape.is_some(){self.prepare_native_passive_shape()?;}
        self.stage_native_scroll_internal(Some(registry))
    }

    /// Isolated settled native shape presenter. The real native stock metric
    /// provider must already be installed; the older independent contour
    /// and metric/minimum leases cannot run at the same time. A real active
    /// adaptive-only port may use the passive full-display shell; ordinary,
    /// mixed, obstructed or unsupported geometry stays conservative.
    /// Continuous native motion/input admission is a separate qualification.
    pub fn stage_native_passive_shape_scene(&mut self)->Result<NativeScrollScene,String>{
        if self.pending_native_list.is_some()||self.native_contour_enabled
            ||self.native_scroll_epoch.as_ref().is_some_and(|state|state.active())
            ||!self.native_adaptive_metric_leases.is_empty()||!self.native_symbol_minima.is_empty()
            ||self.native_adaptive_metrics.is_none(){
            return Err("native passive shape requires an isolated measured stock provider".into());
        }
        if let Some(state)=self.native_scroll_epoch.as_mut(){state.ensure_can_stage()?;}
        if self.native_passive_shape.is_none(){self.native_passive_shape=Some(Default::default());}
        self.stage_native_scroll_scene()
    }

    /// Whether the actual currently admitted scene has a passive shape shell.
    pub fn native_passive_shape_active(&self)->bool{
        self.native_passive_shape.as_ref().is_some_and(|s|s.shell.is_some())
    }

    /// Specific conservative fallback reason for the current isolated
    /// passive shape trial, not a claim that a native shell was admitted.
    pub fn native_passive_shape_refusal(&self)->Option<&str>{
        self.native_passive_shape.as_ref()?.refusal.as_deref()
    }

    pub(crate) fn revoke_native_passive_shape(&mut self)->Result<(),String>{
        if self.pending_native_list.is_some(){return Err("native shape frame pending".into());}
        let Some(old)=self.native_passive_shape.take()else{return Ok(())};
        let metrics=old.metrics.iter().map(|b|(b.clone(),None)).collect::<Vec<_>>();
        let minima=old.minima.iter().map(|b|(b.clone(),None)).collect::<Vec<_>>();
        let spans=old.spans.iter().map(|b|(b.clone(),None)).collect::<Vec<_>>();
        let shells=old.shell.as_ref().map(|(b,_)|(b.clone(),None)).into_iter().collect::<Vec<_>>();
        if let Err(error)=self.host.native_present_adaptive_shape(&metrics,&minima,&[],&spans,&shells){
            self.native_passive_shape=Some(old);return Err(error);
        }
        Ok(())
    }

    /// Stock compact symbol buttons receive an actual native minimum box,
    /// and verified symmetric toolbar reserves mirror it. The existing safe
    /// scene gate then measures real Rust layout and rejects any overlap.
    fn normalize_native_symbol_minima(&mut self)->Result<(),String>{
        let candidates=self.host.native_symbol_button_minima();let mut updates=Vec::new();let mut next=Vec::new();
        for old in &self.native_symbol_minima{
            if !candidates.iter().any(|(new,_)|new==old){updates.push((old.clone(),None));}
        }
        for (binding,size) in candidates{
            let retained=self.native_symbol_minima.iter().any(|r|r.owner==binding.owner);
            let exact=self.native_symbol_minima.contains(&binding);
            if (size[0]<40.||size[1]<40.)||(retained&&!exact){updates.push((binding.clone(),Some([40.,40.])));}
            if retained||size[0]<40.||size[1]<40.{next.push(binding);}
        }
        self.host.native_present_symbol_minima(&updates)?;
        self.native_symbol_minima=next;
        Ok(())
    }

    /// Enable the legacy native adaptive-list contour trial independently
    /// of stock kinetic scroll. A strict epoch session refuses this
    /// incompatible opt-in rather than exposing a legacy input path.
    pub fn enable_native_contour_trial(&mut self){
        if self.native_scroll_epoch.is_none(){self.native_contour_enabled=true;}
    }
    /// Whether the current measured native scroll owner has contour rows.
    pub fn native_contour_live(&self)->bool{self.native_contour_enabled&&!self.native_contour_leases.is_empty()}

    pub(crate) fn clear_native_contour(&mut self)->Result<(),String>{
        let updates=self.native_contour_leases.iter().map(|l|(l.binding.clone(),None)).collect::<Vec<_>>();
        self.host.native_present_contour_rows(&updates)?;
        self.native_contour_leases.clear();self.native_contour_prepared=false;Ok(())
    }

    fn normalize_native_contour(&mut self,target:NativeScrollTarget)->Result<bool,String>{
        if !self.native_contour_enabled{return Ok(false);}
        let candidates=self.host.native_contour_rows(target.node);
        if candidates.len()>128{return Err("native contour active owner limit".into());}
        let mut updates=Vec::new();let mut next=Vec::new();
        for old in &self.native_contour_leases{
            if !candidates.iter().any(|(b,_,p)|b==&old.binding&&p.w==old.parent_width){
                updates.push((old.binding.clone(),None));
            }
        }
        for (binding,row,parent) in candidates{
            let old=self.native_contour_leases.iter().find(|old|old.binding==binding);
            if old.is_some_and(|old|old.parent_width!=parent.w){continue;}
            let baseline=old.map_or(row.w,|l|l.baseline);
            let height=old.map_or(row.h,|l|l.height);
            let floor=old.map_or(40,|l|l.floor);
            if baseline<40||height<32{continue;}
            let y=(row.y as f32-target.offset).max(target.port.y as f32);
            let b=(row.y as f32+row.h as f32-target.offset).min((target.port.y+target.port.h) as f32);
            let band_height=(b-y).max(0.) as u32;
            let (screen_w,screen_h)=self.region.viewport().size();
            let center_top=screen_h.saturating_sub(row.h as u32)/2;
            let center_bottom=(center_top+row.h as u32).min(screen_h);
            let center=self.region.safe_spans(center_top,center_bottom,0).iter().map(|s|s.right-s.left).max().unwrap_or(screen_w).max(1);
            // The current conservative scroll port is safe at every Y.
            // Normalized full-band contour gives true row reflow inside that
            // authored width, preserving the user's legibility floor.
            let ratio=if band_height>=1{
                let top=y.floor().max(0.) as u32;let bottom=b.ceil().min(screen_h as f32) as u32;
                self.region.safe_spans(top,bottom,0).iter().map(|s|s.right-s.left).max()
                    .map_or(1.,|w|(w as f32/center as f32).clamp(0.72,1.))
            }else{1.};
            let width=((baseline as f32*ratio).floor() as i32).max(floor).min(baseline);
            if width!=row.w || old.is_some_and(|old|old.width!=width) {
                if width==baseline{updates.push((binding.clone(),None));}
                else{let delta=(baseline-width)as f32/2.;updates.push((binding.clone(),Some([width as f32,delta,delta])));}
            }
            next.push(ContourLease{binding,baseline,parent_width:parent.w,height,floor,width});
        }
        let changed=!updates.is_empty();
        self.host.native_present_contour_rows(&updates)?;
        if changed {
            // A genuine native text measure may wrap after width reflow.
            // Continuous width morph must not feed back into vertical scroll
            // extent. Retire that unsafe provisional width before display,
            // restoring the last known full-height-safe width. No text scales
            // or invented line clamp; only actual remeasured geometry passes.
            let measured=self.host.native_contour_rows(target.node);
            let mut corrections=Vec::new();
            for lease in &mut next {
                let Some((_,row,_))=measured.iter().find(|(binding,_,_)|binding==&lease.binding) else{continue};
                if row.h!=lease.height {
                    let previous=self.native_contour_leases.iter().find(|old|old.binding==lease.binding)
                        .map_or(lease.baseline,|old|old.width);
                    lease.width=previous;lease.floor=lease.floor.max(previous);
                    let sample=if previous==lease.baseline{None}else{let delta=(lease.baseline-previous) as f32/2.;Some([previous as f32,delta,delta])};
                    corrections.push((lease.binding.clone(),sample));
                }
            }
            if !corrections.is_empty(){
                self.host.native_present_contour_rows(&corrections)?;
                let measured=self.host.native_contour_rows(target.node);
                if next.iter().any(|lease|measured.iter().find(|(binding,_,_)|binding==&lease.binding).is_some_and(|(_,row,_)|row.h!=lease.height)){
                    return Err("adaptive contour cannot preserve actual native row height".into());
                }
            }
        }
        self.native_contour_leases=next;
        Ok(changed)
    }

    fn passive_port_is_actual(&self,port:Rect)->bool{
        let Some(shell)=self.region.passive_inline_shell()else{return false};
        let Some(insets)=self.region.rectangular_content_insets(40,32)else{return false};
        let(_,h)=self.region.viewport().size();
        port.x==shell.left as i32&&port.w==(shell.right-shell.left)as i32
            &&port.y>=insets.top as i32&&port.h>0
            &&port.y+port.h<=(h-insets.bottom)as i32
    }

    fn passive_shape_conservative(
        &mut self,provider:crate::NativeStockAdaptiveMetrics,
        blocked:Option<exact_linux::NativeAdaptiveViewportBinding>,refusal:String,
    )->Result<(),String>{
        self.revoke_native_passive_shape()?;
        let metrics=self.host.native_adaptive_metric_owners();
        let minima=self.host.native_symbol_button_minima().into_iter()
            .filter(|(_,size)|size[0]<40.||size[1]<40.).map(|(b,_)|b).collect::<Vec<_>>();
        let metric_samples=metrics.iter().map(|b|(b.clone(),Some(provider.offer()))).collect::<Vec<_>>();
        let minimum_samples=minima.iter().map(|b|(b.clone(),Some([40.,40.]))).collect::<Vec<_>>();
        self.host.native_present_adaptive_shape(&metric_samples,&minimum_samples,&[],&[],&[])?;
        self.native_passive_shape=Some(NativePassiveShapeState{generation:provider.generation,metrics,minima,blocked,refusal:Some(refusal),..Default::default()});
        Ok(())
    }

    fn prepare_native_passive_shape(&mut self)->Result<(),String>{
        if self.pending_native_list.is_some()||self.native_contour_enabled
            ||!self.native_adaptive_metric_leases.is_empty()||!self.native_symbol_minima.is_empty(){
            return Err("native passive shape has pending frame or incompatible legacy lease".into());
        }
        let provider=self.native_adaptive_metrics.ok_or("native shape has no actual stock metric provider")?;
        let physical=self.region.passive_inline_shell();
        let staged=self.host.stage_with(|_,_,_|false);
        let mut port=match self.actual_root_scroller(&staged){
            Ok(port)=>port,
            Err(error)=>{self.revoke_native_passive_shape()?;return Err(error);}
        };
        let mut binding=physical.and_then(|_|self.host.native_adaptive_viewport_binding(port.node));
        let change=self.native_passive_shape.as_ref().is_some_and(|old|{
            old.generation!=0&&(old.generation!=provider.generation
                ||old.shell.as_ref().is_some_and(|(b,_)|Some(b)!=binding.as_ref())
                ||old.blocked.as_ref().is_some_and(|b|Some(b)!=binding.as_ref()))
        });
        if change{
            self.revoke_native_passive_shape()?;
            self.native_passive_shape=Some(Default::default());
            let staged=self.host.stage_with(|_,_,_|false);
            port=self.actual_root_scroller(&staged)?;
            binding=physical.and_then(|_|self.host.native_adaptive_viewport_binding(port.node));
        }
        let old=self.native_passive_shape.as_ref().ok_or("native shape state absent")?;
        // A previously refused shell is not retried on the same measured
        // route/generation until a genuinely new owner or viewport arrives.
        let blocked=old.blocked.clone();
        let refusal=old.refusal.clone();
        let mut shell=None;
        if let(Some(physical),Some(candidate))=(physical,binding.as_ref()){
            if blocked.as_ref()!=Some(candidate){
                if let Some([parent_left,parent_inline])=self.host.native_adaptive_viewport_parent(candidate){
                    let left=parent_left-physical.left as f32;
                    let right=physical.right as f32-parent_left-parent_inline;
                    let former=old.shell.as_ref().is_some_and(|(b,_)|b==candidate);
                    let baseline=(port.port.x as f32-parent_left).abs()<=1.
                        &&(port.port.w as f32-parent_inline).abs()<=1.;
                    if left>=0.&&right>=0.&&(baseline||former&&self.passive_port_is_actual(port.port)){
                        shell=Some((candidate.clone(),exact_linux::NativeAdaptiveViewportShell{
                            parent_inline,left_extension:left,right_extension:right,
                        }));
                    }
                }
            }
        }
        if old.shell.is_some()&&shell.is_none(){
            return self.passive_shape_conservative(provider,binding,"active passive viewport geometry no longer valid".into());
        }
        let metrics=self.host.native_adaptive_metric_owners();
        let minima=self.host.native_symbol_button_minima().into_iter()
            .filter(|(b,size)|size[0]<40.||size[1]<40.||old.minima.contains(b)).map(|(b,_)|b).collect::<Vec<_>>();
        let mut metric_samples=old.metrics.iter().filter(|b|!metrics.contains(b)).map(|b|(b.clone(),None)).collect::<Vec<_>>();
        metric_samples.extend(metrics.iter().map(|b|(b.clone(),Some(provider.offer()))));
        let mut minimum_samples=old.minima.iter().filter(|b|!minima.contains(b)).map(|b|(b.clone(),None)).collect::<Vec<_>>();
        minimum_samples.extend(minima.iter().map(|b|(b.clone(),Some([40.,40.]))));
        let clear_spans=old.spans.iter().map(|b|(b.clone(),None)).collect::<Vec<_>>();
        let shells=shell.as_ref().map(|(b,s)|(b.clone(),Some(*s))).into_iter().collect::<Vec<_>>();
        // Settle the actual stock metric + shell while unshown, with prior
        // row span contributors revoked. Only then measure containing spans
        // against the real expanded parent geometry. No native paint yet.
        if let Err(error)=self.host.native_present_adaptive_shape(&metric_samples,&minimum_samples,&[],&clear_spans,&shells){
            if shell.is_some(){return self.passive_shape_conservative(provider,binding,format!("actual solver refused passive shell: {error}"));}
            return Err(error);
        }
        let refusal=if shell.is_some(){None}else{refusal.or_else(||Some("no admitted adaptive-only passive shell or physical parent".into()))};
        self.native_passive_shape=Some(NativePassiveShapeState{
            generation:provider.generation,metrics,minima,shell,blocked,refusal,spans:Vec::new(),
        });
        if !self.native_passive_shape_active(){return Ok(());}
        let expanded=self.host.stage_with(|_,_,_|false);
        let port=match self.actual_root_scroller(&expanded){
            Ok(port)=>port,
            Err(error)=>return self.passive_shape_conservative(provider,binding,format!("expanded root scroll refused: {error}")),
        };
        if !self.passive_port_is_actual(port.port){
            return self.passive_shape_conservative(provider,binding,format!("actual passive port {:?} differs from physical shell",port.port));
        }
        let rows=self.host.native_contour_rows(port.node);
        if rows.is_empty()||rows.len()>128{return self.passive_shape_conservative(provider,binding,"no bounded actual adaptive rows".into());}
        let mut spans=Vec::new();
        for (row_binding,row,_) in rows{
            let physical_top=row.y as f32-port.offset;
            let physical_bottom=physical_top+row.h as f32;
            let top=physical_top.max(port.port.y as f32);
            let bottom=physical_bottom.min((port.port.y+port.port.h)as f32);
            if bottom<=top{continue;}
            let fully_visible=physical_top>=port.port.y as f32&&physical_bottom<=(port.port.y+port.port.h)as f32;
            let Some([parent_left,parent_inline])=self.host.native_contour_inline_parent(&row_binding)else{
                return self.passive_shape_conservative(provider,binding,"missing actual measured row parent".into());
            };
            let parent_right=parent_left+parent_inline;
            let safe=self.region.safe_spans(top.floor().max(0.)as u32,bottom.ceil()as u32,0);
            let candidate=safe.into_iter().filter_map(|span|{
                let left=(span.left as f32).max(parent_left);
                let right=(span.right as f32).min(parent_right);
                (right-left>=40.).then_some((left,right))
            }).max_by(|a,b|(a.1-a.0).total_cmp(&(b.1-b.0)));
            if let Some((left,right))=candidate{
                spans.push((row_binding,Some(exact_linux::NativeAdaptiveInlineSpan{
                    parent_inline,start:left-parent_left,extent:right-left,
                })));
            }else if fully_visible{
                return self.passive_shape_conservative(provider,binding,"fully visible row has no safe full-band target".into());
            }
            // A partially clipped edge row can remain mounted without an
            // available action. Native full-box hit/clip checks below, never
            // the passive viewport itself, determine event admission.
        }
        let state=self.native_passive_shape.as_ref().unwrap();
        let metric_samples=state.metrics.iter().map(|b|(b.clone(),Some(provider.offer()))).collect::<Vec<_>>();
        let minimum_samples=state.minima.iter().map(|b|(b.clone(),Some([40.,40.]))).collect::<Vec<_>>();
        let shells=state.shell.as_ref().map(|(b,s)|(b.clone(),Some(*s))).into_iter().collect::<Vec<_>>();
        if let Err(error)=self.host.native_present_adaptive_shape(&metric_samples,&minimum_samples,&[],&spans,&shells){
            return self.passive_shape_conservative(provider,binding,format!("actual row span solver refused: {error}"));
        }
        self.native_passive_shape.as_mut().unwrap().spans=spans.into_iter().map(|(b,_)|b).collect();
        Ok(())
    }

    fn actual_root_scroller(&self,staged:&exact_linux::Painted)->Result<exact_linux::paint::Scroller,String>{
        // A grouped, intrinsic eager list can carry a passive clip and report
        // a SCROLLS flag even though it has no independent scroll range.
        // The *unclipped* layout height, not the viewport-intersected paint
        // rectangle, determines its range. Keep exactly one top-level
        // owner; never convert an actually scrollable nested list or another
        // root scroll into the same native port.
        let snapshot=self.host.snapshot();
        let descendant=|node:u32,ancestor:u32|{
            let mut parent=snapshot.parent(node);
            while let Some(id)=parent {
                if id==ancestor{return true;}
                parent=snapshot.parent(id);
            }
            false
        };
        let active_ports=staged.scrollers.iter().filter(|p|!(p.port.is_empty() && p.content==0. && p.offset==0.
            && self.host.native_authored_hidden(p.node)
            && snapshot.item(p.node).is_some_and(|item|item.node.width==0. && item.node.height==0.)))
            .collect::<Vec<_>>();
        let root_ports=active_ports.iter().copied().filter(|p|!active_ports.iter()
            .any(|other|other.node!=p.node && descendant(p.node,other.node))).collect::<Vec<_>>();
        let [port]=root_ports.as_slice() else{
            let ports=staged.scrollers.iter().map(|p|(p.node,p.port,p.content,p.offset)).collect::<Vec<_>>();
            return Err(format!("native scroll requires exactly one root vertical port, observed {ports:?}"));
        };
        for nested in active_ports.iter().copied().filter(|p|p.node!=port.node){
            let role_list=self.host.native_passive_nested_list(nested.node);
            let raw_height=snapshot.item(nested.node).map(|item|item.node.height).ok_or("missing nested scroll occurrence")?;
            if !role_list || !descendant(nested.node,port.node) || !raw_height.is_finite()
                || !nested.content.is_finite() || nested.content>raw_height || nested.offset!=0. {
                return Err(format!("nested native scroll has independent range or unsupported clip: node={} raw={} content={} offset={}",
                    nested.node,raw_height,nested.content,nested.offset));
            }
        }
        if !port.content.is_finite() || port.content<0.
            || !port.offset.is_finite() || port.offset<0. {
            return Err("native scroll port invalid extent".into());
        }
        Ok(**port)
    }

    fn stage_native_scroll_internal(&mut self,
        #[cfg(all(feature = "native-views", exact_native))]
        registry:Option<&mut crate::NativeViewRegistry>
    )->Result<NativeScrollScene,String>{
        if self.pending_native_list.is_some(){return Err("native frame already pending".into());}
        if self.native_passive_shape.is_none(){
            self.normalize_native_symbol_minima()?;
            self.normalize_adaptive_metrics()?;
        }
        let model=self.host.project_native_list();
        let mut visual=Vec::new();
        let staged=self.host.stage_with(|node,_,rect|{
            visual.push((node,rect));
            false
        });
        let port=self.actual_root_scroller(&staged)?;
        let wide=self.native_passive_shape.as_ref().and_then(|state|state.shell.as_ref())
            .is_some_and(|(binding,_)|binding.owner.node==port.node&&self.passive_port_is_actual(port.port));
        if !wide&&!self.safe_native_rect(port.port){return Err("native scroll port outside safe region".into());}
        let snapshot=self.host.snapshot();
        let generation=snapshot.item(port.node).ok_or("missing scroll node")?.node.generation;
        let target=NativeScrollTarget{node:port.node,generation,port:port.port,content_height:port.content,offset:port.offset};
        if self.native_contour_enabled && !self.native_contour_prepared {
            self.native_contour_prepared=true;
            if self.normalize_native_contour(target)? {
                return self.stage_native_scroll_internal(
                    #[cfg(all(feature = "native-views", exact_native))]
                    registry
                );
            }
        }
        self.native_contour_prepared=false;
        let snapshot=self.host.snapshot();

        let mut rows:Vec<NativeScrollRow>=Vec::new();
        let mut visible=BTreeSet::new();
        let mut captions=std::collections::HashMap::new();
        let in_port=|node:u32|{
            let mut ancestor=snapshot.parent(node);
            while let Some(id)=ancestor {
                if id==port.node{return true;}
                ancestor=snapshot.parent(id);
            }
            false
        };
        let model_nodes=model.items.iter().filter_map(|item|match item{
            NativeListItem::Text{node,..}=>Some(*node),
            NativeListItem::Action(a)=>Some(a.target.node),
            NativeListItem::Unsupported{node,..}=>Some(*node)
        }).collect::<BTreeSet<_>>();
        let content_bounds=Rect{x:0,y:0,w:port.port.w,h:port.content.ceil() as i32};
        for item in &model.items {
            let (node,action)=match item {
                NativeListItem::Text{node,..}=>(*node,false),
                NativeListItem::Action(row) if matches!(row.kind,NativeActionKind::Command)=>(row.target.node,true),
                NativeListItem::Unsupported{node,..} if self.host.native_caption_visible(*node)
                    && snapshot.name(*node).is_none_or(|name|name.is_empty())
                    && self.host.companion().nodes.get(node).and_then(|m|m.image_source.as_deref())
                        .and_then(|src|src.strip_prefix("symbol:")).and_then(crate::qt::native_glyph).is_some()=>(*node,false),
                _=>return Err(format!("unsupported native scroll item {item:?}"))
            };
            let scrolling=in_port(node);
            let (x,y,w,h)=snapshot.window_frame(node).ok_or("missing native scroll item layout")?;
            let raw=Rect::snap(x,y,w,h);
            let rect=if scrolling {Rect{x:raw.x-port.port.x,y:raw.y-port.port.y,w:raw.w,h:raw.h}} else {raw};
            if rect.is_empty() || (action && (rect.w<40 || rect.h<32)){
                return Err(format!("native scroll item {node} undersized: {rect:?}, action={action}, scrolling={scrolling}, item={item:?}, port={:?}",port.port));
            }
            if scrolling {
                if rect.x<0 || rect.y<0 || rect.x+rect.w>port.port.w || (rect.y+rect.h) as f32>port.content+1. {
                    return Err(format!("native scroll row {node} {rect:?} beyond measured content {content_bounds:?} port {:?}",port.port));
                }
            }else if !self.safe_native_rect(rect) || !rect.intersect(port.port).is_empty(){
                return Err(format!("fixed native scroll item {node} overlaps port or unsafe region"));
            }
            if rows.iter().any(|r|r.scrolling==scrolling && !r.rect.intersect(rect).is_empty()){
                return Err(format!("native scroll rows overlap at {node}"));
            }
            if wide&&action&&scrolling{
                let actual_y=raw.y as f32-port.offset;
                let fully_visible=actual_y>=port.port.y as f32
                    &&actual_y+raw.h as f32<=(port.port.y+port.port.h)as f32;
                if fully_visible&&!self.safe_native_rect(Rect::snap(raw.x as f32,actual_y,raw.w as f32,raw.h as f32)){
                    return Err(format!("fully visible native adaptive row {node} outside actual shape band"));
                }
            }
            if action && staged.controls.iter().any(|control|control.node==node
                && !control.pointer_ignored && control.rect.intersect(control.clip)==control.rect
                && self.safe_native_rect(control.rect)){
                visible.insert(node);
            }
            if action {
                // A native command retains one accessible name/action, while
                // independently authored passive text descendants keep their
                // actual geometry, typography and resolved semantic ink.
                let mut stack=snapshot.item(node).ok_or("missing caption owner")?
                    .children.iter().rev().copied().collect::<Vec<_>>();
                let mut runs=Vec::new();
                let mut atomic=false;
                while let Some(child)=stack.pop(){
                    let Some(part)=snapshot.item(child) else{continue};
                    if !self.host.native_caption_visible(child){continue;}
                    if !part.children.is_empty(){
                        stack.extend(part.children.iter().rev().copied());
                        continue;
                    }
                    let text=exact_linux::paint::label(snapshot,child);
                    if text.is_empty(){continue;}
                    let (cx,cy,cw,ch)=snapshot.window_frame(child).ok_or("missing scroll caption geometry")?;
                    let cr=Rect::snap(cx,cy,cw,ch);
                    // Both edges snap on the same absolute pixel grid.
                    let mut caption=Rect{x:rect.x+cr.x-raw.x,y:rect.y+cr.y-raw.y,w:cr.w,h:cr.h};
                    let atomic_label=cr.w==0&&cr.h==0;
                    if atomic_label {
                        // A plain atomic native control delegates its only label
                        // to the toolkit; the core intentionally has no separate
                        // text box. Its actual admitted owner is the label bounds.
                        // Multiple labels never use this single-label fallback.
                        caption=rect;
                        atomic=true;
                    }else if caption.is_empty()||caption.intersect(rect)!=caption{
                        return Err(format!("native scroll caption {child} {caption:?} outside its control {rect:?} raw {raw:?} child {cr:?}"));
                    }
                    runs.push(NativeCaptionRun{node:child,rect:caption,text,
                        // The default measured line is laid out with the shared host font.
                        // A screen-relative toolkit default is appropriate only
                        // when the toolkit owns the atomic label geometry.
                        font_size:exact_linux::paint::label_font_size(snapshot,child)
                            .or(if atomic_label{None}else{Some(exact_linux::font::SIZE)}),
                        ink:self.host.palette_at(child).text_ink(snapshot,child),
                        alignment:exact_linux::paint::label_alignment(snapshot,child).or(if atomic_label{Some(2)}else{None})});
                }
                if atomic&&runs.len()!=1{
                    return Err(format!("native composite scroll control {node} needs actual authored caption layout"));
                }
                if !runs.is_empty(){captions.insert(node,runs);}
            }
            rows.push(NativeScrollRow{item:item.clone(),rect,scrolling});
        }
        let mut paint=Vec::new();
        for (node,shown) in visual {
            if shown.is_empty()||model_nodes.contains(&node){continue;}
            let mut ancestor=snapshot.parent(node);
            let mut inside_row=false;
            while let Some(id)=ancestor {
                if model_nodes.contains(&id){inside_row=true;break}
                ancestor=snapshot.parent(id);
            }
            if inside_row{continue;}
            let Some(fill)=self.host.palette_at(node).box_paint(snapshot,node) else{continue};
            let color=fill.background_light;
            if color&255!=255{continue;}
            let scrolling=in_port(node);
            let rect=if scrolling{
                let Some((x,y,w,h))=snapshot.window_frame(node) else{continue};
                let r=Rect::snap(x,y,w,h);
                Rect{x:r.x-port.port.x,y:r.y-port.port.y,w:r.w,h:r.h}.intersect(content_bounds)
            }else{shown};
            if !rect.is_empty(){paint.push((rect,color,scrolling));}
        }
        #[cfg(all(feature = "native-views", exact_native))]
        if let Some(registry)=registry {
            registry.stage(model.scene,Vec::new())?;
            self.pending_native_view_receipts=true;
        }
        let presentation=self.native_scroll_epoch.as_mut()
            .map(|state|state.issue(model.scene,target)).transpose()?;
        self.host.hold_presentation();
        self.pending_scroll_guard=Some(ScrollGuard{scene:model.scene,presentation,target,visible});
        self.pending_native_list=Some((model.scene,staged));
        Ok(NativeScrollScene{model,presentation,target,rows,captions,paint})
    }

    /// Deliver settled native vertical offset; an unacknowledged frame or
    /// stale port cannot alter the shared model.
    pub fn native_scroll(&mut self,scene:NativeSceneIdentity,node:u32,generation:u32,offset:f64)
        ->Result<NativeActionResult,String>{
        use NativeActionResult::*;
        if self.native_scroll_epoch.is_some()||self.pending_native_list.is_some(){return Ok(RejectedStale);}
        let Some(guard)=&self.presented_scroll_guard else{return Ok(RejectedUnavailable)};
        if guard.scene!=scene || guard.target.node!=node || guard.target.generation!=generation{
            return Ok(RejectedStale);
        }
        let result=self.host.dispatch_native_scroll(scene,node,generation,offset)?;
        if result==Applied {
            if self.native_contour_enabled {
                let mut target=guard.target;target.offset=offset as f32;
                self.normalize_native_contour(target)?;
                self.native_contour_prepared=true;
            }
            // In the new settled passive compositor, stock/shape geometry
            // is prepared during the next actual stage, not while the
            // display owns a staged frame. dispatch_native_scroll already
            // marks the old scene stale (or unshown), so all old/unknown
            // native actions and additional samples remain rejected. Hold
            // only when stage_native_scroll_internal has validated the
            // actual new frame. Legacy scroll/contour semantics stay intact.
            if self.native_passive_shape.is_none(){self.host.hold_presentation();}
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{NativeActionRequest,WatchRegion,WatchViewport};
    const CHROME_FIXTURE:&str=include_str!("../qt/pairs/contracts/native-chrome.contract");

    const PASSIVE_SHAPE_FIXTURE:&str=r#"component App:
  state selected = 0
  action choose(i:number):
    selected = i
  view:
    column width="100%" height="100%" box-sizing="border-box" padding-top="env(safe-area-inset-top)" padding-right="env(safe-area-inset-right)" padding-bottom="env(safe-area-inset-bottom)" padding-left="env(safe-area-inset-left)":
      text `Selected ${selected}` width="100%" height=24
      scroll width="100%" flex=1 min-height=0 box-sizing="border-box":
        list listStyle="adaptive-elliptical" flex="none" overflow-y="hidden" width="100%":
          section:
            for i in [1,2,3,4,5,6,7,8,9,10,11,12] key=i:
              button press=choose(i) aria-label=`Entry ${i}` width="100%" height=40 box-sizing="border-box":
                image "symbol:pin" width=16 height=16
                text `Entry ${i}`
"#;
    fn shape_metrics(region:&WatchRegion)->crate::NativeStockAdaptiveMetrics{
        let(w,h)=region.viewport().size();
        // Deterministic test provider, using the prior actually measured
        // 192/240 stock heights for those specimens. The 184px cases use a
        // fixed fixture metric, not a claim of a new native measurement.
        let stock=if w==240{50.4}else{40.32};
        crate::NativeStockAdaptiveMetrics{generation:1,viewport:[w,h],row_height:stock,label_height:18.,icon_height:stock-12.}
    }
    fn visible_full_rows(scene:&NativeScrollScene)->Vec<&NativeScrollRow>{
        scene.rows.iter().filter(|r|r.scrolling&&matches!(&r.item,NativeListItem::Action(_))
            &&r.rect.y as f32>=scene.target.offset
            &&(r.rect.y+r.rect.h)as f32<=scene.target.offset+scene.target.port.h as f32).collect()
    }
    fn fixed_shape_header(scene:&NativeScrollScene)->Rect{
        scene.rows.iter().find(|r|!r.scrolling&&matches!(&r.item,NativeListItem::Text{label,..}if label.starts_with("Selected "))).unwrap().rect
    }

    #[test]
    fn passive_shape_shell_uses_full_display_width_and_real_full_band_rows_without_header_drift(){
        for (size,shape) in [("192x192","round"),("240x240","round"),("240x216","flat-tire:24"),("192x192","square"),("184x208","rectangle"),("184x208","rounded:32")]{
            let region=WatchRegion::unobstructed(WatchViewport::parse(size,shape).unwrap());
            let offer=shape_metrics(&region);
            let plan=contract::compile(PASSIVE_SHAPE_FIXTURE).unwrap();
            let mut control=WatchSession::boot_safe(plan.clone(),"/",(),(),region.clone(),(40,32)).unwrap();
            control.set_native_stock_adaptive_metrics(offer).unwrap();
            let baseline=control.stage_native_scroll_scene().unwrap();
            let header=fixed_shape_header(&baseline);
            let initial_heights=baseline.rows.iter().filter(|r|r.scrolling).map(|r|r.rect.h).collect::<Vec<_>>();
            let mut session=WatchSession::boot_safe(plan,"/",(),(),region.clone(),(40,32)).unwrap();
            session.set_native_stock_adaptive_metrics(offer).unwrap();
            let mut frame=session.stage_native_passive_shape_scene().unwrap();
            let shell=region.passive_inline_shell().unwrap();
            assert!(session.native_passive_shape_active(),"{shape} actual passive shell must be admitted: {:?}",session.native_passive_shape_refusal());
            assert_eq!((frame.target.port.x,frame.target.port.w),(shell.left as i32,(shell.right-shell.left)as i32));
            assert_eq!((frame.target.port.y,frame.target.port.h),(baseline.target.port.y,baseline.target.port.h));
            assert_eq!(fixed_shape_header(&frame),header);
            assert_eq!(frame.target.content_height,baseline.target.content_height);
            assert_eq!(frame.rows.iter().filter(|r|r.scrolling).map(|r|r.rect.h).collect::<Vec<_>>(),initial_heights);
            assert_eq!(visible_full_rows(&frame).len(),visible_full_rows(&baseline).len());
            let is_curved=matches!(region.viewport().shape(),crate::WatchShape::Round{..}|crate::WatchShape::Rectangle{radius:1..});
            let first_width=visible_full_rows(&frame).iter().map(|r|r.rect.w).max().unwrap();
            if is_curved&&shape!="rounded:32"{assert!(first_width>baseline.target.port.w,"{shape} did not use actual wider band");}
            if !is_curved{assert_eq!(first_width,baseline.target.port.w);}
            let check=|scene:&NativeScrollScene|{
                for row in visible_full_rows(scene){
                    let x=scene.target.port.x+row.rect.x;
                    let y=scene.target.port.y as f32+row.rect.y as f32-scene.target.offset;
                    assert!(row.rect.w>=40&&row.rect.h>=40);
                    assert!(region.safe_spans(y.floor()as u32,(y+row.rect.h as f32).ceil()as u32,0)
                        .iter().any(|span|span.left as i32<=x&&span.right as i32>=x+row.rect.w),
                        "{shape} full row outside actual safe chord: {row:?}");
                }
                assert_eq!(fixed_shape_header(scene),header);
                assert_eq!(scene.target.content_height,baseline.target.content_height);
                assert_eq!(scene.rows.iter().filter(|r|r.scrolling).map(|r|r.rect.h).collect::<Vec<_>>(),initial_heights);
            };
            check(&frame);
            let row=frame.rows.iter().find(|r|matches!(&r.item,NativeListItem::Action(a)if a.label=="Entry 4")).unwrap();
            let (width,height)=region.viewport().size();
            // Flat-tire geometry keeps the underlying circle's true center,
            // not half the cropped viewport's height.
            let center=if matches!(region.viewport().shape(),crate::WatchShape::Round{..}){width as f64/2.}else{height as f64/2.};
            let middle=(frame.target.port.y+row.rect.y+row.rect.h/2)as f64-center;
            // Use offsets whose test row remains wholly visible even with
            // the safe header and the smaller 192px round display.
            let travel=(frame.target.content_height-frame.target.port.h as f32)as f64;
            let delta=if height<=192{18.}else{24.};
            let offsets=[middle-delta,middle,middle+delta];
            assert!(offsets[0]>=0.&&offsets[2]<=travel);
            let mut actual_widths=Vec::new();
            for offset in offsets{
                let token=frame.model.scene;let port=frame.target;
                let old_visible=visible_full_rows(&frame).into_iter().find_map(|r|match &r.item{NativeListItem::Action(a)=>Some(a.target),_=>None}).unwrap();
                let unknown=exact_linux::NativeActionTarget{scene:NativeSceneIdentity{revision:token.revision.wrapping_add(0x1000_0000),..token},..old_visible};
                session.acknowledge_native_list(token).unwrap();
                assert_eq!(session.native_action(unknown,NativeActionRequest::Press).unwrap(),NativeActionResult::RejectedStale);
                assert_eq!(session.native_scroll(token,port.node,port.generation,offset).unwrap(),NativeActionResult::Applied);
                assert_eq!(session.native_action(old_visible,NativeActionRequest::Press).unwrap(),NativeActionResult::RejectedStale);
                assert_eq!(session.native_action(unknown,NativeActionRequest::Press).unwrap(),NativeActionResult::RejectedStale);
                assert_eq!(session.native_scroll(token,port.node,port.generation,offset+1.).unwrap(),NativeActionResult::RejectedStale);
                frame=session.stage_native_scroll_scene().unwrap();
                let next_visible=visible_full_rows(&frame).into_iter().find_map(|r|match &r.item{NativeListItem::Action(a)=>Some(a.target),_=>None}).unwrap();
                assert_eq!(session.native_action(next_visible,NativeActionRequest::Press).unwrap(),NativeActionResult::RejectedStale);
                assert_eq!(session.native_scroll(frame.model.scene,frame.target.node,frame.target.generation,offset+1.).unwrap(),NativeActionResult::RejectedStale);
                assert!(session.native_passive_shape_active());
                assert!((frame.target.offset as f64-offset).abs()<=1.);
                check(&frame);
                let row=frame.rows.iter().find(|r|matches!(&r.item,NativeListItem::Action(a)if a.label=="Entry 4")).unwrap();
                actual_widths.push(row.rect.w);
            }
            eprintln!("actual passive shape {shape} baseline width {} full shell {}, row widths {actual_widths:?}",baseline.target.port.w,frame.target.port.w);
            if matches!(region.viewport().shape(),crate::WatchShape::Round{..}){
                assert!(actual_widths[1]>actual_widths[0]&&actual_widths[1]>actual_widths[2]);
            }else if !is_curved{assert_eq!(actual_widths,[baseline.target.port.w;3]);}
            // Deliberately settle at half of an actual row so both a
            // partly visible row and a wholly offscreen row exist.
            let row=frame.rows.iter().find(|r|matches!(&r.item,NativeListItem::Action(a)if a.label=="Entry 4")).unwrap();
            let partial_offset=(row.rect.y+row.rect.h/2)as f64;
            let token=frame.model.scene;let port=frame.target;
            session.acknowledge_native_list(token).unwrap();
            assert_eq!(session.native_scroll(token,port.node,port.generation,partial_offset).unwrap(),NativeActionResult::Applied);
            frame=session.stage_native_scroll_scene().unwrap();
            assert!(session.native_passive_shape_active());
            check(&frame);
            let offset=frame.target.offset;let bottom=offset+frame.target.port.h as f32;
            let wholly_offscreen=frame.rows.iter().find_map(|r|match &r.item{
                NativeListItem::Action(a)if r.scrolling&&((r.rect.y+r.rect.h)as f32<=offset||r.rect.y as f32>=bottom)=>Some(a.target),_=>None
            }).unwrap();
            let partly_visible=frame.rows.iter().find_map(|r|match &r.item{
                NativeListItem::Action(a)if r.scrolling&&(r.rect.y+r.rect.h)as f32>offset&&(r.rect.y as f32)<bottom
                    &&((r.rect.y as f32)<offset||(r.rect.y+r.rect.h)as f32>bottom)=>Some(a.target),_=>None
            }).unwrap();
            let visible=visible_full_rows(&frame).into_iter().find_map(|r|match &r.item{NativeListItem::Action(a)=>Some(a.target),_=>None}).unwrap();
            session.acknowledge_native_list(frame.model.scene).unwrap();
            assert_eq!(session.native_action(wholly_offscreen,NativeActionRequest::Press).unwrap(),NativeActionResult::RejectedUnavailable);
            assert_eq!(session.native_action(partly_visible,NativeActionRequest::Press).unwrap(),NativeActionResult::RejectedUnavailable);
            assert_eq!(session.native_action(visible,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
            let selected=session.stage_native_scroll_scene().unwrap();
            assert!(session.native_passive_shape_active());
            assert_eq!(fixed_shape_header(&selected),header);
            assert!(selected.model.items.iter().any(|item|matches!(item,NativeListItem::Text{label,..}if label.starts_with("Selected ")&&label!="Selected 0")));
            session.acknowledge_native_list(selected.model.scene).unwrap();
            session.clear_native_stock_adaptive_metrics().unwrap();
            let restored=session.stage_native_scroll_scene().unwrap();
            assert!(!session.native_passive_shape_active());
            assert_eq!(restored.target.port,baseline.target.port);
            assert_eq!(fixed_shape_header(&restored),header);
            session.acknowledge_native_list(restored.model.scene).unwrap();
            if shape=="round"&&size=="192x192"{
                let square=WatchRegion::unobstructed(WatchViewport::parse("192x192","square").unwrap());
                session.resize_safe(square.clone(),(40,32)).unwrap();
                assert!(session.set_native_stock_adaptive_metrics(offer).is_err(),"same retired provider generation");
                let mut replacement=shape_metrics(&square);replacement.generation=2;
                session.set_native_stock_adaptive_metrics(replacement).unwrap();
                let new_frame=session.stage_native_passive_shape_scene().unwrap();
                assert!(session.native_passive_shape_active());
                assert_eq!(new_frame.target.port.w,192);
                session.acknowledge_native_list(new_frame.model.scene).unwrap();
                assert_eq!(session.native_action(visible,NativeActionRequest::Press).unwrap(),NativeActionResult::RejectedStale);
            }
        }
    }

    #[test]
    fn ordinary_mixed_and_obstructed_scrolls_keep_conservative_native_geometry(){
        assert!(WatchViewport::parse("192x192","unknown").is_err());
        let region=WatchRegion::unobstructed(WatchViewport::parse("240x240","round").unwrap());
        let plain=PASSIVE_SHAPE_FIXTURE.replace("adaptive-elliptical","plain");
        let mixed=format!("{PASSIVE_SHAPE_FIXTURE}        button press=choose(99) aria-label=\"Other\" width=\"100%\" height=40:\n          text \"Other\"\n");
        for source in [plain,mixed]{
            let mut session=WatchSession::boot_safe(contract::compile(&source).unwrap(),"/",(),(),region.clone(),(40,32)).unwrap();
            session.set_native_stock_adaptive_metrics(shape_metrics(&region)).unwrap();
            let scene=session.stage_native_passive_shape_scene().unwrap();
            assert!(!session.native_passive_shape_active());
            assert!(session.safe_native_rect(scene.target.port));
            assert!(scene.rows.iter().any(|r|r.scrolling&&matches!(&r.item,NativeListItem::Action(a)if a.label=="Entry 1")));
            if source.contains("Other"){
                assert!(scene.rows.iter().any(|r|matches!(&r.item,NativeListItem::Action(a)if a.label=="Other")));
                let token=scene.model.scene;let port=scene.target;
                let old=visible_full_rows(&scene).into_iter().find_map(|r|match &r.item{NativeListItem::Action(a)=>Some(a.target),_=>None}).unwrap();
                session.acknowledge_native_list(token).unwrap();
                let end=(port.content_height-port.port.h as f32).max(0.)as f64;
                assert_eq!(session.native_scroll(token,port.node,port.generation,end).unwrap(),NativeActionResult::Applied);
                assert_eq!(session.native_action(old,NativeActionRequest::Press).unwrap(),NativeActionResult::RejectedStale);
                assert_eq!(session.native_scroll(token,port.node,port.generation,end-1.).unwrap(),NativeActionResult::RejectedStale);
                let at_end=session.stage_native_scroll_scene().unwrap();
                assert!(!session.native_passive_shape_active());
                assert_eq!(at_end.target.port,port.port);
                assert_eq!(f64::from(at_end.target.offset),end);
                assert_eq!(at_end.target.content_height,port.content_height);
                let (other_row,other)=at_end.rows.iter().find_map(|r|match &r.item{
                    NativeListItem::Action(a)if a.label=="Other"=>Some((r,a.target)),_=>None
                }).unwrap();
                assert!(other_row.scrolling);
                // The diagnostic showed an actual full final row on a fractional
                // scroll extent. Combining snapped row geometry with a raw logical
                // offset made the old test oracle miss this row by 0.3125px.
                assert_eq!((other_row.rect.y+other_row.rect.h)as f32
                    -(at_end.target.offset+at_end.target.port.h as f32),0.3125);
                assert!(!visible_full_rows(&at_end).iter().any(|r|matches!(&r.item,NativeListItem::Action(a)if a.target==other)));
                let snapshot=session.host.snapshot();
                let (px,py,pw,ph)=snapshot.window_frame(port.node).unwrap();
                assert_eq!(Rect::snap(px,py,pw,ph),at_end.target.port);
                let (x,y,w,h)=snapshot.window_frame(other.node).unwrap();
                let actual_y=y-at_end.target.offset;
                assert!(x>=px&&x+w<=px+pw&&actual_y>=py&&actual_y+h<=py+ph,
                    "unsnapped row must fit the actual raw logical scroll port");
                let expected=Rect::snap(x,y-at_end.target.offset.round(),w,h);
                let (pending,painted)=session.pending_native_list.as_ref().unwrap();
                let guard=session.pending_scroll_guard.as_ref().unwrap();
                assert_eq!(*pending,at_end.model.scene);
                assert_eq!(guard.scene,at_end.model.scene);
                let shown=painted.controls.iter().find(|c|c.node==other.node).unwrap();
                assert_eq!(shown.rect,expected);
                assert_eq!(shown.rect.intersect(at_end.target.port),shown.rect);
                assert_eq!(shown.rect.intersect(shown.clip),shown.rect);
                assert!(!shown.pointer_ignored&&session.safe_native_rect(shown.rect));
                assert!(guard.visible.contains(&other.node));

                // Do not turn the old rounding error into permissive overlap.
                // The immediately preceding visible edge row is only partially
                // painted and must not be actionable, even in the safe region.
                let partial=at_end.rows.iter().find_map(|r|match &r.item{
                    NativeListItem::Action(a)if a.label=="Entry 11"=>Some(a.target),_=>None
                }).unwrap();
                let clipped=painted.controls.iter().find(|c|c.node==partial.node).unwrap();
                let intersection=clipped.rect.intersect(clipped.clip);
                assert!(!intersection.is_empty());
                assert_ne!(intersection,clipped.rect);
                assert!(session.safe_native_rect(clipped.rect));
                assert!(!guard.visible.contains(&partial.node));
                println!("mixed fractional end {end}, rounded row {:?}, actual clip {:?}, partial intersection {:?}; original token {:?}, new token {:?}",
                    shown.rect,shown.clip,intersection,token,at_end.model.scene);
                // A pure scroll can retain the same engine revision; the
                // independent native activation/presentation epoch is the
                // subsequent motion gate, not claimed by this settled test.
                assert_eq!(session.native_action(other,NativeActionRequest::Press).unwrap(),NativeActionResult::RejectedStale);
                session.acknowledge_native_list(at_end.model.scene).unwrap();
                assert_eq!(session.native_action(partial,NativeActionRequest::Press).unwrap(),NativeActionResult::RejectedUnavailable);
                assert_eq!(session.native_action(other,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
                let selected=session.stage_native_scroll_scene().unwrap();
                assert!(selected.model.items.iter().any(|i|matches!(i,NativeListItem::Text{label,..}if label=="Selected 99")));
                assert!(!session.native_passive_shape_active());
            }
        }
        let blocked=WatchRegion::new(region.viewport(),crate::WatchInsets::default(),vec![crate::WatchOcclusion::Rectangle{left:32,top:32,right:48,bottom:66}]).unwrap();
        assert!(blocked.passive_inline_shell().is_none());
        assert!(region.admits_app_touch(42.,54.));
        assert!(!blocked.admits_app_touch(42.,54.));
        let mut session=WatchSession::boot_safe(contract::compile(PASSIVE_SHAPE_FIXTURE).unwrap(),"/",(),(),blocked.clone(),(40,32)).unwrap();
        session.set_native_stock_adaptive_metrics(shape_metrics(&blocked)).unwrap();
        let scene=session.stage_native_passive_shape_scene().unwrap();
        assert!(!session.native_passive_shape_active());
        assert!(session.safe_native_rect(scene.target.port));
        for row in visible_full_rows(&scene){
            let actual=Rect{x:scene.target.port.x+row.rect.x,y:scene.target.port.y+row.rect.y,w:row.rect.w,h:row.rect.h};
            assert!(session.safe_native_rect(actual));
            assert!(actual.intersect(Rect{x:32,y:32,w:16,h:34}).is_empty());
        }
        session.acknowledge_native_list(scene.model.scene).unwrap();
        assert!(!session.touch_down(1,42.,54.),"inside physical silhouette but in the reserved occlusion");
    }

    #[test]
    fn native_chrome_resource_is_actual_contract_scene_and_refuses_invalid_geometry(){
        for(size,shape)in [("192x192","round"),("240x240","round"),("240x216","flat-tire:24"),("192x192","square")]{
            let region=WatchRegion::unobstructed(WatchViewport::parse(size,shape).unwrap());
            let mut s=WatchSession::boot_native_banded(contract::compile(CHROME_FIXTURE).unwrap(),"/",(),(),region.clone(),(40,32)).unwrap();
            let scene=s.stage_native_scroll_scene().unwrap();
            let title=scene.rows.iter().find(|r|matches!(&r.item,NativeListItem::Text{label,..}if label=="Devices")).unwrap();
            let NativeListItem::Text{node,..}=&title.item else{unreachable!()};
            assert!(s.host().native_page_heading(*node));
            assert_eq!(title.rect.x+title.rect.w/2,region.viewport().size().0 as i32/2);
            assert!(!title.scrolling);
            let fixed=scene.rows.iter().filter(|r|!r.scrolling&&matches!(&r.item,NativeListItem::Action(_))).collect::<Vec<_>>();
            assert_eq!(fixed.len(),2);
            assert!(fixed.iter().all(|r|r.rect.w>=40&&r.rect.h>=40));
            assert!(scene.target.port.h>=80,"chrome must leave two complete rows of usable body");
            let inset=region.rectangular_content_insets(40,32).unwrap();
            let baseline=(region.viewport().size().1-inset.top-inset.bottom).saturating_sub(40)/40;
            let visible=scene.rows.iter().filter(|r|r.scrolling&&matches!(&r.item,NativeListItem::Action(_))
                &&r.rect.y>=0&&r.rect.y+r.rect.h<=scene.target.port.h).count();
            assert!(visible>=2 && visible>=baseline as usize,"native title must not reduce full visible row count");
            assert!(s.acknowledge_native_list(scene.model.scene).is_ok());

            let overlap=CHROME_FIXTURE.replace(r#"left=`${rightRect.x}px`"#,r#"left=`${leftRect.x}px`"#);
            assert_ne!(overlap,CHROME_FIXTURE);
            if let Ok(mut s)=WatchSession::boot_native_banded(contract::compile(&overlap).unwrap(),"/",(),(),region.clone(),(40,32)){assert!(s.stage_native_scroll_scene().is_err());}

            let tight=CHROME_FIXTURE.replace("bodyHeight=80","bodyHeight=500");
            if let Ok(mut s)=WatchSession::boot_native_banded(contract::compile(&tight).unwrap(),"/",(),(),region.clone(),(40,32)){assert!(s.stage_native_scroll_scene().is_err());}

            // The actual authored title is the only semantic native title.
            // An absent heading is never invented by the host.
            let absent=CHROME_FIXTURE.lines().filter(|l|!l.contains("id=\"native-header-title\"")).collect::<Vec<_>>().join("\n");
            let mut s=WatchSession::boot_native_banded(contract::compile(&absent).unwrap(),"/",(),(),region.clone(),(40,32)).unwrap();
            let scene=s.stage_native_scroll_scene().unwrap();
            assert!(!scene.rows.iter().any(|r|matches!(&r.item,NativeListItem::Text{node,..}if s.host().native_page_heading(*node))));

            // Duplicate sibling headings invalidate stock header eligibility,
            // even if one happens to have the same visible text.
            let ambiguous=CHROME_FIXTURE.replace("          button press=add", "          text \"Other\" role=\"heading\" aria-level=1 width=20 height=20\n          button press=add");
            let s=WatchSession::boot_native_banded(contract::compile(&ambiguous).unwrap(),"/",(),(),region,(40,32)).unwrap();
            let model=s.host().project_native_list();
            assert_eq!(model.items.iter().filter(|r|matches!(r,NativeListItem::Text{label,..}if label=="Devices"||label=="Other")).count(),2);
            assert!(!model.items.iter().any(|r|matches!(r,NativeListItem::Text{node,..}if s.host().native_page_heading(*node))));
        }
    }

    const FIXTURE:&str=r#"component App:
  state selected = "none"
  action choose(n: number):
    selected = `${n}`
  view:
    column width="100%" height="100%" box-sizing="border-box" padding-top="env(safe-area-inset-top)" padding-right="env(safe-area-inset-right)" padding-bottom="env(safe-area-inset-bottom)" padding-left="env(safe-area-inset-left)":
      text selected testId="selected" width="100%" height=26
      scroll width="100%" flex=1 min-height=0:
        for n in [0,1,2,3,4,5,6,7,8,9] key=n:
          button press=choose(n) aria-label=`Choose ${n}` width="100%" height=40:
            text `${n}`
"#;
    #[test]
    fn native_symbol_minimum_reflows_real_symmetric_toolbar_and_keeps_actual_action(){
        let source=r#"component App:
  state chosen = false
  action choose:
    chosen = true
  view:
    column width="100%" height="100%" box-sizing="border-box":
      row contourChrome="adaptive-bar" width="100%" align-items="center":
        button press=choose aria-label="Back" width=34 height=34 min-width=34 min-height=34 flex-shrink=0:
          image "symbol:back" width=15 height=15
        text "Settings" role="heading" aria-level=1 text-align="center" flex=1 min-width=0
        column width=34 height=34 flex-shrink=0 aria-hidden=true
      scroll width="100%" flex=1 min-height=0:
        text (chosen ? "Applied" : "Waiting") height=40 width="100%"
"#;
        let region=WatchRegion::unobstructed(WatchViewport::parse("240x240","square").unwrap());
        let mut s=WatchSession::boot_safe(contract::compile(source).unwrap(),"/",(),(),region,(40,32)).unwrap();
        let before=s.host().native_symbol_button_minima();assert_eq!(before.len(),1);assert_eq!(before[0].1,[34.,34.]);
        let scene=s.stage_native_scroll_scene().unwrap();
        let back=scene.rows.iter().find(|r|matches!(&r.item,NativeListItem::Action(a)if a.label=="Back")).unwrap();
        assert_eq!((back.rect.w,back.rect.h),(40,40));
        let title=scene.rows.iter().find(|r|matches!(&r.item,NativeListItem::Text{label,..}if label=="Settings")).unwrap();
        assert_eq!(title.rect.x+title.rect.w/2,120,"measured mirrored toolbar reserve must retain centered title");
        let target=match &back.item{NativeListItem::Action(a)=>a.target,_=>unreachable!()};s.acknowledge_native_list(scene.model.scene).unwrap();
        assert_eq!(s.native_action(target,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
        let scene=s.stage_native_scroll_scene().unwrap();assert!(scene.rows.iter().any(|r|matches!(&r.item,NativeListItem::Text{label,..}if label=="Applied")));
        let back=scene.rows.iter().find(|r|matches!(&r.item,NativeListItem::Action(a)if a.label=="Back")).unwrap();assert_eq!(back.rect.w,40);
    }

    #[test]
    fn actual_adaptive_row_layout_changes_with_native_offset_not_plain_rows(){
        let source=r#"component App:
  state selected = 0
  action choose(n:number):
    selected = n
  view:
    column width="100%" height="100%" box-sizing="border-box" padding-top="env(safe-area-inset-top)" padding-right="env(safe-area-inset-right)" padding-bottom="env(safe-area-inset-bottom)" padding-left="env(safe-area-inset-left)":
      scroll width="100%" flex=1 min-height=0:
        list listStyle="adaptive-elliptical" flex="none" overflow-y="hidden" width="100%":
          section:
            for n in [0,1,2,3,4,5,6,7,8,9,10,11] key=n:
              button press=choose(n) aria-label=`Choose ${n}` width="100%" min-height=40 height=40 box-sizing="border-box":
                text `Item ${n}`
"#;
        let shape_test=|shape:&str,size:&str,height:i32|{
            let region=WatchRegion::unobstructed(WatchViewport::parse(size,shape).unwrap());
            let mut s=WatchSession::boot_safe(contract::compile(source).unwrap(),"/",(),(),region,(40,32)).unwrap();
            s.enable_native_contour_trial();
            let mut frame=s.stage_native_scroll_scene().unwrap();
            assert!(s.native_contour_live());
            let mut widths=Vec::new();let mut centers=Vec::new();let mut retired=None;
            let initial=frame.rows.iter().find(|r|matches!(&r.item,NativeListItem::Action(a)if a.label=="Choose 4")).unwrap();
            let middle=(initial.rect.y+frame.target.port.y+initial.rect.h/2-height/2) as f64;
            assert!(middle>=40. && middle+40.<=f64::from(frame.target.content_height-frame.target.port.h as f32));
            for offset in [middle-40.,middle,middle+40.]{
                if offset!=0.{
                    let token=frame.model.scene;let port=frame.target;
                    s.acknowledge_native_list(token).unwrap();
                    if let Some(old)=retired {
                        if old!=token{assert_eq!(s.native_scroll(old,port.node,port.generation,offset).unwrap(),NativeActionResult::RejectedStale);}
                    }
                    assert_eq!(s.native_scroll(token,port.node,port.generation.wrapping_add(1),offset).unwrap(),NativeActionResult::RejectedStale);
                    assert_eq!(s.native_scroll(token,port.node,port.generation,offset).unwrap(),NativeActionResult::Applied);
                    retired=Some(token);
                    frame=s.stage_native_scroll_scene().unwrap();
                }
                let row=frame.rows.iter().find(|r|matches!(&r.item,NativeListItem::Action(a)if a.label=="Choose 4")).unwrap();
                assert!(row.rect.w>=40&&row.rect.h>=32);
                widths.push(row.rect.w);centers.push(row.rect.x as f32+row.rect.w as f32/2.);
            }
            eprintln!("{shape} real offset midpoint {middle} widths {widths:?} centers {centers:?}");
            assert!(centers.iter().all(|&v|(v-centers[0]).abs()<=1.));
            widths
        };
        let round=shape_test("round","240x240",240);let square=shape_test("square","240x240",240);let flat=shape_test("flat-tire:30","360x330",330);
        assert!(round[1]>round[0] && round[1]>round[2],"actual round edge morph {round:?}");
        assert_eq!(square,[square[0];3]);
        assert!(flat[1]>flat[0]&&flat[1]>flat[2],"flat-tire {flat:?}");
        let ordinary=source.replace("adaptive-elliptical","inset-grouped");
        let region=WatchRegion::unobstructed(WatchViewport::parse("240x240","round").unwrap());
        let mut s=WatchSession::boot_safe(contract::compile(&ordinary).unwrap(),"/",(),(),region,(40,32)).unwrap();
        s.enable_native_contour_trial();
        s.stage_native_scroll_scene().unwrap();
        assert!(!s.native_contour_live(),"nonadaptive list must not inherit morph");
    }

    #[test]
    fn pushed_route_refuses_unshown_undersized_revision_and_presents_stock_minimum(){
        let source=r#"routes nav:
  machines "/"
  settings "/settings"
component App:
  action openSettings:
    nav = push(nav, "/settings")
  action closeSettings:
    nav = back(nav)
  view:
    main navigationKey=`${top(nav).id}` navigationBack="back" width="100%" height="100%" display="flex" flex-direction="column":
      for e in stack(nav) key=e.id:
        if e.name == "machines":
          column navigationKey=`${e.id}` navigationBar="none" navigationSplit="none" position="absolute" top=0 right=0 bottom=0 left=0:
            scroll width="100%" flex=1 min-height=0:
              button "Settings" press=openSettings width="100%" height=40
        elif e.name == "settings":
          column navigationKey=`${e.id}` navigationBar="none" navigationSplit="none" position="absolute" top=0 right=0 bottom=0 left=0:
            row contourChrome="adaptive-bar" width="100%" align-items="center":
              button press=closeSettings aria-label="Back" width=34 height=34 min-width=34 min-height=34 flex-shrink=0:
                image "symbol:back" width=15 height=15
              text "Settings" role="heading" aria-level=1 text-align="center" flex=1 min-width=0
              column width=34 height=34 flex-shrink=0 aria-hidden=true
            scroll width="100%" flex=1 min-height=0:
              text "Body" width="100%" height=40
"#;
        let region=WatchRegion::unobstructed(WatchViewport::parse("240x240","square").unwrap());
        let mut s=WatchSession::boot_safe(contract::compile(source).unwrap(),"/",(),(),region,(40,32)).unwrap();
        let first=s.stage_native_scroll_scene().unwrap();
        let open=first.rows.iter().find_map(|r|match &r.item{NativeListItem::Action(a)if a.label=="Settings"=>Some(a.target),_=>None}).unwrap();
        s.acknowledge_native_list(first.model.scene).unwrap();
        assert_eq!(s.native_action(open,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
        let pending=s.host().native_symbol_button_minima();assert_eq!(pending[0].1,[34.,34.]);
        let next=s.stage_native_scroll_scene().unwrap();
        assert_eq!(next.model.route,"/settings");
        let back=next.rows.iter().find(|r|matches!(&r.item,NativeListItem::Action(a)if a.label=="Back")).unwrap();
        assert_eq!((back.rect.w,back.rect.h),(40,40));
        let target=match &back.item{NativeListItem::Action(a)=>a.target,_=>unreachable!()};
        s.acknowledge_native_list(next.model.scene).unwrap();
        assert_eq!(s.native_action(open,NativeActionRequest::Press).unwrap(),NativeActionResult::RejectedStale);
        assert_eq!(s.native_action(target,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
        let final_scene=s.stage_native_scroll_scene().unwrap();assert_eq!(final_scene.model.route,"/");
    }

    #[test]
    fn intrinsic_nested_list_is_not_a_second_scroll_owner_but_active_range_is_refused(){
        let source=r#"component App:
  state chosen = 0
  action choose(n: number):
    chosen = n
  view:
    column width="100%" height="100%" box-sizing="border-box" padding-top="env(safe-area-inset-top)" padding-right="env(safe-area-inset-right)" padding-bottom="env(safe-area-inset-bottom)" padding-left="env(safe-area-inset-left)":
      scroll width="100%" flex=1 min-height=0:
        list listStyle="inset-grouped" flex="none" overflow-y="hidden" width="100%":
          section:
            for n in [0,1,2,3,4,5,6,7,8,9] key=n:
              button press=choose(n) aria-label=`Choose ${n}` width="100%" height=40:
                text `${n}`
      scroll display="none" width="100%" flex=1 min-height=0:
        text "Dormant"
"#;
        let region=WatchRegion::unobstructed(WatchViewport::default());
        let mut session=WatchSession::boot_safe(contract::compile(source).unwrap(),"/",(),(),region.clone(),(40,32)).unwrap();
        let first=session.stage_native_scroll_scene().unwrap();
        assert!(first.target.content_height>first.target.port.h as f32);
        assert_eq!(first.rows.iter().filter(|r|r.scrolling).count(),10);
        let last=first.rows.last().unwrap();
        assert!(matches!(&last.item,NativeListItem::Action(a) if a.label=="Choose 9"));
        assert!(!first.model.items.iter().any(|r|matches!(r,NativeListItem::Text{label,..}if label=="Dormant")));
        session.acknowledge_native_list(first.model.scene).unwrap();
        let limit=f64::from(first.target.content_height-first.target.port.h as f32);
        assert_eq!(session.native_scroll(first.model.scene,first.target.node,first.target.generation,limit).unwrap(),NativeActionResult::Applied);
        let next=session.stage_native_scroll_scene().unwrap();
        assert_eq!(next.rows.len(),10);
        let nested_active=source.replace("flex=\"none\" overflow-y=\"hidden\"","height=60 overflow-y=\"auto\"");
        let mut nested=WatchSession::boot_safe(contract::compile(&nested_active).unwrap(),"/",(),(),region.clone(),(40,32)).unwrap();
        assert!(nested.stage_native_scroll_scene().unwrap_err().contains("independent range"));
        let explicit_auto=source.replace("overflow-y=\"hidden\"","overflow-y=\"auto\"");
        let mut independent=WatchSession::boot_safe(contract::compile(&explicit_auto).unwrap(),"/",(),(),region.clone(),(40,32)).unwrap();
        assert!(independent.stage_native_scroll_scene().unwrap_err().contains("unsupported clip"));
        let two_roots=source.replace("display=\"none\" ","");
        let mut sibling=WatchSession::boot_safe(contract::compile(&two_roots).unwrap(),"/",(),(),region,(40,32)).unwrap();
        assert!(sibling.stage_native_scroll_scene().unwrap_err().contains("exactly one root"));
    }

    #[test]
    fn known_decorative_standalone_symbol_retains_passive_geometry_and_unknown_or_named_refuses(){
        let source=r#"component App:
  view:
    scroll width="100%" height="100%":
      image "symbol:display" alt="" width=20 height=20
      text "No session preview yet" height=30
"#;
        let region=WatchRegion::unobstructed(WatchViewport::parse("240x240","square").unwrap());
        let mut session=WatchSession::boot_safe(contract::compile(source).unwrap(),"/",(),(),region.clone(),(40,32)).unwrap();
        let scene=session.stage_native_scroll_scene().unwrap();
        let icon=scene.rows.iter().find(|r|matches!(r.item,NativeListItem::Unsupported{..})).unwrap();
        assert_eq!((icon.rect.w,icon.rect.h),(20,20));
        assert!(icon.scrolling);
        for bad in [source.replace("symbol:display","symbol:bell"),source.replace("alt=\"\"","alt=\"Meaningful image\"")] {
            let mut session=WatchSession::boot_safe(contract::compile(&bad).unwrap(),"/",(),(),region.clone(),(40,32)).unwrap();
            assert!(session.stage_native_scroll_scene().unwrap_err().contains("unsupported native scroll item"));
        }
    }

    #[test]
    fn shared_scroll_admits_real_port_and_refuses_offscreen_action_until_ack(){
        let plan=contract::compile(FIXTURE).unwrap();
        let region=WatchRegion::unobstructed(WatchViewport::default());
        let mut s=WatchSession::boot_safe(plan,"/",(),(),region,(40,32)).unwrap();
        let first=s.stage_native_scroll_scene().unwrap();
        let target=first.target;
        assert!(target.content_height>target.port.h as f32);
        assert_eq!(first.rows.iter().filter(|r|r.scrolling).count(),10);
        let tail=first.model.items.iter().find_map(|r|match r{
            NativeListItem::Action(a) if a.label=="Choose 9"=>Some(a.target),_=>None
        }).unwrap();
        assert_eq!(s.native_scroll(first.model.scene,target.node,target.generation,10.).unwrap(),NativeActionResult::RejectedStale);
        s.acknowledge_native_list(first.model.scene).unwrap();
        assert_eq!(s.native_action(tail,NativeActionRequest::Press).unwrap(),NativeActionResult::RejectedUnavailable);
        assert_eq!(s.native_scroll(first.model.scene,target.node,target.generation,-1.).unwrap(),NativeActionResult::RejectedUnavailable);
        let max=f64::from(target.content_height-target.port.h as f32);
        assert_eq!(s.native_scroll(first.model.scene,target.node,target.generation,max).unwrap(),NativeActionResult::Applied);
        let after=s.stage_native_scroll_scene().unwrap();
        assert!(after.target.offset>0.);
        let row=after.model.items.iter().find_map(|r|match r{
            NativeListItem::Action(a) if a.label=="Choose 9"=>Some(a.target),_=>None
        }).unwrap();
        s.acknowledge_native_list(after.model.scene).unwrap();
        assert_eq!(s.native_action(row,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
        assert_eq!(s.host().text("selected").as_deref(),Some("9"));
    }
    fn action(model:&NativeListModel,label:&str)->crate::NativeActionTarget {
        model.items.iter().find_map(|item|match item {
            NativeListItem::Action(row) if row.label==label=>Some(row.target),_=>None
        }).unwrap_or_else(||panic!("missing native action {label}"))
    }

    #[test]
    fn dormant_dialogs_are_not_projected_and_active_modal_owns_input() {
        let source=r#"component App:
  state selected = "none"
  action confirm:
    showModal("confirm")
  action choose:
    selected = "confirmed"
  view:
    column width="100%" height="100%" box-sizing="border-box" padding-top="env(safe-area-inset-top)" padding-right="env(safe-area-inset-right)" padding-bottom="env(safe-area-inset-bottom)" padding-left="env(safe-area-inset-left)":
      button "Open confirm" press=confirm width="100%" height=40
      text selected testId="selected" width="100%" height=20
      scroll width="100%" flex=1 min-height=0:
        button "Shell action" press=choose width="100%" height=40
      dialog id="confirm" width=120 height=90:
        text "Confirm?" width="100%" height=24
        button "Confirm" press=choose commandfor="confirm" command="close" width="100%" height=40
      dialog id="other" width=120 height=90:
        button "Dormant action" press=choose width="100%" height=40
"#;
        let mut s=WatchSession::boot_safe(contract::compile(source).unwrap(),"/",(),(),
            WatchRegion::unobstructed(WatchViewport::parse("240x240","square").unwrap()),(40,32)).unwrap();
        let first=s.stage_native_scroll_scene().unwrap();
        assert_eq!(s.host().native_scroll_count(),1);
        assert_eq!(first.model.items.iter().filter(|i|matches!(i,NativeListItem::Action(_))).count(),2);
        let opener=action(&first.model,"Open confirm");
        let shell=action(&first.model,"Shell action");
        let fake=crate::NativeActionTarget{scene:first.model.scene,node:s.host().snapshot().reading_order()
            .into_iter().find(|&node|s.host().snapshot().name(node).as_deref()==Some("Dormant action")).unwrap(),generation:1};
        s.acknowledge_native_list(first.model.scene).unwrap();
        assert_ne!(s.native_action(fake,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
        assert_eq!(s.native_action(opener,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
        // Active modal has its own presented input surface, not the shell's scroll.
        assert_eq!(s.host().native_scroll_count(),0);
        assert!(s.stage_native_scroll_scene().is_err());
        let modal=s.stage_native_list().unwrap();
        let confirm=action(&modal,"Confirm");
        assert_eq!(modal.items.iter().filter(|i|matches!(i,NativeListItem::Action(_))).count(),1);
        s.acknowledge_native_list(modal.scene).unwrap();
        assert_ne!(s.native_action(shell,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
        assert_eq!(s.native_action(confirm,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
        // A close and state write may queue successive revisions; acknowledge
        // any intermediate displayed modal frame rather than bypass the handshake.
        for _ in 0..3 {
            if s.host().native_scroll_count()==1{break;}
            let transition=s.stage_native_list().unwrap();
            s.acknowledge_native_list(transition.scene).unwrap();
        }
        let restored=s.stage_native_scroll_scene().unwrap();
        assert_eq!(restored.model.items.iter().filter(|i|matches!(i,NativeListItem::Action(_))).count(),2);
        s.acknowledge_native_list(restored.model.scene).unwrap();
        assert_eq!(s.host().text("selected").as_deref(),Some("confirmed"));
    }

    #[test]
    fn genuine_visible_fixed_overlap_is_still_refused(){
        let source=FIXTURE.replace("      scroll width=", "      button \"Overlap\" press=choose(0) position=\"absolute\" left=10 top=50 width=100 height=40\n      scroll width=");
        let mut s=WatchSession::boot_safe(contract::compile(&source).unwrap(),"/",(),(),
            WatchRegion::unobstructed(WatchViewport::parse("240x240","square").unwrap()),(40,32)).unwrap();
        let error=s.stage_native_scroll_scene().unwrap_err();
        assert!(error.contains("overlaps port"),"{error}");
    }

    #[test]
    fn mounted_menu_actions_reappear_and_retired_menu_tokens_refuse(){
        let source=r#"component App:
  state status = "idle"
  action select:
    status = "selected"
  view:
    column width="100%" height="100%" box-sizing="border-box" padding-top="env(safe-area-inset-top)" padding-right="env(safe-area-inset-right)" padding-bottom="env(safe-area-inset-bottom)" padding-left="env(safe-area-inset-left)":
      button "Open menu" popovertarget="menu" width="100%" height=40
      text status testId="status" width="100%" height=24
      column id="menu" popover="auto" role="menu" position="absolute" width=100:
        button "Select item" press=select popovertarget="menu" popovertargetaction="hide" width="100%" height=40 testId="select"
"#;
        let mut s=WatchSession::boot_safe(contract::compile(source).unwrap(),"/",(),(),
            WatchRegion::unobstructed(WatchViewport::parse("240x240","square").unwrap()),(40,32)).unwrap();
        let closed=s.stage_native_list().unwrap();
        assert_eq!(closed.items.iter().filter(|i|matches!(i,NativeListItem::Action(_))).count(),1);
        let opener=action(&closed,"Open menu");
        s.acknowledge_native_list(closed.scene).unwrap();
        assert_eq!(s.native_action(opener,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
        let open=s.stage_native_list().unwrap();
        let choice=action(&open,"Select item");
        assert_ne!(open.scene,closed.scene);
        s.acknowledge_native_list(open.scene).unwrap();
        assert_eq!(s.native_action(opener,NativeActionRequest::Press).unwrap(),NativeActionResult::RejectedStale);
        assert_eq!(s.native_action(choice,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
        let after=s.stage_native_list().unwrap();
        s.acknowledge_native_list(after.scene).unwrap();
        let final_model=s.native_list();
        assert!(final_model.items.iter().all(|i|!matches!(i,NativeListItem::Action(a) if a.label=="Select item")));
        assert_eq!(s.host().text("status").as_deref(),Some("selected"));
        assert_ne!(s.native_action(choice,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
    }

    fn readable_contrast(a:u32,b:u32)->f32{
        let l=|rgba:u32| {
            let rgb=[rgba>>24,(rgba>>16)&255,(rgba>>8)&255].map(|c|{
                let x=c as f32/255.;
                if x<=0.04045{x/12.92}else{((x+0.055)/1.055).powf(2.4)}
            });
            0.2126*rgb[0]+0.7152*rgb[1]+0.0722*rgb[2]
        };
        let x=l(a);let y=l(b);
        (x.max(y)+0.05)/(x.min(y)+0.05)
    }

    #[test]
    fn scroll_captions_preserve_native_theme_roles_and_actual_two_line_geometry(){
        let source=r##"component App:
  state picked = false
  action choose:
    picked = true
  view:
    column width="100%" height="100%" box-sizing="border-box" padding-top="env(safe-area-inset-top)" padding-right="env(safe-area-inset-right)" padding-bottom="env(safe-area-inset-bottom)" padding-left="env(safe-area-inset-left)" background-color="-exact-grouped-background":
      text "Catalog" width="100%" height=30 color="-exact-label"
      scroll width="100%" flex=1 min-height=0:
        button press=choose aria-label="Open profile" width="100%" height=54 padding="6px 8px" box-sizing="border-box" display="flex" flex-direction="column" border-radius=10 background-color="-exact-secondary-grouped-background":
          column width="100%" height=38:
            text "Profile name" width="100%" font-size=16 height=20 color="-exact-label"
            text "Connection type" width="100%" font-size=12 height=18 color="-exact-secondary-label"
        view width="100%" height=1 background-color="#ffffff"
        text (picked ? "Opened" : "Ready") testId="status" width="100%" height=25 color="-exact-label"
"##;
        let mut s=WatchSession::boot_safe(contract::compile(source).unwrap(),"/",(),(),
          WatchRegion::unobstructed(WatchViewport::parse("240x240","square").unwrap()),(40,32)).unwrap();
        let light=s.stage_native_scroll_scene().unwrap();
        let target=action(&light.model,"Open profile");
        let old_ink=light.captions[&target.node][0].ink.unwrap();
        s.acknowledge_native_list(light.model.scene).unwrap();
        s.set_native_dark(true).unwrap();
        let dark=s.stage_native_scroll_scene().unwrap();
        let target=action(&dark.model,"Open profile");
        let row=dark.rows.iter().find(|r|matches!(&r.item,NativeListItem::Action(a) if a.target.node==target.node)).unwrap();
        let runs=&dark.captions[&target.node];
        assert_eq!(runs.iter().map(|r|r.text.as_str()).collect::<Vec<_>>(),["Profile name","Connection type"]);
        assert_eq!(runs[0].font_size,Some(16.));
        assert_eq!(runs[1].font_size,Some(12.));
        assert_eq!(runs[0].rect.intersect(row.rect),runs[0].rect);
        assert_eq!(runs[1].rect.intersect(row.rect),runs[1].rect);
        assert!(runs[0].rect.intersect(runs[1].rect).is_empty());
        let fill=s.host().palette_at(target.node).box_paint(s.host().snapshot(),target.node).unwrap().background_light;
        let ink=runs[0].ink.unwrap();let subtitle=runs[1].ink.unwrap();
        assert_ne!(old_ink,ink);
        assert!(readable_contrast(fill,ink)>=4.5 && readable_contrast(fill,subtitle)>=4.5);
        assert!(dark.paint.iter().any(|(r,color,scrolling)|*scrolling&&r.h==1&&*color==0xffffffff));
        s.acknowledge_native_list(dark.model.scene).unwrap();
        assert_eq!(s.native_action(target,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
    }

    #[test]
    fn atomic_scroll_captions_follow_the_admitted_control_bounds() {
        let source=include_str!("../qt/pairs/native/scroll-reference.contract");
        for size in ["240x240","320x320","360x360"] {
            let mut session=WatchSession::boot_safe(contract::compile(source).unwrap(),"/",(),(),
                WatchRegion::unobstructed(WatchViewport::parse(size,"square").unwrap()),(40,32)).unwrap();
            session.set_native_dark(true).unwrap();
            let scene=session.stage_native_scroll_scene().unwrap();
            let mut count=0;
            for row in &scene.rows {
                let NativeListItem::Action(owner)=&row.item else{continue};
                let runs=&scene.captions[&owner.target.node];
                assert_eq!(runs.len(),1);
                assert!(!runs[0].rect.is_empty());
                assert_eq!(runs[0].rect.intersect(row.rect),runs[0].rect,"{}",owner.label);
                assert_eq!(runs[0].text,owner.label.trim_start_matches("Choose "));
                assert_eq!(runs[0].rect.h,18,"actual shared measured line");
                assert_eq!(runs[0].alignment,Some(2));
                assert_eq!(runs[0].font_size,Some(exact_linux::font::SIZE),
                    "native default must match the shared measured line at {size}");
                assert_eq!(runs[0].ink,Some(0xffffffff));
                assert!(row.rect.w>=40 && row.rect.h>=32);
                count+=1;
            }
            assert_eq!(count,10);
        }
    }
}
