//! Generation-scoped native stock-control minima and symmetric adaptive
//! toolbar reserves. Shared declarative state stays authored. The host
//! validates the actual resulting safe geometry and rejects overlap.
use crate::{terminal_menus::Occurrence,CoreEngine,DataPath,TerminalCompanion};
use exact_core::SlotId;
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

    pub fn terminal_present_native_minima(&mut self,scene:&Snapshot,companion:&TerminalCompanion,samples:&[(Binding,Option<[f32;2]>)])->Result<bool,String>{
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
        if staged.is_empty(){return Ok(false);}
        self.session.as_mut().ok_or("missing native layout session")?.present_native_minima(&staged).map_err(|e|format!("native minima layout failed: {e:?}"))?;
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

    pub fn terminal_present_contour_rows(&mut self,scene:&Snapshot,companion:&TerminalCompanion,samples:&[(ContourBinding,Option<[f32;3]>)])->Result<bool,String>{
        let mut staged=Vec::new();
        for (binding,sample) in samples{
            let live=companion.mounted(scene,binding.owner.node)==Some(binding.owner)&&self.mounted_node(binding.owner.node).is_some_and(|(_,s)|s==binding.slot);
            if sample.is_some()&&(!live||self.terminal_contour_row(scene,companion,binding.owner.node).as_ref()!=Some(binding)){return Err("adaptive contour row changed or retired".into());}
            if live{
                if staged.iter().any(|(id,_)|*id==binding.slot){return Err("duplicate adaptive contour row".into());}
                staged.push((binding.slot,*sample));
            }
        }
        if staged.is_empty(){return Ok(false);}
        self.session.as_mut().ok_or("missing native layout session")?.present_contour_rows(&staged).map_err(|e|format!("contour layout failed: {e:?}"))?;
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
