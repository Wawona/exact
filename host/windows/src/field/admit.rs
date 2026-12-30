//! Only the mounted input may change its bound string.
use super::Keyboard;
use exact_core_plan::{
    direct,
    vocab::{NodeType, PropId},
};
use exact_plan::{
    asm::Asm, BindingKind, EventKind, NodesRow, Opcode, Plan, SlotsId, Stdlib, TypeKind,
};
use std::collections::BTreeSet;

pub fn check_input(text: &str) -> Result<(), String> {
    if text.contains(['\r', '\n']) {
        return Err("remove line breaks from the initial value of a single-line input".into());
    }
    Ok(())
}

fn constant_spellcheck(plan: &Plan, code: &[u8]) -> bool {
    if let Some(i) = direct(code, Opcode::Str) {
        return matches!(plan.str(exact_plan::StrId(i)), "true" | "false");
    }
    // Contract lowers a boolean spellcheck to flag ? "true" : "false".
    let id = |word| {
        plan.strings
            .iter()
            .position(|s| s == word)
            .map(|i| exact_plan::StrId(i as u32))
    };
    let (Some(yes), Some(no)) = (id("true"), id("false")) else {
        return false;
    };
    [true, false].into_iter().any(|flag| {
        let mut literal = Asm::new();
        let otherwise = literal.label();
        let end = literal.label();
        literal
            .bool(flag)
            .jump_if_false(otherwise)
            .str(yes)
            .jump(end)
            .place(otherwise)
            .str(no)
            .place(end);
        code == literal.finish()
    })
}

pub fn field_slot(
    plan: &Plan,
    node: NodesRow,
    embedded: bool,
    allow_markdown: bool,
    actions: &mut BTreeSet<exact_plan::ActionsId>,
    computed_inputs: &mut Vec<String>,
) -> Result<Option<SlotsId>, String> {
    inspect(
        plan,
        node,
        embedded,
        allow_markdown,
        Surface::Form(actions),
        computed_inputs,
    )
}

enum Surface<'a> {
    Form(&'a mut BTreeSet<exact_plan::ActionsId>),
    Display,
}

