//! Qt6/QML presenter boundary (not wired into the product binary yet).
//!
//! AsteroidOS ships a Qt6/QML Wayland shell. The first runnable path uses the
//! headless CPU presenter from `exact-linux`. The native QML row and lab
//! are isolated reference code, not a substitute for Contract-driven
//! native control projection.

/// Presenter integration status for tooling and docs.
pub const PRESENTER: &str = "planned";


// Semantic symbols resolve to actual AsteroidOS Ion theme names. The
// upstream asset inventory is pinned in the native verification harness.
// Missing roles are deliberate refusals, never substituted misleading icons.

/// Canonical cross-platform roles and actual stock Ion theme names.
pub const NATIVE_SYMBOLS: &[(&str,&str)] = &[
    ("activity","ios-analytics"),
    ("add","ios-add"),
    ("adjust","ios-options"),
    ("back","ios-arrow-back"),
    ("checkmark","ios-checkmark"),
    ("chevron-down","ios-arrow-dropdown"),
    ("chevron-up","ios-arrow-dropup"),
    ("chooser","ios-arrow-dropdown"),
    ("circle","ios-radio-button-off"),
    ("close","ios-close"),
    ("delete","ios-trash"),
    ("desktopcomputer","ios-desktop"),
    ("display","ios-display-outline"),
    ("download","ios-download"),
    ("forward-chevron","ios-arrow-forward"),
    ("info","ios-information-circle"),
    ("laptopcomputer","ios-laptop"),
    ("layers","ios-albums"),
    ("link","ios-link"),
    ("list","ios-list"),
    ("lock","ios-lock"),
    ("more","ios-more"),
    ("open-app","ios-open"),
    ("package","ios-cube"),
    ("pencil","ios-create"),
    ("person","ios-person"),
    ("pin","ios-pin"),
    ("pin-slash","ios-pin-outline"),
    ("play-fill","ios-play"),
    ("pause-fill","ios-pause"),
    ("refresh","ios-refresh"),
    ("search","ios-search"),
    ("settings","ios-settings"),
    ("shippingbox","ios-cube"),
    ("stop-fill","ios-square"),
    ("tag","ios-pricetag"),
    ("tags-all","ios-pricetags"),
];

/// Resolve a canonical role, or refuse when the stock theme has no admitted
/// semantic equivalent. Authored aliases should be normalized upstream.
pub fn native_symbol(role:&str)->Option<&'static str>{
    NATIVE_SYMBOLS.iter().find(|(name,_)|*name==role).map(|(_,asset)|*asset)
}

/// Only these absent stock roles have a verified canonical Exact vector. The
/// native Qt SVG Image decoder paints them at the actual Rust-owned box.
/// Keep the names separate from Ion inventory; no invented stock assets.
pub fn native_glyph(role:&str)->Option<&'static str>{
    native_symbol(role).or_else(||match role{
        "cpu"=>Some("exact-cpu"),
        "hashtag"=>Some("exact-hashtag"),
        _=>None,
    })
}

/// A trusted schema vector (not user-provided SVG). Qt applies the real
/// native foreground to the currentColor template. The canonical shape,
/// stroke width/joins and fill rule match Exact's existing Web presenter.
pub fn canonical_svg(asset:&str)->Option<String>{
    let role=match asset{"exact-cpu"=>"cpu","exact-hashtag"=>"hashtag",_=>return None};
    let glyph=exact_linux::canonical_symbol_path(role)?;
    let paint=if glyph.filled{format!("fill=\"currentColor\" fill-rule=\"{}\"",if glyph.even_odd{"evenodd"}else{"nonzero"})}
        else{"fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"".into()};
    let paths=glyph.d.split(';').map(|d|format!("<path d=\"{d}\" {paint}/>" )).collect::<String>();
    Some(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{}\" width=\"24\" height=\"24\">{paths}</svg>",glyph.view_box))
}

/// Typed native icon role. Atomic icons are drawn only by the stock native
/// button within its admitted owner; measured icons retain authored geometry.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum NativeIconSlot {
    /// A sole semantic icon inside a role-drawn button; no child geometry.
    Atomic,
    /// An accessory strictly before visible caption geometry.
    Leading,
    /// An accessory strictly after visible caption geometry.
    Trailing,
    /// A single independently measured icon without a side accessory.
    Measured,
}

