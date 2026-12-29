//! Stock GTK header actions projected from the engine's native chrome rows.
//! No app-specific route or command: the existing scene owns identity,
//! enabled state, route coverage, and action admission.
use super::{worker::{Action, Target}, *};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ActionItem {
    pub target: Target,
    pub title: String,
    pub label: String,
    pub symbol: String,
    pub trailing: bool,
    pub ordinal: u32,
    pub enabled: bool,
}

fn fields(mut input: &str) -> Option<[&str; 3]> {
    let mut values = [""; 3];
    for value in &mut values {
        let (len, data) = input.split_once(':')?;
        let len = len.parse::<usize>().ok()?;
        *value = data.get(..len)?;
        input = data.get(len..)?;
    }
    input.is_empty().then_some(values)
}

fn route_visible(surface: &backend::Surface<'_>, node: u32, header: u32) -> bool {
    let scene = surface.view.snapshot;
    !surface.nav.covered_except(scene, node, Some(header))
        && !surface.view.menus.is_some_and(|m| m.hidden(scene, surface.view.companion, node))
}

pub(super) fn accepted(surface: &backend::Surface<'_>, target: Target, visit: u64) -> bool {
    let scene = surface.view.snapshot;
    let Some((row, _)) = scene.row::<exact_scene::ChromeItem>(target.node) else { return false };
    target.visit == visit
        && route_visible(surface, target.node, row.header)
        && scene.row::<exact_scene::ChromeItem>(target.node).is_some()
        && scene.item(target.node).is_some_and(|item| matches!(Kind::of(item.node.kind), Some(Kind::Button | Kind::Pressable)))
        && scene.native_chrome_control_exposed(target.node)
        && scene.accepts_target(&exact_scene::Target::new(
            scene.header.revision, target.node, target.generation,
        ))
}

pub(super) fn read(surface: &backend::Surface<'_>, visit: u64) -> Vec<ActionItem> {
    let scene = surface.view.snapshot;
    let mut actions = Vec::new();
    for (row, spec) in scene.rows::<exact_scene::ChromeItem>().values() {
        let Some(item) = scene.item(row.node) else { continue };
        // Search/editor/readout projections have separate interaction semantics.
        // Do not turn them into buttons, or reveal a covered route.
        if !matches!(Kind::of(item.node.kind), Some(Kind::Button | Kind::Pressable))
            || !scene.native_chrome_control_exposed(row.node)
            || !route_visible(surface, row.node, row.header)
            || row.flags & (1 << 5) != 0
        { continue; }
        let Some([title, symbol, label]) = fields(spec) else { continue };
        let label = if label.is_empty() { title } else { label };
        if label.is_empty() { continue; }
        let title = if title.is_empty() { label } else { title };
        let target = Target { visit, node: row.node, generation: item.node.generation };
        actions.push(ActionItem {
            target,
            title: title.into(),
            label: label.into(),
            symbol: symbol.into(),
            trailing: row.flags & 1 != 0,
            ordinal: row.ordinal,
            enabled: row.flags & (1 << 1) == 0 && accepted(surface, target, visit),
        });
    }
    actions.sort_by_key(|item| (item.trailing, item.ordinal, item.target.node));
    actions
}

// Resolve the scene's authored symbol spelling through the shared role registry.
// Stock GTK names are selected by semantics, not by an application's route.
// Unavailable icons retain the authored native text label.
fn stock_icon(symbol: &str) -> Option<&'static str> {
    match exact_schema::symbol_role(symbol)? {
        "add" => Some("list-add-symbolic"),
        "settings" => Some("emblem-system-symbolic"),
        "back" => Some("go-previous-symbolic"),
        "forward-chevron" => Some("go-next-symbolic"),
        "search" => Some("edit-find-symbolic"),
        "close" => Some("window-close-symbolic"),
        "delete" => Some("edit-delete-symbolic"),
        "edit" => Some("document-edit-symbolic"),
        "refresh" => Some("view-refresh-symbolic"),
        "save" => Some("document-save-symbolic"),
        _ => None,
    }
}

fn set_content(button: &Button, item: &ActionItem) {
    let icon = stock_icon(&item.symbol).filter(|name| {
        gtk4::IconTheme::for_display(&button.display()).has_icon(name)
    });
    if let Some(icon) = icon {
        if button.icon_name().as_deref() != Some(icon) { button.set_icon_name(icon); }
    } else if button.label().as_deref() != Some(item.title.as_str()) {
        button.set_label(&item.title);
    }
    button.set_tooltip_text(Some(&item.label));
    // GTK 4.14 label children install LabelledBy, which takes precedence
    // over an authored accessible name even after the child is replaced by
    // an icon. Clear the stale relation (also for distinct text labels).
    button.reset_relation(gtk4::AccessibleRelation::LabelledBy);
    button.update_property(&[Property::Label(&item.label)]);
}

pub(super) fn button(item: &ActionItem, input: Sender<Action>) -> Button {
    let button = Button::new();
    set_content(&button, item);
    button.set_sensitive(item.enabled);
    let target = item.target;
    button.connect_clicked(move |_| { let _ = input.send(Action::Press(target)); });
    button
}

#[derive(Default)]
pub(super) struct Toolbar {
    items: Vec<ActionItem>,
    // Aligned with items, not GTK's reverse trailing packing order.
    buttons: Vec<Button>,
}

