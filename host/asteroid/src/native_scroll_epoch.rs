//! Native watch scroll presentation and motion identities. A core scene can
//! remain unchanged across physical scrolling; native display epochs cannot.
//! The toolkit owns kinetic movement and focus/AX; Rust owns the actual
//! layout, clip and action admission. No product-specific gesture state.
use crate::{Calls,Http,NativeActionRequest,NativeActionResult,NativeActionTarget,
    NativeSceneIdentity,NativeScrollScene,NativeScrollTarget,NativeSwipePoint,WatchSession};

/// Exact displayed scroll-frame identity. The epoch names the host's actual
/// stored port, painted geometry, and eligible row set, not a core revision.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct NativeScrollPresentation {
    /// Shared engine scene shown by the native frame.
    pub scene:NativeSceneIdentity,
    /// Never-reused session-local presentation epoch.
    pub epoch:u64,
    /// Actual root vertical port node.
    pub port_node:u32,
    /// Actual port node incarnation.
    pub port_generation:u32,
}

/// One native movement lifetime, independently retired on context change.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct NativeScrollMotion {
    /// Actual acknowledged frame that originated the gesture.
    pub origin:NativeScrollPresentation,
    /// Never-reused session-local motion generation.
    pub generation:u64,
}

/// Origin of actual native scroll intent. Indirect scrolling is a toolkit
/// wheel/crown/keyboard/accessibility scroll, never a fabricated touch.
#[derive(Clone,Copy,Debug,PartialEq)]
pub enum NativeScrollOrigin {
    /// Actual native logical touch begins inside the shown, physical port.
    Touch {
        /// Native logical screen X.
        x:f64,
        /// Native logical screen Y.
        y:f64,
    },
    /// Authentic native indirect scroll intent.
    Indirect,
}

/// Bounded diagnostic counts for the current motion lifetime.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct NativeScrollMotionStats {
    /// Valid sequenced samples accepted without layout or paint work.
    pub accepted:u64,
    /// Older queued samples replaced by the newest one.
    pub coalesced:u64,
    /// Unchanged intermediate offsets requiring no solver or paint.
    pub unchanged:u64,
    /// Actual staged frames; each requires its own native acknowledgement.
    pub staged:u64,
}

#[derive(Clone,Copy,Debug)]
struct Sample { offset:f64, final_sample:bool }

struct Motion {
    id:NativeScrollMotion,
    route:String,
    target:NativeScrollTarget,
    maximum:f32,
    last_sequence:u64,
    queued:Option<Sample>,
    ending:bool,
    final_epoch:Option<u64>,
}

pub(crate) struct NativeScrollEpochState {
    next_presentation:u64,
    next_motion:u64,
    exhausted:bool,
    reduce_motion:bool,
    motion:Option<Motion>,
    stats:NativeScrollMotionStats,
}
impl NativeScrollEpochState {
    fn new(reduce_motion:bool)->Self{
        Self{next_presentation:0,next_motion:0,exhausted:false,reduce_motion,motion:None,stats:Default::default()}
    }
    pub(crate) fn active(&self)->bool{self.motion.is_some()}
    fn exhaust(&mut self)->String{self.exhausted=true;self.motion=None;"native scroll identity exhausted".into()}
    pub(crate) fn ensure_can_stage(&mut self)->Result<(),String>{
        if self.exhausted{return Err("native scroll identity exhausted".into());}
        if self.next_presentation==u64::MAX{return Err(self.exhaust())}
        Ok(())
    }
    pub(crate) fn issue(&mut self,scene:NativeSceneIdentity,target:NativeScrollTarget)->Result<NativeScrollPresentation,String>{
        self.ensure_can_stage()?;
        let Some(epoch)=self.next_presentation.checked_add(1)else{return Err(self.exhaust())};
        self.next_presentation=epoch;
        Ok(NativeScrollPresentation{scene,epoch,port_node:target.node,port_generation:target.generation})
    }
    fn issue_motion(&mut self,origin:NativeScrollPresentation)->Result<NativeScrollMotion,String>{
        if self.exhausted{return Err("native scroll identity exhausted".into());}
        let Some(generation)=self.next_motion.checked_add(1)else{return Err(self.exhaust())};
        self.next_motion=generation;
        Ok(NativeScrollMotion{origin,generation})
    }
    // A geometry or route change retires the old motion, not the new frame.
    fn same_owner(motion:&Motion,frame:&NativeScrollScene)->bool{
        let a=motion.target;let b=frame.target;
        motion.route==frame.model.route&&a.node==b.node&&a.generation==b.generation
            &&a.port==b.port&&a.content_height==b.content_height
            &&motion.id.origin.scene.session==frame.model.scene.session
            &&motion.id.origin.scene.generation==frame.model.scene.generation
            &&motion.id.origin.scene.overlay_serial==frame.model.scene.overlay_serial
    }
}

impl<C:Calls,H:Http> WatchSession<C,H>{
    /// Opt into the generation-bound native scroll seam before native
    /// presentation. Unversioned native action/ack/scroll entry points are
    /// subsequently refused; legacy sessions are unchanged.
    pub fn enable_native_scroll_epoch_trial(&mut self,reduce_motion:bool)->Result<(),String>{
        if self.native_scroll_epoch.is_some()||self.pending_native_list.is_some()
            ||self.native_contour_enabled{
            return Err("incompatible native scroll epoch configuration".into());
        }
        self.host.touch_cancel();
        self.presented_scroll_guard=None;
        self.native_scroll_epoch=Some(NativeScrollEpochState::new(reduce_motion));
        Ok(())
    }

    /// Retire native input and any unshown frame on lifecycle, presenter
    /// replacement, route or physical viewport change. The counters never
    /// reset during the session, even when content/port generation repeats.
    pub fn retire_native_scroll_context(&mut self)->Result<(),String>{
        let Some(state)=self.native_scroll_epoch.as_mut()else{return Ok(())};
        state.motion=None;
        self.presented_scroll_guard=None;
        // Invalidate the receipt before attempting host retirement. If the
        // underlying engine refuses retirement, no old ACK regains authority.
        self.pending_scroll_guard=None;
        if self.pending_native_list.is_some(){
            if let Err(error)=self.host.discard_staged_native_presentation(){
                // A disagreement between the actual host hold and our
                // pending frame is fatal to this epoch authority. Neither
                // its old receipt nor a new gesture can revive this session.
                self.native_scroll_epoch.as_mut().unwrap().exhausted=true;
                return Err(error);
            }
            self.pending_native_list=None;
        }
        Ok(())
    }

