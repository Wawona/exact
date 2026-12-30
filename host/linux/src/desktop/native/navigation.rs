//! Typed navigation selection: a navigation landmark containing a listbox
//! and direct, scalar option actions. The engine remains the selection owner.
//! No generic ListItem pool or fixed-position duplicate row participates.
use super::*;
use gtk4::{ListBox, ListBoxRow, Orientation, SelectionMode};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::desktop) enum Part {
    List,
    Row,
}

#[derive(Default)]
pub(in crate::desktop) struct Plan {
    parts: HashMap<Target, Part>,
    owners: Vec<(Target, Vec<(Target, bool)>)>,
}

fn simple(c: &Control) -> bool {
    #[cfg(feature = "shortcut-menu")]
    if c.meta.context_popover.is_some() || c.meta.auto_menu {
        return false;
    }
    #[cfg(feature = "transfers")]
    if c.transfer.is_some() {
        return false;
    }
    c.port.is_none()
        && c.sticky.is_none()
        && c.material.is_none()
        && c.background.as_ref().is_none_or(|p| {
            p.background_light & 255 == 0
                && p.top == 0.
                && p.right == 0.
                && p.bottom == 0.
                && p.left == 0.
        })
        && c.menu.is_none()
        && c.handle.is_none()
        && !c.meta.has_gesture
        && !c.meta.has_hover
        && !c.meta.has_key
        && !c.meta.has_submit
        && !c.meta.height_drag
        && !c.meta.height_owner
        && !c.meta.retain_focus
        && !c.meta.negative_tab_index
        && c.meta.href.is_none()
        && c.meta.popover.is_none()
        && !c.meta.toggle
        && !c.meta.destructive
        && c.meta.button_style.is_none()
        && c.meta.tint.is_none()
        && !c.meta.pointer_ignored
        && c.meta.opacity == 1.
        && !c.hidden
        && !c.multiline
}

impl Plan {
    pub(in crate::desktop) fn read(controls: &[Control]) -> Result<Self, String> {
        if !controls.iter().any(|c| c.role == Role::Listbox) {
            return Ok(Self::default());
        }
        let by_target = controls
            .iter()
            .map(|c| (c.target, c))
            .collect::<HashMap<_, _>>();
        let mut children: HashMap<Target, Vec<&Control>> = HashMap::new();
        for c in controls {
            if let Some(parent) = c.parent {
                children.entry(parent).or_default().push(c);
            }
        }
        let mut plan = Self::default();
        for owner in controls.iter().filter(|c| {
            c.role == Role::Listbox
                && c.parent
                    .and_then(|p| by_target.get(&p))
                    .is_some_and(|p| p.role == Role::Navigation)
        }) {
            if owner.kind != Kind::Box
                || !owner.group
                || !simple(owner)
                || owner.meta.has_press
                || owner.name.trim().is_empty()
                || owner.rect.w <= 0
                || owner.rect.h < 0
                || owner
                    .parent
                    .and_then(|p| by_target.get(&p))
                    .is_some_and(|p| p.port.is_some())
            {
                return Err("Linux native navigation list requires a plain listbox owner".into());
            }
            let mut bottom = 0i32;
            let mut selected = false;
            let mut rows = Vec::new();
            for row in children.get(&owner.target).into_iter().flatten() {
                let current = row.state & state::SELECTED != 0;
                if row.role != Role::Option
                    || !matches!(row.kind, Kind::Button | Kind::Pressable)
                    || !row.meta.has_press
                    || row.group
                    || !simple(row)
                    || row.title.trim().is_empty()
                    || row.symbol.is_some()
                    || row.graphic.is_some()
                    || row.photo.is_some()
                    || row.runs.len() > 1
                    || row.state
                        & (state::CHECKED | state::PRESSED | state::EXPANDED | state::COLLAPSED)
                        != 0
                    || children.contains_key(&row.target)
                    || row.modal != owner.modal
                    || row.target.visit != owner.target.visit
                    || row.rect.x != 0
                    || row.rect.w != owner.rect.w
                    || row.rect.y != bottom
                    || row.rect.h <= 0
                    || (current && selected)
                {
                    return Err("Linux native navigation list requires contiguous scalar option actions, with at most one selected row".into());
                }
                bottom = bottom
                    .checked_add(row.rect.h)
                    .ok_or("Linux navigation row geometry overflow")?;
                selected |= current;
                if plan.parts.insert(row.target, Part::Row).is_some() {
                    return Err("duplicate native navigation row identity".into());
                }
                rows.push((row.target, current));
            }
            // Authored contiguous row minima may leave trailing space for the
            // stock theme's own list padding. GTK owns the actual row geometry.
            if bottom > owner.rect.h {
                return Err("Linux native navigation row minima exceed the owner".into());
            }
            if plan.parts.insert(owner.target, Part::List).is_some() {
                return Err("duplicate native navigation owner identity".into());
            }
            plan.owners.push((owner.target, rows));
        }
        Ok(plan)
    }

