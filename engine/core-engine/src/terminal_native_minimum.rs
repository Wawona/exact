//! Generation-scoped native stock-control minima and symmetric adaptive
//! toolbar reserves. Shared declarative state stays authored. The host
//! validates the actual resulting safe geometry and rejects overlap.
use crate::{terminal_menus::Occurrence,CoreEngine,DataPath,TerminalCompanion};
use exact_core::SlotId;
pub use exact_core::layout_seam::{NativeAdaptiveInlineSpan,NativeAdaptiveViewportShell};
use exact_core_plan::{node_bindings,BindingKey};
use exact_scene::{flag,Snapshot,Authored,state};
use exact_schema::{PropId,StyleId};

#[derive(Clone,Debug,Eq,PartialEq)]
pub struct Binding {
    pub owner:Occurrence,
    slot:SlotId,
    mirror:Option<(Occurrence,SlotId)>,
}

#[derive(Clone,Debug,Eq,PartialEq)]
pub struct ContourBinding {
    pub owner:Occurrence,
    pub list:Occurrence,
    pub parent:Occurrence,
    slot:SlotId,
}

/// Live passive root scroll and its actual parent, admitted only when all
/// interactive descendants are rows of an adaptive list.
#[derive(Clone,Debug,Eq,PartialEq)]
pub struct AdaptiveViewportBinding {
    /// Actual mounted scroll occurrence, with generation/route identity.
    pub owner:Occurrence,
    parent:Occurrence,
    slot:SlotId,
}

/// Stock native control metrics offered by a real host. The native row
/// intrinsic size is not inferred from the neutral platform's list table.
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct AdaptiveMetricOffer {
    /// Actual stock intrinsic row height, logical points.
    pub row_height:f32,
    /// Actual stock native font line-box height, logical points.
    pub label_height:f32,
    /// Actual stock native accessory icon height, logical points.
    pub icon_height:f32,
}

impl AdaptiveMetricOffer {
    /// Reject nonfinite, negative, or physically inconsistent native metrics.
    pub fn valid(self)->bool{
        self.row_height.is_finite()&&self.label_height.is_finite()&&self.icon_height.is_finite()
            &&self.row_height>0.&&self.row_height<=2048.
            &&self.label_height>0.&&self.label_height<=self.row_height
            &&self.icon_height>=0.&&self.icon_height<=self.row_height
    }
    fn row_minimum(self)->f32{self.row_height.max(40.)}
    fn padding(self)->f32{(self.row_minimum()-self.label_height.max(self.icon_height))/2.}
}

/// A mounted adaptive-list generated metric owner and its exact containing list.
#[derive(Clone,Debug,Eq,PartialEq)]
pub struct AdaptiveMetricBinding {
    /// The admitted actual occurrence; a recycled or retired node cannot reuse it.
    pub owner:Occurrence,
    list:Occurrence,
    slot:SlotId,
    generated:u16,
}

