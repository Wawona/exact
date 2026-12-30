//! Native editors for fields mounted by routes, conditions and keyed rows.
use super::settings::Settings;
use super::{admit, Face, Keyboard};
use crate::{Display, Host, Message, Sources, Targets};
use display::{paint::Control, Rect};
use exact_plan::{NodesId, SlotsId};
use exact_scene::Kind;
use exact_windows_editor::{Document, Field};
use std::ops::Range;
use std::sync::{atomic::Ordering, Arc};

/// Maximum number of simultaneously visible native editors in one window.
pub const MAX_MOUNTED_FIELDS: usize = 64;

/// Typed native host configuration. Permanent editors retain their old contract.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Configuration {
    #[default]
    Permanent,
    Mounted,
}

/// Built-in native host configuration for mounted fields.
pub struct MountedFields;

impl crate::Calls for MountedFields {
    fn call(&mut self, source: &str, arguments: &[exact_plan::Value], answer: crate::Answer) {
        ().call(source, arguments, answer);
    }
}

impl Sources for MountedFields {
    const NAMES: &'static [&'static str] = &[];
    const FIELDS: Configuration = Configuration::Mounted;
}

/// Mounted fields whose persisted root state is kept in this store.
#[derive(Clone)]
pub struct PersistentFields(pub Arc<dyn super::Backing>);

impl crate::Calls for PersistentFields {
    fn call(&mut self, source: &str, arguments: &[exact_plan::Value], answer: crate::Answer) {
        ().call(source, arguments, answer);
    }
}

impl Sources for PersistentFields {
    const NAMES: &'static [&'static str] = &[];
    const FIELDS: Configuration = Configuration::Mounted;
    fn field_settings(&self) -> Option<Arc<dyn super::Backing>> {
        Some(self.0.clone())
    }
}

/// One navigation visit that owns a mounted field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RouteInstance {
    pub node: u32,
    pub generation: u32,
    pub visit: u64,
}

/// Stable only while one visible, active editor remains mounted.
/// Leaving, hiding or replacing the editor or its model retires this identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldId {
    pub declaration: NodesId,
    pub route: Option<RouteInstance>,
    pub mount: u64,
    native: Field,
}

impl FieldId {
    pub fn node(&self) -> u32 {
        self.native.node
    }
    pub fn generation(&self) -> u64 {
        self.native.generation
    }
    pub fn native(&self) -> Field {
        self.native
    }
}

/// Input captured for one mounted editor.
#[derive(Clone, PartialEq, Eq)]
pub enum FieldAction {
    Focus,
    Blur,
    Edit {
        revision: u64,
        replaced: Range<usize>,
        inserted: String,
        composing: bool,
    },
    Select(Range<usize>),
    EndComposition,
    CancelComposition,
    /// Escape: discard a draft that has not reached the model.
    Revert,
    Submit {
        revision: u64,
    },
    Tab {
        back: bool,
    },
}

impl std::fmt::Debug for FieldAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Text may be private; diagnostics name only the action.
        f.write_str(match self {
            Self::Focus => "Focus",
            Self::Blur => "Blur",
            Self::Edit { .. } => "Edit",
            Self::Select(_) => "Select",
            Self::EndComposition => "EndComposition",
            Self::CancelComposition => "CancelComposition",
            Self::Revert => "Revert",
            Self::Submit { .. } => "Submit",
            Self::Tab { .. } => "Tab",
        })
    }
}

/// Observable state of one mounted editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldState {
    pub id: FieldId,
    pub slot: SlotsId,
    pub draft: String,
    pub selection: Range<usize>,
    pub composing: bool,
    pub revision: u64,
    pub focused: bool,
    pub keyboard: Keyboard,
    pub area: Rect,
    /// The draft has not reached the model yet.
    pub pending: bool,
    /// Why the last edit or commit was refused, until one is accepted.
    pub rejection: Option<Rejection>,
    pub commit: admit::Commit,
    pub persistent: bool,
}

