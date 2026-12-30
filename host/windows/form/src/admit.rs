//! A field owns its value while mounted. Check every branch before launch.
use super::navigation::KeyMode;
use exact_core_plan::{
    direct,
    vocab::{NodeType, PropId, StyleId},
    Links, StyleColumn,
};
use exact_plan::{BindingKind, EventKind, NodesRow, Opcode, Plan};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const LINKS: Links = Links {
    data: None,
    fetches: None,
    regions: if cfg!(feature = "apps") {
        exact_core_link::dynamic(StyleColumn::Neutral).regions
    } else {
        None
    },
    routes: if cfg!(feature = "apps") {
        Some(exact_core_plan::ROUTES)
    } else {
        None
    },
    ..exact_core_link::dynamic(StyleColumn::Neutral)
};

pub(super) use exact_windows::field::admit::check_input;
use exact_windows::field::admit::{check_writers, field_slot};

pub enum AppPlan {
    Display(exact_windows::Program),
    Form(Box<FormPlan>),
}

impl AppPlan {
    pub fn decode(bytes: &[u8], url: &str) -> Result<Self, String> {
        let plan = decode_plan(bytes)?;
        // Inspect inactive branches too. A rejected form cannot fall
        // through to a display with no editor.
        if plan
            .nodes
            .iter()
            .any(|node| node.node_type == NodeType::TextInput as u8)
        {
            FormPlan::admit(plan, Entry::App(url)).map(|form| Self::Form(Box::new(form)))
        } else {
            exact_windows::Program::admit(plan, url).map(Self::Display)
        }
    }
}

fn decode_plan(bytes: &[u8]) -> Result<Plan, String> {
    Plan::decode_admitted::<{ LINKS.admitted_tables_mask() }>(bytes)
        .map_err(|e| format!("rebuild with contract build --target windows: {e:?}"))
}

enum Entry<'a> {
    Profile,
    Fixed,
    App(&'a str),
}

pub struct FormPlan {
    pub(super) url: Option<String>,
    pub(super) plan: Plan,
    pub(super) fields: usize,
    pub(super) buttons: usize,
    pub(super) computed_inputs: Vec<String>,
    pub(super) keyed_navigation: BTreeMap<String, KeyMode>,
    pub(super) keyed_lists: BTreeSet<String>,
    pub(super) views: usize,
    pub(super) bound: bool,
}

impl FormPlan {
    pub fn profile() -> Result<Self, String> {
        Self::admit(
            decode_plan(include_bytes!(concat!(env!("OUT_DIR"), "/profile.plan")))?,
            Entry::Profile,
        )
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        Self::admit(decode_plan(bytes)?, Entry::Fixed)
    }

    pub fn routed(&self) -> bool {
        self.url.is_some()
    }

    #[cfg(feature = "documents")]
    pub fn uses_markdown(&self) -> bool {
        self.plan
            .bindings
            .iter()
            .any(|binding| binding.kind == BindingKind::Prop && binding.id == PropId::Markup as u16)
    }