    pub(in crate::desktop) fn exclusive(
        &self,
        reordering: bool,
        workspace: bool,
    ) -> Result<(), String> {
        if !self.owners.is_empty() && reordering {
            return Err(
                "Linux native navigation list cannot share an explicit reorder chain".into(),
            );
        }
        if !self.owners.is_empty() && workspace {
            return Err(
                "Linux native navigation list requires an independent workspace owner".into(),
            );
        }
        Ok(())
    }

    // A presentation receipt contains only enabled exact owner/row
    // identities from this same typed plan. It is not a selection model.
    pub(in crate::desktop) fn bindings(
        &self,
        controls: &[Control],
    ) -> std::collections::HashSet<(Target, Target)> {
        if self.owners.is_empty() {
            return Default::default();
        }
        let enabled = controls
            .iter()
            .filter(|c| c.enabled && !c.hidden)
            .map(|c| c.target)
            .collect::<std::collections::HashSet<_>>();
        let mut bindings = std::collections::HashSet::new();
        for (owner, rows) in &self.owners {
            if !enabled.contains(owner) {
                continue;
            }
            for (row, _) in rows {
                if enabled.contains(row) {
                    bindings.insert((*owner, *row));
                }
            }
        }
        bindings
    }

    pub(in crate::desktop) fn part(&self, target: Target) -> Option<Part> {
        self.parts.get(&target).copied()
    }

    pub(in crate::desktop) fn sync(self, widgets: &Widgets) -> Result<(), String> {
        for (owner, targets) in self.owners {
            let native = widgets
                .get(&owner)
                .ok_or("missing native navigation owner")?;
            let list = native
                .navigation_list
                .as_ref()
                .ok_or("missing GtkListBox owner")?;
            let mut rows = Vec::with_capacity(targets.len());
            for (target, selected) in targets {
                let row = widgets
                    .get(&target)
                    .ok_or("missing native navigation row")?
                    .widget
                    .downcast_ref::<ListBoxRow>()
                    .ok_or("missing GtkListBoxRow")?;
                rows.push((target, row.clone(), selected));
            }
            list.sync(&rows)?;
        }
        Ok(())
    }
}

#[derive(Default)]
struct Selection {
    applying: Cell<bool>,
    committed: RefCell<Option<ListBoxRow>>,
    pending: Cell<Option<Target>>,
    // A native widget only belongs to its exact generation and visit.
    targets: RefCell<HashMap<ListBoxRow, Target>>,
}

impl Selection {
    fn restore(&self, list: &ListBox) {
        let previous = self.applying.replace(true);
        // Only an actual mounted/selectable row from the committed frame may
        // be selected. An insensitive committed row (e.g. a covered page) is
        // still model state, never a user action.
        let committed = self.committed.borrow();
        list.select_row(
            committed
                .as_ref()
                .filter(|r| r.parent().as_ref() == Some(list.upcast_ref()) && r.is_selectable()),
        );
        self.applying.set(previous);
    }

    fn restore_pending(&self, list: &ListBox) {
        if !list.is_mapped() || !list.is_sensitive() {
            return;
        }
        let proposed = self
            .pending
            .get()
            .and_then(|t| {
                self.targets
                    .borrow()
                    .iter()
                    .find(|(_, target)| **target == t)
                    .map(|(row, _)| row.clone())
            })
            .filter(|row| {
                row.parent().as_ref() == Some(list.upcast_ref())
                    && row.is_mapped()
                    && row.is_sensitive()
                    && row.is_selectable()
            });
        if let Some(row) = proposed {
            let previous = self.applying.replace(true);
            list.select_row(Some(&row));
            self.applying.set(previous);
        } else {
            self.pending.take();
            self.restore(list);
        }
    }

    fn request(
        &self,
        list: &ListBox,
        owner: Target,
        row: Option<&ListBoxRow>,
        tx: &Sender<Action>,
    ) {
        if self.applying.get() {
            return;
        }
        let target = row
            .filter(|row| {
                list.is_mapped()
                    && row.is_mapped()
                    && list.is_sensitive()
                    && row.is_sensitive()
                    && row.is_selectable()
            })
            .and_then(|row| self.targets.borrow().get(row).copied());
        let Some(target) = target else {
            self.restore_pending(list);
            return;
        };
        let already = row.is_some_and(|row| self.committed.borrow().as_ref() == Some(row));
        if self.pending.get() == Some(target) || (already && self.pending.get().is_none()) {
            return;
        }
        // Leave GTK's native cursor, arrow movement and transient selection
        // intact until the worker acknowledges this proposal. A later
        // proposal can supersede it without suppressing rapid arrow inputs.
        self.pending.set(Some(target));
        if tx
            .send(Action::NavigationSelect { owner, row: target })
            .is_err()
        {
            self.pending.take();
            self.restore(list);
        }
    }
}