    /// Update the actual platform's Reduce Motion setting. A live movement
    /// is retired on setting change and a fresh presentation must be shown.
    pub fn set_native_scroll_reduce_motion(&mut self,reduce_motion:bool)->Result<(),String>{
        let state=self.native_scroll_epoch.as_ref().ok_or("native scroll epoch disabled")?;
        if state.reduce_motion==reduce_motion{return Ok(())}
        self.retire_native_scroll_context()?;
        self.native_scroll_epoch.as_mut().unwrap().reduce_motion=reduce_motion;
        Ok(())
    }

    /// The most recent measured queue/dedup/stage counters, retained after
    /// movement finishes until the next actual Begin.
    pub fn native_scroll_motion_stats(&self)->Option<NativeScrollMotionStats>{
        Some(self.native_scroll_epoch.as_ref()?.stats)
    }

    fn native_scroll_epoch_current(&self,presentation:NativeScrollPresentation)->bool{
        self.native_scroll_epoch.as_ref().is_some_and(|s|!s.exhausted)
            &&self.pending_native_list.is_none()
            &&self.presented_scroll_guard.as_ref().is_some_and(|g|g.presentation==Some(presentation))
            &&self.host.native_presentation_is_current(presentation.scene)
    }

    /// Acknowledge precisely the native frame actually drawn. Duplicate,
    /// stale, unknown, or unversioned receipts cannot advance it.
    pub fn acknowledge_native_scroll_epoch(&mut self,presentation:NativeScrollPresentation)->Result<(),String>{
        if self.native_scroll_epoch.as_ref().is_none_or(|s|s.exhausted)
            ||!self.pending_scroll_guard.as_ref().is_some_and(|g|g.presentation==Some(presentation)){
            return Err("stale native scroll presentation epoch".into());
        }
        if let Err(error)=self.finish_native_presentation(presentation.scene){
            self.retire_native_scroll_context()?;
            return Err(error);
        }
        let current=self.native_scroll_epoch_current(presentation);
        let state=self.native_scroll_epoch.as_mut().unwrap();
        if !current||state.motion.as_ref().is_some_and(|m|m.final_epoch==Some(presentation.epoch)){
            state.motion=None;
        }
        if !current{self.presented_scroll_guard=None;}
        Ok(())
    }

    /// Begin a real native movement on the actual acknowledged port. A
    /// touch must originate inside the physical region and shown port.
    /// Indirect motion is admitted only on a real scrollable owner.
    pub fn begin_native_scroll_motion(&mut self,presentation:NativeScrollPresentation,origin:NativeScrollOrigin)
        ->Result<NativeScrollMotion,String>{
        if !self.native_scroll_epoch_current(presentation)
            ||self.native_scroll_epoch.as_ref().unwrap().active(){
            return Err("stale or already active native movement".into());
        }
        let target=self.presented_scroll_guard.as_ref().unwrap().target;
        if let NativeScrollOrigin::Touch{x,y}=origin{
            if !x.is_finite()||!y.is_finite()||!self.region.admits_app_touch(x,y)
                ||x<f64::from(target.port.x)||y<f64::from(target.port.y)
                ||x>=f64::from(target.port.x+target.port.w)||y>=f64::from(target.port.y+target.port.h){
                return Err("native movement outside actual scroll region".into());
            }
        }
        let maximum=self.host.native_scroll_maximum(presentation.scene,target.node,target.generation)
            .filter(|v|v.is_finite()&&*v>0.).ok_or("no actual native scroll range")?;
        let route=self.host.project_native_actions().route;
        let state=self.native_scroll_epoch.as_mut().unwrap();
        let id=state.issue_motion(presentation)?;
        state.stats=Default::default();
        state.motion=Some(Motion{id,route,target,maximum,last_sequence:0,queued:None,ending:false,final_epoch:None});
        Ok(id)
    }

    fn queue_native_scroll_motion(&mut self,id:NativeScrollMotion,sequence:u64,offset:f64,final_sample:bool)
        ->NativeActionResult{
        use NativeActionResult::*;
        let Some(state)=self.native_scroll_epoch.as_mut()else{return RejectedStale};
        let Some(m)=state.motion.as_mut()else{return RejectedStale};
        if state.exhausted||m.id!=id||m.ending||sequence==0||sequence<=m.last_sequence||(sequence==u64::MAX&&!final_sample){
            return RejectedStale;
        }
        if !offset.is_finite()||offset<0.||offset>f64::from(m.maximum)+0.5{return RejectedUnavailable;}
        // One latest-only slot. Even when a frame is in flight, queued input
        // is bounded and does not touch the shared layout or engine state.
        if m.queued.is_some(){state.stats.coalesced=state.stats.coalesced.saturating_add(1);}
        m.last_sequence=sequence;
        m.queued=Some(Sample{offset,final_sample});
        m.ending=final_sample;
        state.stats.accepted=state.stats.accepted.saturating_add(1);
        Applied
    }

    /// Queue a native motion sample (Applied means queued, not rendered).
    /// The native frame scheduler drains at most one newest sample per turn.
    /// A replay or stale identity cannot change any queued or shared state.
    pub fn sample_native_scroll_motion(&mut self,id:NativeScrollMotion,sequence:u64,offset:f64)->NativeActionResult{
        self.queue_native_scroll_motion(id,sequence,offset,false)
    }

    /// Seal the final actual native offset, using a fresh sequence. Even
    /// an unchanged final offset requires one new actual displayed epoch.
    pub fn end_native_scroll_motion(&mut self,id:NativeScrollMotion,sequence:u64,offset:f64)->NativeActionResult{
        self.queue_native_scroll_motion(id,sequence,offset,true)
    }

    /// Cancel exactly the active native movement whose identity was
    /// captured at Begin. A delayed old cancellation never affects a newer
    /// gesture, queue, or pending frame. Drop queued/unshown work and retire
    /// all row authority; only a new actual presentation and ACK can rearm.
    /// The next stage uses the current shared offset, never a fabricated
    /// rollback to an unobserved native position.
    pub fn cancel_native_scroll_motion(&mut self,id:NativeScrollMotion)->Result<NativeActionResult,String>{
        use NativeActionResult::*;
        if !self.native_scroll_epoch.as_ref().is_some_and(|state|
            !state.exhausted&&state.motion.as_ref().is_some_and(|m|m.id==id)){
            return Ok(RejectedStale);
        }
        self.retire_native_scroll_context()?;
        Ok(Applied)
    }