    fn admit(plan: Plan, entry: Entry<'_>) -> Result<Self, String> {
        if !plan.component_uses.is_empty() || !plan.surfaces.is_empty() {
            return Err("use a form without embedded components".into());
        }
        let mut keyed_navigation = BTreeMap::new();
        let mut keyed_lists = BTreeSet::new();
        if !plan.regions.is_empty() {
            if !cfg!(feature = "apps") || !matches!(entry, Entry::App(_)) {
                return Err("use a fixed form or enable apps for conditional regions".into());
            }
            for region in plan.regions.iter() {
                match region.kind {
                    exact_plan::RegionKind::When => (),
                    exact_plan::RegionKind::Each => {
                        if keyed_options(&plan, region).is_none() {
                            if route_carrier(&plan, region) {
                                continue;
                            }
                            if let Some(owner) = keyed_rows(&plan, region) {
                                let label = literal_label(&plan, plan.node(owner))
                                    .ok_or("give each keyed list a constant accessible label")?;
                                if !keyed_lists.insert(label.to_owned())
                                    || plan
                                        .nodes
                                        .iter()
                                        .filter(|n| {
                                            role(&plan, *n) == Some("list")
                                                && literal_label(&plan, *n) == Some(label)
                                        })
                                        .count()
                                        != 1
                                {
                                    return Err(
                                        "give each keyed list a distinct accessible label".into()
                                    );
                                }
                                continue;
                            }
                            return Err(
                                "form regions support only if/else, direct keyed listbox options, keyed list rows, and typed tab or stack carriers"
                                    .into(),
                            );
                        }
                        let (mode, owner) = keyed_options(&plan, region).unwrap();
                        let label = literal_label(&plan, plan.node(owner))
                            .ok_or("give each keyed listbox a constant accessible label")?;
                        if keyed_navigation.insert(label.to_owned(), mode).is_some()
                            || plan
                                .nodes
                                .iter()
                                .filter(|n| {
                                    role(&plan, *n) == Some("listbox")
                                        && literal_label(&plan, *n) == Some(label)
                                })
                                .count()
                                != 1
                        {
                            return Err(
                                "give each keyed listbox a distinct accessible label".into()
                            );
                        }
                    }
                    _ => {
                        return Err(
                            "form regions support only if/else and direct keyed listbox options"
                                .into(),
                        )
                    }
                }
            }
        }
        let embedded = matches!(entry, Entry::Profile);
        // Only a native scene marks which tab stack is presented. Elsewhere the scene
        // covers entries in one order across every tab, so the mounted controls and
        // the host's selected-tab staging would disagree.
        if !cfg!(exact_native) && plan.routes.iter().any(|r| r.tab) {
            return Err(
                "tabbed routes need the native scene selection (--cfg exact_native)".into(),
            );
        }
        let url = match entry {
            Entry::App(url) if cfg!(feature = "apps") && plan.router.is_some() => Some(url.into()),
            _ if plan.router.is_some() || !plan.routes.is_empty() => {
                return Err("open a routed form with the apps feature".into());
            }
            Entry::App(url) if url != "/" => {
                return Err("a Windows form without routes opens only at /".into())
            }
            _ => None,
        };
        if !plan.sources.is_empty()
            || !plan.resources.is_empty()
            || !plan.fetches.is_empty()
            || !plan.modules.is_empty()
            || !plan.timers.is_empty()
            || !plan.sequences.is_empty()
            || plan.slots.iter().any(|s| s.persist)
            || exact_core_plan::any_command(&plan, |_, _| true)
        {
            return Err("use local state without services, commands, timers or persistence".into());
        }
        let mut slots = BTreeSet::new();
        let mut actions = BTreeSet::new();
        let mut fields = 0;
        let mut buttons = 0;
        let mut captions = BTreeSet::new();
        let mut option_icons = BTreeSet::new();
        let mut computed_inputs = Vec::new();
        let mut views = 0;
        for (index, node) in plan.nodes.iter().enumerate() {
            if node.node_type == NodeType::NativeView as u8 {
                native_view(&plan, exact_plan::NodesId(index as u32), node)?;
                views += 1;
                continue;
            }
            if node.node_type == NodeType::TextInput as u8 {
                fields += 1;
            }
            if let Some(parent) = node.parent.filter(|&p| is_action(&plan, plan.node(p))) {
                if role(&plan, plan.node(parent)) == Some("option") && option_icon(&plan, node) {
                    if !option_icons.insert(parent) {
                        return Err("give each native option at most one portable icon".into());
                    }
                } else if !captions.insert(parent)
                    || !plain_caption(
                        &plan,
                        node,
                        keyed_option(&plan, plan.node(parent))
                            .or_else(|| keyed_row(&plan, plan.node(parent))),
                    )
                {
                    return Err("give each button one constant text caption".into());
                }
            } else if is_action(&plan, node) && !embedded {
                actions.insert(button_action(&plan, node)?);
                buttons += 1;
            } else if let Some(slot) = field_slot(
                &plan,
                node,
                embedded,
                cfg!(feature = "markdown"),
                &mut actions,
                &mut computed_inputs,
            )? {
                if !slots.insert(slot) {
                    return Err("use a distinct state slot for each field".into());
                }
            }
        }
        if fields == 0 {
            return Err("include an input or textarea in the form".into());
        }
        if captions.len() != buttons {
            return Err("give each button one constant text caption".into());
        }
        // An earlier action can write the slot of a later field.
        check_writers(&plan, actions, &slots)?;
        LINKS.admit_selected::<false>(&plan)?.require_supported()?;
        let bound = views == 0 && plan.views.is_empty();
        Ok(Self {
            url,
            plan,
            fields,
            buttons,
            computed_inputs,
            keyed_navigation,
            keyed_lists,
            views,
            bound,
        })
    }