/// A refused edit or commit. The model and any persisted value are unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rejection {
    /// An integer field received a character other than a decimal digit.
    NotNumeric,
    /// The committed text is not an integer within the field's min and max.
    OutOfRange,
    /// The settings store did not write the value durably.
    Persistence(String),
    /// The engine did not apply the field's action; the store was restored.
    NotApplied,
}

pub(crate) struct Delivery {
    id: FieldId,
    displayed: u64,
    action: FieldAction,
}

struct Editor {
    id: FieldId,
    binding: admit::Binding,
    face: Face,
    draft: String,
    /// The text the model holds for this editor.
    model: String,
    rejection: Option<Rejection>,
    selection: Range<usize>,
    composition: Option<(String, Range<usize>)>,
    revision: u64,
    presented: bool,
}

#[derive(Default)]
pub(crate) struct Registry {
    editors: Vec<Editor>,
    next: u64,
    settings: Option<Arc<Settings>>,
}

fn route<C: Sources>(host: &Host<C>, node: u32) -> Result<Option<RouteInstance>, String> {
    let scene = host.snapshot();
    let entries = scene.entries();
    for n in std::iter::successors(Some(node), |&n| scene.parent(n)) {
        let mut owners = entries.iter().filter(|(e, _)| e.node == n);
        if let Some((e, _)) = owners.next() {
            if owners.any(|(other, _)| other.visit != e.visit) {
                return Err("a mounted field has ambiguous navigation ownership".into());
            }
            let generation = scene
                .item(n)
                .ok_or("the field's route is no longer mounted")?
                .node
                .generation;
            return Ok(Some(RouteInstance {
                node: n,
                generation,
                visit: e.visit,
            }));
        }
    }
    Ok(None)
}

fn area(controls: &[Control], node: u32, size: (u32, u32)) -> Rect {
    controls
        .iter()
        .find(|c| c.node == node)
        .map(|c| c.rect.intersect(c.clip).intersect(controls_viewport(size)))
        .unwrap_or_default()
}

fn controls_viewport(size: (u32, u32)) -> Rect {
    Rect::snap(0., 0., size.0 as f32, size.1 as f32)
}

fn boundary(text: &str, at: usize) -> bool {
    let mut units = 0;
    if at == 0 {
        return true;
    }
    for c in text.chars() {
        units += c.len_utf16();
        if units == at {
            return true;
        }
        if units > at {
            return false;
        }
    }
    false
}

impl Editor {
    /// The model's text as this editor shows it. A multiline editor holds
    /// LF breaks only; the model keeps whatever line endings it stored until
    /// a typed draft replaces it, so an unedited field never writes back.
    fn shown(&self) -> std::borrow::Cow<'_, str> {
        if self.binding.multiline {
            admit::normalize_breaks(&self.model)
        } else {
            std::borrow::Cow::Borrowed(self.model.as_str())
        }
    }

    fn settled(&self) -> bool {
        self.draft == self.shown()
    }

    fn live<C: Sources>(&self, host: &Host<C>) -> Result<bool, String> {
        let scene = host.snapshot();
        let node = self.id.node();
        if scene.header.session != self.id.native.session
            || scene.item(node).is_none_or(|i| {
                u64::from(i.node.generation) != self.id.generation()
                    || Kind::of(i.node.kind) != Some(Kind::Field)
            })
            || host.live_generation(node).map(u64::from) != Some(self.id.generation())
            || host.field_declaration(node) != Some(self.id.declaration)
            || !host.field_active(node)
        {
            return Ok(false);
        }
        Ok(route(host, node)? == self.id.route && host.field_text(node) == self.model)
    }
}

impl Registry {
    pub(crate) fn with_settings(settings: Option<Arc<Settings>>) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    pub(crate) fn settings(&self) -> Option<&Arc<Settings>> {
        self.settings.as_ref()
    }