    /// Drain at most one coalesced sample into an actual shared frame.
    /// Pending display ownership, unchanged intermediate offsets, ordinary
    /// fallback and Reduce Motion avoid redundant hidden solver/paint work.
    /// The native toolkit retains its own kinetic position and focus/AX.
    pub fn drain_native_scroll_motion(&mut self,id:NativeScrollMotion)->Result<Option<NativeScrollScene>,String>{
        let Some(state)=self.native_scroll_epoch.as_ref()else{return Err("native scroll epoch disabled".into())};
        let Some(m)=state.motion.as_ref()else{return Err("retired native scroll motion".into())};
        if state.exhausted||m.id!=id{return Err("stale native scroll motion".into());}
        if self.pending_native_list.is_some(){return Ok(None);}
        let Some(sample)=m.queued else{return Ok(None)};
        if !sample.final_sample&&(state.reduce_motion||!self.native_passive_shape_active()){
            return Ok(None);
        }
        let Some(guard)=self.presented_scroll_guard.as_ref()else{
            self.retire_native_scroll_context()?;return Err("native motion presentation retired".into())
        };
        let presentation=guard.presentation.ok_or("native motion presentation missing epoch")?;
        let target=guard.target;
        if !self.native_scroll_epoch_current(presentation)||target.node!=m.target.node
            ||target.generation!=m.target.generation||target.port!=m.target.port
            ||target.content_height!=m.target.content_height{
            self.retire_native_scroll_context()?;return Err("native motion owner changed".into())
        }
        let state=self.native_scroll_epoch.as_mut().unwrap();
        state.ensure_can_stage()?;
        state.motion.as_mut().unwrap().queued=None;
        let requested=(sample.offset as f32).min(state.motion.as_ref().unwrap().maximum);
        if !sample.final_sample&&requested==target.offset{
            state.stats.unchanged=state.stats.unchanged.saturating_add(1);
            return Ok(None);
        }
        // Only the drained latest sample reaches the shared engine. Do not
        // hold an unshown provisional frame before adaptive geometry settles.
        match self.host.dispatch_native_scroll(presentation.scene,target.node,target.generation,sample.offset){
            Ok(NativeActionResult::Applied|NativeActionResult::NoChange)=>{},
            Ok(other)=>{self.retire_native_scroll_context()?;return Err(format!("native motion scroll refused: {other:?}"))},
            Err(error)=>{self.retire_native_scroll_context()?;return Err(error)}
        }
        let frame=match self.stage_native_scroll_scene_inner(){
            Ok(frame)=>frame,
            Err(error)=>{self.retire_native_scroll_context()?;return Err(error)}
        };
        let epoch=frame.presentation.ok_or("native motion stage omitted epoch")?.epoch;
        let state=self.native_scroll_epoch.as_mut().unwrap();
        state.stats.staged=state.stats.staged.saturating_add(1);
        // Actual route owner, port generation or geometry replacement makes
        // all old samples unavailable. The new frame still needs its own ACK.
        if !state.motion.as_ref().is_some_and(|m|NativeScrollEpochState::same_owner(m,&frame)){
            state.motion=None;
        }else if sample.final_sample{
            state.motion.as_mut().unwrap().final_epoch=Some(epoch);
        }
        Ok(Some(frame))
    }

    /// Dispatch one stock action using the epoch captured with its actual
    /// native contact/keyboard/AX activation, never the token at release.
    /// Scrolling content keeps its native semantics; activation remains
    /// suspended until the final actual frame has been acknowledged.
    pub fn native_scroll_epoch_action(&mut self,presentation:NativeScrollPresentation,target:NativeActionTarget,
        request:NativeActionRequest)->Result<NativeActionResult,String>{
        use NativeActionResult::*;
        if !self.native_scroll_epoch_current(presentation)||target.scene!=presentation.scene
            ||self.native_scroll_epoch.as_ref().unwrap().active(){
            return Ok(RejectedStale);
        }
        let guard=self.presented_scroll_guard.as_ref().unwrap();
        if !guard.visible.contains(&target.node){return Ok(RejectedUnavailable);}
        let result=match self.host.dispatch_native_action(target,request){
            Ok(result)=>result,Err(error)=>{self.retire_native_scroll_context()?;return Err(error)}
        };
        if result==Applied{self.retire_native_scroll_context()?;}
        Ok(result)
    }

    /// Versioned native back route. A kinetic gesture cannot retarget an
    /// older captured route action; use a new actual acknowledged epoch.
    pub fn native_scroll_epoch_back(&mut self,presentation:NativeScrollPresentation)->Result<NativeActionResult,String>{
        use NativeActionResult::*;
        if !self.native_scroll_epoch_current(presentation)||self.native_scroll_epoch.as_ref().unwrap().active(){
            return Ok(RejectedStale);
        }
        let result=match self.host.dispatch_native_back(presentation.scene){
            Ok(result)=>result,Err(error)=>{self.retire_native_scroll_context()?;return Err(error)}
        };
        if result==Applied{self.retire_native_scroll_context()?;}
        Ok(result)
    }

    /// Versioned native directional gesture using the shared DSL and actual
    /// points captured with an acknowledged epoch, not a second recognizer.
    pub fn native_scroll_epoch_swipe(&mut self,presentation:NativeScrollPresentation,node:u32,generation:u32,
        points:&[NativeSwipePoint])->Result<NativeActionResult,String>{
        use NativeActionResult::*;
        if !self.native_scroll_epoch_current(presentation)||self.native_scroll_epoch.as_ref().unwrap().active(){
            return Ok(RejectedStale);
        }
        let result=match self.native_swipe_internal(presentation.scene,node,generation,points){
            Ok(result)=>result,Err(error)=>{self.retire_native_scroll_context()?;return Err(error)}
        };
        if result==Applied{self.retire_native_scroll_context()?;}
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NativeListItem,NativeStockAdaptiveMetrics,WatchRegion,WatchViewport};