    /// Bind the native views this plan uses to the providers compiled into the
    /// presenter. A plan with an unbound, stale or mismatched provider is refused
    /// here, before the form opens.
    pub fn bind_views(
        &mut self,
        package: Option<&crate::views::Package>,
    ) -> Result<crate::views::Registry, String> {
        let registry = crate::views::Registry::bind(&self.plan, package)?;
        self.bound = true;
        Ok(registry)
    }

    pub fn uses_views(&self) -> bool {
        self.views > 0
    }
}

/// A native view is a leaf a local package's Windows provider serves.
fn native_view(plan: &Plan, id: exact_plan::NodesId, node: NodesRow) -> Result<(), String> {
    let tag = crate::views::admit_node(plan, id, &node)?;
    if node.parent.is_some_and(|p| is_action(plan, plan.node(p))) {
        return Err(format!("keep {tag} a leaf outside buttons on Windows"));
    }
    Ok(())
}

fn ops(code: &[u8]) -> Option<Vec<(Opcode, u64)>> {
    let mut out = Vec::new();
    for op in exact_plan::bytecode::instructions(code) {
        let op = op.ok()?;
        out.push((op.op, op.args[0]));
    }
    Some(out)
}

fn record_field(
    plan: &Plan,
    ty: exact_plan::TypesId,
    name: &str,
) -> Option<(u16, exact_plan::TypesId)> {
    let row = plan.type_(ty);
    if row.kind != exact_plan::TypeKind::Record {
        return None;
    }
    row.fields.iter().enumerate().find_map(|(index, id)| {
        let field = &plan.fields[id.0 as usize];
        (plan.str(field.name) == name).then_some((index as u16, field.ty))
    })
}

fn router_types(
    plan: &Plan,
) -> Option<(
    exact_plan::SlotsId,
    exact_plan::TypesId,
    exact_plan::TypesId,
)> {
    let router = plan.router?;
    let slot = plan.slot(router);
    let router_ty = plan.type_(slot.ty);
    if router_ty.kind != exact_plan::TypeKind::Record || plan.str(router_ty.name) != "Router" {
        return None;
    }
    let (_, tabs_list) = record_field(plan, slot.ty, "tabs")?;
    let tabs = plan.type_(tabs_list);
    if tabs.kind != exact_plan::TypeKind::List {
        return None;
    }
    let tab_ty = tabs.elem?;
    let tab = plan.type_(tab_ty);
    if tab.kind != exact_plan::TypeKind::Record || plan.str(tab.name) != "Tab" {
        return None;
    }
    let (_, stack_list) = record_field(plan, tab_ty, "stack")?;
    let stack = plan.type_(stack_list);
    if stack.kind != exact_plan::TypeKind::List {
        return None;
    }
    let entry_ty = stack.elem?;
    let entry = plan.type_(entry_ty);
    if entry.kind != exact_plan::TypeKind::Record || plan.str(entry.name) != "Entry" {
        return None;
    }
    Some((router, tab_ty, entry_ty))
}