fn inspect(
    plan: &Plan,
    node: NodesRow,
    embedded: bool,
    allow_markdown: bool,
    mut surface: Surface,
    computed_inputs: &mut Vec<String>,
) -> Result<Option<SlotsId>, String> {
    let field = match NodeType::from_wire(node.node_type) {
        Some(NodeType::View | NodeType::Text) if node.handlers.is_empty() => false,
        Some(NodeType::ScrollView) if node.parent.is_none() && node.handlers.is_empty() => false,
        Some(NodeType::TextInput) => true,
        Some(NodeType::Image)
            if matches!(surface, Surface::Form(_))
                && (generated_not_found_image(plan, node) || option_icon_image(plan, node)) =>
        {
            false
        }
        Some(NodeType::Pressable)
            if matches!(surface, Surface::Form(_)) && generated_not_found_link(plan, node) =>
        {
            false
        }
        _ => return Err("use only views, text labels, text fields and plain buttons".into()),
    };
    let mut value = None;
    let mut read_only = None;
    let mut multiline = false;
    let mut markdown = false;
    for id in node.bindings.iter() {
        let b = plan.binding(id);
        let code = plan.code(b.expr);
        if b.kind == BindingKind::Style {
            if !exact_plan::is_literal(plan, code) {
                return Err("keep the form layout independent of live edits".into());
            }
            continue;
        }
        use PropId::*;
        match PropId::from_wire(b.id) {
            Some(Text) if !field => (),
            Some(Value) if field && value.is_none() => {
                value = Some(code);
            }
            Some(Editable) if field && read_only.is_none() => {
                // Contract lowers readonly to the negation of the authored boolean.
                read_only = [true, false].into_iter().find(|&flag| {
                    let mut literal = Asm::new();
                    literal.bool(flag).simple(Opcode::Not);
                    code == literal.finish()
                });
                if read_only.is_none() {
                    return Err("use a constant readonly flag".into());
                }
            }
            Some(Placeholder) if field => {
                direct(code, Opcode::Str).ok_or("use a constant placeholder")?;
            }
            Some(Markup) if allow_markdown && field && !markdown => {
                let id = direct(code, Opcode::Str).ok_or("use a constant markup mode")?;
                if plan.str(exact_plan::StrId(id)) != "markdown" {
                    return Err("use markdown for source highlighting".into());
                }
                markdown = true;
            }
            Some(Spellcheck) if field => {
                if !constant_spellcheck(plan, code) {
                    return Err("use a constant spellcheck flag".into());
                }
            }
            Some(InputMode) if field => {
                let id = direct(code, Opcode::Str).ok_or("use a constant inputmode")?;
                Keyboard::parse(plan.str(exact_plan::StrId(id)))?;
            }
            Some(Type) if field => {
                match direct(code, Opcode::Str).map(|i| plan.str(exact_plan::StrId(i))) {
                    Some("text") => (),
                    Some("password") if embedded => (),
                    _ => return Err("use plain text fields in a supplied plan".into()),
                }
            }
            Some(SemanticTag) if field => {
                let id = direct(code, Opcode::Str).ok_or("use a constant field tag")?;
                multiline = plan.str(exact_plan::StrId(id)) == "textarea";
            }
            // Form-only semantic listbox carrier. The form's admission validates
            // its direct option actions; the ordinary display path stays unchanged.
            Some(AccessibilityRole)
                if node.node_type == NodeType::View as u8
                    && matches!(surface, Surface::Form(_))
                    && direct(code, Opcode::Str)
                        .is_some_and(|id| plan.str(exact_plan::StrId(id)) == "listbox") => {}
            Some(AccessibilityLabel | TestId | SemanticTag | Maxlength)
                if exact_plan::is_literal(plan, code) => {}
            Some(Id) if exact_plan::is_literal(plan, code) => {}
            Some(Id)
                if matches!(surface, Surface::Form(_))
                    && role_is(plan, node, "tabpanel")
                    && panel_id(plan, code) => {}
            // A keyed list row names its item key. The form's admission requires
            // it to be the region's own key.
            Some(Id)
                if matches!(surface, Surface::Form(_))
                    && role_is(plan, node, "listitem")
                    && item_key(code) => {}
            Some(NavigationKey)
                if matches!(surface, Surface::Form(_)) && navigation_key(plan, code) => {}
            Some(NavigationBack)
                if matches!(surface, Surface::Form(_))
                    && plan.router.is_some()
                    && direct(code, Opcode::Str)
                        .is_some_and(|id| plan.str(exact_plan::StrId(id)) == "back") => {}
            Some(AccessibilityControls)
                if matches!(surface, Surface::Form(_)) && exact_plan::is_literal(plan, code) => {}
            Some(AccessibilityRole)
                if matches!(surface, Surface::Form(_))
                    && direct(code, Opcode::Str).is_some_and(|id| {
                        matches!(
                            plan.str(exact_plan::StrId(id)),
                            "tab"
                                | "tablist"
                                | "tabpanel"
                                | "heading"
                                | "button"
                                | "listbox"
                                | "option"
                                | "list"
                                | "listitem"
                        ) || (plan.str(exact_plan::StrId(id)) == "link"
                            && generated_not_found_link(plan, node))
                    }) => {}
            Some(FontShorthand)
                if matches!(surface, Surface::Form(_))
                    && (role_is(plan, node, "heading") || in_not_found(plan, node))
                    && code == [Opcode::Bool as u8, 1, Opcode::Return as u8] => {}
            Some(AccessibilityHeadingLevel)
                if matches!(surface, Surface::Form(_))
                    && role_is(plan, node, "heading")
                    && exact_plan::is_literal(plan, code) => {}
            Some(AccessibilityElementsHidden)
                if matches!(surface, Surface::Form(_))
                    && code == [Opcode::Bool as u8, 1, Opcode::Return as u8]
                    && (generated_not_found_image(plan, node) || option_icon_image(plan, node)) => {
            }
            Some(Href)
                if matches!(surface, Surface::Form(_)) && generated_not_found_link(plan, node) => {}
            Some(ImageSource)
                if matches!(surface, Surface::Form(_))
                    && (generated_not_found_image(plan, node) || option_icon_image(plan, node)) => {
            }
            Some(AccessibilitySelected)
                if matches!(surface, Surface::Form(_))
                    && (role_is(plan, node, "tab") || role_is(plan, node, "option")) => {}
            Some(prop) => {
                return Err(format!(
                    "remove unsupported or dynamic form property {prop:?}"
                ))
            }
            None => return Err("unknown form property".into()),
        }
    }

    if !field {
        return Ok(None);
    }
    let value = value.ok_or("give each field a value")?;
    let read_only = read_only.unwrap_or(false);
    if markdown && (!multiline || read_only) {
        return Err("use markdown on an editable textarea".into());
    }
    if read_only {
        if !node.handlers.is_empty() {
            return Err("omit input and submit actions on a read-only field".into());
        }
        if let Some(id) = direct(value, Opcode::Str) {
            if !multiline {
                check_input(plan.str(exact_plan::StrId(id)))?;
            }
            return Ok(None);
        }
    }
    let slot = SlotsId(
        direct(value, Opcode::LoadSlot).ok_or("bind the field value directly to a state slot")?,
    );
    let state = plan.slot(slot);
    if plan.type_(state.ty).kind != TypeKind::String {
        return Err("bind the field to a string".into());
    }
    match direct(plan.code(state.init), Opcode::Str) {
        Some(id) if !multiline => check_input(plan.str(exact_plan::StrId(id)))?,
        None if !multiline || matches!(surface, Surface::Display) => {
            computed_inputs.push(plan.str(state.name).to_owned());
        }
        _ => {}
    }
    if read_only {
        return Ok(Some(slot));
    }
    let mut assign = Asm::new();
    assign.load_param(0).store_slot(slot);
    let assign = assign.finish();
    let mut input = false;
    let mut submit = false;
    for id in node.handlers.iter() {
        let handler = plan.handler(id);
        let action = plan.action(handler.action);
        if handler.event == EventKind::Submit {
            if submit || embedded || !handler.args.is_empty() || action.params.len != 0 {
                return Err("use one submit action without arguments on an ordinary input".into());
            }
            if let Surface::Form(actions) = &mut surface {
                actions.insert(handler.action);
            } else if multiline {
                return Err("use a single-line input for submit".into());
            }
            submit = true;
            continue;
        }
        if input
            || handler.event != EventKind::Input
            || !handler.args.is_empty()
            || action.params.len != 1
        {
            return Err("use one input action with one string parameter".into());
        }
        let body = plan.code(action.body);
        match surface {
            Surface::Form(_) if body != assign => {
                return Err(format!(
                    "assign the input argument only to the field's own state `{}`",
                    plan.str(state.name)
                ));
            }
            Surface::Display if !resets(plan, body, &assign, slot) => {
                return Err(format!(
                    "first assign the input argument directly to `{}`. Use only literals to reset other local, nonpersistent state",
                    plan.str(state.name)
                ));
            }
            _ => input = true,
        }
    }
    if !input {
        return Err("supply an input action for each field".into());
    }
    Ok(Some(slot))
}