    const ADAPTIVE:&str=r#"component App:
  state selected = 0
  action choose(i:number):
    selected = i
  view:
    column width="100%" height="100%" box-sizing="border-box" padding-top="env(safe-area-inset-top)" padding-right="env(safe-area-inset-right)" padding-bottom="env(safe-area-inset-bottom)" padding-left="env(safe-area-inset-left)":
      text `Selected ${selected}` testId="selected" width="100%" height=24
      scroll width="100%" flex=1 min-height=0 box-sizing="border-box":
        list listStyle="adaptive-elliptical" flex="none" overflow-y="hidden" width="100%":
          section:
            for i in [1,2,3,4,5,6,7,8,9,10,11,12] key=i:
              button press=choose(i) aria-label=`Entry ${i}` width="100%" height=40 box-sizing="border-box":
                image "symbol:pin" width=16 height=16
                text `Entry ${i}`
"#;
    fn round()->WatchRegion{
        WatchRegion::unobstructed(WatchViewport::parse("240x240","round").unwrap())
    }
    fn offer(region:&WatchRegion,generation:u64)->NativeStockAdaptiveMetrics{
        let(w,h)=region.viewport().size();
        let stock=if w==240{50.4}else{40.32};
        NativeStockAdaptiveMetrics{generation,viewport:[w,h],row_height:stock,label_height:18.,icon_height:stock-12.}
    }
    fn boot(source:&str,region:WatchRegion,reduce:bool)->WatchSession{
        let mut s=WatchSession::boot_safe(contract::compile(source).unwrap(),"/",(),(),region,(40,32)).unwrap();
        s.enable_native_scroll_epoch_trial(reduce).unwrap();
        s
    }
    fn action(frame:&NativeScrollScene,label:&str)->NativeActionTarget{
        frame.rows.iter().find_map(|row|match &row.item{NativeListItem::Action(a)if a.label==label=>Some(a.target),_=>None}).unwrap()
    }
    fn first_available(s:&WatchSession,frame:&NativeScrollScene)->NativeActionTarget{
        let visible=&s.pending_scroll_guard.as_ref().unwrap().visible;
        frame.rows.iter().find_map(|row|match &row.item{NativeListItem::Action(a)if row.scrolling&&a.enabled&&visible.contains(&a.target.node)=>Some(a.target),_=>None}).unwrap()
    }
    fn presentation(frame:&NativeScrollScene)->NativeScrollPresentation{frame.presentation.unwrap()}
    fn ack(s:&mut WatchSession,frame:&NativeScrollScene){s.acknowledge_native_scroll_epoch(presentation(frame)).unwrap();}

    #[test]
    fn same_core_scene_after_scroll_cannot_replay_captured_native_epoch(){
        use NativeActionResult::*;
        let region=round();
        let source=format!("{ADAPTIVE}        button press=choose(99) aria-label=\"Other\" width=\"100%\" height=40:\n          text \"Other\"\n");
        let mut s=boot(&source,region.clone(),false);
        s.set_native_stock_adaptive_metrics(offer(&region,1)).unwrap();
        let first=s.stage_native_passive_shape_scene().unwrap();
        assert!(!s.native_passive_shape_active(),"mixed remains conservative");
        let old=presentation(&first);
        let old_target=action(&first,"Entry 1");
        assert!(s.pending_scroll_guard.as_ref().unwrap().visible.contains(&old_target.node));
        assert!(s.acknowledge_native_list(first.model.scene).is_err());
        let mut wrong=old;wrong.port_generation=wrong.port_generation.checked_add(1).unwrap();
        assert!(s.acknowledge_native_scroll_epoch(wrong).is_err());
        assert_eq!(s.native_scroll_epoch_action(old,old_target,NativeActionRequest::Press).unwrap(),RejectedStale);
        ack(&mut s,&first);
        assert!(s.acknowledge_native_scroll_epoch(old).is_err(),"duplicate receipt");
        assert_eq!(s.native_action(old_target,NativeActionRequest::Press).unwrap(),RejectedStale);
        assert_eq!(s.native_scroll(first.model.scene,first.target.node,first.target.generation,1.).unwrap(),RejectedStale);
        assert!(!s.touch_down(1,120.,90.),"unversioned raw touch refused");
        assert!(s.begin_native_scroll_motion(old,NativeScrollOrigin::Touch{x:0.,y:0.}).is_err());
        assert!(s.begin_native_scroll_motion(old,NativeScrollOrigin::Touch{x:120.,y:40.}).is_err(),
            "inside panel but outside actual scroll port");
        let motion=s.begin_native_scroll_motion(old,NativeScrollOrigin::Touch{x:120.,y:90.}).unwrap();
        assert!(s.begin_native_scroll_motion(old,NativeScrollOrigin::Indirect).is_err());
        assert_eq!(s.sample_native_scroll_motion(motion,1,0.5),Applied);
        assert!(s.drain_native_scroll_motion(motion).unwrap().is_none(),"ordinary mixed fallback scrolls natively and defers contour work");
        assert_eq!(s.native_scroll_motion_stats().unwrap().staged,0);
        assert_eq!(s.sample_native_scroll_motion(motion,u64::MAX,1.),RejectedStale);
        assert_eq!(s.end_native_scroll_motion(motion,u64::MAX,1.),Applied);
        assert_eq!(s.end_native_scroll_motion(motion,0,2.),RejectedStale);
        assert_eq!(s.end_native_scroll_motion(motion,u64::MAX,2.),RejectedStale);
        let next=s.drain_native_scroll_motion(motion).unwrap().unwrap();
        let actual=presentation(&next);
        assert_eq!(old.scene,actual.scene,"pure motion deliberately retains same core scene revision");
        assert!(actual.epoch>old.epoch);
        assert_eq!(next.target.offset,1.);
        let same_target=action(&next,"Entry 1");
        assert_eq!(old_target,same_target,"same live action and occurrence");
        assert!(s.pending_scroll_guard.as_ref().unwrap().visible.contains(&same_target.node));
        assert_eq!(s.native_scroll_epoch_action(actual,same_target,NativeActionRequest::Press).unwrap(),RejectedStale);
        assert!(s.acknowledge_native_scroll_epoch(old).is_err(),"old frame cannot ACK same core revision");
        ack(&mut s,&next);
        assert!(s.begin_native_scroll_motion(old,NativeScrollOrigin::Indirect).is_err());
        assert_eq!(s.sample_native_scroll_motion(motion,3,3.),RejectedStale);
        assert_eq!(s.end_native_scroll_motion(motion,3,3.),RejectedStale);
        assert!(s.drain_native_scroll_motion(motion).is_err());
        assert_eq!(s.native_scroll_epoch_action(old,old_target,NativeActionRequest::Press).unwrap(),RejectedStale);
        let mut wrong_generation=same_target;wrong_generation.generation=wrong_generation.generation.checked_add(1).unwrap();
        assert_eq!(s.native_scroll_epoch_action(actual,wrong_generation,NativeActionRequest::Press).unwrap(),RejectedStale);
        assert_eq!(s.host().text("selected").as_deref(),Some("Selected 0"));
        assert_eq!(s.native_scroll_epoch_action(actual,same_target,NativeActionRequest::Press).unwrap(),Applied);
        assert_eq!(s.native_scroll_epoch_action(actual,same_target,NativeActionRequest::Press).unwrap(),RejectedStale);
        let selected=s.stage_native_scroll_scene().unwrap();
        assert!(selected.model.items.iter().any(|i|matches!(i,NativeListItem::Text{label,..}if label=="Selected 1")));
        assert!(presentation(&selected).epoch>actual.epoch);
        println!("same core scene {:?}, epochs {} -> {}; actual new captured action only",old.scene,old.epoch,actual.epoch);
    }