fn is_tabs_carrier(plan: &Plan, region: &exact_plan::RegionsRow) -> bool {
    let Some((router, tab_ty, _)) = router_types(plan) else {
        return false;
    };
    let Some((tabs_field, _)) = record_field(plan, plan.slot(router).ty, "tabs") else {
        return false;
    };
    let Some((name_field, _)) = record_field(plan, tab_ty, "name") else {
        return false;
    };
    if region.kind != exact_plan::RegionKind::Each || region.arms.len != 1 || region.arm.is_some() {
        return false;
    }
    let subject = ops(plan.code(region.subject));
    let key = ops(plan.code(region.key));
    let subject_ok = subject.as_deref()
        == Some(&[
            (Opcode::LoadSlot, router.0 as u64),
            (Opcode::Field, tabs_field as u64),
            (Opcode::Return, 0),
        ]);
    let key_ok = key.as_deref()
        == Some(&[
            (Opcode::LoadItem, 0),
            (Opcode::Field, name_field as u64),
            (Opcode::Return, 0),
        ]);
    if !subject_ok || !key_ok {
        return false;
    }
    let Some(arm) = region.arms.iter().next() else {
        return false;
    };
    let mut roots = plan
        .nodes
        .iter()
        .filter(|n| n.arm == Some(arm) && n.parent.is_none());
    let Some(root) = roots.next() else {
        return false;
    };
    roots.next().is_none() && role(plan, root) == Some("tabpanel")
}

fn enclosing_region<'a>(
    plan: &'a Plan,
    region: &exact_plan::RegionsRow,
) -> Option<&'a exact_plan::RegionsRow> {
    let arm = region.arm?;
    Some(plan.region(plan.arm(arm).region))
}

fn inside_tabs_carrier(plan: &Plan, region: &exact_plan::RegionsRow) -> bool {
    let mut current = enclosing_region(plan, region);
    while let Some(parent) = current {
        if is_tabs_carrier(plan, parent) {
            return true;
        }
        current = enclosing_region(plan, parent);
    }
    false
}

fn is_stack_carrier(plan: &Plan, region: &exact_plan::RegionsRow) -> bool {
    let Some((_, tab_ty, entry_ty)) = router_types(plan) else {
        return false;
    };
    let Some((stack_field, _)) = record_field(plan, tab_ty, "stack") else {
        return false;
    };
    let Some((id_field, _)) = record_field(plan, entry_ty, "id") else {
        return false;
    };
    if region.kind != exact_plan::RegionKind::Each || region.arms.len != 1 {
        return false;
    }
    let subject = ops(plan.code(region.subject));
    let key = ops(plan.code(region.key));
    let subject_ok = matches!(subject.as_deref(), Some([
        (Opcode::LoadItem, _),
        (Opcode::Field, field),
        (Opcode::Return, 0),
    ]) if *field == stack_field as u64);
    let key_ok = key.as_deref()
        == Some(&[
            (Opcode::LoadItem, 0),
            (Opcode::Field, id_field as u64),
            (Opcode::Return, 0),
        ]);
    subject_ok && key_ok && inside_tabs_carrier(plan, region)
}

fn route_carrier(plan: &Plan, region: &exact_plan::RegionsRow) -> bool {
    plan.routes.iter().any(|route| route.tab)
        && (is_tabs_carrier(plan, region) || is_stack_carrier(plan, region))
}

// The repeated item is either a scalar string or a record with a
// direct string key field. For records the plan explicitly carries the
// same field in the option id and action argument; user-facing captions
// may differ. The shared engine still owns identity and action dispatch.
fn direct_item(code: &[u8]) -> bool {
    code == [Opcode::LoadItem as u8, 0, 0, Opcode::Return as u8]
}

fn item_field(code: &[u8]) -> bool {
    matches!(code, [load, 0, 0, field, _, _, ret]
        if *load == Opcode::LoadItem as u8 && *field == Opcode::Field as u8
            && *ret == Opcode::Return as u8)
}

