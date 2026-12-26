//! Explicit native child registration, presentation leases and typed event routing.
use crate::{NativeActionResult,NativeActionTarget,NativeSceneIdentity,Rect};
use exact_linux::NativeViewBinding;
use std::collections::{BTreeMap,BTreeSet};

/// A mounted app-declared native child and safe shared geometry.
#[derive(Clone,Debug)]
pub struct NativeViewMount {
    /// Actual plan binding and current scene incarnation.
    pub binding:NativeViewBinding,
    /// Actual safe logical viewport.
    pub rect:Rect,
}

/// Provider identities explicitly registered by the native toolkit host.
/// Registration alone is not a claim that the child rendered a frame.
#[derive(Default)]
pub struct NativeViewRegistry {
    providers:BTreeSet<(String,String)>,
    pending:Option<(NativeSceneIdentity,BTreeMap<u32,NativeViewMount>)>,
    presented:Option<(NativeSceneIdentity,BTreeMap<u32,NativeViewMount>)>,
}
impl NativeViewRegistry {
    /// Register an app module package and its canonical compiled view tag.
    /// Duplicate or blank registration is refused, not replaced.
    pub fn register(&mut self,package:&str,tag:&str)->Result<(),String>{
        if package.is_empty()||tag.is_empty()||self.pending.is_some()||
            !self.providers.insert((package.into(),tag.into())) {
            return Err("invalid or duplicate native view registration".into());
        }
        Ok(())
    }
    pub(crate) fn admits(&self,binding:&NativeViewBinding)->bool{
        self.providers.contains(&(binding.package.clone(),binding.tag.clone()))
    }
    pub(crate) fn stage(&mut self,scene:NativeSceneIdentity,mounts:Vec<NativeViewMount>)->Result<(),String>{
        if self.pending.is_some(){return Err("native view frame pending".into());}
        let mut by_node=BTreeMap::new();
        for mount in mounts {
            if mount.binding.target.scene!=scene || !self.admits(&mount.binding)
                || by_node.insert(mount.binding.target.node,mount).is_some() {
                return Err("invalid or unregistered native view mount".into());
            }
        }
        self.pending=Some((scene,by_node));Ok(())
    }
    /// Staged view descriptors for the native renderer to mount.
    pub fn pending_mounts(&self,scene:NativeSceneIdentity)->Result<Vec<NativeViewMount>,String>{
        let (token,views)=self.pending.as_ref().ok_or("no staged native views")?;
        if *token!=scene{return Err("stale native view scene".into());}
        Ok(views.values().cloned().collect())
    }
    /// Validate actual toolkit mount receipts before acknowledging the frame.
    /// The renderer must report each actual mounted node and generation once.
    pub fn validate_mounts(&self,scene:NativeSceneIdentity,actual:&[(u32,u32)])->Result<(),String>{
        let views=self.pending_mounts(scene)?;
        let expected=views.iter().map(|m|(m.binding.target.node,m.binding.target.generation)).collect::<BTreeSet<_>>();
        let actual_set=actual.iter().copied().collect::<BTreeSet<_>>();
        if actual.len()!=actual_set.len()||actual_set!=expected{return Err("native view mount receipts mismatch".into());}
        Ok(())
    }
    pub(crate) fn acknowledge(&mut self,scene:NativeSceneIdentity,actual:&[(u32,u32)])->Result<(),String>{
        self.validate_mounts(scene,actual)?;
        self.presented=self.pending.take();Ok(())
    }
    pub(crate) fn authorize(&self,target:NativeActionTarget)->NativeActionResult{
        use NativeActionResult::*;
        if self.pending.is_some(){return RejectedStale;}
        match &self.presented {
            Some((scene,_)) if *scene!=target.scene=>RejectedStale,
            Some((_,views)) if views.get(&target.node).is_some_and(|m|m.binding.target==target)=>Applied,
            _=>RejectedUnavailable,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{WatchSession,WatchRegion,WatchViewport,NativeListItem,NativeActionRequest};

    #[test]
    fn explicit_native_child_registration_receipts_events_and_retirement(){
        let path=std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("qt/pairs/native/view-fixture/app.contract");
        let plan=contract::compile_path(&path).unwrap();
        assert_eq!(plan.views.len(),1);
        let tag=plan.str(plan.views[0].tag).to_owned();
        let package=plan.str(plan.views[0].package).to_owned();
        assert_eq!(package,"local/watch");
        let mut session=WatchSession::boot_safe(plan,"/",(),(),
            WatchRegion::unobstructed(WatchViewport::parse("240x240","square").unwrap()),(40,32)).unwrap();
        assert!(session.stage_native_grid_scene().is_err());
        let mut registry=NativeViewRegistry::default();
        assert!(session.stage_native_grid_with_views(&mut registry).is_err());
        registry.register(&package,&tag).unwrap();
        assert!(registry.register(&package,&tag).is_err());
        let (model,_,_,_)=session.stage_native_grid_with_views(&mut registry).unwrap();
        let mounts=registry.pending_mounts(model.scene).unwrap();
        assert_eq!(mounts.len(),1);
        assert_eq!(mounts[0].binding.props["status"],"Ready");
        let target=mounts[0].binding.target;
        assert!(session.acknowledge_native_list(model.scene).is_err());
        assert!(session.acknowledge_native_views(&mut registry,model.scene,&[]).is_err());
        assert_eq!(session.native_view_event(&registry,target,"changed",vec![serde_json::json!("Tapped")]).unwrap(),NativeActionResult::RejectedStale);
        session.acknowledge_native_views(&mut registry,model.scene,&[(target.node,target.generation)]).unwrap();
        assert_eq!(session.native_view_event(&registry,target,"unknown",vec![]).unwrap(),NativeActionResult::RejectedKind);
        assert_eq!(session.native_view_event(&registry,target,"changed",vec![serde_json::json!(1)]).unwrap(),NativeActionResult::RejectedKind);
        assert_eq!(session.native_view_event(&registry,target,"changed",vec![serde_json::json!("Tapped")]).unwrap(),NativeActionResult::Applied);
        let (model,_,_,_)=session.stage_native_grid_with_views(&mut registry).unwrap();
        let mounts=registry.pending_mounts(model.scene).unwrap();
        let shown=mounts[0].binding.target;
        assert_eq!(shown.node,target.node);
        assert_eq!(shown.generation,target.generation);
        assert_eq!(mounts[0].binding.props["status"],"Tapped");
        session.acknowledge_native_views(&mut registry,model.scene,&[(shown.node,shown.generation)]).unwrap();
        assert_eq!(session.native_view_event(&registry,target,"changed",vec![serde_json::json!("Stale")]).unwrap(),NativeActionResult::RejectedStale);
        let retire=model.items.iter().find_map(|r|match r{
            NativeListItem::Action(a) if a.label=="Retire"=>Some(a.target),_=>None
        }).unwrap();
        assert_eq!(session.native_action(retire,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
        let (model,_,_,_)=session.stage_native_grid_with_views(&mut registry).unwrap();
        assert!(registry.pending_mounts(model.scene).unwrap().is_empty());
        session.acknowledge_native_views(&mut registry,model.scene,&[]).unwrap();
        assert_ne!(session.native_view_event(&registry,shown,"changed",vec![serde_json::json!("Retired")]).unwrap(),NativeActionResult::Applied);
        assert_eq!(session.host().text("status").as_deref(),Some("Tapped"));
    }

    #[test]
    fn adaptive_scroll_retires_grid_provider_and_requires_empty_mount_receipts(){
        let path=std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("qt/pairs/native/view-fixture/adaptive.contract");
        let plan=contract::compile_path(&path).unwrap();
        let tag=plan.str(plan.views[0].tag).to_owned();
        let package=plan.str(plan.views[0].package).to_owned();
        let mut session=WatchSession::boot_safe(plan,"/",(),(),
            WatchRegion::unobstructed(WatchViewport::parse("240x240","square").unwrap()),(40,32)).unwrap();
        let mut registry=NativeViewRegistry::default();
        registry.register(&package,&tag).unwrap();
        let (grid,_,_,_)=session.stage_native_grid_with_views(&mut registry).unwrap();
        let mount=registry.pending_mounts(grid.scene).unwrap()[0].binding.target;
        session.acknowledge_native_views(&mut registry,grid.scene,&[(mount.node,mount.generation)]).unwrap();
        let action=|model:&crate::NativeListModel,label:&str| model.items.iter().find_map(|r|match r{
            NativeListItem::Action(a) if a.label==label=>Some(a.target),_=>None
        }).unwrap();
        assert_eq!(session.native_action(action(&grid,"Retire"),NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
        let scroll=session.stage_native_scroll_with_views(&mut registry).unwrap();
        assert!(registry.pending_mounts(scroll.model.scene).unwrap().is_empty());
        assert!(session.acknowledge_native_list(scroll.model.scene).is_err());
        assert!(session.acknowledge_native_views(&mut registry,scroll.model.scene,&[(mount.node,mount.generation)]).is_err());
        assert_eq!(session.native_view_event(&registry,mount,"changed",vec![serde_json::json!("Stale")]).unwrap(),NativeActionResult::RejectedStale);
        session.acknowledge_native_views(&mut registry,scroll.model.scene,&[]).unwrap();
        assert_ne!(session.native_view_event(&registry,mount,"changed",vec![serde_json::json!("Retired")]).unwrap(),NativeActionResult::Applied);
        assert_eq!(session.native_action(action(&scroll.model,"Restore"),NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
        let (grid,_,_,_)=session.stage_native_grid_with_views(&mut registry).unwrap();
        let restored=registry.pending_mounts(grid.scene).unwrap()[0].binding.target;
        session.acknowledge_native_views(&mut registry,grid.scene,&[(restored.node,restored.generation)]).unwrap();
        assert_ne!(session.native_view_event(&registry,mount,"changed",vec![serde_json::json!("Old")]).unwrap(),NativeActionResult::Applied);
        assert_eq!(session.native_view_event(&registry,restored,"changed",vec![serde_json::json!("Restored")]).unwrap(),NativeActionResult::Applied);
        assert_eq!(session.host().text("status").as_deref(),Some("Restored"));
    }

    // Native scene admission selects DocumentTitle instead of suppressing
    // metadata from a shared multi-platform plan. Head is not a visible
    // or actionable watch row.
    #[cfg(exact_scene_admission)]
    #[test]
    fn native_scene_document_title_is_read_not_a_control(){
        let plan=contract::compile(r#"component App:
  view:
    column width="100%" height="100%":
      head title="Native document"
      text "Body" width="100%" height=40
"#).unwrap();
        let mut session=WatchSession::boot_safe(plan,"/",(),(),
            WatchRegion::unobstructed(WatchViewport::parse("240x240","square").unwrap()),(40,32)).unwrap();
        assert_eq!(session.host().title(),Some("Native document"));
        let model=session.stage_native_list().unwrap();
        assert_eq!(model.items.len(),1);
        assert!(matches!(&model.items[0],NativeListItem::Text{label,..} if label=="Body"));
    }
}
