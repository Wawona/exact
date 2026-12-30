// Local diagnostic only; no Wawona product code is modified.
#![cfg(feature = "apps")]
use exact_core_plan::vocab::{NodeType, PropId};
use exact_windows_form::AppPlan;
use std::{collections::BTreeMap, path::PathBuf};

#[test]
fn actual_product_admission_audit() {
    let path=PathBuf::from(std::env::var("PRODUCT_CONTRACT").expect("PRODUCT_CONTRACT"));
    let (plan,map)=contract::compile_path_mapped(&path).expect("compile actual Wawona Contract with imports");
    eprintln!("SOURCE={}",path.display());
    eprintln!("PLAN nodes={} component_defs={} component_uses={} surfaces={} sources={} resources={} modules={} fetches={} timers={} sequences={} slots={} persisted_slots={} actions={} derives={} regions={} routes={} handlers={}",
        plan.nodes.len(),plan.component_defs.len(),plan.component_uses.len(),plan.surfaces.len(),plan.sources.len(),plan.resources.len(),plan.modules.len(),plan.fetches.len(),plan.timers.len(),plan.sequences.len(),plan.slots.len(),plan.slots.iter().filter(|s|s.persist).count(),plan.actions.len(),plan.derives.len(),plan.regions.len(),plan.routes.len(),plan.handlers.len());
    let mut nodes=BTreeMap::new();
    for n in plan.nodes.iter(){*nodes.entry(format!("{:?}",NodeType::from_wire(n.node_type))).or_insert(0usize)+=1;}
    eprintln!("NODE_TYPES={nodes:?}");
    let mut props=BTreeMap::new();
    for b in plan.bindings.iter(){if b.kind==exact_plan::BindingKind::Prop{*props.entry(format!("{:?}",PropId::from_wire(b.id))).or_insert(0usize)+=1;}}
    eprintln!("PROPS={props:?}");
    let mut regions=BTreeMap::new();
    for r in plan.regions.iter(){*regions.entry(format!("{:?}",r.kind)).or_insert(0usize)+=1;}
    eprintln!("REGIONS={regions:?}");
    let mut event_types=BTreeMap::new();
    for h in plan.handlers.iter(){*event_types.entry(format!("{:?}",h.event)).or_insert(0usize)+=1;}
    eprintln!("EVENTS={event_types:?}");
    match contract::check_plan_target(&plan,"windows",Some(&map),&path){
        Ok(())=>eprintln!("TARGET_CHECK=pass"),
        Err(errors)=>{eprintln!("TARGET_CHECK=refused count={}",errors.len());for e in errors.iter().take(12){eprintln!("TARGET_REFUSAL={e:?}");}}
    }
    match AppPlan::decode(&plan.encode(),"/"){
        Ok(_) => panic!("unexpected product admission; investigate before any launch"),
        Err(e)=>eprintln!("ACTUAL_WINDOWS_FORM_ADMISSION_REFUSAL={e}"),
    }
}