pub(super) struct List {
    pub widget: ListBox,
    state: Rc<Selection>,
}

impl List {
    pub(super) fn new(owner: Target, tx: Sender<Action>) -> Self {
        let widget = ListBox::new();
        widget.set_selection_mode(SelectionMode::Single);
        widget.set_activate_on_single_click(true);
        widget.add_css_class("navigation-sidebar");
        let state = Rc::new(Selection::default());
        state.applying.set(true);
        let select = state.clone();
        let input = tx.clone();
        widget.connect_row_selected(move |list, row| select.request(list, owner, row, &input));
        let activate = state.clone();
        widget
            .connect_row_activated(move |list, row| activate.request(list, owner, Some(row), &tx));
        Self { widget, state }
    }

    pub(super) fn suspend(&self) {
        self.state.applying.set(true);
    }

    pub(super) fn resume(&self) {
        self.state.applying.set(false);
    }

    fn sync(&self, rows: &[(Target, ListBoxRow, bool)]) -> Result<(), String> {
        let list = &self.widget;
        self.state.applying.set(true);
        let focused = list.focus_child().and_downcast::<ListBoxRow>();
        let desired = rows
            .iter()
            .map(|(_, row, _)| row.clone())
            .collect::<Vec<_>>();
        let membership = desired
            .iter()
            .cloned()
            .collect::<std::collections::HashSet<_>>();
        let mut index = 0;
        while let Some(row) = list.row_at_index(index) {
            if !membership.contains(&row) {
                list.remove(&row);
            } else {
                index += 1;
            }
        }
        for (i, row) in desired.iter().enumerate() {
            if list.row_at_index(i as i32).as_ref() != Some(row) {
                if let Some(parent) = row.parent() {
                    let parent = parent
                        .downcast::<ListBox>()
                        .map_err(|_| "native navigation row cannot leave a non-listbox parent")?;
                    parent.remove(row);
                }
                list.insert(row, i as i32);
            }
        }
        *self.state.targets.borrow_mut() = rows.iter().map(|(t, r, _)| (r.clone(), *t)).collect();
        *self.state.committed.borrow_mut() = rows
            .iter()
            .find(|(_, _, selected)| *selected)
            .map(|(_, row, _)| row.clone());
        self.state.pending.take();
        self.state.restore(list);
        if let Some(focused) = focused {
            if membership.contains(&focused) && focused.is_sensitive() && focused.is_mapped() {
                focused.grab_focus();
            } else if let Some(row) = self
                .state
                .committed
                .borrow()
                .as_ref()
                .filter(|r| r.is_sensitive() && r.is_mapped())
            {
                row.grab_focus();
            }
        }
        // The enclosing full-frame transaction resumes signals only after
        // every native owner and projection has succeeded.
        // A standard GTK theme may need more room than the authored minimum.
        // Refuse rather than clip a native row or silently change the scene.
        let width = list.width_request();
        let height = list.height_request();
        if list.measure(Orientation::Horizontal, -1).0 > width
            || list.measure(Orientation::Vertical, width).0 > height
        {
            return Err(
                "Linux native navigation list requires more room for stock GTK rows".into(),
            );
        }
        Ok(())
    }
}

impl Drop for List {
    fn drop(&mut self) {
        self.state.applying.set(true);
        self.state.targets.borrow_mut().clear();
        self.state.committed.borrow_mut().take();
    }
}

pub(super) fn row() -> ListBoxRow {
    let row = ListBoxRow::new();
    let caption = Label::new(None);
    caption.set_xalign(0.);
    caption.set_wrap(true);
    caption.set_wrap_mode(pango::WrapMode::WordChar);
    caption.set_max_width_chars(1);
    row.set_child(Some(&caption));
    row
}

pub(super) fn apply(widget: &Widget, part: Part, c: &Control, described: &mut bool) {
    widget.set_sensitive(c.enabled);
    let name = if c.name.is_empty() { &c.title } else { &c.name };
    if part == Part::Row {
        let row = widget.downcast_ref::<ListBoxRow>().unwrap();
        row.set_selectable(c.enabled || c.state & state::SELECTED != 0);
        row.set_activatable(c.enabled);
        row.set_size_request(-1, c.rect.h);
        let caption = row.child().and_downcast::<Label>().unwrap();
        if caption.text().as_str() != c.title {
            caption.set_text(&c.title);
        }
        text::apply(&caption, c);
    } else {
        widget.set_size_request(c.rect.w, c.rect.h);
    }
    let accessible = widget.upcast_ref::<gtk4::Accessible>();
    content::set_flags(accessible, false, c.state & state::BUSY != 0);
    content::set_name(accessible, name);
    content::set_description(widget, c.role, name, &c.meta, described);
}