    /// Focus the one visible field whose aria-keyshortcuts names this chord.
    /// A focused field owns the keyboard, so its keys are never taken.
    pub(crate) fn shortcut<C: Sources>(
        &mut self,
        host: &mut Host<C>,
        key: &str,
        held: crate::Held,
        repeat: bool,
    ) -> Result<bool, String> {
        if self
            .editors
            .iter()
            .any(|e| host.focus() == Some(e.id.node()))
        {
            return Ok(false);
        }
        let mut owners = self.editors.iter().filter(|e| {
            e.presented
                && host.field_active(e.id.node())
                && e.binding
                    .shortcut
                    .is_some_and(|s| s.matches(key, held.meta, held.control, held.alt, held.shift))
        });
        let (Some(owner), None) = (owners.next(), owners.next()) else {
            // None, or an ambiguous chord: leave the key to the page.
            return Ok(false);
        };
        let node = owner.id.node();
        if !repeat {
            host.native_field_focus(Some(node))?;
        }
        Ok(true)
    }

    /// Remove retired editors without creating new ones from an old frame.
    pub(crate) fn retain_live<C: Sources>(&mut self, host: &mut Host<C>) -> Result<(), String> {
        let mut old = std::mem::take(&mut self.editors);
        let mut failure = None;
        for e in old.drain(..) {
            match e.live(host) {
                Ok(true) => self.editors.push(e),
                Ok(false) => {
                    // Another live instance may now occupy the same node id.
                    // Clear focus only if it still names the retired field.
                    if host.focus() == Some(e.id.node()) {
                        if let Err(err) = host.native_field_focus(None) {
                            failure.get_or_insert(err);
                        }
                    }
                }
                Err(err) => {
                    failure.get_or_insert(err);
                }
            }
        }
        match failure {
            Some(e) => Err(e),
            None => Ok(()),
        }
    }

    /// Reconcile with the controls of the frame being prepared.
    pub(crate) fn sync<C: Sources>(
        &mut self,
        host: &mut Host<C>,
        controls: &[Control],
    ) -> Result<(), String> {
        self.retain_live(host)?;
        let size = host.size();
        let scene = host.snapshot();
        let mut visible = Vec::new();
        for node in scene.reading_order() {
            if !scene
                .item(node)
                .is_some_and(|i| Kind::of(i.node.kind) == Some(Kind::Field))
                || !host.field_active(node)
            {
                continue;
            }
            let a = area(controls, node, size);
            if !a.is_empty() {
                visible.push((node, a));
            }
        }
        if visible.len() > MAX_MOUNTED_FIELDS {
            return Err("too many visible native inputs in one Windows window".into());
        }
        for (i, (_, a)) in visible.iter().enumerate() {
            if visible[i + 1..]
                .iter()
                .any(|(_, b)| !a.intersect(*b).is_empty())
            {
                return Err("place native inputs in separate rectangles".into());
            }
        }

        let mut previous = std::mem::take(&mut self.editors);
        let mut next = Vec::new();
        for (node, a) in visible {
            if let Some(index) = previous.iter().position(|e| e.id.node() == node) {
                let mut e = previous.remove(index);
                e.face.area = a;
                e.face.colors = host.dark_field_colors(node);
                next.push(e);
                continue;
            }
            let declaration = host
                .field_declaration(node)
                .ok_or("visible input has no live field declaration")?;
            let plan = host.field_plan();
            let binding = admit::mounted(plan, &plan.node(declaration))
                .map_err(|e| format!("Windows field #{}: {e}", declaration.0))?;
            if binding.persistent && self.settings.is_none() {
                return Err(format!(
                    "Windows mounted input #{}: persisted state `{}` has no field settings store in this window",
                    declaration.0,
                    plan.str(plan.slot(binding.slot).name)
                ));
            }
            let meta = host
                .companion()
                .nodes
                .get(&node)
                .ok_or("visible input has no field metadata")?;
            let model = host.field_text(node);
            // The document boundary: a textarea's editor receives LF breaks.
            let initial = if binding.multiline {
                admit::normalize_breaks(model)
            } else {
                std::borrow::Cow::Borrowed(model)
            };
            let initial = initial.as_ref();
            if initial.contains(['\r', '\0'])
                || (!binding.multiline && initial.contains('\n'))
                || binding
                    .max_length
                    .is_some_and(|m| initial.encode_utf16().count() > m as usize)
            {
                return Err("mounted input has an invalid initial value".into());
            }
            let mut face = Face::project(
                host.snapshot(),
                meta,
                node,
                a,
                Arc::from(initial),
                Some(binding.keyboard),
            );
            if face.secure || face.read_only {
                return Err("Windows mounted input requires an editable plain field".into());
            }
            if face.multiline != binding.multiline {
                return Err(
                    "Windows mounted input disagrees with its declaration about line breaks".into(),
                );
            }
            if face.multiline {
                // Enter inserts a line break; it never submits a textarea.
                face.submit = false;
            }
            face.max_length = binding.max_length;
            face.colors = host.dark_field_colors(node);
            self.next = self
                .next
                .checked_add(1)
                .ok_or("Windows field mount identities are exhausted")?;
            let id = FieldId {
                declaration,
                route: route(host, node)?,
                mount: self.next,
                native: face.field,
            };
            face.mounted = Some(id);
            let end = initial.encode_utf16().count();
            next.push(Editor {
                id,
                binding,
                draft: initial.to_owned(),
                model: model.to_owned(),
                rejection: None,
                face,
                selection: end..end,
                composition: None,
                revision: 0,
                presented: false,
            });
        }
        for retired in previous {
            if host.focus() == Some(retired.id.node()) {
                host.native_field_focus(None)?;
            }
        }
        self.editors = next;
        // Focus may remain on another kind of control. A field that has no
        // visible native editor must not keep or acquire keyboard focus.
        if let Some(node) = host.focus() {
            if host
                .snapshot()
                .item(node)
                .is_some_and(|i| Kind::of(i.node.kind) == Some(Kind::Field))
                && !self.editors.iter().any(|e| e.id.node() == node)
            {
                host.native_field_focus(None)?;
            }
        }
        Ok(())
    }