// A display can reset selection alongside an edit. The assignment to
// the field comes first and the remaining stores cannot reach it.
fn resets(plan: &Plan, body: &[u8], assign: &[u8], field: SlotsId) -> bool {
    let Some(tail) = body.strip_prefix(&assign[..assign.len() - 1]) else {
        return false;
    };
    let mut ops = exact_plan::bytecode::instructions(tail);
    while let Some(Ok(value)) = ops.next() {
        match value.op {
            Opcode::Return => return ops.next().is_none(),
            Opcode::Number | Opcode::Bool | Opcode::Str => (),
            _ => return false,
        }
        let Some(Ok(store)) = ops.next() else {
            return false;
        };
        if store.op != Opcode::StoreSlot {
            return false;
        }
        let target = SlotsId(store.args[0] as u32);
        if target == field || plan.slot(target).persist {
            return false;
        }
    }
    false
}

pub fn check_writers(
    plan: &Plan,
    actions: impl IntoIterator<Item = exact_plan::ActionsId>,
    slots: &BTreeSet<SlotsId>,
) -> Result<(), String> {
    for id in actions {
        #[cfg(feature = "range-text")]
        let (mut replaces, mut focuses) = (false, false);
        for op in exact_plan::bytecode::instructions(plan.code(plan.action(id).body)) {
            let op = op.map_err(|_| "invalid field action")?;
            #[cfg(feature = "range-text")]
            if op.op == Opcode::Command {
                let name = plan.str(exact_plan::StrId(op.args[0] as u32));
                let repeated = replaces && name == "setRangeText";
                focuses |= name == "focus";
                replaces |= name == "setRangeText";
                if repeated || focuses && replaces {
                    return Err("use one setRangeText per action and omit focus. The edit focuses the field".into());
                }
            }
            if op.op == Opcode::StoreSlot && slots.contains(&SlotsId(op.args[0] as u32)) {
                return Err("submit and other actions cannot change a live field".into());
            }
        }
    }
    Ok(())
}

fn scroll_only(plan: &Plan, action: exact_plan::ActionsId) -> bool {
    use Opcode::{LoadDerive, LoadSlot, Number, Str};
    let mut ops = exact_plan::bytecode::instructions(plan.code(plan.action(action).body));
    while let Some(Ok(op)) = ops.next() {
        match op.op {
            Str | Number | Opcode::None | LoadSlot | LoadDerive => continue,
            Opcode::Command => {
                return plan.str(exact_plan::StrId(op.args[0] as u32)) == "scrollIntoView"
                    && matches!(ops.next(), Some(Ok(i)) if i.op == Opcode::Return)
                    && ops.next().is_none()
            }
            _ => return false,
        }
    }
    false
}

pub(crate) fn permanent(plan: &Plan, count: usize) -> Result<(), String> {
    let fields = || {
        plan.nodes
            .iter()
            .filter(|n| n.node_type == NodeType::TextInput as u8)
    };
    if count > super::LIMIT {
        return Err("use one input or enable paired-fields for two permanent inputs".into());
    }
    if fields().count() != count {
        let expected = if count == 1 {
            "one permanent input"
        } else {
            "two permanent inputs"
        };
        return Err(format!("use {expected} in this display"));
    }
    fields().try_for_each(|node| check_field(plan, node))
}

fn check_field(plan: &Plan, node: NodesRow) -> Result<(), String> {
    if node.arm.is_some() {
        return Err("use a permanent input".into());
    }
    let mut parent = node.parent;
    while let Some(id) = parent {
        let row = plan.node(id);
        if row.arm.is_some() || row.node_type != NodeType::View as u8 {
            return Err("place the input outside lists and scrolling containers".into());
        }
        parent = row.parent;
    }
    let mut computed = Vec::new();
    let slot = inspect(plan, node, false, false, Surface::Display, &mut computed)?
        .ok_or("use an editable input")?;
    if !computed.is_empty() || plan.slot(slot).persist {
        return Err("use a local string with a constant initial value".into());
    }
    let handler = node
        .handlers
        .iter()
        .map(|id| plan.handler(id))
        .find(|h| h.event == EventKind::Input)
        .ok_or("supply an input action")?;
    if plan
        .handlers
        .iter()
        .filter(|h| h.action == handler.action)
        .count()
        != 1
        || plan.timers.iter().any(|t| t.action == handler.action)
        || !plan.sequences.is_empty()
    {
        return Err("only the input can call its input action".into());
    }
    for task in &plan.timers {
        if !task.change || !scroll_only(plan, task.action) {
            return Err("a display with an input supports only change tasks with one scrollIntoView command".into());
        }
    }
    let others = (0..plan.actions.len() as u32)
        .map(exact_plan::ActionsId)
        .filter(|&id| id != handler.action);
    check_writers(plan, others, &BTreeSet::from([slot]))
}

fn ops(code: &[u8]) -> Option<Vec<(Opcode, u64)>> {
    let mut out = Vec::new();
    for op in exact_plan::bytecode::instructions(code) {
        let op = op.ok()?;
        out.push((op.op, op.args[0]));
    }
    Some(out)
}

