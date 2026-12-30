//! Titles declared by the root or by navigation routes.
use exact_core_plan::vocab::{NodeType, PropId};
use exact_plan::{ArmsId, BindingKind, NodesId, NodesRow, Plan, RegionKind};

fn bound(plan: &Plan, node: &NodesRow, prop: PropId) -> bool {
    node.bindings.iter().any(|id| {
        let b = plan.binding(id);
        b.kind == BindingKind::Prop && b.id == prop as u16
    })
}

/// The nearest view declaring navigation that owns this node.
fn owner(plan: &Plan, node: &NodesRow) -> Option<NodesId> {
    let mut at = exact_core_plan::enclosing_row(plan, node);
    for _ in 0..=plan.nodes.len() {
        let id = at?;
        let n = plan.node(id);
        if bound(plan, &n, PropId::NavigationKey) {
            return (n.node_type == NodeType::View as u8).then_some(id);
        }
        at = exact_core_plan::enclosing_row(plan, &n);
    }
    None
}

/// Arms between a route owner and its head.
fn within(plan: &Plan, node: &NodesRow, owner: NodesId) -> Vec<ArmsId> {
    let mut out = Vec::new();
    let (mut parent, mut arm) = (node.parent, node.arm);
    for _ in 0..=plan.nodes.len() + plan.regions.len() {
        if let Some(a) = arm {
            out.push(a);
        }
        if parent == Some(owner) {
            break;
        }
        if let Some(id) = parent {
            let n = plan.node(id);
            (parent, arm) = (n.parent, n.arm);
        } else if let Some(a) = arm {
            let r = plan.region(plan.arm(a).region);
            (parent, arm) = (r.parent, r.arm);
        } else {
            break;
        }
    }
    out
}

/// Admit a root default title or a title owned by a navigation route.
pub(crate) fn admit(plan: &Plan, node: &NodesRow, root: &mut bool) -> Result<(), String> {
    let error = || {
        "put one permanent head with only a title under the root view, or a title-only head in a navigation route"
            .to_string()
    };
    let title = node.bindings.len == 1 && bound(plan, node, PropId::HeadTitle);
    let permanent = node.arm.is_none()
        && node.parent.is_some_and(|id| {
            let parent = plan.node(id);
            parent.parent.is_none()
                && parent.arm.is_none()
                && parent.node_type == NodeType::View as u8
        });
    if !title {
        return Err(error());
    }
    if permanent {
        if *root {
            return Err(error());
        }
        *root = true;
        return Ok(());
    }
    owner(plan, node).ok_or_else(error)?;
    Ok(())
}

/// Refuse declarations in one route instance that are unconditionally simultaneous.
pub(crate) fn conflicts(plan: &Plan) -> Result<(), String> {
    let mut heads = Vec::new();
    for node in plan.nodes.iter() {
        if node.node_type != NodeType::Head as u8 {
            continue;
        }
        let permanent = node.arm.is_none()
            && node.parent.is_some_and(|id| {
                let p = plan.node(id);
                p.parent.is_none() && p.arm.is_none()
            });
        if permanent {
            continue;
        }
        if let Some(o) = owner(plan, &node) {
            let arms = within(plan, &node, o);
            heads.push((o, arms));
        }
    }
    for (i, (a, aa)) in heads.iter().enumerate() {
        for (b, bb) in &heads[i + 1..] {
            let optional = aa
                .iter()
                .chain(bb)
                .any(|&arm| plan.region(plan.arm(arm).region).kind != RegionKind::Each);
            // Optional conflicts are rejected against the live scene.
            if a == b && !optional {
                return Err("navigation route has simultaneous conflicting head titles".into());
            }
        }
    }
    Ok(())
}