    pub(crate) fn presented(&mut self) {
        for e in &mut self.editors {
            e.presented = true;
        }
    }

    pub(crate) fn contains(&self, node: u32) -> bool {
        self.editors.iter().any(|e| e.id.node() == node)
    }

    pub(crate) fn focused<C: Sources>(&self, host: &Host<C>) -> bool {
        self.editors
            .iter()
            .any(|e| host.focus() == Some(e.id.node()) && host.field_active(e.id.node()))
    }

    #[cfg(windows)]
    pub(crate) fn faces(&self) -> Vec<Face> {
        self.editors
            .iter()
            .filter(|e| e.presented)
            .map(|e| {
                let mut face = e.face.clone();
                face.initial = Arc::from(e.draft.as_str());
                face.revision = e.revision;
                face
            })
            .collect()
    }
}

impl Targets {
    /// Capture an action for the mounted editor displayed in this window.
    pub fn mounted_field(&self, id: FieldId, action: FieldAction) -> Message {
        let mut message = self.capture(crate::Input::Tick);
        let displayed = message.version;
        message.field = Some(super::Event::Mounted(Box::new(Delivery {
            id,
            displayed,
            action,
        })));
        message
    }
}

impl<C: Sources> Display<C> {
    /// Failures the field settings store recorded; empty without a store.
    pub fn field_settings_failures(&self) -> Vec<String> {
        self.view
            .mounted
            .settings()
            .map(|s| s.failures())
            .unwrap_or_default()
    }

    /// Writes the field settings store published without proven durability,
    /// and compensations it skipped because another window saved a newer
    /// value; empty without a store.
    pub fn field_settings_notices(&self) -> Vec<String> {
        self.view
            .mounted
            .settings()
            .map(|s| s.notices())
            .unwrap_or_default()
    }