fn record_field_index(plan: &Plan, ty: exact_plan::TypesId, name: &str) -> Option<u16> {
    let row = plan.type_(ty);
    if row.kind != TypeKind::Record {
        return None;
    }
    row.fields.iter().enumerate().find_map(|(index, id)| {
        (plan.str(plan.fields[id.0 as usize].name) == name).then_some(index as u16)
    })
}

fn router_field(plan: &Plan, record: &str, field: &str) -> Option<u16> {
    let router = plan.router?;
    let router_ty = plan.slot(router).ty;
    let named = |ty: exact_plan::TypesId, name: &str| {
        let row = plan.type_(ty);
        row.kind == TypeKind::Record && plan.str(row.name) == name
    };
    if !named(router_ty, "Router") {
        return None;
    }
    let field_ty = |ty: exact_plan::TypesId, name: &str| {
        let row = plan.type_(ty);
        row.fields.iter().find_map(|id| {
            let f = &plan.fields[id.0 as usize];
            (plan.str(f.name) == name).then_some(f.ty)
        })
    };
    let tabs_list = field_ty(router_ty, "tabs")?;
    let tab_ty = plan.type_(tabs_list).elem?;
    if !named(tab_ty, "Tab") {
        return None;
    }
    let stack_list = field_ty(tab_ty, "stack")?;
    let entry_ty = plan.type_(stack_list).elem?;
    if !named(entry_ty, "Entry") {
        return None;
    }
    match record {
        "Router" => record_field_index(plan, router_ty, field),
        "Tab" => record_field_index(plan, tab_ty, field),
        "Entry" => record_field_index(plan, entry_ty, field),
        _ => None,
    }
}

fn panel_id(plan: &Plan, code: &[u8]) -> bool {
    let Some(name_field) = router_field(plan, "Tab", "name") else {
        return false;
    };
    let Some(ops) = ops(code) else {
        return false;
    };
    matches!(ops.as_slice(), [
        (Opcode::Str, prefix),
        (Opcode::LoadItem, 0),
        (Opcode::Field, field),
        (Opcode::Concat, _),
        (Opcode::Return, _),
    ] if plan.str(exact_plan::StrId(*prefix as u32)) == "panel-" && *field == name_field as u64)
}

fn navigation_key(plan: &Plan, code: &[u8]) -> bool {
    let Some(router) = plan.router else {
        return false;
    };
    let Some(id_field) = router_field(plan, "Entry", "id") else {
        return false;
    };
    let Some(ops) = ops(code) else {
        return false;
    };
    let entry = matches!(ops.as_slice(), [
        (Opcode::LoadItem, _),
        (Opcode::Field, field),
        (Opcode::Call, call),
        (Opcode::Return, _),
    ] if *field == id_field as u64 && *call == exact_plan::Stdlib::ToString as u64);
    let top = matches!(ops.as_slice(), [
        (Opcode::LoadSlot, slot),
        (Opcode::Call, top),
        (Opcode::Field, field),
        (Opcode::Call, call),
        (Opcode::Return, _),
    ] if *slot == router.0 as u64
        && *top == exact_plan::Stdlib::Top as u64
        && *field == id_field as u64
        && *call == exact_plan::Stdlib::ToString as u64);
    entry || top
}

fn in_not_found(plan: &Plan, node: NodesRow) -> bool {
    let Some(name_field) = router_field(plan, "Entry", "name") else {
        return false;
    };
    let mut arm = node.arm;
    while let Some(id) = arm {
        let region = plan.region(plan.arm(id).region);
        if region.kind == exact_plan::RegionKind::When {
            if let Some(ops) = ops(plan.code(region.subject)) {
                let matched = matches!(ops.as_slice(), [
                    (Opcode::LoadItem, _),
                    (Opcode::Field, field),
                    (Opcode::Str, text),
                    (Opcode::Eq, _),
                    (Opcode::Return, _),
                ] if *field == name_field as u64
                    && plan.str(exact_plan::StrId(*text as u32)) == "notfound");
                if matched {
                    return region.arms.iter().next() == Some(id);
                }
            }
        }
        arm = region.arm;
    }
    false
}

fn literal_prop<'a>(plan: &'a Plan, node: NodesRow, prop: PropId) -> Option<&'a str> {
    node.bindings.iter().find_map(|id| {
        let b = plan.binding(id);
        if b.kind != BindingKind::Prop || b.id != prop as u16 {
            return None;
        }
        direct(plan.code(b.expr), Opcode::Str).map(|i| plan.str(exact_plan::StrId(i)))
    })
}

fn generated_not_found_image(plan: &Plan, node: NodesRow) -> bool {
    node.node_type == NodeType::Image as u8
        && node.handlers.is_empty()
        && in_not_found(plan, node)
        && literal_prop(plan, node, PropId::ImageSource) == Some("symbol:alert")
}

fn generated_not_found_link(plan: &Plan, node: NodesRow) -> bool {
    node.node_type == NodeType::Pressable as u8
        && node.handlers.is_empty()
        && in_not_found(plan, node)
        && role_is(plan, node, "link")
        && literal_prop(plan, node, PropId::Href).is_some_and(|href| {
            plan.routes
                .iter()
                .any(|route| !route.notfound && plan.str(route.pattern) == href)
                || href == "/"
        })
}