fn literal_label(plan: &Plan, node: NodesRow) -> Option<&str> {
    node.bindings.iter().find_map(|id| {
        let b = plan.binding(id);
        if b.kind != BindingKind::Prop || b.id != PropId::AccessibilityLabel as u16 {
            return None;
        }
        direct(plan.code(b.expr), Opcode::Str)
            .map(|i| plan.str(exact_plan::StrId(i)))
            .filter(|s| !s.trim().is_empty())
    })
}

fn keyed_options(
    plan: &Plan,
    region: &exact_plan::RegionsRow,
) -> Option<(KeyMode, exact_plan::NodesId)> {
    let owner = region.parent?;
    let key = plan.code(region.key);
    let mode = if direct_item(key) {
        KeyMode::Scalar
    } else if item_field(key) {
        KeyMode::Record
    } else {
        return None;
    };
    if region.kind != exact_plan::RegionKind::Each
        || region.arms.len != 1
        || role(plan, plan.node(owner)) != Some("listbox")
        // A record list must project only the admitted repeated option template.
        || (mode == KeyMode::Record && (
            plan.nodes.iter().any(|n| n.parent == Some(owner))
            || plan.regions.iter().filter(|r| r.parent == Some(owner)).count() != 1
        ))
    {
        return None;
    }
    let arm = region.arms.iter().next()?;
    if plan.regions.iter().any(|r| r.arm == Some(arm)) {
        return None;
    }
    let mut roots = plan
        .nodes
        .iter()
        .filter(|n| n.arm == Some(arm) && n.parent.is_none());
    let root = roots.next()?;
    if !is_action(plan, root) || roots.next().is_some() {
        return None;
    }
    Some((mode, owner))
}

/// A keyed list is a role="list" with one keyed for and nothing else. Each item
/// is one role="listitem" that carries id=<key> and holds exactly one plain
/// button. The scene keeps an item's nodes for as long as its key lives, so a
/// row's button keeps its press target through updates and reorders and a
/// removed key retires it. No nested region, field or native view may repeat.
fn keyed_rows(plan: &Plan, region: &exact_plan::RegionsRow) -> Option<exact_plan::NodesId> {
    let owner = region.parent?;
    let key = plan.code(region.key);
    if region.kind != exact_plan::RegionKind::Each
        || region.arms.len != 1
        || !(direct_item(key) || item_field(key))
        || role(plan, plan.node(owner)) != Some("list")
        || plan.nodes.iter().any(|n| n.parent == Some(owner))
        || plan
            .regions
            .iter()
            .filter(|r| r.parent == Some(owner))
            .count()
            != 1
    {
        return None;
    }
    let arm = region.arms.iter().next()?;
    if plan.regions.iter().any(|r| r.arm == Some(arm)) {
        return None;
    }
    let mut roots = plan
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.arm == Some(arm) && n.parent.is_none());
    let (index, root) = roots.next()?;
    if roots.next().is_some() || !root.handlers.is_empty() {
        return None;
    }
    let mut keyed = false;
    for id in root.bindings.iter() {
        let b = plan.binding(id);
        let code = plan.code(b.expr);
        match (b.kind, PropId::from_wire(b.id)) {
            (BindingKind::Prop, Some(PropId::AccessibilityRole))
                if direct(code, Opcode::Str)
                    .is_some_and(|i| plan.str(exact_plan::StrId(i)) == "listitem") => {}
            (BindingKind::Prop, Some(PropId::Id)) if code == key => keyed = true,
            (BindingKind::Style, _) if exact_plan::is_literal(plan, code) => {}
            _ => return None,
        }
    }
    let root_id = exact_plan::NodesId(index as u32);
    let mut children = plan.nodes.iter().filter(|n| n.parent == Some(root_id));
    let button = children.next()?;
    let in_item = |n: &NodesRow| {
        let mut parent = n.parent;
        while let Some(p) = parent {
            if p == root_id {
                return true;
            }
            parent = plan.node(p).parent;
        }
        false
    };
    if children.next().is_some()
        || role(plan, root) != Some("listitem")
        || button.node_type != NodeType::Control as u8
        || !is_action(plan, button)
        || plan.nodes.iter().any(|n| {
            in_item(&n)
                && (n.node_type == NodeType::TextInput as u8
                    || n.node_type == NodeType::NativeView as u8)
        })
    {
        return None;
    }
    keyed.then_some(owner)
}