impl<const DATA:bool,const EDITS:bool,const ROUTES:bool,const SELECT:u32>
    CoreEngine<DATA,EDITS,ROUTES,SELECT> where Self:DataPath {
    /// A native PageHeader is an opt-in authored adaptive heading, not any
    /// arbitrary label in the application. A single direct heading has one
    /// occurrence; layout and accessible text remain from the Rust scene.
    pub fn terminal_native_page_heading(&self,scene:&Snapshot,companion:&TerminalCompanion,node:u32)->bool{
        if scene.role(node)!=Some(exact_scene::Role::Heading)||companion.mounted(scene,node).is_none(){return false;}
        let Some(parent)=scene.parent(node) else{return false};
        let Some(owner)=scene.item(parent) else{return false};
        if owner.children.iter().filter(|&&id|scene.role(id)==Some(exact_scene::Role::Heading)).count()!=1{return false;}
        let Some((session,slot))=self.mounted_node(parent) else{return false};
        let Some((_,site))=self.view.sites.site(session.core(),slot) else{return false};
        let decl=self.plan.node(exact_plan::NodesId(site.declaration));
        node_bindings(&self.plan,&decl).filter(|b|b.is_prop(PropId::ContourChrome)).last().and_then(|b|b.direct_text(&self.plan))==Some("adaptive-header")
    }

    pub fn terminal_native_symbol_button(&self,scene:&Snapshot,companion:&TerminalCompanion,node:u32)->Option<Binding>{
        let control=scene.item(node)?;
        if control.node.flags & flag::PRESSABLE==0||scene.name(node).is_none_or(|name|name.is_empty())
            ||scene.row::<Authored>(node).is_some_and(|(r,_)|r.state & (state::HIDDEN|state::DISPLAYNONE)!=0){return None;}
        // True native action with one actual decorative symbol and no visible
        // text. A composite row or editor is not a square toolbar button.
        let mut stack=control.children.clone();let mut symbols=0;
        while let Some(child)=stack.pop(){
            let part=scene.item(child)?;
            if scene.row::<Authored>(child).is_some_and(|(r,_)|r.state & state::DISPLAYNONE!=0){continue;}
            if part.node.flags & (flag::EDITABLE|flag::PRESSABLE)!=0{return None;}
            if scene.row::<exact_scene::Text>(child).is_some_and(|(_,text)|!text.is_empty()){return None;}
            if let Some(source)=companion.nodes.get(&child).and_then(|m|m.image_source.as_deref()){
                // The verified semantic button owns its complete accessible
                // name. Its sole symbol is passive paint even when the source
                // omits alt=""; standalone named images remain independent
                // and are not admitted by the passive-symbol projection.
                if !source.starts_with("symbol:"){return None;}symbols+=1;
            }
            stack.extend(part.children.iter().copied());
        }
        if symbols!=1{return None;}
        let owner=companion.mounted(scene,node)?;
        let (_,slot)=self.mounted_node(node)?;
        let mirror=(||{
            let parent=scene.parent(node)?;
            let (_,parent_slot)=self.mounted_node(parent)?;
            let session=self.session.as_ref()?;
            let (_,site)=self.view.sites.site(session.core(),parent_slot)?;
            let decl=self.plan.node(exact_plan::NodesId(site.declaration));
            if node_bindings(&self.plan,&decl).filter(|b|b.is_prop(PropId::ContourChrome)).last().and_then(|b|b.direct_text(&self.plan))!=Some("adaptive-bar"){return None;}
            let children=&scene.item(parent)?.children;
            if children.len()!=3||children.first().copied()!=Some(node){return None;}
            let spacer=*children.last()?;
            let blank=scene.item(spacer)?;
            if !blank.children.is_empty()||blank.node.flags & (flag::PRESSABLE|flag::EDITABLE|flag::FOCUSABLE)!=0
                || scene.name(spacer).is_some_and(|v|!v.is_empty())
                || !scene.row::<Authored>(spacer).is_some_and(|(r,_)|r.state & state::HIDDEN!=0)
                || (blank.node.width-control.node.width).abs()>0.5 ||(blank.node.height-control.node.height).abs()>0.5{return None;}
            Some((companion.mounted(scene,spacer)?,self.mounted_node(spacer)?.1))
        })();
        Some(Binding{owner,slot,mirror})
    }

    fn stage_native_minima(&self,scene:&Snapshot,companion:&TerminalCompanion,samples:&[(Binding,Option<[f32;2]>)])->Result<Vec<(SlotId,Option<[f32;2]>)>,String>{
        let mut staged:Vec<(SlotId,Option<[f32;2]>)>=Vec::new();
        let mut record=|slot,minimum:Option<[f32;2]>|->Result<(),String>{
            if let Some((_,existing))=staged.iter_mut().find(|(id,_)|*id==slot){
                // Clear-old/rebind-new of the same real owner is one atomic
                // replacement. Two separate enabled owners cannot duplicate a
                // SlotId, nor can a late clear overwrite the new lease.
                if existing.is_some()&&minimum.is_some(){return Err("duplicate enabled native minimum slot".into());}
                if minimum.is_some(){*existing=minimum;}
            }else{staged.push((slot,minimum));}
            Ok(())
        };
        for (binding,minimum) in samples {
            let live=|occ:Occurrence,slot|companion.mounted(scene,occ.node)==Some(occ)&&self.mounted_node(occ.node).is_some_and(|(_,s)|s==slot);
            let owner_live=live(binding.owner,binding.slot);
            if minimum.is_some()&&(!owner_live||self.terminal_native_symbol_button(scene,companion,binding.owner.node).as_ref()!=Some(binding)){return Err("native minimum semantic owner changed or retired".into());}
            if owner_live{record(binding.slot,*minimum)?;}
            // A still-live mirrored spacer must clear even if its former
            // button retired or moved; never mutate a newly recycled slot.
            if let Some((occ,slot))=binding.mirror{if live(occ,slot){record(slot,*minimum)?;}else if minimum.is_some(){return Err("native toolbar mirror retired".into());}}
        }
        Ok(staged)
    }

    pub fn terminal_present_native_minima(&mut self,scene:&Snapshot,companion:&TerminalCompanion,samples:&[(Binding,Option<[f32;2]>)])->Result<bool,String>{
        let staged=self.stage_native_minima(scene,companion,samples)?;
        if staged.is_empty(){return Ok(false);}
        self.session.as_mut().ok_or("missing native layout session")?.present_native_minima(&staged).map_err(|e|format!("native minima layout failed: {e:?}"))?;
        self.view.status.changed(false);Ok(true)
    }

    /// Identify only live generated metrics inside the nearest authored
    /// adaptive elliptical list. Explicit min-height, padding, cardInset,
    /// and edge declarations remain the author's, including literal or
    /// computed overrides that happen to resolve to the same default value.
    pub fn terminal_adaptive_metric_binding(&self,scene:&Snapshot,companion:&TerminalCompanion,node:u32)->Option<AdaptiveMetricBinding>{
        let item=scene.item(node)?;
        if scene.row::<Authored>(node).is_some_and(|(r,_)|r.state&(state::HIDDEN|state::DISPLAYNONE)!=0){return None;}
        let (session,slot)=self.mounted_node(node)?;
        let (_,site)=self.view.sites.site(session.core(),slot)?;
        let decl=self.plan.node(exact_plan::NodesId(site.declaration));
        let mut ancestor=scene.parent(node);
        let list=loop{
            let id=ancestor?;
            if scene.role(id)==Some(exact_scene::Role::List)||companion.nodes.get(&id).is_some_and(|m|m.semantic_tag.as_deref()==Some("list")){
                let (_,list_slot)=self.mounted_node(id)?;
                let (_,site)=self.view.sites.site(session.core(),list_slot)?;
                let list_decl=self.plan.node(exact_plan::NodesId(site.declaration));
                if node_bindings(&self.plan,&list_decl).filter(|b|b.is_prop(PropId::ListStyle)).last().and_then(|b|b.direct_text(&self.plan))!=Some("adaptive-elliptical"){return None;}
                break companion.mounted(scene,id)?;
            }
            ancestor=scene.parent(id);
        };
        let generated=|id:StyleId,names:&[&str]|{
            node_bindings(&self.plan,&decl).filter(|b|b.is_style(id)).last().is_some_and(|b|!b.written&&b.direct_text(&self.plan).is_some_and(|name|names.contains(&name)))
        };
        let bit=|n:usize,on:bool|if on{1u16<<n}else{0};
        let mut mask=0;
        if item.node.flags&flag::PRESSABLE!=0{
            mask|=bit(0,generated(StyleId::MinHeight,&["-exact-grouped-row-min-height","-exact-grouped-stack-min-height"]));
            for (i,id) in [StyleId::PaddingTop,StyleId::PaddingBottom].into_iter().enumerate(){
                mask|=bit(1+i,generated(id,&["-exact-grouped-row-padding-block","-exact-grouped-stack-padding-block"]));
            }
        }else{
            // A generated card owns its default outer inset and edge; only
            // these exact generated metric strings are eligible for removal.
            for(i,id)in [StyleId::MarginRight,StyleId::MarginLeft].into_iter().enumerate(){
                mask|=bit(3+i,generated(id,&["-exact-grouped-card-inset"]));
            }
            // An explicit border color/style/radius may communicate a
            // border intent even when its width alone was left implicit.
            let explicit_edge=node_bindings(&self.plan,&decl).any(|b|b.written&&b.style_id().is_some_and(|id|id.name()=="border"||id.name().starts_with("border-")));
            if !explicit_edge{
                for(i,id)in [StyleId::BorderWidthTop,StyleId::BorderWidthRight,StyleId::BorderWidthBottom,StyleId::BorderWidthLeft].into_iter().enumerate(){
                    mask|=bit(5+i,generated(id,&["-exact-grouped-card-edge-width"]));
                }
            }
        }
        if mask==0{return None;}
        Some(AdaptiveMetricBinding{owner:companion.mounted(scene,node)?,list,slot,generated:mask})
    }

    fn stage_adaptive_metrics(&self,scene:&Snapshot,companion:&TerminalCompanion,samples:&[(AdaptiveMetricBinding,Option<AdaptiveMetricOffer>)])->Result<Vec<(SlotId,Option<exact_core::layout_seam::NativeAdaptiveMetricPatch>)>,String>{
        use exact_core::layout_seam::NativeAdaptiveMetricPatch;
        let mut staged:Vec<(SlotId,Option<NativeAdaptiveMetricPatch>)>=Vec::new();
        for(binding,sample)in samples{
            let live=companion.mounted(scene,binding.owner.node)==Some(binding.owner)&&self.mounted_node(binding.owner.node).is_some_and(|(_,s)|s==binding.slot);
            let patch=if let Some(offer)=sample{
                if !offer.valid()||!live||self.terminal_adaptive_metric_binding(scene,companion,binding.owner.node).as_ref()!=Some(binding){return Err("native adaptive metric owner or measured offer invalid".into());}
                let has=|i|binding.generated&(1u16<<i)!=0;
                Some(NativeAdaptiveMetricPatch{minimum_height:has(0).then_some(offer.row_minimum()),
                    block_padding:core::array::from_fn(|i|has(1+i).then_some(offer.padding())),
                    inline_margin:core::array::from_fn(|i|has(3+i).then_some(0.)),
                    border_width:core::array::from_fn(|i|has(5+i).then_some(0.))})
            }else{None};
            if live{
                if let Some((_,old))=staged.iter_mut().find(|(id,_)|*id==binding.slot){
                    if old.is_some()&&patch.is_some(){return Err("duplicate enabled native adaptive metric owner".into());}
                    if patch.is_some(){*old=patch;}
                }else{staged.push((binding.slot,patch));}
            }
        }
        Ok(staged)
    }

    /// Apply or clear the certified current adaptive-list native metric offer.
    /// Enabled stale owners, changed membership or invalid offers fail closed.
    pub fn terminal_present_adaptive_metrics(&mut self,scene:&Snapshot,companion:&TerminalCompanion,samples:&[(AdaptiveMetricBinding,Option<AdaptiveMetricOffer>)])->Result<bool,String>{
        let staged=self.stage_adaptive_metrics(scene,companion,samples)?;
        if staged.is_empty(){return Ok(false);}
        self.session.as_mut().ok_or("missing native layout session")?.present_native_adaptive_metrics(&staged).map_err(|e|format!("native adaptive metric layout failed: {e:?}"))?;
        self.view.status.changed(false);Ok(true)
    }

    /// Only true semantic pressable rows in the nearest declared adaptive
    /// elliptical list can receive a contour lease. Nested different list
    /// styles cannot accidentally inherit the outer presentation policy.
    pub fn terminal_contour_row(&self,scene:&Snapshot,companion:&TerminalCompanion,node:u32)->Option<ContourBinding>{
        let owner=scene.item(node)?;
        if owner.node.flags & flag::PRESSABLE==0{return None;}
        let (session,slot)=self.mounted_node(node)?;
        let mut parent=scene.parent(node);
        while let Some(id)=parent{
            if scene.role(id)==Some(exact_scene::Role::List)||companion.nodes.get(&id).is_some_and(|m|m.semantic_tag.as_deref()==Some("list")){
                let (_,list_slot)=self.mounted_node(id)?;
                let (_,site)=self.view.sites.site(session.core(),list_slot)?;
                let decl=self.plan.node(exact_plan::NodesId(site.declaration));
                let style=node_bindings(&self.plan,&decl).filter(|b|b.is_prop(PropId::ListStyle)).last().and_then(|b|b.direct_text(&self.plan))?;
                if style!="adaptive-elliptical"{return None;}
                return Some(ContourBinding{owner:companion.mounted(scene,node)?,list:companion.mounted(scene,id)?,parent:companion.mounted(scene,scene.parent(node)?)?,slot});
            }
            parent=scene.parent(id);
        }
        None
    }

    /// Actual measured parent content inline bounds [absolute left, extent]
    /// for a live contour row. The current narrow presentation supports
    /// parent cards without unresolved horizontal padding; any actual
    /// border clip is retained, not guessed from a neutral card constant.
    pub fn terminal_contour_inline_parent(
        &self,scene:&Snapshot,companion:&TerminalCompanion,binding:&ContourBinding,
    )->Option<[f32;2]>{
        if self.terminal_contour_row(scene,companion,binding.owner.node).as_ref()!=Some(binding){return None;}
        let (session,slot)=self.mounted_node(binding.parent.node)?;
        let style=session.core().computed_style(slot)?;
        use exact_core::style_ir::StyleValue;
        let zero=|value|match value{
            StyleValue::Auto|StyleValue::Length(0)=>true,
            StyleValue::Points(bits)=>f32::from_bits(bits)==0.,
            _=>false,
        };
        // ClipRect describes the inside-border clip, not arbitrary CSS
        // content padding. Refuse until a real padding basis is available.
        if !zero(style.border)||!zero(style.padding[1])||!zero(style.padding[3]){return None;}
        let (x,_,w,_)=scene.window_frame(binding.parent.node)?;
        let (left,extent)=if let Some((clip,_))=scene.row::<exact_scene::ClipRect>(binding.parent.node){
            (clip.x,clip.width)
        }else{
            if !zero(style.border)||style.painted_border()!=[0.;4]{return None;}
            (0.,w)
        };
        let absolute=x+left;
        (absolute.is_finite()&&left.is_finite()&&left>=0.&&extent.is_finite()
            &&extent>0.&&left+extent<=w+1./64.).then_some([absolute,extent])
    }

    /// Admit a single passive vertical scroll shell only when its visible
    /// actionable and painted row content belongs to actual adaptive rows.
    /// Ordinary/mixed/editor/nested active scrolling stay conservative.
    pub fn terminal_adaptive_viewport_binding(
        &self,scene:&Snapshot,companion:&TerminalCompanion,node:u32,
    )->Option<AdaptiveViewportBinding>{
        let item=scene.item(node)?;
        if item.node.flags&flag::SCROLLS==0 || item.node.flags&(flag::PRESSABLE|flag::EDITABLE)!=0
            ||std::iter::successors(scene.parent(node),|&id|scene.parent(id))
                .any(|id|scene.item(id).is_some_and(|r|r.node.flags&flag::SCROLLS!=0))
        {return None;}
        let mut stack=item.children.iter().map(|&id|(id,false)).collect::<Vec<_>>();
        let mut rows=0usize;let mut seen=0usize;
        while let Some((id,mut inside_row))=stack.pop(){
            seen+=1;if seen>4096{return None;}
            let part=scene.item(id)?;
            if part.node.flags&flag::AUTHOREDINERT!=0||scene.row::<Authored>(id)
                .is_some_and(|(r,_)|r.state&(state::HIDDEN|state::DISPLAYNONE)!=0){continue;}
            if companion.mounted(scene,id).is_none(){return None;}
            let passive_nested=part.node.flags&flag::SCROLLS!=0;
            if passive_nested{
                if !self.terminal_passive_nested_list(scene,companion,id){return None;}
                if let Some((extent,_))=scene.row::<exact_scene::ScrollExtent>(id){
                    if extent.height>part.node.height+1./64.||extent.width>part.node.width+1./64.{return None;}
                }
            }
            if part.node.flags&flag::EDITABLE!=0{return None;}
            if part.node.flags&flag::PRESSABLE!=0{
                if inside_row||self.terminal_contour_row(scene,companion,id).is_none(){return None;}
                inside_row=true;rows+=1;
                if rows>128{return None;}
            }else if !inside_row && ((!passive_nested&&part.node.flags&flag::FOCUSABLE!=0)
                ||scene.row::<exact_scene::Text>(id).is_some_and(|(_,text)|!text.is_empty())
                ||companion.nodes.get(&id).and_then(|m|m.image_source.as_deref()).is_some()){
                return None;
            }
            stack.extend(part.children.iter().map(|&child|(child,inside_row)));
        }
        if rows==0{return None;}
        let parent=scene.parent(node)?;
        Some(AdaptiveViewportBinding{owner:companion.mounted(scene,node)?,parent:companion.mounted(scene,parent)?,slot:self.mounted_node(node)?.1})
    }

    /// Real current parent content origin and inline extent for a verified
    /// passive shell. Unlike a row card, the parent may have resolved actual
    /// safe-area padding, which is not removed by this native lease.
    pub fn terminal_adaptive_viewport_parent(
        &self,scene:&Snapshot,companion:&TerminalCompanion,binding:&AdaptiveViewportBinding,
    )->Option<[f32;2]>{
        if self.terminal_adaptive_viewport_binding(scene,companion,binding.owner.node).as_ref()!=Some(binding){return None;}
        let (session,slot)=self.mounted_node(binding.parent.node)?;
        let style=session.core().computed_style(slot)?;
        use exact_core::style_ir::StyleValue;
        let fixed=|v|match v{
            StyleValue::Auto=>Some(0.),
            StyleValue::Length(n)if n>=0=>Some(n as f32/64.),
            StyleValue::Points(bits)=>Some(f32::from_bits(bits)).filter(|v|v.is_finite()&&*v>=0.),
            _=>None,
        };
        if fixed(style.border)!=Some(0.){return None;}
        let [_,border_right,_,border_left]=style.painted_border();
        let left=border_left+fixed(style.padding[3])?;
        let right=border_right+fixed(style.padding[1])?;
        let (x,_,w,_)=scene.window_frame(binding.parent.node)?;
        let extent=w-left-right;
        (x.is_finite()&&left.is_finite()&&extent.is_finite()&&extent>=40.).then_some([x+left,extent])
    }

    fn stage_adaptive_viewports(
        &self,scene:&Snapshot,companion:&TerminalCompanion,samples:&[(AdaptiveViewportBinding,Option<NativeAdaptiveViewportShell>)],
    )->Result<Vec<(SlotId,Option<NativeAdaptiveViewportShell>)>,String>{
        if samples.len()>1{return Err("one passive native viewport shell at a time".into());}
        let mut staged=Vec::new();
        for (binding,sample) in samples{
            let live=companion.mounted(scene,binding.owner.node)==Some(binding.owner)
                &&self.mounted_node(binding.owner.node).is_some_and(|(_,slot)|slot==binding.slot);
            if let Some(shell)=sample{
                if !live{return Err("passive native viewport retired".into());}
                let [_,actual]=self.terminal_adaptive_viewport_parent(scene,companion,binding)
                    .ok_or("passive native viewport is ordinary/mixed/independent or has no measured parent")?;
                if !shell.parent_inline.is_finite()||(shell.parent_inline-actual).abs()>1./64.{
                    return Err("passive native viewport parent measurement changed".into());
                }
            }
            if live{staged.push((binding.slot,*sample));}
        }
        Ok(staged)
    }

    fn stage_contour_rows<T:Copy>(&self,scene:&Snapshot,companion:&TerminalCompanion,samples:&[(ContourBinding,Option<T>)])->Result<Vec<(SlotId,Option<T>)>,String>{
        let mut staged=Vec::new();
        for (binding,sample) in samples{
            let live=companion.mounted(scene,binding.owner.node)==Some(binding.owner)&&self.mounted_node(binding.owner.node).is_some_and(|(_,s)|s==binding.slot);
            if sample.is_some()&&(!live||self.terminal_contour_row(scene,companion,binding.owner.node).as_ref()!=Some(binding)){return Err("adaptive contour row changed or retired".into());}
            if live{
                if staged.iter().any(|(id,_)|*id==binding.slot){return Err("duplicate adaptive contour row".into());}
                staged.push((binding.slot,*sample));
            }
        }
        Ok(staged)
    }

    pub fn terminal_present_contour_rows(&mut self,scene:&Snapshot,companion:&TerminalCompanion,samples:&[(ContourBinding,Option<[f32;3]>)])->Result<bool,String>{
        let staged=self.stage_contour_rows(scene,companion,samples)?;
        if staged.is_empty(){return Ok(false);}
        self.session.as_mut().ok_or("missing native layout session")?.present_contour_rows(&staged).map_err(|e|format!("contour layout failed: {e:?}"))?;
        self.view.status.changed(false);Ok(true)
    }

    /// Compose independently certified adaptive metric, symbol minimum and
    /// contour contributors into one full per-occurrence replacement. The
    /// caller must supply all current contributors for every touched slot and
    /// explicit clears for retired live slots; no implicit cross-turn merges.
    /// Every binding is revalidated against the same actual scene before the
    /// single transaction. No app action, route or layout is synthesized.
    pub fn terminal_present_native_adaptive_presentation(
        &mut self, scene:&Snapshot, companion:&TerminalCompanion,
        metrics:&[(AdaptiveMetricBinding,Option<AdaptiveMetricOffer>)],
        minima:&[(Binding,Option<[f32;2]>)],
        contours:&[(ContourBinding,Option<[f32;3]>)],
    )->Result<bool,String>{
        self.terminal_present_adaptive_inline_spans(scene,companion,metrics,minima,contours,&[])
    }

    /// Compose a measured containing-span offer for actual adaptive list rows.
    /// A span uses the same typed row occurrence admission as legacy contour,
    /// but preserves relative/fixed author width in a real resolved layout.
    /// Legacy contour and inline-span presentation are mutually exclusive.
    pub fn terminal_present_adaptive_inline_spans(
        &mut self, scene:&Snapshot, companion:&TerminalCompanion,
        metrics:&[(AdaptiveMetricBinding,Option<AdaptiveMetricOffer>)],
        minima:&[(Binding,Option<[f32;2]>)],
        contours:&[(ContourBinding,Option<[f32;3]>)],
        spans:&[(ContourBinding,Option<exact_core::layout_seam::NativeAdaptiveInlineSpan>)],
    )->Result<bool,String>{
        self.terminal_present_adaptive_shape(scene,companion,metrics,minima,contours,spans,&[])
    }

    /// Compose the optional certified passive scroll shell alongside actual
    /// row contributors. The shell may not own an action or other row patch;
    /// layout checks the real expanded port before publishing the scene.
    pub fn terminal_present_adaptive_shape(
        &mut self,scene:&Snapshot,companion:&TerminalCompanion,
        metrics:&[(AdaptiveMetricBinding,Option<AdaptiveMetricOffer>)],
        minima:&[(Binding,Option<[f32;2]>)],
        contours:&[(ContourBinding,Option<[f32;3]>)],
        spans:&[(ContourBinding,Option<NativeAdaptiveInlineSpan>)],
        viewports:&[(AdaptiveViewportBinding,Option<NativeAdaptiveViewportShell>)],
    )->Result<bool,String>{
        use exact_core::layout_seam::NativeAdaptivePresentationPatch as Patch;
        if [metrics.len(),minima.len(),contours.len(),spans.len()].into_iter().any(|n|n>256){
            return Err("native adaptive composition contributor limit".into());
        }
        let metrics=self.stage_adaptive_metrics(scene,companion,metrics)?;
        let minima=self.stage_native_minima(scene,companion,minima)?;
        let contours=self.stage_contour_rows(scene,companion,contours)?;
        for (binding,span) in spans {
            if let Some(span)=span {
                let [_,actual]=self.terminal_contour_inline_parent(scene,companion,binding)
                    .ok_or("missing measured native adaptive parent content")?;
                if !span.parent_inline.is_finite()||(span.parent_inline-actual).abs()>1./64.{
                    return Err("native adaptive inline span parent measurement changed".into());
                }
            }
        }
        let spans=self.stage_contour_rows(scene,companion,spans)?;
        let viewports=self.stage_adaptive_viewports(scene,companion,viewports)?;
        let mut staged=alloc::collections::BTreeMap::<SlotId,Patch>::new();
        for (id,metric) in metrics{staged.entry(id).or_default().metrics=metric;}
        for (id,minimum) in minima{staged.entry(id).or_default().minimum=minimum;}
        for (id,contour) in contours{staged.entry(id).or_default().contour=contour;}
        for (id,span) in spans{staged.entry(id).or_default().inline_span=span;}
        for (id,shell) in viewports{staged.entry(id).or_default().viewport_shell=shell;}
        if staged.len()>256{return Err("native adaptive composition occurrence limit".into());}
        let staged=staged.into_iter().map(|(id,patch)|{
            let active=patch.metrics.is_some()||patch.minimum.is_some()||patch.contour.is_some()||patch.inline_span.is_some()||patch.viewport_shell.is_some();
            (id,active.then_some(patch))
        }).collect::<Vec<_>>();
        if staged.is_empty(){return Ok(false);}
        self.session.as_mut().ok_or("missing native layout session")?
            .present_native_adaptive_presentation(&staged).map_err(|e|format!("adaptive composition failed: {e:?}"))?;
        self.view.status.changed(false);Ok(true)
    }

    /// A zero-range nested list is passive only if the authored declaration
    /// never requested an independent scrolling/offset/height/window lease.
    /// Explicit hidden clip is acceptable; auto/scroll authored is not.
    pub fn terminal_passive_nested_list(&self,scene:&Snapshot,companion:&TerminalCompanion,node:u32)->bool{
        let Some((session,slot))=self.mounted_node(node) else{return false};
        let Some((_,site))=self.view.sites.site(session.core(),slot) else{return false};
        let decl=self.plan.node(exact_plan::NodesId(site.declaration));
        let Some(style)=node_bindings(&self.plan,&decl).filter(|b|b.is_prop(PropId::ListStyle)).last().and_then(|b|b.direct_text(&self.plan)) else{return false};
        if !matches!(style,"adaptive-elliptical"|"inset-grouped"|"grouped"|"plain"){return false;}
        if node_bindings(&self.plan,&decl).any(|b|(b.is_style(StyleId::OverflowY)&&b.direct_text(&self.plan)!=Some("hidden"))
            ||b.is_style(StyleId::Height)||b.is_style(StyleId::MaxHeight)||b.is_prop(PropId::Virtualized)||b.is_prop(PropId::ScrollTop)
            ||b.is_prop(PropId::ScrollLeft)||b.is_prop(PropId::ScrollFollowEnd)||b.is_prop(PropId::ScrollStart)){return false;}
        use exact_plan::EventKind::*;
        if [Scroll,Scrollend,Scrolldragstart,Reachstart,Reachend].iter().any(|&event|session.handler(slot,event).is_some()){return false;}
        if let Some(name)=companion.nodes.get(&node).and_then(|m|m.id.as_deref()){
            if std::iter::successors(scene.parent(node),|&id|scene.parent(id)).any(|id|companion.nodes.get(&id).and_then(|m|m.navigation.as_ref()).and_then(|n|n.scroll.as_deref())==Some(name)){return false;}
        }
        true
    }
}