fn option_icon_image(plan: &Plan, node: NodesRow) -> bool {
    if node.node_type != NodeType::Image as u8 || !node.handlers.is_empty() {
        return false;
    }
    matches!(
        literal_prop(plan, node, PropId::ImageSource),
        Some("symbol:computer" | "symbol:network-computer")
    )
}

/// The current item, or one field of it.
fn item_key(code: &[u8]) -> bool {
    matches!(code, [load, 0, 0, ret] if *load == Opcode::LoadItem as u8 && *ret == Opcode::Return as u8)
        || matches!(code, [load, 0, 0, field, _, _, ret]
            if *load == Opcode::LoadItem as u8 && *field == Opcode::Field as u8
                && *ret == Opcode::Return as u8)
}

fn role_is(plan: &Plan, node: NodesRow, role: &str) -> bool {
    node.bindings.iter().any(|id| {
        let b = plan.binding(id);
        b.kind == BindingKind::Prop
            && b.id == PropId::AccessibilityRole as u16
            && direct(plan.code(b.expr), Opcode::Str)
                .is_some_and(|i| plan.str(exact_plan::StrId(i)) == role)
    })
}

/// When a mounted field's draft reaches its model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Commit {
    /// Every accepted edit runs the input action.
    Input,
    /// Only blur or Enter runs the change action; Escape discards the draft.
    Change,
}

/// An authored min and max on a text input: the draft must be empty or a
/// canonical decimal integer in this inclusive range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntegerRange {
    pub min: u64,
    pub max: u64,
}

impl IntegerRange {
    /// Digits only, no sign, no leading zero except "0" itself.
    pub fn digits(text: &str) -> bool {
        text.bytes().all(|b| b.is_ascii_digit())
    }

    pub fn accepts(&self, text: &str) -> bool {
        if text.is_empty() {
            return true;
        }
        canonical(text).is_some_and(|n| (self.min..=self.max).contains(&n))
    }
}

/// The largest integer every host can represent exactly.
const MAX_INTEGER: u64 = (1 << 53) - 1;

fn canonical(text: &str) -> Option<u64> {
    if text.is_empty() || !IntegerRange::digits(text) || (text.len() > 1 && text.starts_with('0')) {
        return None;
    }
    text.parse::<u64>().ok().filter(|&n| n <= MAX_INTEGER)
}

/// Modifier sets as bits: Meta 1, Control 2, Shift 8. Alt is refused.
pub const CHORD_META: u16 = 1;
pub const CHORD_CONTROL: u16 = 2;
pub const CHORD_SHIFT: u16 = 8;

/// The chords of an authored aria-keyshortcuts that focus a mounted field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    /// A lowercase ASCII letter or digit.
    pub key: char,
    /// One bit per accepted modifier set, indexed by meta | control << 1 | shift << 3.
    pub chords: u32,
}

impl Shortcut {
    pub fn matches(&self, key: &str, meta: bool, control: bool, alt: bool, shift: bool) -> bool {
        let mut letters = key.chars();
        let (Some(c), None) = (letters.next(), letters.next()) else {
            return false;
        };
        let set = u16::from(meta) * CHORD_META
            + u16::from(control) * CHORD_CONTROL
            + u16::from(shift) * CHORD_SHIFT;
        !alt && c.to_ascii_lowercase() == self.key && self.chords & (1 << set) != 0
    }
}

/// Parse a constant aria-keyshortcuts value. Each chord must hold Control or
/// Meta, may add Shift, never Alt (Control+Alt is AltGr text input on Windows),
/// and all chords must end in the same letter or digit.
pub fn shortcut(text: &str) -> Result<Shortcut, String> {
    let mut key = None;
    let mut chords = 0u32;
    let refuse = || -> String {
        "use aria-keyshortcuts chords of Control or Meta, optionally with Shift, and one letter or digit".into()
    };
    let mut any = false;
    for chord in text.split_ascii_whitespace() {
        any = true;
        let mut parts: Vec<&str> = chord.split('+').collect();
        let last = parts.pop().ok_or_else(refuse)?;
        let mut letters = last.chars();
        let (Some(c), None) = (letters.next(), letters.next()) else {
            return Err(refuse());
        };
        if !c.is_ascii_alphanumeric() {
            return Err(refuse());
        }
        let c = c.to_ascii_lowercase();
        if key.is_some_and(|k| k != c) {
            return Err("give one field's aria-keyshortcuts a single key".into());
        }
        key = Some(c);
        let mut set = 0u16;
        for part in parts {
            let bit = match part {
                "Meta" => CHORD_META,
                "Control" => CHORD_CONTROL,
                "Shift" => CHORD_SHIFT,
                _ => return Err(refuse()),
            };
            if set & bit != 0 {
                return Err(refuse());
            }
            set |= bit;
        }
        if set & (CHORD_META | CHORD_CONTROL) == 0 {
            // A bare or Shift-only letter would take text input from fields.
            return Err(refuse());
        }
        chords |= 1 << set;
    }
    match key {
        Some(key) if any => Ok(Shortcut { key, chords }),
        _ => Err(refuse()),
    }
}

fn range_bound(code: &[u8], text: Option<&str>) -> Result<Option<u64>, String> {
    if text == Some("") {
        return Ok(None);
    }
    let refuse = || "use constant nonnegative integer min and max".to_string();
    if let Some(t) = text {
        return canonical(t).map(Some).ok_or_else(refuse);
    }
    let ops = exact_plan::bytecode::instructions(code)
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|_| refuse())?;
    match ops.as_slice() {
        [n, r]
            if n.op == Opcode::Number
                && r.op == Opcode::Return
                && n.number.is_finite()
                && n.number.fract() == 0.0
                && (0.0..=MAX_INTEGER as f64).contains(&n.number) =>
        {
            Ok(Some(n.number as u64))
        }
        _ => Err(refuse()),
    }
}