    #[test]
    fn native_motion_coalesces_to_actual_frames_and_final_ack_restores_actions(){
        use NativeActionResult::*;
        let region=round();
        let mut s=boot(ADAPTIVE,region.clone(),false);
        s.set_native_stock_adaptive_metrics(offer(&region,1)).unwrap();
        let first=s.stage_native_passive_shape_scene().unwrap();
        assert!(s.native_passive_shape_active());
        let old=presentation(&first);let target=first_available(&s,&first);
        ack(&mut s,&first);
        let motion=s.begin_native_scroll_motion(old,NativeScrollOrigin::Indirect).unwrap();
        assert_eq!(s.sample_native_scroll_motion(motion,1,10.),Applied);
        assert_eq!(s.sample_native_scroll_motion(motion,2,20.),Applied);
        assert_eq!(s.sample_native_scroll_motion(motion,3,30.),Applied);
        let stats=s.native_scroll_motion_stats().unwrap();
        assert_eq!(stats,NativeScrollMotionStats{accepted:3,coalesced:2,unchanged:0,staged:0});
        assert_eq!(s.native_actions().scene,old.scene);
        assert_eq!(s.host().presented().unwrap().scrollers.iter().find(|p|p.node==old.port_node).unwrap().offset,0.);
        assert_eq!(s.sample_native_scroll_motion(motion,2,400.),RejectedStale);
        assert_eq!(s.sample_native_scroll_motion(motion,4,f64::NAN),RejectedUnavailable);
        assert_eq!(s.sample_native_scroll_motion(motion,4,-2.),RejectedUnavailable);
        assert_eq!(s.sample_native_scroll_motion(motion,u64::MAX,30.),RejectedStale);
        assert_eq!(s.native_scroll_motion_stats().unwrap(),stats);
        assert!(s.stage_native_scroll_scene().is_err(),"external stage may not bypass motion drain");
        assert_eq!(s.native_scroll_epoch_action(old,target,NativeActionRequest::Press).unwrap(),RejectedStale);
        let next=s.drain_native_scroll_motion(motion).unwrap().unwrap();
        assert_eq!(next.target.offset,30.);
        let next_target=first_available(&s,&next);
        assert_eq!(s.sample_native_scroll_motion(motion,4,40.),Applied);
        assert_eq!(s.sample_native_scroll_motion(motion,5,50.),Applied);
        assert!(s.drain_native_scroll_motion(motion).unwrap().is_none(),"one in-flight frame");
        assert_eq!(s.native_scroll_epoch_action(presentation(&next),next_target,NativeActionRequest::Press).unwrap(),RejectedStale);
        ack(&mut s,&next);
        assert_eq!(s.native_scroll_epoch_action(presentation(&next),next_target,NativeActionRequest::Press).unwrap(),RejectedStale,
            "row semantics remain present but activation is disabled until final ACK");
        assert!(s.native_list().items.iter().any(|i|matches!(i,NativeListItem::Action(a)if a.target.node==next_target.node)));
        let third=s.drain_native_scroll_motion(motion).unwrap().unwrap();
        assert_eq!(third.target.offset,50.);
        ack(&mut s,&third);
        assert_eq!(s.sample_native_scroll_motion(motion,6,50.),Applied);
        assert!(s.drain_native_scroll_motion(motion).unwrap().is_none(),"dedup unchanged intermediate offset");
        assert_eq!(s.end_native_scroll_motion(motion,7,50.),Applied);
        assert_eq!(s.sample_native_scroll_motion(motion,8,60.),RejectedStale);
        let final_frame=s.drain_native_scroll_motion(motion).unwrap().unwrap();
        assert_eq!(final_frame.target.offset,50.);
        assert!(presentation(&final_frame).epoch>presentation(&third).epoch);
        let final_target=first_available(&s,&final_frame);
        assert_eq!(s.native_scroll_epoch_action(presentation(&final_frame),final_target,NativeActionRequest::Press).unwrap(),RejectedStale);
        assert!(s.acknowledge_native_scroll_epoch(presentation(&third)).is_err());
        ack(&mut s,&final_frame);
        assert_eq!(s.native_scroll_motion_stats().unwrap(),NativeScrollMotionStats{accepted:7,coalesced:3,unchanged:1,staged:3});
        assert_eq!(s.native_scroll_epoch_action(presentation(&third),final_target,NativeActionRequest::Press).unwrap(),RejectedStale);
        assert_eq!(s.native_scroll_epoch_action(presentation(&final_frame),final_target,NativeActionRequest::Press).unwrap(),Applied);
    }

