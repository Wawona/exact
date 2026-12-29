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

    // A Qt presenter draws the shared route header in its measured scene, not
    // a replacement native toolbar. Reproduce the covered header on a real
    // push/pop route with the provider-enabled adaptive scroll path.
    #[cfg(exact_scene_admission)]
    #[test]
    fn authored_route_bar_has_real_geometry_after_push_and_pop() {
        let source = r#"routes nav:
  machines "/"
  settings "/settings"
component App:
  action openSettings:
    nav = push(nav, "/settings")
  action closeSettings:
    nav = back(nav)
  view:
    main navigationKey=`${top(nav).id}` navigationBack="back" width="100%" height="100%" display="flex" flex-direction="column" box-sizing="border-box":
      for e in stack(nav) key=e.id:
        if e.name == "machines":
          column navigationKey=`${e.id}` navigationBar="none" navigationSplit="none" position="absolute" top="env(safe-area-inset-top)" right="env(safe-area-inset-right)" bottom="env(safe-area-inset-bottom)" left="env(safe-area-inset-left)" display="flex" flex-direction="column":
            scroll width="100%" flex=1 min-height=0:
              button "Settings" press=openSettings width="100%" height=40
        elif e.name == "settings":
          column navigationKey=`${e.id}` navigationBar="auto" navigationSplit="none" navigationScroll="settings-body" position="absolute" top="env(safe-area-inset-top)" right="env(safe-area-inset-right)" bottom="env(safe-area-inset-bottom)" left="env(safe-area-inset-left)" display="flex" flex-direction="column":
            header width="100%" height=40 display="flex" align-items="center":
              button press=closeSettings aria-label="Close Settings" width=80 height=40:
                text "Done"
            scroll id="settings-body" width="100%" flex=1 min-height=0:
              text "Settings" width="100%" height=26
              for n in [0,1,2,3,4] key=n:
                text `${n}` width="100%" height=36
"#;
        fn action(model: &crate::NativeListModel, label: &str) -> NativeActionTarget {
            model.items.iter().find_map(|item| match item {
                NativeListItem::Action(row) if row.label == label => Some(row.target),
                _ => None,
            }).unwrap_or_else(|| panic!("missing action {label}"))
        }
        for (size, shape) in [("240x240", "square"), ("240x240", "round"), ("360x330", "flat-tire:30")] {
            let region = WatchRegion::unobstructed(WatchViewport::parse(size, shape).unwrap());
            let plan = contract::compile(source).unwrap();
            let mut covered = WatchSession::boot_banded(plan, "/", (), (), region.clone(), (40,32)).unwrap();
            let mut registry = NativeViewRegistry::default();
            let first = covered.stage_native_scroll_with_views(&mut registry).unwrap();
            covered.acknowledge_native_views(&mut registry,first.model.scene,&[]).unwrap();
            assert_eq!(covered.native_action(action(&first.model,"Settings"),NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
            match covered.stage_native_scroll_with_views(&mut registry) {
                Ok(scene) => {
                    // Native cover legitimately removes the authored control
                    // from the measured row projection. The native-QML driver
                    // has no separate toolbar, so the close action is absent.
                    assert_eq!(scene.model.route, "/settings");
                    assert!(scene.model.items.iter().all(|item| !matches!(item,
                        NativeListItem::Action(a) if a.label=="Close Settings")), "covered {shape}: close unexpectedly exposed");
                    assert!(scene.rows.iter().all(|row| !matches!(&row.item,
                        NativeListItem::Action(a) if a.label=="Close Settings")), "covered {shape}: close has hit geometry");
                }
                Err(refused) => assert!(refused.contains("undersized") && refused.contains("Close Settings"),
                    "covered {shape}: {refused}"),
            }

            let plan = contract::compile(source).unwrap();
            let mut shown = WatchSession::boot_native_banded(plan, "/", (), (), region, (40,32)).unwrap();
            let mut registry = NativeViewRegistry::default();
            let first = shown.stage_native_scroll_with_views(&mut registry).unwrap();
            let open = action(&first.model,"Settings");
            shown.acknowledge_native_views(&mut registry,first.model.scene,&[]).unwrap();
            assert_eq!(shown.native_action(open,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
            let settings = shown.stage_native_scroll_with_views(&mut registry).unwrap();
            let close = action(&settings.model,"Close Settings");
            let row = settings.rows.iter().find(|row| matches!(&row.item,NativeListItem::Action(a) if a.target == close)).unwrap();
            assert!(!row.scrolling && row.rect.w >= 40 && row.rect.h >= 32, "{shape}: {row:?}");
            assert!(row.rect.intersect(settings.target.port).is_empty(), "{shape}: fixed route bar overlaps scroll");
            assert!(row.rect.y + row.rect.h <= settings.target.port.y, "{shape}: scroll did not reserve fixed bar");
            assert!(settings.rows.iter().any(|row| row.scrolling && matches!(&row.item, NativeListItem::Text{label,..} if label=="Settings")));
            shown.acknowledge_native_views(&mut registry,settings.model.scene,&[]).unwrap();
            assert_eq!(shown.native_action(open,NativeActionRequest::Press).unwrap(),NativeActionResult::RejectedStale);
            assert_eq!(shown.native_action(close,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
            let back = shown.stage_native_scroll_with_views(&mut registry).unwrap();
            assert!(back.model.items.iter().all(|item| !matches!(item, NativeListItem::Action(a) if a.label=="Close Settings")));
            let _ = action(&back.model,"Settings");
            shown.acknowledge_native_views(&mut registry,back.model.scene,&[]).unwrap();
            assert_eq!(shown.native_action(close,NativeActionRequest::Press).unwrap(),NativeActionResult::RejectedStale);
        }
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
