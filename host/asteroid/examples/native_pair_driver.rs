//! Reference-only Qt runner protocol: real Contract, shared scene generation,
//! presentation acknowledgement and typed events. No rendered CPU pixels cross
//! the transport. Production toolkit linkage and native layout are separate.
use exact_asteroid::*;
use serde_json::{Value, json};
use std::io::{self, Write};
use std::{cell::{Cell,RefCell},collections::BTreeMap,rc::Rc};
use std::time::Instant;

// Native epochs stay lossless across QML/JSON: no floating-point u64s.
fn canonical_u64(value:&str)->Option<u64>{
    let n=value.parse::<u64>().ok()?;
    (n>0&&n.to_string()==value).then_some(n)
}
fn epoch_token(p:NativeScrollPresentation)->String{
    format!("{}|{}|{}|{}",p.scene.token(),p.epoch,p.port_node,p.port_generation)
}
fn parse_epoch_token(value:&str)->Option<NativeScrollPresentation>{
    let mut fields=value.split('|');
    let scene=NativeSceneIdentity::from_token(fields.next()?)?;
    let epoch=canonical_u64(fields.next()?)?;
    let port_node=u32::try_from(canonical_u64(fields.next()?)?).ok()?;
    let port_generation=u32::try_from(canonical_u64(fields.next()?)?).ok()?;
    let p=NativeScrollPresentation{scene,epoch,port_node,port_generation};
    (fields.next().is_none()&&epoch_token(p)==value).then_some(p)
}
fn motion_token(m:NativeScrollMotion)->String{
    format!("{}|{}",epoch_token(m.origin),m.generation)
}
fn parse_motion_token(value:&str)->Option<NativeScrollMotion>{
    let (origin,generation)=value.rsplit_once('|')?;
    Some(NativeScrollMotion{origin:parse_epoch_token(origin)?,generation:canonical_u64(generation)?})
}
fn strict_epoch_mode()->bool{
    std::env::var("EXACT_WATCH_SCROLL_EPOCH_TRIAL").as_deref()==Ok("1")
}
fn emit(v: Value) -> Result<(), String> {
    let mut out = io::stdout().lock();
    writeln!(out, "{v}")
        .and_then(|_| out.flush())
        .map_err(|e| e.to_string())
}
// Native QML supplies actual stock font metrics before shared layout.
 // The runner's private request/response channel carries no app state; cache
// measurements per actual host typography epoch, and refuse all failed
// receipts instead of silently falling back to bitmap metrics.
struct QtTextState {
    epoch:String,
    sequence:Cell<u64>,
    failure:RefCell<Option<String>>,
    cache:RefCell<BTreeMap<String,[f32;3]>>,
}
struct QtTextMeasure(Rc<QtTextState>);
impl QtTextState {
    fn new(epoch:String)->Rc<Self>{
        Rc::new(Self{epoch,sequence:Cell::new(0),failure:RefCell::new(None),cache:RefCell::new(BTreeMap::new())})
    }
    fn check(&self)->Result<(),String>{
        self.failure.borrow().as_ref().map_or(Ok(()),|error|Err(error.clone()))
    }
}
impl exact_asteroid::NativeTextPlatform for QtTextMeasure {
    fn measure(&self,req:&exact_asteroid::NativeTextMeasurement<'_>)->exact_asteroid::NativeTextMetrics{
        use exact_asteroid::{NativeAxisOffer as Offer,NativeTextMetrics as Metrics};
        let fail=|message:String|{*self.0.failure.borrow_mut()=Some(message);Metrics::new(0.,0.,0.)};
        if self.0.failure.borrow().is_some(){return Metrics::new(0.,0.,0.);}
        if req.runs.is_empty()||req.runs.len()>128||req.runs.iter().map(|r|r.text.len()).sum::<usize>()>8192
            || !req.exclusions.is_empty() || req.atoms!=Default::default()
            || req.runs.iter().any(|r|r.inline.is_some()||!r.edges.is_empty())
        {return fail("unsupported native text measurement request".into());}
        let style=|s:&exact_asteroid::NativeResolvedTextStyle| {
            json!({"size":s.font_size,"weight":s.font_weight,"italic":format!("{:?}",s.font_style),
                "stretch":s.font_stretch,"spacing":s.letter_spacing,"line_height":s.line_height,
                "family_id":s.font_family,"signature":format!("{s:?}")})
        };
        let offer=|axis|match axis{
            Offer::Definite(v)=>json!({"kind":"definite","value":v}),
            Offer::MinContent=>json!({"kind":"min"}),
            Offer::MaxContent=>json!({"kind":"max"}),
        };
        let payload=json!({"epoch":self.0.epoch,"runs":req.runs.iter().map(|r|json!({"text":r.text.as_ref(),"style":style(&r.style)})).collect::<Vec<_>>(),
            "strut":style(&req.paragraph.strut),"width":offer(req.width),"height":offer(req.height),
            "white_space":format!("{:?}",req.paragraph.white_space),"overflow_wrap":format!("{:?}",req.paragraph.overflow_wrap),
            "direction":format!("{:?}",req.paragraph.direction),"clamp":req.paragraph.line_clamp,
            "indent":req.paragraph.text_indent,"paragraph":format!("{:?}",req.paragraph)});
        let key=payload.to_string();
        if let Some([w,h,b])=self.0.cache.borrow().get(&key).copied(){return Metrics::new(w,h,b);}
        let Some(seq)=self.0.sequence.get().checked_add(1) else{return fail("native text sequence exhausted".into())};
        self.0.sequence.set(seq);
        let id=seq.to_string();
        if let Err(error)=emit(json!({"type":"measure_text","id":id,"request":payload})){
            return fail(error);
        }
        let mut line=String::new();
        if io::stdin().read_line(&mut line).ok().is_none_or(|n|n==0||n>65536){
            return fail("missing native Qt text receipt".into());
        }
        let Ok(reply)=serde_json::from_str::<Value>(&line) else{return fail("malformed native Qt text receipt".into())};
        if reply["type"]!="measure_text_result"||reply["id"]!=id||reply["epoch"]!=self.0.epoch{
            return fail("stale native Qt typography receipt".into());
        }
        if let Some(error)=reply["error"].as_str(){return fail(format!("native Qt measurement refused: {error}"));}
        let Some(values)=reply["metrics"].as_array().filter(|v|v.len()==3) else{return fail("missing native Qt metrics".into())};
        let mut m=[0f32;3];
        for (slot,v) in m.iter_mut().zip(values){
            let Some(n)=v.as_f64().filter(|n|n.is_finite()&&*n>=0.&&*n<=1_000_000.) else{return fail("invalid native Qt metrics".into())};
            *slot=n as f32;
        }
        if m[2]>m[1]{return fail("native Qt baseline outside text height".into());}
        let mut cache=self.0.cache.borrow_mut();
        if cache.len()>=512{cache.clear();}
        cache.insert(key,m);
        Metrics::new(m[0],m[1],m[2])
    }
}
// Native platform symbol mapping: use actual Ion theme assets, never a
// synthetic image or an app-specific button name.
// Snap both rectangles in one window coordinate system. Snapping a local
// width independently from the owner's screen-space edges can add a pixel
// when a half-pixel origin/extent rounds in opposite directions.
fn relative_icon_rect(owner:(f32,f32,f32,f32), icon:(f32,f32,f32,f32)) -> Rect {
    let outer=Rect::snap(owner.0,owner.1,owner.2,owner.3);
    let inner=Rect::snap(icon.0,icon.1,icon.2,icon.3);
    Rect{x:inner.x-outer.x,y:inner.y-outer.y,w:inner.w,h:inner.h}
}