/// The key of the keyed list row whose single button this is.
fn keyed_row(plan: &Plan, node: NodesRow) -> Option<(KeyMode, &[u8])> {
    let item = plan.node(node.parent?);
    if item.parent.is_some() {
        return None;
    }
    let region = plan.region(plan.arm(item.arm?).region);
    keyed_rows(plan, region)?;
    let key = plan.code(region.key);
    Some((
        if direct_item(key) {
            KeyMode::Scalar
        } else {
            KeyMode::Record
        },
        key,
    ))
}

fn keyed_option(plan: &Plan, node: NodesRow) -> Option<(KeyMode, &[u8])> {
    if node.parent.is_some() {
        return None;
    }
    let region = plan.region(plan.arm(node.arm?).region);
    let (mode, _) = keyed_options(plan, region)?;
    Some((mode, plan.code(region.key)))
}

fn plain_caption(plan: &Plan, node: NodesRow, keyed: Option<(KeyMode, &[u8])>) -> bool {
    if node.node_type != NodeType::Text as u8 || !node.handlers.is_empty() || node.bindings.len != 1
    {
        return false;
    }
    let b = plan.binding(node.bindings.iter().next().unwrap());
    b.kind == BindingKind::Prop
        && b.id == PropId::Text as u16
        && match keyed {
            Some((KeyMode::Scalar, _)) => direct_item(plan.code(b.expr)),
            Some((KeyMode::Record, _)) => item_field(plan.code(b.expr)),
            None => direct(plan.code(b.expr), Opcode::Str)
                .map(|i| plan.str(exact_plan::StrId(i)))
                .is_some_and(|s| !s.trim().is_empty() && !s.contains(['\0', '\n', '\r'])),
        }
}

fn option_icon(plan: &Plan, node: NodesRow) -> bool {
    if node.node_type != NodeType::Image as u8 || !node.handlers.is_empty() {
        return false;
    }
    let mut source = false;
    let mut hidden = false;
    for id in node.bindings.iter() {
        let b = plan.binding(id);
        let code = plan.code(b.expr);
        if b.kind == BindingKind::Style {
            if (b.id == StyleId::Width as u16 || b.id == StyleId::Height as u16)
                && exact_plan::is_literal(plan, code)
            {
                continue;
            }
            return false;
        }
        if b.kind != BindingKind::Prop {
            return false;
        }
        match PropId::from_wire(b.id) {
            Some(PropId::ImageSource) => {
                source = direct(code, Opcode::Str)
                    .map(|i| plan.str(exact_plan::StrId(i)))
                    .is_some_and(|s| matches!(s, "symbol:computer" | "symbol:network-computer"));
            }
            Some(PropId::AccessibilityElementsHidden) => {
                hidden = code == [Opcode::Bool as u8, 1, Opcode::Return as u8];
            }
            _ => return false,
        }
    }
    source && hidden
}

fn role(plan: &Plan, node: NodesRow) -> Option<&str> {
    node.bindings.iter().find_map(|id| {
        let b = plan.binding(id);
        (b.kind == BindingKind::Prop && b.id == PropId::AccessibilityRole as u16)
            .then(|| direct(plan.code(b.expr), Opcode::Str).map(|i| plan.str(exact_plan::StrId(i))))
            .flatten()
    })
}

fn is_action(plan: &Plan, node: NodesRow) -> bool {
    node.node_type == NodeType::Control as u8
        || (node.node_type == NodeType::Pressable as u8
            && role(plan, node) == Some("option")
            && exact_core_plan::enclosing_row(plan, &node)
                .is_some_and(|id| role(plan, plan.node(id)) == Some("listbox")))
}