/// A checked mounted-field declaration in the general host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding {
    pub slot: SlotsId,
    pub keyboard: Keyboard,
    /// None preserves an authored absence of maxlength.
    pub max_length: Option<u32>,
    pub commit: Commit,
    /// The slot is root state declared persist. Requires a settings store.
    pub persistent: bool,
    pub range: Option<IntegerRange>,
    pub shortcut: Option<Shortcut>,
    /// The field's declared action transforms its input before storing it.
    /// The engine runs that action; the editor then adopts the model's text.
    pub transform: bool,
    /// A textarea: Enter inserts a line feed and never submits or settles.
    /// Model text crosses into the editor with CRLF and CR normalized to LF.
    pub multiline: bool,
}

/// Line breaks as a multiline editor holds them: CRLF and a lone CR become
/// one LF each, so every intentional break, including an empty or trailing
/// line, survives as exactly one LF. Other text is unchanged.
pub fn normalize_breaks(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.contains('\r') {
        return std::borrow::Cow::Borrowed(text);
    }
    std::borrow::Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
}

/// Standard calls a transforming field action may make: total functions of
/// their arguments, with no clock, locale, layout, document or router input.
const TRANSFORM_CALLS: &[Stdlib] = &[
    Stdlib::Length,
    Stdlib::IsEmpty,
    Stdlib::ToString,
    Stdlib::Floor,
    Stdlib::Ceil,
    Stdlib::Round,
    Stdlib::Max,
    Stdlib::Min,
    Stdlib::Includes,
    Stdlib::Trim,
    Stdlib::First,
    Stdlib::Join,
    Stdlib::At,
    Stdlib::StartsWith,
    Stdlib::EndsWith,
    Stdlib::Slice,
    Stdlib::ReplaceAll,
    Stdlib::ToLowerCase,
    Stdlib::ToUpperCase,
    Stdlib::Concat,
    Stdlib::IndexOf,
    Stdlib::Split,
    Stdlib::ParseNumber,
];

/// Validate every effect of a field action that does more than assign its
/// argument. The action still runs as the engine's own declared action; the
/// host admits it only when each instruction is one of: a constant without a
/// line break, the argument, a state or local read, pure arithmetic and
/// comparison, a total standard call, a forward jump, or a store to the
/// field's own state or to other root state that is neither persisted nor
/// bound to a text input. No command, send, navigation, resource, callback or
/// backward jump is admitted, so the action ends and changes nothing else.
fn transformed(plan: &Plan, body: &[u8], field: SlotsId) -> Result<(), String> {
    use Opcode as O;
    let inputs: BTreeSet<SlotsId> = plan
        .nodes
        .iter()
        .filter(|n| n.node_type == NodeType::TextInput as u8)
        .flat_map(|n| {
            n.bindings
                .iter()
                .map(|b| plan.binding(b))
                .collect::<Vec<_>>()
        })
        .filter(|b| b.kind == BindingKind::Prop && b.id == PropId::Value as u16)
        .filter_map(|b| direct(&plan.code_at(b.expr), O::LoadSlot))
        .map(SlotsId)
        .collect();
    let mut stores_field = false;
    for op in exact_plan::bytecode::instructions(body) {
        let op = op.map_err(|_| "invalid field action")?;
        match op.op {
            O::Str
                if plan
                    .str(exact_plan::StrId(op.args[0] as u32))
                    .contains(['\r', '\n', '\0']) =>
            {
                return Err("its text constants contain a line break".into());
            }
            O::Number
            | O::Bool
            | O::Str
            | O::None
            | O::Unit
            | O::Some
            | O::LoadSlot
            | O::LoadParam
            | O::Field
            | O::Record
            | O::List
            | O::Add
            | O::Sub
            | O::Mul
            | O::Div
            | O::Rem
            | O::Neg
            | O::Eq
            | O::Ne
            | O::Lt
            | O::Le
            | O::Gt
            | O::Ge
            | O::Not
            | O::Concat
            | O::Unwrap
            | O::Pop
            | O::BindLocal
            | O::LoadLocal
            | O::DropLocal
            | O::Return => {}
            O::Jump | O::JumpIfFalse | O::JumpIfNone => {
                if op.args[0] as usize <= op.pc {
                    return Err("it jumps backward".into());
                }
            }
            O::Call => match Stdlib::from_wire(op.args[0] as u8) {
                Some(call) if TRANSFORM_CALLS.contains(&call) => {}
                Some(call) => return Err(format!("it calls `{}`", call.name())),
                None => return Err("invalid field action".into()),
            },
            O::StoreSlot => {
                let target = SlotsId(op.args[0] as u32);
                if target == field {
                    stores_field = true;
                    continue;
                }
                let state = plan.slot(target);
                let name = plan.str(state.name);
                if state.persist {
                    return Err(format!("it changes persisted state `{name}`"));
                }
                if state.owner.is_some() {
                    return Err(format!("it changes component state `{name}`"));
                }
                if inputs.contains(&target) {
                    return Err(format!("it changes `{name}`, the state of a text input"));
                }
            }
            other => return Err(format!("it has the effect {other:?}")),
        }
    }
    if !stores_field {
        return Err("it never stores the field's own state".into());
    }
    Ok(())
}