#[cfg(test)]
mod icon_geometry_tests {
    use super::*;
    #[test]
    fn equal_fractional_edges_remain_equal_in_native_control_space() {
        let owner=(131.75,202.5,56.5,56.5);
        let snapped=Rect::snap(owner.0,owner.1,owner.2,owner.3);
        let icon=relative_icon_rect(owner,owner);
        assert_eq!(icon,Rect{x:0,y:0,w:snapped.w,h:snapped.h});
        assert_ne!(Rect::snap(0.,0.,owner.2,owner.3).h,snapped.h);
        let outside=relative_icon_rect(owner,(owner.0,owner.1-2.,owner.2,owner.3));
        assert!(outside.y<0);
    }
}

fn platform_icons<C: Calls>(s: &WatchSession<WatchBandCalls<C>>, control: u32,
    row:Rect, captions:&[Rect]) -> Result<Vec<exact_asteroid::qt::NativeIcon>,String> {
    use exact_asteroid::qt::{IconCandidate,project_icons};
    let snapshot=s.host().snapshot();
    let Some(item)=snapshot.item(control) else { return Ok(Vec::new()) };
    let mut stack=item.children.iter().rev().copied().collect::<Vec<_>>();
    let mut candidates=Vec::new();
    let owner=snapshot.window_frame(control).ok_or("missing native icon owner")?;
    while let Some(child)=stack.pop() {
        if !s.host().native_caption_visible(child){continue;}
        if let Some(source)=s.host().companion().nodes.get(&child).and_then(|n|n.image_source.as_deref()) {
            let symbol=source.strip_prefix("symbol:").ok_or("unsupported native grid image")?;
            let asset=exact_asteroid::qt::native_glyph(symbol)
                .ok_or_else(||format!("no verified AsteroidOS native icon mapping for {symbol}"))?;
            let icon=snapshot.window_frame(child).ok_or("missing native icon layout")?;
            candidates.push(IconCandidate{node:child,asset,rect:relative_icon_rect(owner,icon)});
        } else if let Some(item)=snapshot.item(child) {
            stack.extend(item.children.iter().rev().copied());
        }
    }
    project_icons(row,s.host().native_role_button(control),captions,&candidates)
        .map_err(|error|format!("native icon owner {control}: {error}; candidates {candidates:?}"))
}

