//! Accessible names and authoritative edits of live widget content.
use super::*;
use gtk4::ffi::{self, GTK_ACCESSIBLE_STATE_BUSY, GTK_ACCESSIBLE_STATE_HIDDEN};

pub(super) fn set_flags(w: &gtk4::Accessible, hidden: bool, busy: bool) {
    let mut keys = [GTK_ACCESSIBLE_STATE_HIDDEN, GTK_ACCESSIBLE_STATE_BUSY];
    let values = [hidden.to_value(), busy.to_value()];
    let flags = values.as_ptr().cast();
    // SAFETY: Value wraps GValue transparently. Both arrays live for this
    // synchronous call, with a matching boolean for each state in order.
    unsafe { ffi::gtk_accessible_update_state_value(w.as_ptr(), 2, keys.as_mut_ptr(), flags) }
}

// GTK 4.14 collapses distinct roles in its AT-SPI bridge. Preserve those
// annotations when projecting the current item, then clear the authored
// description on deselection so a recycled control cannot remain current.
pub(super) fn set_description(
    widget: &Widget,
    role: Role,
    name: &str,
    meta: &exact_core_engine::TerminalNodeMeta,
    described: &mut bool,
) {
    let role = match role {
        Role::Region if name.trim().is_empty() => None,
        Role::Columnheader => Some("column header"),
        Role::Contentinfo => Some("content info"),
        Role::Main
        | Role::Navigation
        | Role::Banner
        | Role::Complementary
        | Role::Code
        | Role::Region
        | Role::Feed => Some(role.name()),
        _ => None,
    };
    match (role, worker::current_description(meta)) {
        (Some(role), Some(current)) => {
            widget.update_property(&[Property::Description(&format!("{role}. {current}"))]);
        }
        (Some(description), None) | (None, Some(description)) => {
            widget.update_property(&[Property::Description(description)]);
        }
        (None, None) => {
            if *described {
                widget.reset_property(gtk4::AccessibleProperty::Description);
            }
            *described = false;
            return;
        }
    }
    *described = true;
}

// Keep native appearance independent of real pressed or selected state.
pub(super) fn set_button_look(
    button: &Button,
    look: api::NativeButtonLook,
    active: bool,
    destructive: bool,
) {
    use api::NativeButtonLook::*;
    button.set_has_frame(look != Flat);
    if active || (look == Prominent && !destructive) {
        button.add_css_class("suggested-action");
    } else {
        button.remove_css_class("suggested-action");
    }
}

pub(super) fn label_value(name: &str) -> glib::Value {
    match name {
        "" => glib::Value::from_static_str(glib::gstr!("")),
        text => text.to_value(),
    }
}

pub(super) fn set_name(w: &gtk4::Accessible, name: &str) {
    let mut label = ffi::GTK_ACCESSIBLE_PROPERTY_LABEL;
    let value = label_value(name);
    // SAFETY: The widget, label key and its string GValue stay live for
    // this synchronous GTK call. A single property needs no vectors.
    unsafe { ffi::gtk_accessible_update_property_value(w.as_ptr(), 1, &mut label, value.as_ptr()) }
}

/// Use GTK's own entry icons for a search field, preserving its IME and edit
/// pipeline. GTK toggles the clear icon from the actual edited value rather
/// than from the last scene revision.
pub(super) fn prepare_entry(field: &Entry) {
    use gtk4::EntryIconPosition::{Primary, Secondary};
    field.set_width_chars(1);
    field.connect_icon_release(|field, position| {
        if position == Secondary
            && field.is_editable()
            && field.is_sensitive()
            && field.icon_name(Primary).as_deref() == Some("edit-find-symbolic")
        {
            field.set_text("");
        }
    });
    field.connect_changed(|field| update_clear_icon(field));
}

pub(super) fn configure_entry(field: &Entry, c: &Control) {
    use gtk4::EntryIconPosition::Primary;
    field.set_placeholder_text(c.meta.placeholder.as_deref());
    let search = (c.role == Role::Searchbox
        || c.meta.preferences.as_ref().is_some_and(|p| p.search))
        && !c.meta.secure;
    let role = if search { Ar::SearchBox } else { Ar::TextBox };
    if field.accessible_role() != role {
        field.set_accessible_role(role);
    }
    let icon = search.then_some("edit-find-symbolic");
    if field.icon_name(Primary).as_deref() != icon {
        field.set_icon_from_icon_name(Primary, icon);
        field.set_icon_activatable(Primary, false);
    }
    update_clear_icon(field);
}

fn update_clear_icon(field: &Entry) {
    use gtk4::EntryIconPosition::{Primary, Secondary};
    let show = field.icon_name(Primary).as_deref() == Some("edit-find-symbolic")
        && field.is_editable()
        && field.is_sensitive()
        && !field.text().is_empty();
    let icon = show.then_some("edit-clear-symbolic");
    if field.icon_name(Secondary).as_deref() != icon {
        field.set_icon_from_icon_name(Secondary, icon);
        field.set_icon_activatable(Secondary, show);
        field.set_icon_tooltip_text(Secondary, show.then_some("Clear search"));
    }
}

// Clearing a selection releases PRIMARY on X11. A delayed loss of
// ownership can then erase the restored selection. Move both ends to
// the replacement before removing the original text.
pub(super) fn replace_entry(field: &Entry, source: &str) {
    let Some(text) = field.delegate().filter(|text| text.is_focus()) else {
        field.set_text(source);
        return;
    };
    let cursor = text.position();
    let anchor = text.selection_bound();
    if anchor != cursor {
        let buffer = field.buffer();
        let old = buffer.length();
        let undo = text.enables_undo();
        text.set_enable_undo(false);
        // The two strings may exceed GTK's entry buffer limit together.
        let inserted = buffer.insert_text(old, source);
        if usize::from(inserted) == source.chars().count() {
            let shift = |i: i32| i32::from(old) + i.min(i32::from(inserted));
            field.select_region(shift(anchor), shift(cursor));
            buffer.delete_text(0, Some(old));
            text.set_enable_undo(undo);
            return;
        }
        text.set_enable_undo(undo);
    }
    field.set_text(source);
    let end = i32::from(field.text_length());
    field.select_region(anchor.min(end), cursor.min(end));
}

pub(in crate::desktop) fn replace_text(field: &TextView, source: &str) {
    let buffer = field.buffer();
    if !field.is_focus() || !field.is_editable() {
        buffer.set_text(source);
        return;
    }
    let cursor = buffer.cursor_position();
    let anchor = buffer.iter_at_mark(&buffer.selection_bound()).offset();
    if cursor == anchor {
        buffer.set_text(source);
        buffer.place_cursor(&buffer.iter_at_offset(cursor.min(buffer.char_count())));
        return;
    }
    let old = buffer.char_count();
    buffer.begin_irreversible_action();
    buffer.insert(&mut buffer.end_iter(), source);
    let length = buffer.char_count() - old;
    let shift = |i: i32| buffer.iter_at_offset(old + i.min(length));
    buffer.select_range(&shift(cursor), &shift(anchor));
    buffer.delete(&mut buffer.start_iter(), &mut buffer.iter_at_offset(old));
    buffer.end_irreversible_action();
}