/// One visible authored native symbol and its exact shared owner-local box.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct IconCandidate {
    /// Actual passive node, never an interaction target.
    pub node:u32,
    /// Verified stock Ion theme symbol, not an app label.
    pub asset:&'static str,
    /// Owner-local measured box; zero area only for role-drawn atomic button.
    pub rect:crate::Rect,
}

/// A native icon projection carrying its semantics, not a synthetic hit zone.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct NativeIcon {
    /// Actual passive scene child and verified asset.
    pub icon:IconCandidate,
    /// How the stock toolkit places the icon.
    pub slot:NativeIconSlot,
}

/// Classify zero/one/two icons using actual owner and authored caption boxes.
/// A composite row can have a leading and trailing accessory, but an
/// ambiguous, overlapping, outside or zero-size measured icon is refused.
pub fn project_icons(owner:crate::Rect, role_button:bool, captions:&[crate::Rect],
    icons:&[IconCandidate])->Result<Vec<NativeIcon>,String>{
    use NativeIconSlot::*;
    if icons.is_empty(){return Ok(Vec::new());}
    if owner.is_empty()||icons.len()>2{return Err("invalid icon owner or unsupported accessory count".into());}
    if icons.len()==1 && icons[0].rect.is_empty() {
        let r=icons[0].rect;
        if role_button && captions.is_empty() && r.x==0 && r.y==0 && r.w==0 && r.h==0 {
            return Ok(vec![NativeIcon{icon:icons[0],slot:Atomic}]);
        }
        return Err("zero-size symbol is not a sole role-drawn atomic button icon".into());
    }
    let bounds=crate::Rect{x:0,y:0,w:owner.w,h:owner.h};
    if icons.iter().any(|icon|icon.rect.is_empty()||icon.rect.intersect(bounds)!=icon.rect)
        || icons.iter().enumerate().any(|(i,icon)| icons[..i].iter().any(|other|other.node==icon.node||!other.rect.intersect(icon.rect).is_empty()))
    {return Err("invalid or overlapping measured native symbol accessory".into());}
    if captions.iter().any(|c|c.is_empty()||c.intersect(bounds)!=*c) {
        return Err("invalid native icon caption geometry".into());
    }
    let start=captions.iter().map(|r|r.x).min();
    let end=captions.iter().map(|r|r.x+r.w).max();
    let projected=icons.iter().map(|&icon| {
        let r=icon.rect;
        let slot=match (start,end){
            (Some(left),_) if r.x+r.w<=left=>Leading,
            (_,Some(right)) if r.x>=right=>Trailing,
            _ if icons.len()==1=>Measured,
            _=>return Err("multiple native icons must be unambiguous side accessories".into()),
        };
        Ok(NativeIcon{icon,slot})
    }).collect::<Result<Vec<_>,String>>()?;
    if projected.len()==2 && !(projected.iter().any(|i|i.slot==Leading)&&projected.iter().any(|i|i.slot==Trailing)) {
        return Err("native row requires one leading and one trailing accessory".into());
    }
    Ok(projected)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_icon_ownership_refuses_fake_geometry_and_ambiguous_accessories(){
        use NativeIconSlot::*;
        let r=|x,y,w,h| crate::Rect{x,y,w,h};
        let owner=r(32,48,120,40);
        let empty=IconCandidate{node:2,asset:"ios-add",rect:r(0,0,0,0)};
        let left=IconCandidate{node:3,asset:"ios-display-outline",rect:r(4,10,16,16)};
        let right=IconCandidate{node:4,asset:"ios-checkmark",rect:r(100,10,16,16)};
        let caption=r(24,10,72,18);
        assert!(project_icons(owner,false,&[],&[]).unwrap().is_empty());
        assert_eq!(project_icons(owner,true,&[],&[empty]).unwrap()[0].slot,Atomic);
        assert!(project_icons(owner,false,&[],&[empty]).is_err());
        assert!(project_icons(owner,true,&[caption],&[empty]).is_err());
        assert!(project_icons(owner,true,&[],&[empty,left]).is_err());
        assert_eq!(project_icons(owner,false,&[caption],&[left]).unwrap()[0].slot,Leading);
        let pair=project_icons(owner,false,&[caption],&[left,right]).unwrap();
        assert_eq!(pair[0].slot,Leading);assert_eq!(pair[1].slot,Trailing);
        assert!(project_icons(owner,false,&[],&[left,right]).is_err());
        assert!(project_icons(owner,false,&[caption],&[left,left]).is_err());
        assert!(project_icons(owner,false,&[caption],&[IconCandidate{rect:r(118,10,16,16),..right}]).is_err());
    }

    #[test]
    fn semantic_list_selection_is_owned_by_the_shared_scene(){
        use crate::{WatchSession,WatchRegion,WatchViewport,NativeListItem,NativeActionRequest,NativeActionResult};
        let plan=contract::compile(r#"component App:
  state selected = false
  action choose:
    selected = !selected
  view:
    list listStyle="inset-grouped" width="100%" height="100%":
      section:
        button appearance="none" press=choose aria-selected=selected aria-label="Machine row" width="100%" height=40:
          text "Machine"
"#).unwrap();
        let mut session=WatchSession::boot_native_banded(plan,"/",(),(),
            WatchRegion::unobstructed(WatchViewport::parse("240x240","square").unwrap()),(40,32)).unwrap();
        let first=session.stage_native_scroll_scene().unwrap();
        let target=first.model.items.iter().find_map(|item|match item{
            NativeListItem::Action(a) if a.label=="Machine row"=>Some(a.target),_=>None,
        }).unwrap();
        assert!(session.host().native_list_row(target.node));
        assert!(!session.host().native_row_selected(target.node));
        session.acknowledge_native_list(first.model.scene).unwrap();
        assert_eq!(session.native_action(target,NativeActionRequest::Press).unwrap(),NativeActionResult::Applied);
        let after=session.stage_native_scroll_scene().unwrap();
        let next=after.model.items.iter().find_map(|item|match item{
            NativeListItem::Action(a) if a.label=="Machine row"=>Some(a.target),_=>None,
        }).unwrap();
        assert_eq!(target.node,next.node);
        assert!(session.host().native_row_selected(next.node));
        session.acknowledge_native_list(after.model.scene).unwrap();
        assert_eq!(session.native_action(target,NativeActionRequest::Press).unwrap(),NativeActionResult::RejectedStale);
    }

    #[test]
    fn canonical_roles_are_unique_and_missing_semantics_fail_closed(){
        let mut names=std::collections::BTreeSet::new();
        for (role,asset) in NATIVE_SYMBOLS {
            assert!(names.insert(*role));
            assert!(asset.starts_with("ios-"));
            assert_eq!(native_symbol(role),Some(*asset));
        }
        assert_eq!(native_symbol("refresh"),Some("ios-refresh"));
        assert_eq!(native_symbol("settings"),Some("ios-settings"));
        assert_eq!(native_symbol("chevron-up"),Some("ios-arrow-dropup"));
        assert_eq!(native_symbol("chevron-down"),Some("ios-arrow-dropdown"));
        contract::compile("component App:\n  view:\n    row:\n      image \"symbol:chevron-up\"\n      image \"symbol:chevron-down\"\n").unwrap();
        // A plain pin doesn't mean unpin; a keypad isn't a hashtag.
        assert_eq!(native_symbol("pin-slash"),Some("ios-pin-outline"));
        assert_eq!(native_glyph("cpu"),Some("exact-cpu"));
        assert!(canonical_svg("exact-cpu").unwrap().contains(exact_linux::canonical_symbol_path("cpu").unwrap().d));
        assert_eq!(native_glyph("hashtag"),Some("exact-hashtag"));
        assert!(canonical_svg("exact-hashtag").unwrap().contains(exact_linux::canonical_symbol_path("hashtag").unwrap().d));
        assert!(canonical_svg("exact-arbitrary").is_none());
        assert_eq!(native_symbol("hashtag"),None);
    }
}