#[derive(Clone,Copy,PartialEq,Eq)]
enum Mode { List, Grid, Scroll, Adaptive }
#[cfg(all(feature="native-views",exact_native))]
type ProviderRegistry=Option<NativeViewRegistry>;
#[cfg(not(all(feature="native-views",exact_native)))]
type ProviderRegistry=Option<()>;
fn scene<C: Calls>(s: &mut WatchSession<WatchBandCalls<C>>, mode: Mode, clock: &Instant, registry:&mut ProviderRegistry,
    measurement:Option<&QtTextState>, staged:Option<NativeScrollScene>, wire:Value) -> Result<(), String> {
    if let Some(state)=measurement{state.check()?;}
    let effective=if mode==Mode::Adaptive {
        if s.host().native_scroll_count()>0 {Mode::Scroll}else{Mode::Grid}
    }else{mode};
    let strict=strict_epoch_mode();
    if strict&&(effective!=Mode::Scroll||registry.is_some()){return Err("strict epoch trial requires actual scroll-only native mode".into());}
    let mut staged=staged;
    let mut presentation=None;
    let grid=effective!=Mode::List;
    let gestures=if grid { s.native_swipe_targets()? }else{Vec::new()};
    let page_indicators=if grid {s.native_page_indicators()?}else{Vec::new()};
    let page_indicators=page_indicators.into_iter().map(|p|json!({"node":p.node,"count":p.count,"index":p.index,
        "rect":[p.rect.x,p.rect.y,p.rect.w,p.rect.h]})).collect::<Vec<_>>();
    let gestures=gestures.into_iter().map(|g|json!({"node":g.node,"generation":g.generation,"rect":[g.rect.x,g.rect.y,g.rect.w,g.rect.h]})).collect::<Vec<_>>();
    let wake_after = s.deadline().map(|due| (due-clock.elapsed().as_secs_f64()*1000.).max(1.).ceil() as u64);
    let (model, geometry, paint, captions, scroll) = match effective {
        Mode::Grid=>{
            #[cfg(all(feature="native-views",exact_native))]
            let (model,rects,paint,captions)=if let Some(r)=registry.as_mut(){s.stage_native_grid_with_views(r)?}else{s.stage_native_grid_scene()?};
            #[cfg(not(all(feature="native-views",exact_native)))]
            let (model,rects,paint,captions)=s.stage_native_grid_scene()?;
            (model,Some(rects.into_iter().map(|r|(r,false)).collect::<Vec<_>>()),paint.into_iter().map(|(r,c)|(r,c,false)).collect::<Vec<_>>(),captions,None)
        }
        Mode::Scroll=>{
            let scene=if strict{
                if let Some(frame)=staged.take(){frame}else{s.stage_native_passive_shape_scene()?}
            }else{
                #[cfg(all(feature="native-views",exact_native))]
                {if let Some(r)=registry.as_mut(){s.stage_native_scroll_with_views(r)?}else{s.stage_native_scroll_scene()?}}
                #[cfg(not(all(feature="native-views",exact_native)))]
                {s.stage_native_scroll_scene()?}
            };
            presentation=scene.presentation;
            let rects=scene.rows.iter().map(|r|(r.rect,r.scrolling)).collect::<Vec<_>>();
            let t=scene.target;
            let contour=if strict{s.native_passive_shape_active()}else{s.native_contour_live()};
            let mut scroll=json!({"contour":contour,"contour_motion":contour && std::env::var("EXACT_WATCH_REDUCE_MOTION").as_deref()!=Ok("1"),"node":t.node,"generation":t.generation,
                "rect":[t.port.x,t.port.y,t.port.w,t.port.h],"content_height":t.content_height,"offset":t.offset});
            if strict{scroll["strict_epoch"]=json!(true);}
            (scene.model,Some(rects),scene.paint,scene.captions,Some(scroll))
        }
        Mode::List=>{
            if registry.is_some(){return Err("native view provider requires grid or adaptive route".into());}
            (s.stage_native_list()?,None,Vec::new(),Default::default(),None)
        },
        Mode::Adaptive=>unreachable!("resolved adaptive mode"),
    };
    #[cfg(all(feature="native-views",exact_native))]
    let mounts=if let Some(r)=registry.as_ref(){r.pending_mounts(model.scene)?}else{Vec::new()};
    let rows=model.items.into_iter().map(|item| match item {
        NativeListItem::Text{node,label}=>Ok(json!({"kind":"text","node":node,"label":label})),
        NativeListItem::Action(row)=>{
            let (kind,checked)=match row.kind{
                NativeActionKind::Navigation=>("navigation",None),
                NativeActionKind::Command=>("command",None),
                NativeActionKind::Toggle{checked}=>("toggle",Some(checked)),
                NativeActionKind::Unsupported{kind}=>{
                    #[cfg(all(feature="native-views",exact_native))]
                    if let Some(mount)=mounts.iter().find(|m|m.binding.target==row.target){
                        return Ok(json!({"kind":"native-view","node":row.target.node,"generation":row.target.generation,
                            "label":row.label,"enabled":row.enabled,"package":mount.binding.package,"tag":mount.binding.tag,"props":mount.binding.props}));
                    }
                    return Err(format!("unsupported {kind}"));
                },
            };
            Ok(json!({"kind":kind,"node":row.target.node,"generation":row.target.generation,"label":row.label,"enabled":row.enabled,"checked":checked}))
        },
        NativeListItem::Unsupported{node,kind}=>{
            if effective==Mode::Scroll && s.host().snapshot().name(node).is_none_or(|name|name.is_empty()) {
                if let Some(asset)=s.host().companion().nodes.get(&node).and_then(|m|m.image_source.as_deref())
                    .and_then(|src|src.strip_prefix("symbol:")).and_then(exact_asteroid::qt::native_glyph){
                    return Ok(json!({"kind":"icon","node":node,"label":"","asset":asset,"svg":exact_asteroid::qt::canonical_svg(asset)}));
                }
            }
            Err(format!("unsupported {kind}"))
        },
    }).collect::<Result<Vec<_>,_>>()?;
    let mut rows = rows;
    if let Some(geometry) = geometry {
        for (row, (rect, scrolling)) in rows.iter_mut().zip(geometry) {
            row["scrolling"]=json!(scrolling);
            row["rect"] = json!([rect.x, rect.y, rect.w, rect.h]);
            if row["kind"]=="native-view"||row["kind"]=="icon"{continue;}
            let node = row["node"].as_u64().ok_or("grid node missing")? as u32;
            // Keep native accessible name separate from the visible Contract text.
            let caption = exact_asteroid::reference_paint::label(s.host().snapshot(), node);
            row["caption"] = json!(if caption.is_empty() {
                row["label"].as_str().unwrap_or("").to_owned()
            } else {
                caption
            });
            if let Some(paint) = s
                .host()
                .palette_at(node)
                .box_paint(s.host().snapshot(), node)
            {
                let rgba = paint.background_light;
                row["background"] = json!(format!("#{:02x}{:06x}", rgba & 255, rgba >> 8));
                let corners=[paint.top_left_x,paint.top_left_y,paint.top_right_x,paint.top_right_y,
                    paint.bottom_left_x,paint.bottom_left_y,paint.bottom_right_x,paint.bottom_right_y];
                if corners.iter().all(|r|r.is_finite()&&(*r-corners[0]).abs()<0.01){
                    row["radius"]=json!(corners[0].max(0.).min(rect.w.min(rect.h) as f32/2.));
                }
            }
            // A full-width display/key has its own native compact typography.
            // It remains a normal command with the measured shared rectangle.
            row["wide"] = json!(rect.w >= rect.h * 3 || row["caption"] != row["label"]);
            row["alignment"] = json!(exact_asteroid::reference_paint::label_alignment(s.host().snapshot(), node));
            let meta=s.host().companion().nodes.get(&node);
            let para=meta.and_then(|m|m.paragraph.as_ref());
            let passive=row["kind"]=="text";
            row["heading"]=json!(passive&&s.host().native_heading(node));
            row["native_page_header"]=json!(std::env::var("EXACT_WATCH_NATIVE_CHROME_TRIAL").as_deref()==Ok("1")
                &&passive&&!scrolling&&s.host().native_page_heading(node));
            // Native heading and named font ramps may omit the Font row;
            // the resolved paragraph is the actual measurement receipt, never
            // replace a measured text size with toolkit-relative Dims.
            row["font_size"]=json!(if passive{para.map(|p|p.size)}else{None}
                .or_else(||exact_asteroid::reference_paint::label_font_size(s.host().snapshot(),node)));
            row["font_weight"]=json!(if passive{para.map(|p|u32::from(p.weight)).filter(|w|*w>0)}else{None}
                .or_else(||exact_asteroid::reference_paint::label_font_weight(s.host().snapshot(),node)));
            row["spacing"]=json!(para.map_or(0.,|p|p.spacing));
            row["line_height"]=json!(para.and_then(|p|p.line_height));
            row["slant"]=json!(meta.map_or(0,|m|m.font_slant));
            row["wrap"]=json!(!matches!(meta.map(|m|m.white_space),Some(1|2)));
            row["clamp"]=json!(para.map_or(0,|p|p.clamp));
            row["ink"]=json!(s.host().palette_at(node).text_ink(s.host().snapshot(),node)
                .map(|rgba|format!("#{:02x}{:06x}",rgba&255,rgba>>8)));
            row["control_kind"]=json!(if row["kind"]!="text" && s.host().native_list_row(node){"list-row"}else{"ordinary"});
            row["selected"]=json!(s.host().native_row_selected(node));
            let caption_rects=captions.get(&node).into_iter().flatten().map(|run|{
                let r=run.rect;
                Rect{x:r.x-rect.x,y:r.y-rect.y,w:r.w,h:r.h}
            }).collect::<Vec<_>>();
            let icons=platform_icons(s,node,rect,&caption_rects)?;
            if icons.iter().any(|i|i.slot==exact_asteroid::qt::NativeIconSlot::Atomic && exact_asteroid::qt::canonical_svg(i.icon.asset).is_some()) {
                return Err("canonical SVG requires measured native icon geometry, not a stock atomic IconButton".into());
            }
            row["icons"]=json!(icons.iter().map(|admitted|{
                use exact_asteroid::qt::NativeIconSlot::*;
                let i=admitted.icon;
                let slot=match admitted.slot{Atomic=>"atomic",Leading=>"leading",Trailing=>"trailing",Measured=>"measured"};
                let r=i.rect;
                let svg=exact_asteroid::qt::canonical_svg(i.asset);
                json!({"node":i.node,"asset":i.asset,"slot":slot,"svg":svg,
                    "ink":s.host().palette_at(i.node).text_ink(s.host().snapshot(),i.node).map(|rgba|format!("#{:02x}{:06x}",rgba&255,rgba>>8)),
                    "rect":if admitted.slot==Atomic{Value::Null}else{json!([r.x,r.y,r.w,r.h])}})
            }).collect::<Vec<_>>());
            // Compatibility receipt for archived single-icon native lab
            // validators; the actual presenter consumes only typed icons.
            row["icon"]=json!(if icons.len()==1{Some(icons[0].icon.asset)}else{None});


            row["runs"] = json!(captions.get(&node).map(|runs| runs.iter().map(|run| {
                let r=run.rect;
                let meta=s.host().companion().nodes.get(&run.node);
                let para=meta.and_then(|m|m.paragraph.as_ref());
                json!({"node":run.node,"text":run.text,
                    "rect":[r.x-rect.x,r.y-rect.y,r.w,r.h],
                    "font_size":para.map(|p|p.size).or(run.font_size),"alignment":run.alignment,
                    "font_weight":para.map(|p|u32::from(p.weight)).filter(|w|*w>0).or_else(||exact_asteroid::reference_paint::label_font_weight(s.host().snapshot(),run.node)),
                    "spacing":para.map_or(0.,|p|p.spacing),"line_height":para.and_then(|p|p.line_height),"slant":meta.map_or(0,|m|m.font_slant),
                    "wrap":!matches!(meta.map(|m|m.white_space),Some(1|2)),
                    "clamp":para.map_or(0,|p|p.clamp),
                    "ink":run.ink.map(|rgba|format!("#{:02x}{:06x}",rgba&255,rgba>>8))})
            }).collect::<Vec<_>>()).unwrap_or_default());
        }
    }
    let backgrounds = paint.into_iter().map(|(rect, rgba, scrolling)| json!({
        "scrolling":scrolling,
        "rect": [rect.x, rect.y, rect.w, rect.h],
        "color": format!("#{:02x}{:06x}", rgba & 255, rgba >> 8)
    })).collect::<Vec<_>>();
    let token=if strict{epoch_token(presentation.ok_or("strict scene omitted epoch")?)}else{model.scene.token()};
    let mut message=json!({"type":"scene","token":token,"route":model.route,"title":s.host().title(),"grid":grid,"rows":rows,"backgrounds":backgrounds,"gestures":gestures,"page_indicators":page_indicators,"scroll":scroll,"wake_after_ms":wake_after});
    if strict{message["wire"]=wire;}
    emit(message)
}
fn run<C:Calls>(calls:C,mut registry:ProviderRegistry) -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or("Contract path required")?;
    let size = args.next().ok_or("logical size required")?;
    let shape = args.next().ok_or("explicit shape required")?;
    let mode = match args.next().as_deref() {
        None => Mode::List,
        Some("grid") => Mode::Grid,
        Some("scroll") => Mode::Scroll,
        Some("adaptive") => Mode::Adaptive,
        _ => return Err("unexpected argument".into()),
    };
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    let plan = contract::compile_path(std::path::Path::new(&path))
        .map_err(|e| format!("contract compile refused: {e:?}"))?;
    let viewport = WatchViewport::parse(&size, &shape).map_err(str::to_string)?;
    // In the independent gesture lab only, the native toolkit explicitly
    // dedicates the left/top strips to right/down gestures. No launcher
    // reservation is inferred solely from a device's nominal edge width.
    let region = match std::env::var("EXACT_WATCH_LAB_GESTURE_BOUNDARY") {
        Ok(value) => {
            let boundary = value.parse::<u32>().map_err(|_| "invalid native gesture boundary")?;
            WatchRegion::new(viewport, WatchInsets {
                left: boundary, top: boundary, right: 0, bottom: 0
            }, vec![]).map_err(str::to_string)?
        }
        Err(std::env::VarError::NotPresent) => WatchRegion::unobstructed(viewport),
        Err(_) => return Err("non-UTF8 native gesture boundary".into()),
    };
    let measurement=match std::env::var("EXACT_WATCH_QT_METRICS_EPOCH"){
        Ok(epoch) if !epoch.is_empty() && epoch.len()<=1024=>Some(QtTextState::new(epoch)),
        Ok(_)=>return Err("invalid native Qt typography epoch".into()),
        Err(std::env::VarError::NotPresent)=>None, // explicit headless reference only
        Err(_)=>return Err("invalid native Qt typography epoch".into()),
    };
    let boot=match &measurement {
        Some(state)=>WatchSession::boot_native_banded_measured(plan,"/",calls,(),region,(40,32),Box::new(QtTextMeasure(state.clone()))),
        None=>WatchSession::boot_native_banded(plan,"/",calls,(),region,(40,32)),
    };
    if let Some(state)=&measurement{state.check()?;}
    let mut session=boot.map_err(|e|format!("shared watch boot refused: {e}"))?;
    let strict=strict_epoch_mode();
    if strict{
        if mode!=Mode::Scroll||measurement.is_none()||registry.is_some()||std::env::var("EXACT_WATCH_NATIVE_ADAPTIVE_METRICS_TRIAL").as_deref()!=Ok("1")||std::env::var("EXACT_WATCH_CONTOUR_TRIAL").as_deref()==Ok("1"){
            return Err("strict native epoch trial requires measured stock scroll-only mode, not legacy contour/provider".into());
        }
        session.enable_native_scroll_epoch_trial(std::env::var("EXACT_WATCH_REDUCE_MOTION").as_deref()==Ok("1"))?;
    }
    if std::env::var("EXACT_WATCH_CONTOUR_TRIAL").as_deref()==Ok("1") {
        session.enable_native_contour_trial();
    }
    if std::env::var("EXACT_WATCH_NATIVE_ADAPTIVE_METRICS_TRIAL").as_deref()==Ok("1"){
        if measurement.is_none(){return Err("actual native Qt metric provider required".into());}
        let wire=std::env::var("EXACT_WATCH_NATIVE_ADAPTIVE_METRICS").map_err(|_|"missing native stock adaptive metrics")?;
        if wire.len()>1024{return Err("native stock adaptive metric wire limit".into());}
        let v:serde_json::Value=serde_json::from_str(&wire).map_err(|_|"invalid native stock adaptive metric JSON")?;
        let number=|name:&str|v[name].as_f64().filter(|n|n.is_finite()&&*n>=0.&&*n<=2048.).map(|n|n as f32).ok_or("invalid native stock metric value");
        let pixels=|i:usize|v["viewport"][i].as_u64().and_then(|n|u32::try_from(n).ok()).ok_or("invalid native stock metric viewport");
        session.set_native_stock_adaptive_metrics(exact_asteroid::NativeStockAdaptiveMetrics{
            generation:v["generation"].as_u64().ok_or("invalid native stock metric generation")?,
            viewport:[pixels(0)?,pixels(1)?],row_height:number("row_height")?,label_height:number("label_height")?,icon_height:number("icon_height")?,
        })?;
    }
    match std::env::var("EXACT_WATCH_NATIVE_APPEARANCE").as_deref(){
        Ok("dark")=>session.set_native_dark(true)?,
        Ok("light")=>session.set_native_dark(false)?,
        Err(std::env::VarError::NotPresent)=>{}, // independent headless diagnostic only
        _=>return Err("invalid native appearance".into()),
    }
    let clock=Instant::now();
    let native_clock=clock;
    session.lend_clock(Box::new(move || native_clock.elapsed().as_secs_f64()*1000.))?;
    let mut context=1u64;
    let mut suspended=false;
    let mut queued_motion:Option<(NativeScrollMotion,u64,bool)>=None;
    let initial=if strict{json!({"context":context.to_string(),"cause":"initial"})}else{Value::Null};
    scene(&mut session,mode,&clock,&mut registry,measurement.as_deref(),None,initial)?;
    let mut awaiting_presentation=true;
    loop {
        // Do not hold a stdin lock while applying an action: actual native
        // layout may synchronously request another Qt text receipt.
        let mut line=String::new();
        if io::stdin().read_line(&mut line).map_err(|e|e.to_string())?==0{break;}
        if line.len() > 65536 {
            return Err("command exceeds reference wire bound".into());
        }
        let v: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        if v["type"] == "quit" {
            return Ok(());
        }
        if strict {
            use NativeActionResult::*;
            let kind=v["type"].as_str().ok_or("type required")?;
            let incoming=v["context"].as_str().and_then(canonical_u64);
            let receipt=|tag:&str,status:NativeActionResult,extra:Value|->Result<(),String>{
                let mut result=json!({"type":tag,"status":format!("{status:?}"),"context":v["context"],"token":v["token"],"motion":v["motion"],"sequence":v["sequence"],"request":kind});
                if let Some(fields)=extra.as_object(){for(k,value)in fields{result[k]=value.clone();}}
                emit(result)
            };
            if kind=="context_suspend"{
                if incoming!=Some(context)||suspended{receipt("epoch_rejected",RejectedStale,Value::Null)?;continue;}
                session.retire_native_scroll_context()?;
                queued_motion=None;suspended=true;
                receipt("context_suspended",Applied,Value::Null)?;
                continue;
            }
            if kind=="context_resume"{
                let next=context.checked_add(1).ok_or("strict wire context exhausted")?;
                if !suspended||incoming!=Some(next){receipt("epoch_rejected",RejectedStale,Value::Null)?;continue;}
                context=next;suspended=false;
                receipt("context_resumed",Applied,Value::Null)?;
                scene(&mut session,mode,&clock,&mut registry,measurement.as_deref(),None,json!({"context":context.to_string(),"cause":"resume"}))?;
                continue;
            }
            if suspended||incoming!=Some(context){
                receipt("epoch_rejected",RejectedStale,Value::Null)?;
                continue;
            }
            let parsed=v["token"].as_str().and_then(parse_epoch_token);
            let motion=v["motion"].as_str().and_then(parse_motion_token);
            let sequence=v["sequence"].as_str().and_then(canonical_u64);
            match kind{
                "ack"=>{
                    if let Some(p)=parsed{
                        match session.acknowledge_native_scroll_epoch(p){
                            Ok(())=>receipt("acked",Applied,Value::Null)?,
                            Err(error) if error=="stale native scroll presentation epoch"=>receipt("epoch_rejected",RejectedStale,Value::Null)?,
                            Err(error)=>return Err(error),
                        }
                    }else{receipt("epoch_rejected",RejectedStale,Value::Null)?;}
                },
                "motion_begin"=>{
                    let origin=match v["origin"].as_str(){
                        Some("touch")=>v["x"].as_f64().zip(v["y"].as_f64()).map(|(x,y)|NativeScrollOrigin::Touch{x,y}),
                        Some("indirect")=>Some(NativeScrollOrigin::Indirect),
                        _=>None,
                    };
                    let accepted=parsed.zip(origin).and_then(|(p,o)|session.begin_native_scroll_motion(p,o).ok());
                    if let Some(m)=accepted{
                        queued_motion=None;
                        receipt("motion_began",Applied,json!({"motion":motion_token(m)}))?;
                    }else{receipt("motion_began",RejectedStale,Value::Null)?;}
                },
                "motion_sample"|"motion_end"=>{
                    let final_sample=kind=="motion_end";
                    let status=if let Some((m,(n,offset)))=motion.zip(sequence.zip(v["offset"].as_f64())){
                        let status=if final_sample{session.end_native_scroll_motion(m,n,offset)}
                            else{session.sample_native_scroll_motion(m,n,offset)};
                        if status==Applied{queued_motion=Some((m,n,final_sample));}
                        status
                    }else{RejectedStale};
                    receipt("motion_queued",status,Value::Null)?;
                },
                "motion_drain"=>{
                    if let Some((m,n,final_sample))=queued_motion.filter(|(m,n,_)|Some(*m)==motion&&Some(*n)==sequence){
                        queued_motion=None;
                        match session.drain_native_scroll_motion(m){
                            Ok(Some(frame))=>{
                                receipt("motion_drained",Applied,json!({"frame":true}))?;
                                scene(&mut session,mode,&clock,&mut registry,measurement.as_deref(),Some(frame),json!({
                                    "context":context.to_string(),"cause":"motion","motion":motion_token(m),"sequence":n.to_string(),"final":final_sample}))?;
                            },
                            Ok(None)=>receipt("motion_drained",NoChange,json!({"frame":false}))?,
                            Err(error)=>return Err(error),
                        }
                    }else{receipt("motion_drained",RejectedStale,json!({"frame":false}))?;}
                },
                "motion_cancel"=>{
                    let status=if let Some(m)=motion{session.cancel_native_scroll_motion(m)?}else{RejectedStale};
                    receipt("motion_cancelled",status,Value::Null)?;
                    if status==Applied{
                        queued_motion=None;
                        scene(&mut session,mode,&clock,&mut registry,measurement.as_deref(),None,json!({
                            "context":context.to_string(),"cause":"cancel","motion":v["motion"]}))?;
                    }
                },
                "press"|"toggle"=>{
                    let node=v["node"].as_u64().and_then(|n|u32::try_from(n).ok());
                    let generation=v["generation"].as_u64().and_then(|n|u32::try_from(n).ok());
                    let request=if kind=="press"{Some(NativeActionRequest::Press)}
                        else{v["checked"].as_bool().map(NativeActionRequest::SetToggle)};
                    let status=if let Some((p,((node,generation),request)))=parsed.zip(node.zip(generation).zip(request)){
                        session.native_scroll_epoch_action(p,NativeActionTarget{scene:p.scene,node,generation},request)?
                    }else{RejectedStale};
                    receipt("result",status,Value::Null)?;
                    if status==Applied{scene(&mut session,mode,&clock,&mut registry,measurement.as_deref(),None,json!({"context":context.to_string(),"cause":"action"}))?;}
                },
                "back"=>{
                    let status=if let Some(p)=parsed{session.native_scroll_epoch_back(p)?}else{RejectedStale};
                    receipt("result",status,Value::Null)?;
                    if status==Applied{scene(&mut session,mode,&clock,&mut registry,measurement.as_deref(),None,json!({"context":context.to_string(),"cause":"action"}))?;}
                },
                _=>receipt("epoch_rejected",RejectedStale,Value::Null)?,
            }
            continue;
        }
        let token = NativeSceneIdentity::from_token(v["token"].as_str().ok_or("token required")?)
            .ok_or("invalid scene token")?;
        match v["type"].as_str() {
            Some("ack") => {
                #[cfg(all(feature="native-views",exact_native))]
                if let Some(r)=registry.as_mut(){
                    let mounted=v["mounts"].as_array().ok_or("missing native toolkit receipts")?.iter()
                        .map(|v|Ok::<_,&str>((u32::try_from(v["node"].as_u64().ok_or("missing node")?).map_err(|_|"invalid node")?,
                            u32::try_from(v["generation"].as_u64().ok_or("missing generation")?).map_err(|_|"invalid generation")?)))
                        .collect::<Result<Vec<_>,_>>()?;
                    session.acknowledge_native_views(r,token,&mounted)?;
                }else{session.acknowledge_native_list(token)?;}
                #[cfg(not(all(feature="native-views",exact_native)))]
                session.acknowledge_native_list(token)?;
                awaiting_presentation=false;
                emit(json!({"type":"acked","token":token.token()}))?;
            }
            #[cfg(all(feature="native-views",exact_native))]
            Some("view")=>{
                let r=registry.as_ref().ok_or("native view registry unavailable")?;
                let node=u32::try_from(v["node"].as_u64().ok_or("missing node")?).map_err(|_|"invalid node")?;
                let generation=u32::try_from(v["generation"].as_u64().ok_or("missing generation")?).map_err(|_|"invalid generation")?;
                let result=session.native_view_event(r,NativeActionTarget{scene:token,node,generation},
                    v["event"].as_str().ok_or("missing event")?,v["args"].as_array().ok_or("missing args")?.clone())?;
                emit(json!({"type":"result","status":format!("{result:?}")}))?;
                if result==NativeActionResult::Applied{scene(&mut session,mode,&clock,&mut registry,measurement.as_deref(),None,Value::Null)?;awaiting_presentation=true;}
            }
            Some("press" | "toggle") => {
                let node = u32::try_from(v["node"].as_u64().ok_or("node required")?)
                    .map_err(|_| "invalid node")?;
                let generation =
                    u32::try_from(v["generation"].as_u64().ok_or("generation required")?)
                        .map_err(|_| "invalid generation")?;
                let request = if v["type"] == "press" {
                    NativeActionRequest::Press
                } else {
                    NativeActionRequest::SetToggle(
                        v["checked"].as_bool().ok_or("checked required")?,
                    )
                };
                let result = session.native_action(
                    NativeActionTarget {
                        scene: token,
                        node,
                        generation,
                    },
                    request,
                )?;
                emit(json!({"type":"result","status":format!("{result:?}")}))?;
                if result == NativeActionResult::Applied {
                    scene(&mut session, mode, &clock,&mut registry,measurement.as_deref(),None,Value::Null)?;
                    awaiting_presentation=true;
                }
            }
            Some("swipe") => {
                let node=u32::try_from(v["node"].as_u64().ok_or("gesture node required")?).map_err(|_|"invalid gesture node")?;
                let generation=u32::try_from(v["generation"].as_u64().ok_or("gesture generation required")?).map_err(|_|"invalid gesture generation")?;
                let points=v["points"].as_array().ok_or("gesture points required")?;
                if points.len()>128 { return Err("gesture wire limit exceeded".into()); }
                let points=points.iter().map(|p|Ok::<_,String>(NativeSwipePoint{
                    x:p["x"].as_f64().ok_or("invalid pointer x")?,
                    y:p["y"].as_f64().ok_or("invalid pointer y")?,
                    ms:p["ms"].as_f64().ok_or("invalid pointer time")?,
                })).collect::<Result<Vec<_>,_>>()?;
                let result=session.native_swipe(token,node,generation,&points)?;
                emit(json!({"type":"gesture_result","status":format!("{result:?}")}))?;
                if matches!(result,NativeActionResult::Applied|NativeActionResult::NoChange){
                    scene(&mut session,mode,&clock,&mut registry,measurement.as_deref(),None,Value::Null)?;
                    awaiting_presentation=true;
                }
            }
            Some("scroll") => {
                let node=u32::try_from(v["node"].as_u64().ok_or("scroll node required")?).map_err(|_|"invalid scroll node")?;
                let generation=u32::try_from(v["generation"].as_u64().ok_or("scroll generation required")?).map_err(|_|"invalid scroll generation")?;
                let offset=v["offset"].as_f64().ok_or("scroll offset required")?;
                // Optional profiling receipt for an independently measured
                // native contour benchmark. No timing changes or new app state.
                let profile=v["profile_id"].as_u64().filter(|id|*id>0&&*id<=256);
                let started=profile.map(|_|Instant::now());
                let result=session.native_scroll(token,node,generation,offset)?;
                let turn_us=started.map(|t|t.elapsed().as_micros() as u64);
                emit(json!({"type":"scroll_result","status":format!("{result:?}"),"offset":offset,"profile_id":profile,"turn_us":turn_us}))?;
                if matches!(result,NativeActionResult::Applied|NativeActionResult::NoChange){
                    let stage_started=profile.map(|_|Instant::now());
                    scene(&mut session,mode,&clock,&mut registry,measurement.as_deref(),None,Value::Null)?;
                    awaiting_presentation=true;
                    if let (Some(id),Some(t))=(profile,stage_started){
                        emit(json!({"type":"contour_profile","profile_id":id,"stage_us":t.elapsed().as_micros() as u64}))?;
                    }
                }
            }
            Some("wake") => {
                if awaiting_presentation || session.native_actions().scene != token {
                    return Err("native clock wake before exact frame acknowledgement".into());
                }
                let now = clock.elapsed().as_secs_f64()*1000.;
                session.wake(now)?;
                emit(json!({"type":"clock","monotonic_ms":now}))?;
                scene(&mut session, mode, &clock,&mut registry,measurement.as_deref(),None,Value::Null)?;
                awaiting_presentation=true;
            }
            _ => return Err("unknown command".into()),
        }
    }
    Ok(())
}
/// Entry point for an independently linked application's real data-call
/// provider. The reference runner keeps exactly the same native protocol.
pub fn main_with_calls<C:Calls>(calls:C) {
    if let Err(e) = run(calls,None) {
        let _ = emit(json!({"type":"error","message":e}));
        std::process::exit(1)
    }
}

