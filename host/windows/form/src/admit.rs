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
        if !plan.regions.is_empty() {
            if !cfg!(feature = "apps") || !matches!(entry, Entry::App(_)) {
                return Err("use a fixed form or enable apps for conditional regions".into());
            }
            for region in plan.regions.iter() {
                match region.kind {
                    exact_plan::RegionKind::When => (),
                    exact_plan::RegionKind::Each => {
                        let (mode, owner) = keyed_options(&plan, region).ok_or(
                            "form regions support only if/else and direct keyed listbox options",
                        )?;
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
        for node in plan.nodes.iter() {
            if node.node_type == NodeType::TextInput as u8 {
                fields += 1;
            }
            if let Some(parent) = node.parent.filter(|&p| is_action(&plan, plan.node(p))) {
                if role(&plan, plan.node(parent)) == Some("option") && option_icon(&plan, node) {
                    if !option_icons.insert(parent) {
                        return Err("give each native option at most one portable icon".into());
                    }
                } else if !captions.insert(parent)
                    || !plain_caption(&plan, node, keyed_option(&plan, plan.node(parent)))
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
        Ok(Self {
            url,
            plan,
            fields,
            buttons,
            computed_inputs,
            keyed_navigation,
        })
    }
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
        || region.arm.is_some()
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
                if literal == Some(if option { "option" } else { "button" }) =>
            {
                ()
            }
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
