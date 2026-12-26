//! Independent actual native child fixture transport, not Wawona compositor.
use exact_asteroid::*;
use serde_json::{json,Value};
use std::io::{self,BufRead,Write};
use std::path::Path;
fn emit(value:Value)->Result<(),String>{
    let mut stdout=io::stdout().lock();
    writeln!(stdout,"{value}").and_then(|_|stdout.flush()).map_err(|e|e.to_string())
}
fn present<C:Calls,H:Http>(s:&mut WatchSession<C,H>,registry:&mut NativeViewRegistry)->Result<(),String>{
    let (model,rects,_,_)=s.stage_native_grid_with_views(registry)?;
    let mounts=registry.pending_mounts(model.scene)?;
    let rows=model.items.iter().zip(rects).map(|(r,rect)|{
        let geom=json!([rect.x,rect.y,rect.w,rect.h]);
        Ok(match r{
            NativeListItem::Text{node,label}=>json!({"kind":"text","node":node,"label":label,"rect":geom,"font_size":16,"ink":"#ffffffff","alignment":2}),
            NativeListItem::Action(a) if a.kind==NativeActionKind::Command=>json!({"kind":"command","node":a.target.node,"generation":a.target.generation,"label":a.label,"enabled":a.enabled,"rect":geom,"caption":a.label}),
            NativeListItem::Action(a)=>{
                let mount=mounts.iter().find(|m|m.binding.target==a.target).ok_or("missing admitted view")?;
                json!({"kind":"native-view","node":a.target.node,"generation":a.target.generation,"label":a.label,"enabled":a.enabled,"rect":geom,
                    "package":mount.binding.package,"tag":mount.binding.tag,"props":mount.binding.props})
            }
            _=>return Err("unsupported native view fixture content".into()),
        })
    }).collect::<Result<Vec<_>,String>>()?;
    emit(json!({"type":"scene","token":model.scene.token(),"route":model.route,"grid":true,"rows":rows}))
}
fn run()->Result<(),String>{
    let args=std::env::args().skip(1).collect::<Vec<_>>();
    if args.len()!=4 || args[3]!="grid"{return Err("native view fixture requires path,size,shape,grid".into());}
    let plan=contract::compile_path(Path::new(&args[0])).map_err(|e|format!("{e:?}"))?;
    let mut registry=NativeViewRegistry::default();
    // Explicit fixture provider registration, not arbitrary plan providers.
    if std::env::var_os("EXACT_VIEW_FIXTURE_DISABLE_PROVIDER").is_none(){
        registry.register("local/watch","local-s5-watch-watch-status")?;
    }
    let region=WatchRegion::unobstructed(WatchViewport::parse(&args[1],&args[2]).map_err(str::to_owned)?);
    let mut session=WatchSession::boot_safe(plan,"/",(),(),region,(40,32))?;
    if std::env::var("EXACT_WATCH_NATIVE_APPEARANCE").as_deref()==Ok("dark"){session.set_native_dark(true)?;}
    present(&mut session,&mut registry)?;
    for line in io::stdin().lock().lines(){
        let line=line.map_err(|e|e.to_string())?;
        if line.len()>65536{return Err("view command exceeds bound".into());}
        let message:Value=serde_json::from_str(&line).map_err(|e|e.to_string())?;
        if message["type"]=="quit"{return Ok(());}
        let scene=NativeSceneIdentity::from_token(message["token"].as_str().ok_or("missing token")?).ok_or("bad token")?;
        let number=|v:&Value|u32::try_from(v.as_u64().ok_or("missing identity")?).map_err(|_|"invalid identity");
        if message["type"]=="ack"{
            let mounted=message["mounts"].as_array().ok_or("missing native toolkit receipts")?
                .iter().map(|v|Ok::<_,&str>((number(&v["node"])?,number(&v["generation"])?))).collect::<Result<Vec<_>,_>>()?;
            session.acknowledge_native_views(&mut registry,scene,&mounted)?;
            emit(json!({"type":"acked","token":scene.token()}))?;
            continue;
        }
        let target=NativeActionTarget{scene,node:number(&message["node"])?,generation:number(&message["generation"])?};
        let result=match message["type"].as_str(){
            Some("press")=>session.native_action(target,NativeActionRequest::Press)?,
            Some("view")=>session.native_view_event(&registry,target,message["event"].as_str().ok_or("missing event")?,
                message["args"].as_array().ok_or("missing arguments")?.clone())?,
            _=>return Err("unsupported native view command".into())
        };
        emit(json!({"type":"result","status":format!("{result:?}")}))?;
        if result==NativeActionResult::Applied{present(&mut session,&mut registry)?;}
    }
    Ok(())
}
fn main(){
    if let Err(error)=run(){let _=emit(json!({"type":"error","message":error}));std::process::exit(1);}
}