    /// Visible native editors and their independent drafts, in reading order.
    pub fn mounted_fields(&self) -> Vec<FieldState> {
        self.view
            .mounted
            .editors
            .iter()
            .map(|e| FieldState {
                id: e.id,
                slot: e.binding.slot,
                draft: e.draft.clone(),
                selection: e.selection.clone(),
                composing: e.composition.is_some(),
                revision: e.revision,
                focused: self.host.focus() == Some(e.id.node()),
                keyboard: e.binding.keyboard,
                area: e.face.area,
                pending: !e.settled(),
                rejection: e.rejection.clone(),
                commit: e.binding.commit,
                persistent: e.binding.persistent,
            })
            .collect()
    }

    pub(crate) fn deliver_mounted(&mut self, delivery: Delivery, shown: u64) -> Result<(), String> {
        if C::FIELDS != Configuration::Mounted {
            return Ok(());
        }
        self.view.mounted.retain_live(&mut self.host)?;
        let Delivery {
            id,
            displayed,
            action,
        } = delivery;
        let current = self.view.targets.version.load(Ordering::Acquire);
        if displayed == 0 || displayed > shown || shown > current {
            return Ok(());
        }
        let Some(index) = self
            .view
            .mounted
            .editors
            .iter()
            .position(|e| e.id == id && e.presented)
        else {
            return Ok(());
        };
        let node = id.node();
        let focused = self.host.focus() == Some(node);
        match action {
            FieldAction::Focus => {
                if !self.host.field_active(node) {
                    return Ok(());
                }
                if !focused {
                    // Leaving another editor commits its draft, as blur would.
                    if let Some(other) = self.focused_editor() {
                        self.settle_draft(other)?;
                        // That commit may have retired this editor.
                        if !self.view.mounted.editors[index].live(&self.host)? {
                            return self.view.mounted.retain_live(&mut self.host);
                        }
                    }
                    // Moving focus ends the previous editor's logical composition.
                    for other in &mut self.view.mounted.editors {
                        other.composition = None;
                    }
                    self.host.native_field_focus(Some(node))?;
                }
            }
            FieldAction::Blur => {
                if focused {
                    self.view.mounted.editors[index].composition = None;
                    self.settle_draft(index)?;
                    self.host.native_field_focus(None)?;
                }
            }
            _ if !focused => {}
            FieldAction::Edit {
                revision,
                replaced,
                inserted,
                composing,
            } => {
                let e = &mut self.view.mounted.editors[index];
                if e.revision.checked_add(1) != Some(revision) {
                    return Err("out of order input edit".into());
                }
                // Native editors insert LF for Enter and normalize pasted
                // CRLF and CR; a CR reaching the draft is refused.
                if inserted.contains(['\r', '\0'])
                    || (!e.binding.multiline && inserted.contains('\n'))
                {
                    return Err("invalid text field edit".into());
                }
                let mut units: Vec<u16> = e.draft.encode_utf16().collect();
                let limit = e.binding.max_length.unwrap_or(i32::MAX as u32) as usize;
                if replaced.start > replaced.end
                    || replaced.end > units.len()
                    || !boundary(&e.draft, replaced.start)
                    || !boundary(&e.draft, replaced.end)
                    || units.len() - (replaced.end - replaced.start)
                        + inserted.encode_utf16().count()
                        > limit
                {
                    return Err("invalid text field edit".into());
                }
                let caret = replaced.start + inserted.encode_utf16().count();
                units.splice(replaced, inserted.encode_utf16());
                let value =
                    String::from_utf16(&units).map_err(|_| "input edit splits a character")?;
                if e.binding.range.is_some() && !admit::IntegerRange::digits(&value) {
                    // Refuse the character; rebuild the native editor from the draft.
                    e.rejection = Some(Rejection::NotNumeric);
                    e.composition = None;
                    return self.rebuild(index);
                }
                let before = (e.draft.clone(), e.selection.clone());
                let baseline = e.composition.clone();
                let commit = e.binding.commit;
                e.draft = value.clone();
                e.selection = caret..caret;
                e.revision = revision;
                e.composition = if composing {
                    Some(baseline.unwrap_or(before))
                } else {
                    None
                };
                if commit == admit::Commit::Input {
                    let in_range = e.binding.range.is_none_or(|r| r.accepts(&value));
                    if in_range {
                        self.commit_draft(index)?;
                    } else {
                        // Keep typing toward a valid value; the model is unchanged.
                        e.rejection = Some(Rejection::OutOfRange);
                    }
                }
            }
            FieldAction::Select(selection) => {
                let e = &mut self.view.mounted.editors[index];
                let mut doc = Document::new(id.native, shown, &e.draft)
                    .map_err(|_| "invalid text field selection")?;
                doc.select(selection.clone())
                    .map_err(|_| "invalid text field selection")?;
                e.selection = selection;
            }
            FieldAction::EndComposition => {
                self.view.mounted.editors[index].composition = None;
            }
            FieldAction::CancelComposition => {
                let e = &mut self.view.mounted.editors[index];
                if let Some((before, selection)) = e.composition.take() {
                    if e.binding.commit == admit::Commit::Input && before != e.shown() {
                        self.host.enter(node, before.clone())?;
                        let e = &mut self.view.mounted.editors[index];
                        e.model = self.host.field_text(node).to_owned();
                    }
                    let e = &mut self.view.mounted.editors[index];
                    if e.binding.transform && e.model != before {
                        // The action transformed the restored text again.
                        let end = e.model.encode_utf16().count();
                        e.draft = e.model.clone();
                        e.selection = end..end;
                    } else {
                        e.draft = before;
                        e.selection = selection;
                    }
                    // Retire this editor so its native control is rebuilt from
                    // the restored draft. Preserve focus only for that same
                    // visible field; queued edits from the cancelled one fail.
                    self.rebuild(index)?;
                }
            }
            FieldAction::Revert => {
                let e = &mut self.view.mounted.editors[index];
                if e.composition.is_none() && !e.settled() {
                    e.draft = e.shown().into_owned();
                    let end = e.draft.encode_utf16().count();
                    e.selection = end..end;
                    self.rebuild(index)?;
                }
            }
            FieldAction::Submit { revision } => {
                let e = &self.view.mounted.editors[index];
                if e.face.submit
                    && !e.binding.multiline
                    && e.revision == revision
                    && e.composition.is_none()
                {
                    if self.settle_draft(index)? {
                        self.host.submit(node)?;
                    }
                }
            }
            FieldAction::Tab { back } => {
                self.settle_draft(index)?;
                let held = crate::Held {
                    shift: back,
                    ..Default::default()
                };
                // A presented provider view between two stops is a stop too.
                #[cfg(feature = "native-views")]
                let after = crate::native_views::stroke(
                    &mut self.host,
                    self.view.views.as_ref(),
                    "Tab",
                    held,
                    false,
                )?;
                #[cfg(not(feature = "native-views"))]
                let after = self.host.stroke("Tab", held, false)?;
                if after != display::After::Stay {
                    return Err("field traversal closed the window".into());
                }
            }
        }
        self.view.mounted.retain_live(&mut self.host)
    }