    #[test]
    fn reduce_motion_rebind_resize_and_pending_retirement_refuse_old_motion(){
        use NativeActionResult::*;
        let region=round();
        let mut s=boot(ADAPTIVE,region.clone(),true);
        s.set_native_stock_adaptive_metrics(offer(&region,1)).unwrap();
        let initial=s.stage_native_passive_shape_scene().unwrap();
        ack(&mut s,&initial);
        let m=s.begin_native_scroll_motion(presentation(&initial),NativeScrollOrigin::Indirect).unwrap();
        assert_eq!(s.sample_native_scroll_motion(m,1,20.),Applied);
        assert_eq!(s.sample_native_scroll_motion(m,2,40.),Applied);
        assert!(s.drain_native_scroll_motion(m).unwrap().is_none(),"Reduce Motion defers intermediate contour work");
        assert_eq!(s.host().presented().unwrap().scrollers.iter().find(|p|p.node==m.origin.port_node).unwrap().offset,0.);
        assert_eq!(s.end_native_scroll_motion(m,3,60.),Applied);
        let pending=s.drain_native_scroll_motion(m).unwrap().unwrap();
        assert_eq!(pending.target.offset,60.);
        assert_eq!(s.native_scroll_motion_stats().unwrap(),NativeScrollMotionStats{accepted:3,coalesced:2,unchanged:0,staged:1});
        // New genuine provider lifetime retires both pending and shown epochs.
        s.set_native_stock_adaptive_metrics(offer(&region,2)).unwrap();
        assert!(s.acknowledge_native_scroll_epoch(presentation(&pending)).is_err());
        assert_eq!(s.sample_native_scroll_motion(m,4,80.),RejectedStale);
        assert_eq!(s.end_native_scroll_motion(m,4,80.),RejectedStale);
        let rebound=s.stage_native_scroll_scene().unwrap();
        assert!(presentation(&rebound).epoch>presentation(&pending).epoch);
        ack(&mut s,&rebound);
        let m2=s.begin_native_scroll_motion(presentation(&rebound),NativeScrollOrigin::Indirect).unwrap();
        assert!(m2.generation>m.generation);
        assert_eq!(s.sample_native_scroll_motion(m,5,80.),RejectedStale);
        assert_eq!(s.native_scroll_motion_stats().unwrap(),NativeScrollMotionStats::default());
        s.set_native_scroll_reduce_motion(false).unwrap();
        assert_eq!(s.end_native_scroll_motion(m2,1,80.),RejectedStale);
        let normal=s.stage_native_scroll_scene().unwrap();
        ack(&mut s,&normal);
        let m3=s.begin_native_scroll_motion(presentation(&normal),NativeScrollOrigin::Indirect).unwrap();
        assert_eq!(s.end_native_scroll_motion(m3,1,90.),Applied);
        let pending_resize=s.drain_native_scroll_motion(m3).unwrap().unwrap();
        let square=WatchRegion::unobstructed(WatchViewport::parse("192x192","square").unwrap());
        s.resize_safe(square.clone(),(40,32)).unwrap();
        assert!(s.acknowledge_native_scroll_epoch(presentation(&pending_resize)).is_err());
        assert_eq!(s.end_native_scroll_motion(m3,2,90.),RejectedStale);
        assert!(s.set_native_stock_adaptive_metrics(offer(&square,2)).is_err(),"old provider generation remains retired");
        s.set_native_stock_adaptive_metrics(offer(&square,3)).unwrap();
        let resized=s.stage_native_passive_shape_scene().unwrap();
        assert!(presentation(&resized).epoch>presentation(&pending_resize).epoch);
        ack(&mut s,&resized);
        let m4=s.begin_native_scroll_motion(presentation(&resized),NativeScrollOrigin::Indirect).unwrap();
        s.retire_native_scroll_context().unwrap();
        assert_eq!(s.end_native_scroll_motion(m4,1,100.),RejectedStale);
        assert!(s.begin_native_scroll_motion(presentation(&resized),NativeScrollOrigin::Indirect).is_err());
        let fresh=s.stage_native_scroll_scene().unwrap();
        assert!(presentation(&fresh).epoch>presentation(&resized).epoch);
    }

    #[test]
    fn actual_disabled_hidden_inert_and_partial_rows_never_gain_epoch_authority(){
        use NativeActionResult::*;
        let source=r#"component App:
  state selected = 0
  action choose(i:number):
    selected = i
  view:
    column width="100%" height="100%" box-sizing="border-box":
      text `Selected ${selected}` testId="selected" width="100%" height=40
      scroll width="100%" flex=1 min-height=0:
        button "Enabled" press=choose(1) width="100%" height=40
        button "Disabled" testId="disabled" disabled=true press=choose(99) width="100%" height=40
        button "Hidden" testId="hidden" display="none" press=choose(99) width="100%" height=40
        button "Inert" testId="inert" inert=true press=choose(99) width="100%" height=40
        for i in [2,3,4,5,6,7,8,9] key=i:
          button press=choose(i) aria-label=`Entry ${i}` width="100%" height=40:
            text `Entry ${i}`
"#;
        let square=WatchRegion::unobstructed(WatchViewport::parse("192x192","square").unwrap());
        let mut s=boot(source,square,false);
        let initial=s.stage_native_scroll_scene().unwrap();
        let disabled=action(&initial,"Disabled");
        let enabled=action(&initial,"Enabled");
        let epoch=presentation(&initial);
        let hidden=s.host().find("hidden").unwrap();
        let inert=s.host().find("inert").unwrap();
        let spoof=|node:u32|NativeActionTarget{scene:epoch.scene,node,generation:s.host().snapshot().item(node).unwrap().node.generation};
        let hidden=spoof(hidden);let inert=spoof(inert);
        assert!(!initial.model.items.iter().any(|i|matches!(i,NativeListItem::Action(a)if a.label=="Hidden"||a.label=="Inert")));
        let painted=&s.pending_native_list.as_ref().unwrap().1;
        let guard=s.pending_scroll_guard.as_ref().unwrap();
        let partial=initial.rows.iter().find_map(|r|match &r.item{
            NativeListItem::Action(a)if r.scrolling&&a.enabled&&painted.controls.iter().any(|ctrl|{
                let clipped=ctrl.rect.intersect(ctrl.clip);
                ctrl.node==a.target.node&&!clipped.is_empty()&&clipped!=ctrl.rect
            })=>Some(a.target),_=>None
        }).unwrap();
        assert!(!guard.visible.contains(&partial.node));
        ack(&mut s,&initial);
        for target in [disabled,hidden,inert,partial]{
            assert_eq!(s.native_scroll_epoch_action(epoch,target,NativeActionRequest::Press).unwrap(),RejectedUnavailable);
        }
        assert_eq!(s.host().text("selected").as_deref(),Some("Selected 0"));
        assert_eq!(s.native_scroll_epoch_action(epoch,enabled,NativeActionRequest::Press).unwrap(),Applied);
    }

