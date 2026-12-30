//! Native watch swipe seam: project actual shared gesture declarations and
//! recognize real host pointer samples using Exact's own motion runtime.
use crate::{Calls,Http,NativeActionResult,NativeSceneIdentity,Rect,WatchSession};
use exact_motion::{Change,Engine,Property,Value,gesture::{
    parse_gesture_dsl, GestureClause, GestureProgram, GestureRuntime, GestureProgramEvent,
    GestureCommitKind, InputChannel, PointerPhase, PointerSample, ReleaseRule, ScrollPolicy,
}};

/// Shared native horizontal-swipe target, tied to node identity and geometry.
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct NativeSwipeTarget {
    /// Shared layout node.
    pub node:u32,
    /// Node generation for stale input refusal.
    pub generation:u32,
    /// Actual shared layout rectangle.
    pub rect:Rect,
}

/// Native host logical coordinates and monotonic milliseconds relative to contact.
#[derive(Clone,Copy,Debug)]
pub struct NativeSwipePoint {
    /// Horizontal logical position.
    pub x:f64,
    /// Vertical logical position.
    pub y:f64,
    /// Elapsed native monotonic milliseconds since contact began.
    pub ms:f64,
}

fn horizontal_spec(dataset:&str)->Option<String>{
    let map:std::collections::BTreeMap<String,String>=serde_json::from_str(dataset).ok()?;
    let spec=map.get("exact-gesture")?;
    let dsl=parse_gesture_dsl(spec).ok()?;
    if !dsl.relations.is_empty(){return None;}
    match dsl.clauses.as_slice(){
        [GestureClause::Program(GestureProgram::Single(program))]
            if program.property==Property::Translate && program.channel==InputChannel::PanX
                && program.scroll==ScrollPolicy::DirectionalLock
                && matches!(&program.release,ReleaseRule::CommitThreshold{..}) => Some(spec.clone()),
        _=>None,
    }
}

impl<C:Calls,H:Http> WatchSession<C,H>{
    /// Project only actual admitted horizontal swipe declarations. Native
    /// QML receives the measured region/node, not an app-owned second state.
    pub fn native_swipe_targets(&self)->Result<Vec<NativeSwipeTarget>,String>{
        if !self.host.companion().nodes.values().any(|meta|meta.has_gesture && !meta.pointer_ignored){
            return Ok(Vec::new());
        }
        let mut targets=Vec::new();
        let mut unsupported=false;
        self.host.stage_with(|node,_,rect|{
            if !rect.is_empty() && self.host.companion().nodes.get(&node)
                .is_some_and(|meta|meta.has_gesture && !meta.pointer_ignored) {
                if self.host.companion().nodes.get(&node)
                    .and_then(|meta|meta.dataset.as_deref()).and_then(horizontal_spec).is_none() {
                    unsupported=true;
                } else if let Some(item)=self.host.snapshot().item(node){
                    targets.push(NativeSwipeTarget{node,generation:item.node.generation,rect});
                }
            }
            false
        });
        if unsupported || targets.len()>1 { Err("native reference does not yet admit this gesture composition".into()) }
        else { Ok(targets) }
    }

    /// Accept a fully observed native pointer sequence, or refuse stale,
    /// clipped, malformed and unsupported contacts before changing shared state.
    /// Actual recognition/commit thresholds belong to the shared gesture DSL.
    pub fn native_swipe(&mut self, scene:NativeSceneIdentity,node:u32,generation:u32,
        points:&[NativeSwipePoint])->Result<NativeActionResult,String>{
        if self.native_scroll_epoch.is_some(){return Ok(NativeActionResult::RejectedStale);}
        self.native_swipe_internal(scene,node,generation,points)
    }