/// Check one field for the mounted-field configuration. Every unsupported
/// property or event refuses the field; nothing is admitted by omission.
pub fn mounted(plan: &Plan, node: &NodesRow) -> Result<Binding, String> {
    use PropId::*;
    if node.node_type != NodeType::TextInput as u8 {
        return Err("expected a text input".into());
    }
    let mut parent = exact_core_plan::enclosing_row(plan, node);
    for step in 0..=plan.nodes.len() {
        let Some(id) = parent else { break };
        if step == plan.nodes.len() {
            return Err("invalid field parent chain".into());
        }
        let p = plan.node(id);
        if !matches!(
            NodeType::from_wire(p.node_type),
            Some(NodeType::View | NodeType::List | NodeType::ScrollView)
        ) {
            return Err("place a mounted input in a view, list or scrolling container".into());
        }
        parent = exact_core_plan::enclosing_row(plan, &p);
    }

    let mut seen = BTreeSet::new();
    let mut slot = None;
    let mut kind = "text";
    let mut mode = None;
    let mut max_length = None;
    let mut label = false;
    let (mut min, mut max) = (None, None);
    let mut label_text = None;
    let mut title = None;
    let mut shortcut_keys = None;
    let mut multiline = false;
    for b in node.bindings.iter().map(|id| plan.binding(id)) {
        plan.check_code(b.expr)
            .map_err(|_| "invalid field binding".to_string())?;
        let data = plan.code_at(b.expr);
        let code: &[u8] = &data;
        if b.kind == BindingKind::Style {
            use exact_core_plan::vocab::StyleId;
            let style = StyleId::from_bit(u32::from(b.id)).ok_or("unknown field style")?;
            // Native child windows occupy axis-aligned rectangles.
            if matches!(
                style,
                StyleId::Transform
                    | StyleId::Rotate
                    | StyleId::RotateAxis
                    | StyleId::Translate
                    | StyleId::Scale
                    | StyleId::Perspective
            ) {
                return Err(format!(
                    "Windows native input cannot follow transformed style {style:?}"
                ));
            }
            continue;
        }
        if !seen.insert(b.id) {
            return Err("duplicate field property".into());
        }
        let text = direct(code, Opcode::Str).map(|i| plan.str(exact_plan::StrId(i)));
        match PropId::from_wire(b.id) {
            Some(Type) => match text {
                Some(t @ ("text" | "search")) => kind = t,
                Some("password") => {
                    return Err("Windows mounted inputs refuse password fields".into())
                }
                _ => return Err("use a constant text or search input type".into()),
            },
            Some(Value) => {
                slot = Some(SlotsId(
                    direct(code, Opcode::LoadSlot)
                        .ok_or("bind the field value directly to a state slot")?,
                ));
            }
            Some(InputMode) => {
                let m = text.ok_or("use a constant inputmode")?;
                mode = Some(Keyboard::parse(m)?);
            }
            Some(Maxlength) => {
                let ops = exact_plan::bytecode::instructions(code)
                    .collect::<std::result::Result<Vec<_>, _>>()
                    .map_err(|_| "invalid field maxlength")?;
                match ops.as_slice() {
                    [n, r]
                        if n.op == Opcode::Number
                            && r.op == Opcode::Return
                            && n.number.is_finite()
                            && n.number.fract() == 0.0
                            && (1.0..=4096.0).contains(&n.number) =>
                    {
                        max_length = Some(n.number as u32);
                    }
                    _ => return Err("set maxlength between 1 and 4096 on the input".into()),
                }
            }
            Some(AccessibilityLabel) => {
                label = text.is_some_and(|s| !s.trim().is_empty());
                label_text = text;
                if !label {
                    return Err("label the input with a constant aria-label".into());
                }
            }
            Some(Placeholder) => {
                text.ok_or("use a constant placeholder")?;
            }
            Some(Spellcheck) => {
                if !constant_spellcheck(plan, code) {
                    return Err("use a constant spellcheck flag".into());
                }
            }
            Some(SemanticTag) => match text {
                Some("input") => {}
                Some("textarea") => multiline = true,
                _ => return Err("use a constant input or textarea tag".into()),
            },
            Some(Id | TestId) => {
                // Identifiers are metadata; mounted identity comes from the engine.
            }
            Some(Min) => min = range_bound(code, text)?,
            Some(Max) => max = range_bound(code, text)?,
            Some(Title) => {
                title = Some(text.ok_or("use a constant title")?);
            }
            Some(AccessibilityKeyShortcuts) => {
                let t = text.ok_or("use a constant aria-keyshortcuts")?;
                shortcut_keys = Some(shortcut(t)?);
            }
            Some(prop) => {
                return Err(format!(
                    "Windows mounted input does not support property {prop:?}"
                ))
            }
            None => return Err("unknown field property".into()),
        }
    }
    if !label {
        return Err("label the input with a constant aria-label".into());
    }
    // A title that repeats the accessible name adds no tooltip text to show.
    if title.is_some() && title != label_text {
        return Err("Windows mounted input supports a title only equal to its aria-label".into());
    }
    let keyboard = mode.unwrap_or(if kind == "search" {
        Keyboard::Search
    } else {
        Keyboard::Text
    });
    if kind == "search" && keyboard != Keyboard::Search {
        return Err("use the search keyboard for a search input".into());
    }
    if multiline {
        // Enter belongs to the text, so the single-line search, range and
        // shortcut affordances stay with single-line inputs.
        if kind != "text" || mode.is_some_and(|m| m != Keyboard::Text) {
            return Err("use a plain text keyboard on a Windows mounted textarea".into());
        }
        if min.is_some() || max.is_some() {
            return Err("Windows mounted textarea does not support an integer range".into());
        }
        if shortcut_keys.is_some() {
            return Err("Windows mounted textarea does not support aria-keyshortcuts".into());
        }
    }
    let slot = slot.ok_or("give each field a value")?;
    let state = plan.slot(slot);
    if plan.type_(state.ty).kind != TypeKind::String {
        return Err("bind the field to a string".into());
    }
    if state.persist && state.owner.is_some() {
        return Err("Windows mounted inputs persist only root state".into());
    }
    let range = match (min, max) {
        (None, None) => None,
        (Some(min), Some(max)) if min <= max => Some(IntegerRange { min, max }),
        (Some(_), Some(_)) => return Err("set min no greater than max".into()),
        _ => return Err("set both min and max for an integer input".into()),
    };
    if range.is_some() && kind != "text" {
        return Err("constrain only a text input to an integer range".into());
    }
    if let (Some(r), Some(m)) = (range, max_length) {
        if (r.max.to_string().len() as u32) > m {
            return Err("maxlength cannot hold the input's maximum".into());
        }
    }
    if let Some(id) = direct(&plan.code_at(state.init), Opcode::Str) {
        let initial = plan.str(exact_plan::StrId(id));
        if !multiline {
            check_input(initial)?;
        }
        let initial = normalize_breaks(initial);
        let initial = initial.as_ref();
        if initial.contains('\0')
            || max_length.is_some_and(|m| initial.encode_utf16().count() > m as usize)
            || range.is_some_and(|r| !r.accepts(initial))
        {
            return Err("initial field value is outside its text limits".into());
        }
    }

    let mut input = false;
    let mut change = false;
    let mut submit = false;
    let mut focus = false;
    let mut blur = false;
    let mut transform = false;
    for h in node.handlers.iter().map(|id| plan.handler(id)) {
        let action = plan.action(h.action);
        if !h.args.is_empty() {
            return Err("use field actions without bound arguments".into());
        }
        match h.event {
            EventKind::Input | EventKind::Change if !input && !change => {
                let mut assign = Asm::new();
                assign.load_param(0).store_slot(slot);
                let param = action.params.iter().next().map(|id| plan.param(id));
                if action.params.len != 1
                    || param.is_none_or(|p| plan.type_(p.ty).kind != TypeKind::String)
                {
                    return Err(format!(
                        "assign the input argument only to the field's own state `{}`",
                        plan.str(state.name)
                    ));
                }
                if plan.code(action.body) != assign.finish().as_slice() {
                    if multiline {
                        return Err(format!(
                            "assign the input argument only to the textarea's own state `{}`; Windows mounted textareas do not admit transforming actions",
                            plan.str(state.name)
                        ));
                    }
                    let refuse = |why: String| {
                        format!(
                            "assign the input argument only to the field's own state `{}`, or transform it in an action whose effects Windows can check: {why}",
                            plan.str(state.name)
                        )
                    };
                    if state.persist || state.owner.is_some() {
                        return Err(refuse(
                            "a transforming action must own nonpersistent root state".into(),
                        ));
                    }
                    if range.is_some() || max_length.is_some() {
                        return Err(refuse(
                            "a transforming action cannot also have an integer range or maxlength"
                                .into(),
                        ));
                    }
                    transformed(plan, plan.code(action.body), slot).map_err(refuse)?;
                    transform = true;
                }
                if h.event == EventKind::Input {
                    input = true;
                } else {
                    change = true;
                }
            }
            EventKind::Input | EventKind::Change => {
                return Err("use either one input or one change action for a field".into())
            }
            EventKind::Submit if multiline => {
                return Err(
                    "Enter inserts a line break in a Windows mounted textarea; remove its submit action"
                        .into(),
                )
            }
            EventKind::Submit if !submit && action.params.len == 0 => submit = true,
            EventKind::Focus if !focus && action.params.len == 0 => focus = true,
            EventKind::Blur if !blur && action.params.len == 0 => blur = true,
            event => {
                return Err(format!(
                    "Windows mounted input does not support field event {event:?}"
                ))
            }
        }
    }
    if !input && !change {
        return Err("supply an input or change action for each field".into());
    }
    Ok(Binding {
        slot,
        keyboard,
        max_length,
        commit: if input { Commit::Input } else { Commit::Change },
        persistent: state.persist,
        range,
        shortcut: shortcut_keys,
        transform,
        multiline,
    })
}

#[cfg(test)]
mod tests {
    use super::normalize_breaks;

    #[test]
    fn line_breaks_normalize_without_losing_intentional_lines() {
        for (from, to) in [
            ("", ""),
            ("plain", "plain"),
            ("a\nb", "a\nb"),
            ("a\r\nb", "a\nb"),
            ("a\rb", "a\nb"),
            ("\r\n\r\n", "\n\n"),
            ("\r\r\n", "\n\n"),
            ("\n\r", "\n\n"),
            ("end\r", "end\n"),
            ("🦊\r\n日本\r", "🦊\n日本\n"),
        ] {
            assert_eq!(normalize_breaks(from), to, "{from:?}");
        }
        assert!(matches!(
            normalize_breaks("a\nb"),
            std::borrow::Cow::Borrowed(_)
        ));
    }
}
