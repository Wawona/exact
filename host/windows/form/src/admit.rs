//! A field owns its value while mounted. Check every branch before launch.
use exact_core_plan::{
    direct,
    vocab::{NodeType, PropId, StyleId},
    Links, StyleColumn,
};
use exact_plan::{BindingKind, EventKind, NodesRow, Opcode, Plan};
use std::collections::BTreeSet;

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
        if !plan.regions.is_empty() {
            if !cfg!(feature = "apps") || !matches!(entry, Entry::App(_)) {
                return Err("use a fixed form or enable apps for conditional regions".into());
            }
            if plan
                .regions
                .iter()
                .any(|r| r.kind != exact_plan::RegionKind::When)
            {
                return Err("form regions support only if and else".into());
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
                } else if !captions.insert(parent) || !plain_caption(&plan, node) {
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
        })
    }
}

fn plain_caption(plan: &Plan, node: NodesRow) -> bool {
    if node.node_type != NodeType::Text as u8 || !node.handlers.is_empty() || node.bindings.len != 1
    {
        return false;
    }
    let b = plan.binding(node.bindings.iter().next().unwrap());
    b.kind == BindingKind::Prop
        && b.id == PropId::Text as u16
        && direct(plan.code(b.expr), Opcode::Str)
            .map(|i| plan.str(exact_plan::StrId(i)))
            .is_some_and(|s| !s.trim().is_empty() && !s.contains(['\0', '\n', '\r']))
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
            Some(PropId::Id | PropId::TestId) if literal.is_some() => (),
            _ => return Err("use a plain button with its caption as the accessible name".into()),
        }
    }
    if !button || node.handlers.len != 1 || (option && !selected) {
        return Err("use a button with one press action".into());
    }
    let handler = plan.handler(node.handlers.iter().next().unwrap());
    if handler.event != EventKind::Press
        || !handler.args.is_empty()
        || plan.action(handler.action).params.len != 0
    {
        return Err("use a button press action without arguments".into());
    }
    Ok(handler.action)
}
