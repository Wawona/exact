//! Single vertical watch scroll-port admission. No duplicate native state:
//! coordinates, content extent, visible targets and offset come from Exact.
use crate::{Calls,Http,NativeActionKind,NativeActionResult,NativeListItem,NativeListModel,
    NativeSceneIdentity,Rect,WatchSession};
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
    /// The single admitted vertical port.
    pub target:NativeScrollTarget,
    /// Actual layout rows, including off-screen content.
    pub rows:Vec<NativeScrollRow>,
}

pub(crate) struct ScrollGuard {
    pub scene:NativeSceneIdentity,
    pub target:NativeScrollTarget,
    pub visible:BTreeSet<u32>,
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
        if self.pending_native_list.is_some(){return Err("native frame already pending".into());}
        let model=self.host.project_native_list();
        let staged=self.host.stage();
        let [port]=staged.scrollers.as_slice() else{return Err("native scroll requires precisely one measured vertical port".into());};
        if !self.safe_native_rect(port.port) || !port.content.is_finite() || port.content<0.
            || !port.offset.is_finite() || port.offset<0. {
            return Err("native scroll port outside safe region or invalid extent".into());
        }
        let snapshot=self.host.snapshot();
        let generation=snapshot.item(port.node).ok_or("missing scroll node")?.node.generation;
        let target=NativeScrollTarget{node:port.node,generation,port:port.port,content_height:port.content,offset:port.offset};
        let mut rows:Vec<NativeScrollRow>=Vec::new();
        let mut visible=BTreeSet::new();
        for item in &model.items {
            let (node,action)=match item {
                NativeListItem::Text{node,..}=>(*node,false),
                NativeListItem::Action(row) if matches!(row.kind,NativeActionKind::Command)=>(row.target.node,true),
                _=>return Err("unsupported native scroll item".into())
            };
            let mut parent=snapshot.parent(node);
            let mut scrolling=false;
            while let Some(id)=parent {
                if id==port.node{scrolling=true;break}
                parent=snapshot.parent(id);
            }
            let (x,y,w,h)=snapshot.window_frame(node).ok_or("missing native scroll item layout")?;
            let raw=Rect::snap(x,y,w,h);
            let rect=if scrolling {Rect{x:raw.x-port.port.x,y:raw.y-port.port.y,w:raw.w,h:raw.h}} else {raw};
            if rect.is_empty() || (action && (rect.w<40 || rect.h<32)){
                return Err(format!("native scroll item {node} undersized"));
            }
            if scrolling {
                if rect.x<0 || rect.y<0 || rect.x+rect.w>port.port.w || (rect.y+rect.h) as f32>port.content+1. {
                    return Err(format!("native scroll row {node} beyond measured content"));
                }
            }else if !self.safe_native_rect(rect) || !rect.intersect(port.port).is_empty(){
                return Err(format!("fixed native scroll item {node} overlaps port or unsafe region"));
            }
            if rows.iter().any(|r|r.scrolling==scrolling && !r.rect.intersect(rect).is_empty()){
                return Err(format!("native scroll rows overlap at {node}"));
            }
            if action && staged.controls.iter().any(|control|control.node==node
                && !control.pointer_ignored && control.rect.intersect(control.clip)==control.rect
                && self.safe_native_rect(control.rect)){
                visible.insert(node);
            }
            rows.push(NativeScrollRow{item:item.clone(),rect,scrolling});
        }
        self.host.hold_presentation();
        self.pending_scroll_guard=Some(ScrollGuard{scene:model.scene,target,visible});
        self.pending_native_list=Some((model.scene,staged));
        Ok(NativeScrollScene{model,target,rows})
    }

    /// Deliver settled native vertical offset; an unacknowledged frame or
    /// stale port cannot alter the shared model.
    pub fn native_scroll(&mut self,scene:NativeSceneIdentity,node:u32,generation:u32,offset:f64)
        ->Result<NativeActionResult,String>{
        use NativeActionResult::*;
        if self.pending_native_list.is_some(){return Ok(RejectedStale);}
        let Some(guard)=&self.presented_scroll_guard else{return Ok(RejectedUnavailable)};
        if guard.scene!=scene || guard.target.node!=node || guard.target.generation!=generation{
            return Ok(RejectedStale);
        }
        let result=self.host.dispatch_native_scroll(scene,node,generation,offset)?;
        if result==Applied { self.host.hold_presentation(); }
        Ok(result)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{NativeActionRequest,WatchRegion,WatchViewport};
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
}