    pub(crate) fn native_swipe_internal(&mut self,scene:NativeSceneIdentity,node:u32,generation:u32,
        points:&[NativeSwipePoint])->Result<NativeActionResult,String>{
        use NativeActionResult::*;
        if self.pending_native_list.is_some() || self.native_actions().scene!=scene {
            return Ok(RejectedStale);
        }
        let Some(target)=self.native_swipe_targets()?.into_iter().find(|t|t.node==node && t.generation==generation) else {
            return Ok(RejectedUnavailable);
        };
        if !(3..=128).contains(&points.len()) || points.iter().any(|p|!p.x.is_finite()||!p.y.is_finite()||!p.ms.is_finite()||p.ms<0.||p.ms>10000.)
            || points.windows(2).any(|p|p[1].ms<p[0].ms) {
            return Err("malformed native swipe samples".into());
        }
        let first=points[0];
        if !self.region.admits_app_touch(first.x,first.y)
            || !target.rect.contains(first.x.floor() as i32,first.y.floor() as i32)
            || points.iter().any(|p|!self.region.visible(p.x,p.y)) {
            return Ok(RejectedUnavailable);
        }
        let Some(meta)=self.host.companion().nodes.get(&node) else {return Ok(RejectedUnavailable)};
        let Some(spec)=meta.dataset.as_deref().and_then(horizontal_spec) else {return Ok(RejectedKind)};
        let [dx,dy]=meta.translation.unwrap_or([0.,0.]);
        let key=u64::from(node);
        let mut runtime=GestureRuntime::new();
        let mut engine=Engine::new();
        runtime.register_dsl(key,&spec).map_err(|e|format!("native swipe spec: {e:?}"))?;
        engine.observe(Change{node:key,property:Property::Translate,value:Value::new(dx.into(),dy.into()),velocity:None})
            .map_err(|e|format!("native swipe motion: {e:?}"))?;
        runtime.step_down(PointerSample::new(1,PointerPhase::Down,first.x,first.y,first.ms/1000.),&[key],&mut engine)
            .map_err(|e|format!("native swipe start: {e:?}"))?;
        let mut commit=None;
        for (i,p) in points.iter().enumerate().skip(1){
            let phase=if i==points.len()-1{PointerPhase::Up}else{PointerPhase::Move};
            for event in runtime.step(PointerSample::new(1,phase,p.x,p.y,p.ms/1000.),&mut engine)
                .map_err(|e|format!("native swipe motion: {e:?}"))? {
                if let GestureProgramEvent::Commit(c)=event {
                    if c.node!=key||!matches!(c.kind,GestureCommitKind::SwipeLeft|GestureCommitKind::SwipeRight){return Ok(RejectedKind);}
                    commit=Some(c.kind);
                }
            }
        }
        if let Some(kind)=commit {
            self.host.gesture(node,generation,kind)?;
            Ok(Applied)
        }else{Ok(NoChange)}
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{WatchRegion,WatchViewport};
    const SWIPE:&str=r#"component App:
  state page = 0
  action next:
    page = 1
  action previous:
    page = 0
  view:
    column width="100%" height="100%" box-sizing="border-box" padding-top="env(safe-area-inset-top)" padding-right="env(safe-area-inset-right)" padding-bottom="env(safe-area-inset-bottom)" padding-left="env(safe-area-inset-left)" gesture="swipe(both, knee=40, commit=70, resistance=0.2)" swipeleft=next swiperight=previous:
      text `${page}` testId="page"
"#;
    #[test]
    fn shared_swipe_recognizes_native_samples_refuses_stale_and_outside_points(){
        let plan=contract::compile(SWIPE).unwrap();
        let region=WatchRegion::unobstructed(WatchViewport::default());
        let mut s=WatchSession::boot_safe(plan,"/",(),(),region,(40,32)).unwrap();
        let targets=s.native_swipe_targets().unwrap();
        assert_eq!(targets.len(),1);
        let target=&targets[0];
        let points=[NativeSwipePoint{x:185.,y:120.,ms:0.},NativeSwipePoint{x:120.,y:120.,ms:70.},NativeSwipePoint{x:45.,y:120.,ms:150.}];
        let scene=s.stage_native_list().unwrap().scene;
        assert_eq!(s.native_swipe(scene,target.node,target.generation,&points).unwrap(),NativeActionResult::RejectedStale);
        s.acknowledge_native_list(scene).unwrap();
        let outside=[NativeSwipePoint{x:0.,y:0.,ms:0.},points[1],points[2]];
        assert_eq!(s.native_swipe(scene,target.node,target.generation,&outside).unwrap(),NativeActionResult::RejectedUnavailable);
        assert_eq!(s.native_swipe(scene,target.node,target.generation,&points).unwrap(),NativeActionResult::Applied);
        assert_eq!(s.host().text("page").as_deref(),Some("1"));
    }
}
