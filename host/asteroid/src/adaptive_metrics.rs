//! Opt-in measured stock native adaptive-list metrics. This corrects only
//! generated neutral row/card dimensions in the current safe rectangular
//! port. A full-width passive viewport/contour lease is a separate trial.
use crate::{Calls,Http,WatchSession};
use exact_linux::{NativeAdaptiveMetricBinding,NativeAdaptiveMetricOffer};

/// Host-owned actual stock control measurement tied to a viewport and
/// monotonic provider generation. A resize/rebind invalidates old metrics.
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct NativeStockAdaptiveMetrics {
    /// Positive monotonically increasing native provider measurement id.
    pub generation:u64,
    /// Actual native viewport dimensions.
    pub viewport:[u32;2],
    /// Actual stock ListItem measured intrinsic row height, logical points.
    pub row_height:f32,
    /// Actual stock native font line box height, logical points.
    pub label_height:f32,
    /// Actual stock native icon height, logical points.
    pub icon_height:f32,
}
impl NativeStockAdaptiveMetrics {
    pub(crate) fn offer(self)->NativeAdaptiveMetricOffer{
        NativeAdaptiveMetricOffer{row_height:self.row_height,label_height:self.label_height,icon_height:self.icon_height}
    }
    fn valid_for(self,viewport:(u32,u32))->bool{
        self.generation>0&&self.generation<=9_007_199_254_740_991
            &&self.viewport==[viewport.0,viewport.1]
            &&viewport.0>=40&&viewport.1>=40
            &&self.row_height<=viewport.1 as f32&&self.offer().valid()
    }
}