    #[test]
    fn checked_epoch_and_motion_exhaustion_fail_closed_without_reuse(){
        use NativeActionResult::*;
        let mut s=boot(ADAPTIVE,round(),false);
        let first=s.stage_native_scroll_scene().unwrap();
        let target=first_available(&s,&first);
        ack(&mut s,&first);
        s.native_scroll_epoch.as_mut().unwrap().next_motion=u64::MAX;
        assert!(s.begin_native_scroll_motion(presentation(&first),NativeScrollOrigin::Indirect).is_err());
        assert_eq!(s.native_scroll_epoch_action(presentation(&first),target,NativeActionRequest::Press).unwrap(),RejectedStale);
        assert!(s.stage_native_scroll_scene().is_err());
        assert!(s.native_scroll_epoch.as_ref().unwrap().exhausted);
        let mut second=boot(ADAPTIVE,round(),false);
        let before=second.stage_native_scroll_scene().unwrap();
        let target=first_available(&second,&before);
        ack(&mut second,&before);
        second.native_scroll_epoch.as_mut().unwrap().next_presentation=u64::MAX;
        assert!(second.stage_native_scroll_scene().is_err());
        assert_eq!(second.native_scroll_epoch_action(presentation(&before),target,NativeActionRequest::Press).unwrap(),RejectedStale);
        assert!(second.native_scroll_epoch.as_ref().unwrap().exhausted);
    }

    #[test]
    fn route_reentry_and_legacy_ordinary_scroll_keep_distinct_authorities(){
        use NativeActionResult::*;
        let source=r#"routes nav:
  machines "/"
  settings "/settings"
component App:
  state selection = 0
  action openSettings:
    nav = push(nav, "/settings")
  action closeSettings:
    nav = back(nav)
  action choose(i:number):
    selection = i
  view:
    main navigationKey=`${top(nav).id}` navigationBack="back" width="100%" height="100%" display="flex" flex-direction="column":
      for e in stack(nav) key=e.id:
        if e.name == "machines":
          column navigationKey=`${e.id}` navigationBar="none" navigationSplit="none" position="absolute" top=0 right=0 bottom=0 left=0:
            scroll width="100%" flex=1 min-height=0:
              button "Settings" press=openSettings width="100%" height=40
              for i in [1,2,3,4,5,6,7,8] key=i:
                button press=choose(i) aria-label=`Entry ${i}` width="100%" height=40:
                  text `Entry ${i}`
        elif e.name == "settings":
          column navigationKey=`${e.id}` navigationBar="none" navigationSplit="none" position="absolute" top=0 right=0 bottom=0 left=0:
            scroll width="100%" flex=1 min-height=0:
              button "Back" id="back" press=closeSettings width="100%" height=40
              for i in [1,2,3,4,5,6,7,8] key=i:
                text `Setting ${i}` width="100%" height=40
"#;
        let square=WatchRegion::unobstructed(WatchViewport::parse("240x240","square").unwrap());
        let mut s=boot(source,square.clone(),false);
        let first=s.stage_native_scroll_scene().unwrap();
        let target=action(&first,"Settings");
        ack(&mut s,&first);
        let motion=s.begin_native_scroll_motion(presentation(&first),NativeScrollOrigin::Indirect).unwrap();
        assert_eq!(s.end_native_scroll_motion(motion,1,first.target.offset as f64),Applied);
        let settled=s.drain_native_scroll_motion(motion).unwrap().unwrap();
        let settled_target=action(&settled,"Settings");
        assert_eq!(settled.target.offset,first.target.offset);
        assert!(presentation(&settled).epoch>presentation(&first).epoch);
        assert_eq!(s.native_scroll_epoch_action(presentation(&settled),settled_target,NativeActionRequest::Press).unwrap(),RejectedStale);
        ack(&mut s,&settled);
        assert_eq!(s.native_scroll_epoch_action(presentation(&settled),settled_target,NativeActionRequest::Press).unwrap(),Applied);
        let settings=s.stage_native_scroll_scene().unwrap();
        assert_eq!(settings.model.route,"/settings");
        ack(&mut s,&settings);
        assert_eq!(s.native_scroll_epoch_action(presentation(&first),target,NativeActionRequest::Press).unwrap(),RejectedStale);
        assert_eq!(s.native_scroll_epoch_back(presentation(&settings)).unwrap(),Applied);
        let returned=s.stage_native_scroll_scene().unwrap();
        assert_eq!(returned.model.route,"/");
        assert!(presentation(&returned).epoch>presentation(&settings).epoch);
        ack(&mut s,&returned);
        assert_eq!(s.end_native_scroll_motion(motion,2,20.),RejectedStale);
        assert!(s.begin_native_scroll_motion(presentation(&settled),NativeScrollOrigin::Indirect).is_err());
        assert_eq!(s.native_scroll_epoch_back(presentation(&settings)).unwrap(),RejectedStale);
        assert_eq!(s.native_scroll_epoch_action(presentation(&first),target,NativeActionRequest::Press).unwrap(),RejectedStale);
        let mut legacy=WatchSession::boot_safe(contract::compile(source).unwrap(),"/",(),(),square,(40,32)).unwrap();
        let start=legacy.stage_native_scroll_scene().unwrap();
        assert!(start.presentation.is_none());
        legacy.acknowledge_native_list(start.model.scene).unwrap();
        assert_eq!(legacy.native_scroll(start.model.scene,start.target.node,start.target.generation,20.).unwrap(),Applied);
        let scrolled=legacy.stage_native_scroll_scene().unwrap();
        assert!(scrolled.presentation.is_none());assert_eq!(scrolled.target.offset,20.);
        legacy.acknowledge_native_list(scrolled.model.scene).unwrap();
    }
    #[test]
    fn captured_motion_cancel_retires_queued_and_in_flight_without_retargeting(){
        use NativeActionResult::*;
        let region=round();
        let mut s=boot(ADAPTIVE,region.clone(),false);
        s.set_native_stock_adaptive_metrics(offer(&region,1)).unwrap();
        let initial=s.stage_native_passive_shape_scene().unwrap();
        let initial_target=first_available(&s,&initial);
        ack(&mut s,&initial);
        let first=s.begin_native_scroll_motion(presentation(&initial),NativeScrollOrigin::Indirect).unwrap();
        assert_eq!(s.sample_native_scroll_motion(first,1,20.),Applied);
        assert_eq!(s.cancel_native_scroll_motion(first).unwrap(),Applied);
        assert_eq!(s.native_scroll_motion_stats().unwrap(),NativeScrollMotionStats{accepted:1,coalesced:0,unchanged:0,staged:0});
        assert_eq!(s.cancel_native_scroll_motion(first).unwrap(),RejectedStale);
        assert!(s.drain_native_scroll_motion(first).is_err());
        assert_eq!(s.native_scroll_epoch_action(presentation(&initial),initial_target,NativeActionRequest::Press).unwrap(),RejectedStale);
        // No queued offset was applied; only a genuinely re-shown epoch can
        // regain authority after this canceled physical contact.
        let rearmed=s.stage_native_scroll_scene().unwrap();
        assert_eq!(rearmed.target.offset,initial.target.offset);
        assert!(presentation(&rearmed).epoch>presentation(&initial).epoch);
        let rearmed_target=first_available(&s,&rearmed);
        assert_eq!(s.native_scroll_epoch_action(presentation(&rearmed),rearmed_target,NativeActionRequest::Press).unwrap(),RejectedStale);
        ack(&mut s,&rearmed);
        let second=s.begin_native_scroll_motion(presentation(&rearmed),NativeScrollOrigin::Indirect).unwrap();
        assert!(second.generation>first.generation);
        assert_eq!(s.sample_native_scroll_motion(second,1,40.),Applied);
        let before=s.native_scroll_motion_stats().unwrap();
        assert_eq!(s.cancel_native_scroll_motion(first).unwrap(),RejectedStale);
        s.touch_cancel(); // unversioned CPU/reference contact cannot cancel native motion
        assert_eq!(s.native_scroll_motion_stats().unwrap(),before);
        let pending=s.drain_native_scroll_motion(second).unwrap().unwrap();
        let pending_target=first_available(&s,&pending);
        assert_eq!(pending.target.offset,40.);
        assert_eq!(s.cancel_native_scroll_motion(second).unwrap(),Applied);
        assert!(s.acknowledge_native_scroll_epoch(presentation(&pending)).is_err());
        assert_eq!(s.end_native_scroll_motion(second,2,50.),RejectedStale);
        assert_eq!(s.native_scroll_epoch_action(presentation(&pending),pending_target,NativeActionRequest::Press).unwrap(),RejectedStale);
        // The shared scroll already settled to this offset. Cancellation does
        // not pretend the unshown frame was displayed or fake a rollback.
        let fresh=s.stage_native_scroll_scene().unwrap();
        assert_eq!(fresh.target.offset,40.);
        assert!(presentation(&fresh).epoch>presentation(&pending).epoch);
        let fresh_target=first_available(&s,&fresh);
        assert_eq!(s.native_scroll_epoch_action(presentation(&fresh),fresh_target,NativeActionRequest::Press).unwrap(),RejectedStale);
        assert_eq!(s.native_scroll_epoch_action(presentation(&rearmed),rearmed_target,NativeActionRequest::Press).unwrap(),RejectedStale);
        ack(&mut s,&fresh);
        assert_eq!(s.cancel_native_scroll_motion(second).unwrap(),RejectedStale);
        assert_eq!(s.native_scroll_epoch_action(presentation(&pending),pending_target,NativeActionRequest::Press).unwrap(),RejectedStale);
        assert_eq!(s.native_scroll_epoch_action(presentation(&fresh),fresh_target,NativeActionRequest::Press).unwrap(),Applied);
    }