/// Explicit app-owned provider registration for the same adaptive protocol.
#[cfg(all(feature="native-views",exact_native))]
pub fn main_with_calls_and_native_views<C:Calls>(calls:C,registry:NativeViewRegistry){
    if let Err(e)=run(calls,Some(registry)){
        let _=emit(json!({"type":"error","message":e}));
        std::process::exit(1)
    }
}
fn main() {
    main_with_calls(())
}

#[cfg(test)]
mod epoch_wire_tests {
    use super::*;
    #[test]
    fn native_wire_epoch_and_motion_are_lossless_and_canonical(){
        let p=NativeScrollPresentation{scene:NativeSceneIdentity{session:u64::MAX,generation:u32::MAX,revision:u64::MAX,overlay_serial:u64::MAX},epoch:u64::MAX,port_node:u32::MAX,port_generation:u32::MAX};
        let m=NativeScrollMotion{origin:p,generation:u64::MAX};
        assert_eq!(parse_epoch_token(&epoch_token(p)),Some(p));
        assert_eq!(parse_motion_token(&motion_token(m)),Some(m));
        for bad in ["0","01","+1","1.0","18446744073709551616"]{assert_eq!(canonical_u64(bad),None);}
        assert!(parse_epoch_token(&format!("{}|01|3|1",p.scene.token())).is_none());
        assert!(parse_motion_token(&format!("{}|0",epoch_token(p))).is_none());
        assert!(parse_epoch_token(&motion_token(m)).is_none());
    }
}