    fn focused_editor(&self) -> Option<usize> {
        let focus = self.host.focus()?;
        self.view
            .mounted
            .editors
            .iter()
            .position(|e| e.id.node() == focus)
    }

    /// Give the editor a new identity so its native control is rebuilt from
    /// the current draft. Deliveries to the old identity are dropped.
    fn rebuild(&mut self, index: usize) -> Result<(), String> {
        let r = &mut self.view.mounted;
        r.next = r
            .next
            .checked_add(1)
            .ok_or("Windows field mount identities are exhausted")?;
        let e = &mut r.editors[index];
        e.id.mount = r.next;
        e.face.mounted = Some(e.id);
        e.face.initial = Arc::from(e.draft.as_str());
        e.revision = 0;
        e.presented = false;
        self.host.invalidate_field_frame();
        Ok(())
    }

    /// Commit a pending draft on blur, Enter or traversal. A refused commit
    /// restores the model's text. Returns whether the draft reached the model.
    fn settle_draft(&mut self, index: usize) -> Result<bool, String> {
        let e = &self.view.mounted.editors[index];
        if e.settled() {
            return Ok(true);
        }
        if self.commit_draft(index)? {
            return Ok(true);
        }
        let e = &mut self.view.mounted.editors[index];
        e.draft = e.shown().into_owned();
        let end = e.draft.encode_utf16().count();
        e.selection = end..end;
        e.composition = None;
        self.rebuild(index)?;
        Ok(false)
    }