impl Toolbar {
    pub(super) fn sync(&mut self, window: &Window, items: Vec<ActionItem>, input: &Sender<Action>) {
        if self.items == items { return; }
        let Some(header) = window.titlebar().and_then(|bar| bar.downcast::<gtk4::HeaderBar>().ok()) else {
            return;
        };
        let same_order = self.items.len() == items.len() && self.items.iter().zip(&items)
            .all(|(old, new)| old.target == new.target && old.trailing == new.trailing);
        if same_order {
            for ((old, new), button) in self.items.iter().zip(&items).zip(&self.buttons) {
                if old.title != new.title || old.label != new.label || old.symbol != new.symbol {
                    set_content(button, new);
                }
                if old.enabled != new.enabled { button.set_sensitive(new.enabled); }
            }
            self.items = items;
            return;
        }
        let focus = self.items.iter().zip(&self.buttons)
            .find_map(|(item, button)| button.has_focus().then_some(item.target));
        let mut previous = std::collections::HashMap::new();
        for (item, button) in self.items.drain(..).zip(self.buttons.drain(..)) {
            header.remove(&button);
            previous.insert(item.target, button);
        }
        for item in &items {
            let button = previous.remove(&item.target).unwrap_or_else(|| button(item, input.clone()));
            set_content(&button, item);
            button.set_sensitive(item.enabled);
            self.buttons.push(button);
        }
        for (item, button) in items.iter().zip(&self.buttons).filter(|(item, _)| !item.trailing) {
            let _ = item;
            header.pack_start(button);
        }
        for (item, button) in items.iter().zip(&self.buttons).rev().filter(|(item, _)| item.trailing) {
            let _ = item;
            header.pack_end(button);
        }
        if let Some(focus) = focus {
            if let Some((_, button)) = items.iter().zip(&self.buttons)
                .find(|(item, _)| item.target == focus && item.enabled)
            { button.grab_focus(); }
        }
        self.items = items;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seeded_toolbar_spec_fields_preserve_authored_utf8_and_reject_malformed() {
        assert_eq!(fields("2:é4:plus3:Add"), Some(["é", "plus", "Add"]));
        assert!(fields("1:é4:plus3:Add").is_none());
        assert!(fields("2:é4:plus3:Addx").is_none());
        assert_eq!(stock_icon("plus"), Some("list-add-symbolic"));
        assert_eq!(stock_icon("gearshape"), Some("emblem-system-symbolic"));
    }

    #[gtk4::test]
    #[ignore = "requires a GTK display"]
    fn seeded_toolbar_native_button_dispatches_its_exact_target() {
        let target = Target { visit: 9, node: 24, generation: 3 };
        let item = ActionItem {
            target, title: "Add".into(), label: "Add".into(), symbol: "plus".into(),
            trailing: true, ordinal: 0, enabled: true,
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let button = button(&item, tx);
        assert!(button.is_sensitive());
        assert_eq!(button.accessible_role(), gtk4::AccessibleRole::Button);
        assert_eq!(button.tooltip_text().as_deref(), Some("Add"));
        assert!(gtk4::test_accessible_has_property(&button, gtk4::AccessibleProperty::Label));
        assert!(!gtk4::test_accessible_has_relation(&button, gtk4::AccessibleRelation::LabelledBy));
        let theme = gtk4::IconTheme::for_display(&button.display());
        if theme.has_icon("list-add-symbolic") {
            assert_eq!(button.icon_name().as_deref(), Some("list-add-symbolic"));
        } else {
            assert_eq!(button.label().as_deref(), Some("Add"));
        }
        button.emit_clicked();
        assert!(matches!(rx.try_recv().unwrap(), Action::Press(t) if t == target));
        // A text fallback followed by the icon must not retain its old label child.
        let text_item = ActionItem { symbol: "not-a-symbol".into(), ..item.clone() };
        set_content(&button, &text_item);
        assert_eq!(button.label().as_deref(), Some("Add"));
        assert!(!gtk4::test_accessible_has_relation(&button, gtk4::AccessibleRelation::LabelledBy));
        set_content(&button, &item);
        assert!(!gtk4::test_accessible_has_relation(&button, gtk4::AccessibleRelation::LabelledBy));
        // Adwaita exposes the stock gear as emblem-system-symbolic. A missing
        // icon must fall back to the authored native title, not an image-missing glyph.
        let settings = ActionItem { title: "Settings".into(), label: "Settings".into(),
            symbol: "settings".into(), ..item };
        let (settings_tx, _) = std::sync::mpsc::channel();
        let settings_button = super::button(&settings, settings_tx);
        assert_eq!(settings_button.tooltip_text().as_deref(), Some("Settings"));
        assert!(gtk4::test_accessible_has_property(&settings_button, gtk4::AccessibleProperty::Label));
        assert!(!gtk4::test_accessible_has_relation(&settings_button, gtk4::AccessibleRelation::LabelledBy));
        if theme.has_icon("emblem-system-symbolic") {
            assert_eq!(settings_button.icon_name().as_deref(), Some("emblem-system-symbolic"));
        } else {
            assert_eq!(settings_button.label().as_deref(), Some("Settings"));
        }
    }
}