impl<C:Calls,H:Http> WatchSession<C,H>{
    /// Admit only a new host-owned measured stock metric generation. This
    /// isolated trial cannot be combined with the previous contour-width
    /// lease until the two style transactions are composed centrally.
    pub fn set_native_stock_adaptive_metrics(&mut self,metrics:NativeStockAdaptiveMetrics)->Result<(),String>{
        if (self.pending_native_list.is_some()&&self.native_scroll_epoch.is_none())||self.native_contour_enabled
            ||!metrics.valid_for(self.region.viewport().size())||metrics.generation<=self.native_adaptive_metric_generation{
            return Err("invalid, stale or incompatible native adaptive metric provider".into());
        }
        self.retire_native_scroll_context()?;
        self.native_adaptive_metric_generation=metrics.generation;
        self.native_adaptive_metrics=Some(metrics);
        Ok(())
    }
    /// Revoke the provider and restore current authored styles. An old
    /// generation cannot be replayed after a viewport measurement changes.
    pub fn clear_native_stock_adaptive_metrics(&mut self)->Result<(),String>{
        self.retire_native_scroll_context()?;
        if self.pending_native_list.is_some(){return Err("native frame pending".into());}
        self.revoke_native_passive_shape()?;
        self.clear_adaptive_metric_layout()?;
        self.native_adaptive_metrics=None;
        Ok(())
    }
    pub(crate) fn clear_adaptive_metric_layout(&mut self)->Result<(),String>{
        let updates=self.native_adaptive_metric_leases.iter().map(|b|(b.clone(),None)).collect::<Vec<_>>();
        self.host.native_present_adaptive_metrics(&updates)?;
        self.native_adaptive_metric_leases.clear();
        self.native_adaptive_metric_applied=0;
        self.native_adaptive_metric_scene=None;
        Ok(())
    }
    pub(crate) fn normalize_adaptive_metrics(&mut self)->Result<(),String>{
        let Some(metrics)=self.native_adaptive_metrics else{return self.clear_adaptive_metric_layout()};
        if self.native_contour_enabled{return Err("compose native adaptive metrics and contour lease before enabling both".into());}
        let scene=self.host.project_native_actions().scene;
        let next=self.host.native_adaptive_metric_owners();
        if next.len()>256{return Err("native adaptive metric owner limit".into());}
        if next.iter().any(|b|self.native_symbol_minima.iter().any(|s|s.owner==b.owner)){
            return Err("compose native adaptive metrics and native symbol minima on same occurrence".into());
        }
        let mut updates:Vec<(NativeAdaptiveMetricBinding,Option<NativeAdaptiveMetricOffer>)>=Vec::new();
        for old in &self.native_adaptive_metric_leases{
            if !next.contains(old){updates.push((old.clone(),None));}
        }
        for new in &next{
            if self.native_adaptive_metric_applied!=metrics.generation||self.native_adaptive_metric_scene!=Some(scene)||!self.native_adaptive_metric_leases.contains(new){
                updates.push((new.clone(),Some(metrics.offer())));
            }
        }
        self.host.native_present_adaptive_metrics(&updates)?;
        self.native_adaptive_metric_leases=next;
        self.native_adaptive_metric_applied=metrics.generation;
        self.native_adaptive_metric_scene=Some(self.host.project_native_actions().scene);
        Ok(())
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{WatchRegion,WatchViewport,NativeListItem};
    const ADAPTIVE:&str=include_str!("../qt/pairs/contracts/native-adaptive-metrics.contract");

    fn shape_offer(w:u32,h:u32,stock_height:f32)->NativeStockAdaptiveMetrics{
        NativeStockAdaptiveMetrics{generation:1,viewport:[w,h],row_height:stock_height,label_height:18.,icon_height:stock_height-12.}
    }
    fn row_metrics(scene:&crate::NativeScrollScene)->(i32,i32,usize){
        let first=scene.rows.iter().find(|r|matches!(&r.item,NativeListItem::Action(a)if a.label=="Entry 1")).unwrap();
        let full=scene.rows.iter().filter(|r|r.scrolling&&matches!(&r.item,NativeListItem::Action(_))&&r.rect.y>=0&&r.rect.y+r.rect.h<=scene.target.port.h).count();
        (first.rect.w,first.rect.h,full)
    }

    #[test]
    fn measured_adaptive_metrics_only_replace_generated_dimensions_and_revoke_by_generation(){
        for(size,shape,w,h,stock)in [("192x192","square",192,192,40.32),("192x192","round",192,192,40.32),("240x240","round",240,240,50.4)]{
            let region=WatchRegion::unobstructed(WatchViewport::parse(size,shape).unwrap());
            let mut session=WatchSession::boot_safe(contract::compile(ADAPTIVE).unwrap(),"/",(),(),region.clone(),(40,32)).unwrap();
            let initial=session.stage_native_scroll_scene().unwrap();
            let neutral=row_metrics(&initial);
            assert!(neutral.1>=52);
            let first=initial.rows.iter().find_map(|r|match &r.item{NativeListItem::Action(a)if a.label=="Entry 1"=>Some(a.target.node),_=>None}).unwrap();
            let snapshot=session.host.snapshot();
            let card=std::iter::successors(snapshot.parent(first),|&n|snapshot.parent(n))
                .find(|&n|snapshot.row::<exact_scene::ClipRect>(n).is_some_and(|(r,_)|r.x==1.))
                .expect("generated card edge must publish its neutral one-point inner clip");
            session.acknowledge_native_list(initial.model.scene).unwrap();

            // Headless fixture explicitly supplies synthetic known native
            // dimensions; actual Qt offers are qualified in the native lab.
            let offer=shape_offer(w,h,stock);
            session.set_native_stock_adaptive_metrics(offer).unwrap();
            assert!(session.set_native_stock_adaptive_metrics(offer).is_err());
            let measured=session.stage_native_scroll_scene().unwrap();
            assert!(session.set_native_stock_adaptive_metrics(NativeStockAdaptiveMetrics{generation:2,..offer}).is_err(),"cannot change provider while native frame pending");
            let result=row_metrics(&measured);
            let actual_clip=session.host.snapshot().row::<exact_scene::ClipRect>(card).unwrap().0;
            assert_eq!(actual_clip.x,0.,"effective zero card border must be published as the actual clip");
            let staged=session.host.stage_with(|_,_,_|false);
            let actual=staged.controls.iter().find(|c|c.node==first).expect("same actual row control");
            assert_eq!(actual.rect.intersect(actual.clip),actual.rect,"effective published clip must authorize the whole safe native row");
            assert!(result.0>=neutral.0+32,"remove only generated outer card inset");
            assert!(result.1>=40&&(result.1 as f32-stock).abs()<=1.5,"stock measured row, not neutral52 or forced40");
            assert!(result.2>=neutral.2,"generated metric correction must not lose full usable rows");
            let target=measured.rows.iter().find_map(|r|match &r.item{NativeListItem::Action(a)if a.label=="Entry 1"=>Some(a.target),_=>None}).unwrap();
            session.acknowledge_native_list(measured.model.scene).unwrap();
            assert_eq!(session.native_action(target,crate::NativeActionRequest::Press).unwrap(),crate::NativeActionResult::Applied);
            let next=session.stage_native_scroll_scene().unwrap();
            assert_eq!(row_metrics(&next),result,"shared action revision preserves native stock metric projection");
            session.acknowledge_native_list(next.model.scene).unwrap();
            session.clear_native_stock_adaptive_metrics().unwrap();
            assert!(session.set_native_stock_adaptive_metrics(offer).is_err());
            let restored=session.stage_native_scroll_scene().unwrap();
            assert_eq!(row_metrics(&restored),neutral);
            assert_eq!(session.host.snapshot().row::<exact_scene::ClipRect>(card).unwrap().0.x,1.,"revoke republishes the original generated card border/clip");
            session.acknowledge_native_list(restored.model.scene).unwrap();

            let plain=ADAPTIVE.replace("adaptive-elliptical","plain");
            let mut ordinary=WatchSession::boot_safe(contract::compile(&plain).unwrap(),"/",(),(),region.clone(),(40,32)).unwrap();
            let before=ordinary.stage_native_scroll_scene().unwrap();
            let old=row_metrics(&before);
            ordinary.acknowledge_native_list(before.model.scene).unwrap();
            ordinary.set_native_stock_adaptive_metrics(offer).unwrap();
            let after=ordinary.stage_native_scroll_scene().unwrap();
            assert_eq!(row_metrics(&after),old,"ordinary list remains untouched");

            let authored=ADAPTIVE.replace("listStyle=\"adaptive-elliptical\"","listStyle=\"adaptive-elliptical\" cardInset=16")
                .replace("width=\"100%\" height=40:","width=\"100%\" height=54 min-height=54 padding-top=8 padding-bottom=8:");
            let mut explicit=WatchSession::boot_safe(contract::compile(&authored).unwrap(),"/",(),(),region,(40,32)).unwrap();
            let before=explicit.stage_native_scroll_scene().unwrap();
            let old=row_metrics(&before);
            explicit.acknowledge_native_list(before.model.scene).unwrap();
            explicit.set_native_stock_adaptive_metrics(offer).unwrap();
            let after=explicit.stage_native_scroll_scene().unwrap();
            let result=row_metrics(&after);
            assert!(result.0>=old.0&&result.0<=old.0+2,"explicit cardInset=16 remains; only generated edge may disappear");
            assert_eq!(result.1,old.1,"explicit minimum/padding remain authoritative");
        }
    }

    #[test]
    fn real_icon_bearing_adaptive_row_accepts_full_composed_native_offer_and_actual_press() {
        // Genuine declared adaptive-list row with a sole stock symbol and an
        // accessible action name. It is not a text-only fixture and no fake
        // composed owner/scene is manufactured by this test.
        let source = ADAPTIVE.replace(" aria-selected=i==selected","")
            .replace("width=\"100%\" height=40:\n                text `Entry ${i}`",
                "height=40:\n                image \"symbol:pin\" width=16 height=16");
        assert_ne!(source, ADAPTIVE);
        let region=WatchRegion::unobstructed(WatchViewport::parse("192x192","square").unwrap());
        let mut session=WatchSession::boot_safe(contract::compile(&source).unwrap(),"/",(),(),region,(40,32)).unwrap();
        let initial=session.stage_native_scroll_scene().unwrap();
        let neutral=row_metrics(&initial);
        let first=initial.rows.iter().find_map(|r|match &r.item{
            NativeListItem::Action(a) if a.label=="Entry 1"=>Some(a.target.node),_=>None
        }).unwrap();
        let port=initial.target.node;
        let snap=session.host.snapshot();
        let card=std::iter::successors(snap.parent(first),|&n|snap.parent(n))
            .find(|&n|snap.row::<exact_scene::ClipRect>(n).is_some_and(|(r,_)|r.x==1.)).unwrap();
        session.acknowledge_native_list(initial.model.scene).unwrap();
        let mut metrics=session.host.native_adaptive_metric_owners().into_iter()
            .map(|b|(b,Some(NativeAdaptiveMetricOffer{row_height:50.4,label_height:18.,icon_height:36.})))
            .collect::<Vec<_>>();
        let mut minimum=session.host.native_symbol_button_minima().into_iter()
            .filter(|(b,_)|b.owner.node==first).map(|(b,_)|(b,Some([40.,40.]))).collect::<Vec<_>>();
        let mut contour=session.host.native_contour_rows(port).into_iter()
            .filter(|(b,_,_)|b.owner.node==first).map(|(b,_,_)|(b,Some([120.,36.,36.]))).collect::<Vec<_>>();
        assert!(metrics.iter().any(|(b,_)|b.owner.node==first));
        assert_eq!(minimum.len(),1);
        assert_eq!(contour.len(),1);
        // Reject duplicate enabled contributors without touching the scene.
        let duplicate=vec![minimum[0].clone(),minimum[0].clone()];
        let prior_scene=session.host.project_native_actions().scene;
        assert!(session.host.native_present_adaptive_presentation(&metrics,&duplicate,&contour).is_err());
        let duplicate_contour=vec![contour[0].clone(),contour[0].clone()];
        assert!(session.host.native_present_adaptive_presentation(&metrics,&minimum,&duplicate_contour).is_err());
        assert_eq!(session.host.project_native_actions().scene,prior_scene);
        assert_eq!(session.host.snapshot().row::<exact_scene::ClipRect>(card).unwrap().0.x,1.);
        session.host.native_present_adaptive_presentation(&metrics,&minimum,&contour).unwrap();
        let measured=session.stage_native_scroll_scene().unwrap();
        let row=measured.rows.iter().find(|r|matches!(&r.item,NativeListItem::Action(a)if a.label=="Entry 1")).unwrap();
        assert_eq!(row.rect.w,120);
        assert!((row.rect.h as f32-50.4).abs()<=1.);
        assert_eq!(session.host.snapshot().row::<exact_scene::ClipRect>(card).unwrap().0.x,0.);
        let staged=session.host.stage_with(|_,_,_|false);
        let control=staged.controls.iter().find(|c|c.node==first).unwrap();
        assert_eq!(control.rect.intersect(control.clip),control.rect);
        let target=match &row.item{NativeListItem::Action(a)=>a.target,_=>unreachable!()};
        session.acknowledge_native_list(measured.model.scene).unwrap();
        assert_eq!(session.native_action(target,crate::NativeActionRequest::Press).unwrap(),crate::NativeActionResult::Applied);
        let selected=session.stage_native_scroll_scene().unwrap();
        assert!(selected.model.items.iter().any(|i|matches!(i,NativeListItem::Text{label,..}if label=="Selected 1")));
        session.acknowledge_native_list(selected.model.scene).unwrap();
        // A complete contributor refresh with no contour must retain the
        // native metric and minimum. Then clear all contributors together.
        contour[0].1=None;
        session.host.native_present_adaptive_presentation(&metrics,&minimum,&contour).unwrap();
        let unshaped=session.stage_native_scroll_scene().unwrap();
        assert!(row_metrics(&unshaped).0>120);
        assert!((row_metrics(&unshaped).1 as f32-50.4).abs()<=1.);
        session.acknowledge_native_list(unshaped.model.scene).unwrap();
        for (_,sample) in &mut metrics{*sample=None;}
        minimum[0].1=None;
        session.host.native_present_adaptive_presentation(&metrics,&minimum,&contour).unwrap();
        let restored=session.stage_native_scroll_scene().unwrap();
        assert_eq!(row_metrics(&restored),neutral);
        assert_eq!(session.host.snapshot().row::<exact_scene::ClipRect>(card).unwrap().0.x,1.);
        session.acknowledge_native_list(restored.model.scene).unwrap();
    }

    #[test]
    fn actual_compound_adaptive_row_resolves_authored_fill_against_measured_inline_span() {
        use exact_linux::NativeAdaptiveInlineSpan;
        use crate::qt::{IconCandidate,NativeIconSlot};
        // Actual Contract row keeps author width=100%, a genuine leading
        // stock symbol and text. This is not the earlier symbol-only row.
        let source=ADAPTIVE.replace(" aria-selected=i==selected","")
            .replace("text `Entry ${i}`","image \"symbol:pin\" width=16 height=16\n                text `Entry ${i}`");
        for (size,shape,explicit_inset) in [("192x192","square",false),("240x240","round",false),("240x240","square",true)] {
            let fixture=if explicit_inset{source.replace("listStyle=\"adaptive-elliptical\"","listStyle=\"adaptive-elliptical\" cardInset=16")}else{source.clone()};
            let region=WatchRegion::unobstructed(WatchViewport::parse(size,shape).unwrap());
            let mut session=WatchSession::boot_safe(contract::compile(&fixture).unwrap(),"/",(),(),region,(40,32)).unwrap();
            let neutral=session.stage_native_scroll_scene().unwrap();
            session.acknowledge_native_list(neutral.model.scene).unwrap();
            let mut metrics=session.host.native_adaptive_metric_owners().into_iter()
                .map(|b|(b,Some(NativeAdaptiveMetricOffer{row_height:50.4,label_height:18.,icon_height:36.})))
                .collect::<Vec<_>>();
            session.host.native_present_adaptive_inline_spans(&metrics,&[],&[],&[]).unwrap();
            // Measured stock geometry is settled before shaping; don't
            // guess the containing width before the generated card is fixed.
            let baseline=session.stage_native_scroll_scene().unwrap();
            let old=baseline.rows.iter().find_map(|r|match &r.item{
                NativeListItem::Action(a)if a.label=="Entry 1"=>Some(a.target),_=>None
            }).unwrap();
            let neutral_metrics=row_metrics(&baseline);
            let port=baseline.target.node;
            session.acknowledge_native_list(baseline.model.scene).unwrap();
            assert!(!session.host.native_symbol_button_minima().iter().any(|(b,_)|b.owner.node==old.node),
                "compound text+icon is not a symbol-only native minimum owner");
            let binding=session.host.native_contour_rows(port).into_iter()
                .find(|(b,_,_)|b.owner.node==old.node).unwrap().0;
            let [parent_left,parent_inline]=session.host.native_contour_inline_parent(&binding).unwrap();
            if explicit_inset {
                assert!(parent_left>=baseline.target.port.x as f32+16.);
                assert!(parent_inline<=baseline.target.port.w as f32-32.);
            }
            let span=NativeAdaptiveInlineSpan{parent_inline,start:12.,extent:parent_inline-24.};
            let offered=vec![(binding.clone(),Some(span))];
            let prior=session.host.project_native_actions().scene;
            let bad=vec![(binding.clone(),Some(NativeAdaptiveInlineSpan{parent_inline:parent_inline+1.,..span}))];
            assert!(session.host.native_present_adaptive_inline_spans(&metrics,&[],&[],&bad).is_err());
            assert!(session.host.native_present_adaptive_inline_spans(&metrics,&[],&[],&[offered[0].clone(),offered[0].clone()]).is_err());
            assert!(session.host.native_present_adaptive_inline_spans(&metrics,&[],&[(binding.clone(),Some([120.,0.,0.]))],&offered).is_err());
            assert_eq!(session.host.project_native_actions().scene,prior);
            session.host.native_present_adaptive_inline_spans(&metrics,&[],&[],&offered).unwrap();
            let shaped=session.stage_native_scroll_scene().unwrap();
            let actual=row_metrics(&shaped);
            assert_eq!(actual.0,span.extent.round() as i32);
            assert_eq!(actual.1,neutral_metrics.1);
            assert_eq!(actual.2,neutral_metrics.2,"width adaptation must not reduce full usable rows");
            let row=shaped.rows.iter().find(|r|matches!(&r.item,NativeListItem::Action(a)if a.label=="Entry 1")).unwrap();
            let caption=shaped.captions.get(&old.node).unwrap();
            assert_eq!(caption.len(),1);
            assert_eq!(caption[0].text,"Entry 1");
            let snapshot=session.host.snapshot();
            let (x,y,w,h)=snapshot.window_frame(old.node).unwrap();
            assert!((x-(parent_left+span.start)).abs()<=1./64.);
            let owner=crate::Rect::snap(x,y,w,h);
            let mut stack=snapshot.item(old.node).unwrap().children.clone();
            let mut icons=Vec::new();
            while let Some(child)=stack.pop(){
                let part=snapshot.item(child).unwrap();
                stack.extend(part.children.iter().copied());
                let Some(asset)=session.host.companion().nodes.get(&child).and_then(|m|m.image_source.as_deref()).and_then(|src|src.strip_prefix("symbol:")).and_then(crate::qt::native_glyph)else{continue};
                let (ix,iy,iw,ih)=snapshot.window_frame(child).unwrap();
                icons.push(IconCandidate{node:child,asset,rect:crate::Rect::snap(ix-x,iy-y,iw,ih)});
            }
            let caption_rects=caption.iter().map(|c|crate::Rect{x:c.rect.x-row.rect.x,y:c.rect.y-row.rect.y,w:c.rect.w,h:c.rect.h}).collect::<Vec<_>>();
            let projected=crate::qt::project_icons(owner,false,&caption_rects,&icons).unwrap();
            assert_eq!(projected.len(),1);
            assert_eq!(projected[0].slot,NativeIconSlot::Leading);
            let staged=session.host.stage_with(|_,_,_|false);
            let control=staged.controls.iter().find(|c|c.node==old.node).unwrap();
            assert_eq!(control.rect.intersect(control.clip),control.rect);
            let target=match &row.item{NativeListItem::Action(a)=>a.target,_=>unreachable!()};
            session.acknowledge_native_list(shaped.model.scene).unwrap();
            assert_eq!(session.native_action(old,crate::NativeActionRequest::Press).unwrap(),crate::NativeActionResult::RejectedStale);
            assert_eq!(session.native_action(target,crate::NativeActionRequest::Press).unwrap(),crate::NativeActionResult::Applied);
            let selected=session.stage_native_scroll_scene().unwrap();
            assert!(selected.model.items.iter().any(|i|matches!(i,NativeListItem::Text{label,..}if label=="Selected 1")));
            session.acknowledge_native_list(selected.model.scene).unwrap();
            session.host.native_present_adaptive_inline_spans(&metrics,&[],&[],&[(binding.clone(),None)]).unwrap();
            let restored=session.stage_native_scroll_scene().unwrap();
            assert_eq!(row_metrics(&restored),neutral_metrics);
            session.acknowledge_native_list(restored.model.scene).unwrap();
            for (_,sample) in &mut metrics{*sample=None;}
            session.host.native_present_adaptive_inline_spans(&metrics,&[],&[],&[]).unwrap();
            let clear=session.stage_native_scroll_scene().unwrap();
            assert_eq!(row_metrics(&clear),row_metrics(&neutral));
            session.acknowledge_native_list(clear.model.scene).unwrap();
        }
        // Real fixed author width cannot be coerced into a narrower span.
        let fixed=source.replace("width=\"100%\" height=40:","width=150 height=40:");
        let region=WatchRegion::unobstructed(WatchViewport::parse("192x192","square").unwrap());
        let mut session=WatchSession::boot_safe(contract::compile(&fixed).unwrap(),"/",(),(),region.clone(),(40,32)).unwrap();
        let initial=session.stage_native_scroll_scene().unwrap();
        let old=row_metrics(&initial);
        let port=initial.target.node;
        session.acknowledge_native_list(initial.model.scene).unwrap();
        let binding=session.host.native_contour_rows(port).first().unwrap().0.clone();
        let [_,parent_inline]=session.host.native_contour_inline_parent(&binding).unwrap();
        let span=NativeAdaptiveInlineSpan{parent_inline,start:0.,extent:120.};
        assert!(session.host.native_present_adaptive_inline_spans(&[],&[],&[],&[(binding,Some(span))]).is_err());
        let restored=session.stage_native_scroll_scene().unwrap();
        assert_eq!(row_metrics(&restored),old);
        let ordinary=source.replace("adaptive-elliptical","plain");
        let mut plain=WatchSession::boot_safe(contract::compile(&ordinary).unwrap(),"/",(),(),region,(40,32)).unwrap();
        let p=plain.stage_native_scroll_scene().unwrap();
        assert!(plain.host.native_adaptive_metric_owners().is_empty());
        assert!(plain.host.native_contour_rows(p.target.node).is_empty());
    }

    #[test]
    fn nearest_list_and_retired_measurement_cannot_authorize_new_owner(){
        const NESTED:&str=r#"component App:
  state selected = 0
  action choose(i:number):
    selected = i
  view:
    column width="100%" height="100%":
      scroll width="100%" flex=1 min-height=0:
        list listStyle="adaptive-elliptical" width="100%":
          section:
            button press=choose(1) aria-label="Outer" width="100%" height=40:
              text "Outer"
            column width="100%":
              list listStyle="plain" width="100%":
                section:
                  button press=choose(2) aria-label="Nested ordinary" width="100%" height=40:
                    text "Nested ordinary"
"#;
        let square=WatchRegion::unobstructed(WatchViewport::parse("240x240","square").unwrap());
        let session=WatchSession::boot_safe(contract::compile(NESTED).unwrap(),"/",(),(),square.clone(),(40,32)).unwrap();
        let actions=session.host.project_native_actions();
        let node=|label:&str|actions.rows.iter().find(|r|r.label==label).unwrap().target.node;
        let owners=session.host.native_adaptive_metric_owners();
        assert!(owners.iter().any(|b|b.owner.node==node("Outer")));
        assert!(!owners.iter().any(|b|b.owner.node==node("Nested ordinary")),"nearest ordinary list must not inherit outer contour metrics");

        // Replacing a list arm creates new actual native occurrences even
        // when accessible labels are carried across the route change.
        const SWITCH:&str=r#"component App:
  state adaptive = true
  state selected = 0
  action flipList:
    adaptive = !adaptive
  action choose(i:number):
    selected = i
  view:
    column width="100%" height="100%":
      button "Switch" press=flipList width="100%" height=40
      scroll width="100%" flex=1 min-height=0:
        if adaptive:
          list listStyle="adaptive-elliptical" width="100%":
            section:
              button press=choose(1) aria-label="Entry 1" width="100%" height=40:
                text "Entry 1"
        else:
          list listStyle="plain" width="100%":
            section:
              button press=choose(1) aria-label="Entry 1" width="100%" height=40:
                text "Entry 1"
"#;
        let mut session=WatchSession::boot_safe(contract::compile(SWITCH).unwrap(),"/",(),(),square,(40,32)).unwrap();
        let offer=shape_offer(240,240,50.4);
        session.set_native_stock_adaptive_metrics(offer).unwrap();
        let before=session.stage_native_scroll_scene().unwrap();
        let old_lease=session.host.native_adaptive_metric_owners().into_iter().find(|b|before.rows.iter().any(|r|matches!(&r.item,NativeListItem::Action(a)if a.label=="Entry 1"&&a.target.node==b.owner.node))).unwrap();
        let switch=before.rows.iter().find_map(|r|match &r.item{NativeListItem::Action(a)if a.label=="Switch"=>Some(a.target),_=>None}).unwrap();
        session.acknowledge_native_list(before.model.scene).unwrap();
        assert_eq!(session.native_action(switch,crate::NativeActionRequest::Press).unwrap(),crate::NativeActionResult::Applied);
        let after=session.stage_native_scroll_scene().unwrap();
        assert!(session.host.native_adaptive_metric_owners().is_empty());
        session.acknowledge_native_list(after.model.scene).unwrap();
        assert!(session.host.native_present_adaptive_metrics(&[(old_lease,Some(offer.offer()))]).is_err(),"old mounted adaptive owner must fail closed after reparent or retirement");
    }

    #[test]
    fn resize_revokes_provider_until_new_actual_viewport_generation(){
        let region=WatchRegion::unobstructed(WatchViewport::parse("192x192","square").unwrap());
        let mut session=WatchSession::boot_safe(contract::compile(ADAPTIVE).unwrap(),"/",(),(),region,(40,32)).unwrap();
        let original=shape_offer(192,192,40.32);
        session.set_native_stock_adaptive_metrics(original).unwrap();
        let measured=session.stage_native_scroll_scene().unwrap();
        assert!((row_metrics(&measured).1 as f32-40.32).abs()<=1.5);
        session.acknowledge_native_list(measured.model.scene).unwrap();
        let resized=WatchRegion::unobstructed(WatchViewport::parse("240x240","square").unwrap());
        session.resize_safe(resized,(40,32)).unwrap();
        assert!(session.native_adaptive_metrics.is_none());
        assert!(session.set_native_stock_adaptive_metrics(original).is_err());
        assert!(session.set_native_stock_adaptive_metrics(shape_offer(240,240,50.4)).is_err(),"old generation cannot be reused even with new dimensions");
        let baseline=session.stage_native_scroll_scene().unwrap();
        assert!(row_metrics(&baseline).1>=52);
        session.acknowledge_native_list(baseline.model.scene).unwrap();
        session.set_native_stock_adaptive_metrics(NativeStockAdaptiveMetrics{generation:2,..shape_offer(240,240,50.4)}).unwrap();
        let measured=session.stage_native_scroll_scene().unwrap();
        assert!((row_metrics(&measured).1 as f32-50.4).abs()<=1.5);
    }

    #[test]
    fn invalid_and_stale_native_stock_geometry_never_becomes_offer(){
        let good=NativeStockAdaptiveMetrics{generation:1,viewport:[192,192],row_height:40.32,label_height:18.,icon_height:29.};
        assert!(good.valid_for((192,192)));
        assert!(!good.valid_for((240,240)));
        assert!(!NativeStockAdaptiveMetrics{generation:0,..good}.valid_for((192,192)));
        assert!(!NativeStockAdaptiveMetrics{row_height:f32::NAN,..good}.valid_for((192,192)));
        assert!(!NativeStockAdaptiveMetrics{label_height:80.,..good}.valid_for((192,192)));
        assert!(!NativeStockAdaptiveMetrics{icon_height:-1.,..good}.valid_for((192,192)));
        assert!(!NativeStockAdaptiveMetrics{row_height:193.,..good}.valid_for((192,192)));
        assert!(!NativeStockAdaptiveMetrics{viewport:[20,20],row_height:18.,label_height:10.,icon_height:8.,..good}.valid_for((20,20)));
    }
}