fn button_action(plan: &Plan, node: NodesRow) -> Result<exact_plan::ActionsId, String> {
    let option = role(plan, node) == Some("option");
    let parent_list = exact_core_plan::enclosing_row(plan, &node)
        .is_some_and(|p| role(plan, plan.node(p)) == Some("listbox"));
    if option != parent_list || (option && node.node_type != NodeType::Pressable as u8) {
        return Err("use option buttons directly in an authored listbox".into());
    }
    let mut button = option && node.node_type == NodeType::Pressable as u8;
    let mut selected = false;
    let keyed = keyed_option(plan, node);
    let row = keyed_row(plan, node).is_some();
    let mut record_id = false;
    for id in node.bindings.iter() {
        let b = plan.binding(id);
        let code = plan.code(b.expr);
        let literal = direct(code, Opcode::Str).map(|i| plan.str(exact_plan::StrId(i)));
        if b.kind == BindingKind::Style {
            let is = |style: StyleId| b.id == style as u16;
            if (option && is(StyleId::TextAlign) && literal == Some("center"))
                || (option && is(StyleId::Appearance) && literal == Some("none"))
                || (!option && is(StyleId::Appearance) && literal == Some("auto"))
                || (is(StyleId::Display) && literal == Some("flex"))
                || (is(StyleId::BoxSizing) && literal == Some("border-box"))
                || ((is(StyleId::Width) || is(StyleId::Height))
                    && exact_plan::is_literal(plan, code))
            {
                continue;
            }
            return Err("use a native button with constant dimensions and default styling".into());
        }
        match PropId::from_wire(b.id) {
            Some(PropId::Type) if !option && literal == Some("button") => button = true,
            Some(PropId::AccessibilityRole)
                if literal == Some(if option { "option" } else { "button" })
                    || (!option && literal == Some("tab") && plan.router.is_some()) =>
            {
                ()
            }
            Some(PropId::AccessibilityControls)
                if !option && role(plan, node) == Some("tab") && literal.is_some() => {}
            Some(PropId::AccessibilitySelected)
                if !option && role(plan, node) == Some("tab") && plan.router.is_some() => {}
            Some(PropId::AccessibilitySelected) if option => selected = true,
            Some(PropId::Id) if matches!(keyed, Some((KeyMode::Record, key)) if code == key) => {
                record_id = true;
            }
            Some(PropId::Id | PropId::TestId) if literal.is_some() => (),
            _ => return Err("use a plain button with its caption as the accessible name".into()),
        }
    }
    if !button
        || node.handlers.len != 1
        || (option && !selected)
        || (matches!(keyed, Some((KeyMode::Record, _))) && !record_id)
    {
        return Err("use a button with one press action".into());
    }
    let handler = plan.handler(node.handlers.iter().next().unwrap());
    let valid_args = if let Some((_, key)) = keyed {
        let params = plan.action(handler.action).params;
        handler.args.len == 1
            && params.len == 1
            && params.iter().next().is_some_and(|id| {
                plan.type_(plan.param(id).ty).kind == exact_plan::TypeKind::String
            })
            && handler
                .args
                .iter()
                .next()
                .is_some_and(|id| plan.code(plan.arg(id).expr) == key)
    } else if row {
        // A row's press may read its own item, never another row or a slot.
        handler.args.len == plan.action(handler.action).params.len
            && handler.args.iter().all(|id| {
                let code = plan.code(plan.arg(id).expr);
                exact_plan::is_literal(plan, code) || direct_item(code) || item_field(code)
            })
    } else if plan.router.is_some() {
        (handler.args.is_empty() && plan.action(handler.action).params.len == 0)
            || handler
                .args
                .iter()
                .all(|id| exact_plan::is_literal(plan, plan.code(plan.arg(id).expr)))
    } else {
        handler.args.is_empty() && plan.action(handler.action).params.len == 0
    };
    if handler.event != EventKind::Press || !valid_args {
        return Err(
            "use a button press action without arguments, or one keyed option item argument".into(),
        );
    }
    Ok(handler.action)
}