    /// Validate, persist, then apply a draft through the field's own action.
    /// A persisted value is written before the action runs; when the write
    /// fails nothing changes, and when the engine does not apply the value the
    /// previous stored text is restored.
    fn commit_draft(&mut self, index: usize) -> Result<bool, String> {
        let e = &mut self.view.mounted.editors[index];
        let (node, binding, value) = (e.id.node(), e.binding, e.draft.clone());
        if binding.range.is_some_and(|r| !r.accepts(&value)) {
            e.rejection = Some(Rejection::OutOfRange);
            return Ok(false);
        }
        let prepared = if binding.persistent {
            let settings = self
                .view
                .mounted
                .settings
                .clone()
                .ok_or("persisted field state requires a field settings store")?;
            match settings.prepare(self.host.field_plan(), binding.slot, &value) {
                Ok(previous) => Some((settings, previous)),
                Err(failure) => {
                    self.view.mounted.editors[index].rejection =
                        Some(Rejection::Persistence(failure));
                    return Ok(false);
                }
            }
        } else {
            None
        };
        let entered = self.host.enter(node, value.clone());
        if let Some((settings, previous)) = prepared {
            let plan = self.host.field_plan();
            let name = plan.str(plan.slot(binding.slot).name);
            let applied = entered.is_ok() && self.host.root_string(name) == Some(value.as_str());
            let restored = settings.finish(self.host.field_plan(), binding.slot, previous, applied);
            if !applied {
                entered?;
                restored?;
                self.view.mounted.editors[index].rejection = Some(Rejection::NotApplied);
                return Ok(false);
            }
        }
        entered?;
        if binding.transform {
            return self.adopt_transformed(index, value);
        }
        let e = &mut self.view.mounted.editors[index];
        e.model = value;
        e.rejection = None;
        Ok(true)
    }

    /// After a transforming action ran in the engine, adopt the text the model
    /// now holds. When it differs from what was typed, the editor is rebuilt
    /// from it under a new identity, ending any composition and dropping
    /// queued edits to the old identity; focus stays on the same field.
    fn adopt_transformed(&mut self, index: usize, typed: String) -> Result<bool, String> {
        let e = &self.view.mounted.editors[index];
        let node = e.id.node();
        let plan = self.host.field_plan();
        let name = plan.str(plan.slot(e.binding.slot).name);
        let held = self
            .host
            .root_string(name)
            .ok_or("a transformed field's state is not a string")?;
        // The editor reads what the scene publishes; both must agree.
        if self.host.field_text(node) != held {
            return Err(format!(
                "the field for `{name}` does not show the value its action stored"
            ));
        }
        if held.contains(['\r', '\n', '\0']) {
            return Err(format!(
                "the action for `{name}` stored a value a single-line input cannot show"
            ));
        }
        let held = held.to_owned();
        let e = &mut self.view.mounted.editors[index];
        e.rejection = None;
        if held == typed {
            e.model = held;
            return Ok(true);
        }
        let end = held.encode_utf16().count();
        e.model = held.clone();
        e.draft = held;
        e.selection = end..end;
        e.composition = None;
        self.rebuild(index)?;
        Ok(true)
    }
}

#[cfg(windows)]
impl Delivery {
    pub(crate) fn set_displayed(&mut self, displayed: u64) {
        self.displayed = displayed;
    }
}