    #[test]
    fn actual_host_discard_disagreement_permanently_fails_closed(){
        use NativeActionResult::*;
        let mut s=boot(ADAPTIVE,round(),false);
        let first=s.stage_native_scroll_scene().unwrap();
        ack(&mut s,&first);
        let motion=s.begin_native_scroll_motion(presentation(&first),NativeScrollOrigin::Indirect).unwrap();
        assert_eq!(s.end_native_scroll_motion(motion,1,20.),Applied);
        let pending=s.drain_native_scroll_motion(motion).unwrap().unwrap();
        let target=first_available(&s,&pending);
        // Deliberately reproduce an actual lower-level hold disagreement:
        // discard the host frame first, leaving the watch pending receipt.
        // The second discard must return a real host error, not a fake stub.
        s.host.discard_staged_native_presentation().unwrap();
        assert!(s.cancel_native_scroll_motion(motion).is_err());
        assert!(s.native_scroll_epoch.as_ref().unwrap().exhausted);
        assert!(s.pending_scroll_guard.is_none());
        assert!(s.presented_scroll_guard.is_none());
        assert!(s.acknowledge_native_scroll_epoch(presentation(&pending)).is_err());
        assert!(s.acknowledge_native_list(pending.model.scene).is_err());
        assert_eq!(s.native_scroll_epoch_action(presentation(&pending),target,NativeActionRequest::Press).unwrap(),RejectedStale);
        assert_eq!(s.native_action(target,NativeActionRequest::Press).unwrap(),RejectedStale);
        assert_eq!(s.cancel_native_scroll_motion(motion).unwrap(),RejectedStale);
        assert!(s.stage_native_scroll_scene().is_err());
    }

    #[test]
    fn exhausted_epoch_refuses_before_passive_shape_or_legacy_contour_mutation(){
        let region=round();
        let mut s=boot(ADAPTIVE,region.clone(),false);
        let provider=offer(&region,1);
        s.set_native_stock_adaptive_metrics(provider).unwrap();
        let original=s.native_actions().scene;
        let retained=s.host().retained_counts();
        assert!(s.native_passive_shape.is_none());
        assert!(!s.native_contour_enabled);
        s.enable_native_contour_trial();
        assert!(!s.native_contour_enabled,"strict trial does not enable legacy contour mode");
        s.native_scroll_epoch.as_mut().unwrap().next_presentation=u64::MAX;
        assert!(s.stage_native_passive_shape_scene().is_err());
        assert!(s.native_scroll_epoch.as_ref().unwrap().exhausted);
        assert!(s.native_passive_shape.is_none(),"exhaustion precedes any shape staging mutation");
        assert!(s.pending_native_list.is_none());
        assert_eq!(s.native_adaptive_metrics,Some(provider));
        assert_eq!(s.native_actions().scene,original);
        assert_eq!(s.host().retained_counts(),retained);
        assert!(s.stage_native_scroll_scene().is_err());
    }

}
