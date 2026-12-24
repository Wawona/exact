//! Native detail pane: header, actions, aligned rows, combos, and notes.

use crate::fixture::Machine;
use crate::theme::{self, Fonts};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    UI::{
        Input::KeyboardAndMouse::EnableWindow,
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, MoveWindow, SendMessageW, SetWindowTextW, ShowWindow,
            BS_PUSHBUTTON, CBS_DROPDOWNLIST, ES_AUTOVSCROLL, ES_MULTILINE, ES_WANTRETURN, SW_HIDE,
            SW_SHOW, WM_SETFONT, WS_CHILD, WS_CLIPSIBLINGS, WS_EX_CLIENTEDGE, WS_TABSTOP,
            WS_VISIBLE, WS_VSCROLL,
        },
    },
};

pub const PIN_ID: isize = 300;
pub const EDIT_ID: isize = 301;
pub const START_ID: isize = 302;
pub const FOCUS_ID: isize = 303;
pub const STOP_ID: isize = 304;
pub const TAGS_ID: isize = 305;
pub const OPEN_ID: isize = 306;
pub const DECOR_ID: isize = 307;
pub const NOTES_ID: isize = 308;

pub struct Detail {
    pub icon: HWND,
    pub title: HWND,
    pub subtitle: HWND,
    pub state: HWND,
    pub pin: HWND,
    pub edit: HWND,
    pub start: HWND,
    pub focus: HWND,
    pub stop: HWND,
    pub tags_head: HWND,
    pub tag: HWND,
    pub manage: HWND,
    pub conn_head: HWND,
    pub type_label: HWND,
    pub type_value: HWND,
    pub kind_label: HWND,
    pub kind_value: HWND,
    pub scope_label: HWND,
    pub scope_value: HWND,
    pub host_label: HWND,
    pub host_value: HWND,
    pub user_label: HWND,
    pub user_value: HWND,
    pub port_label: HWND,
    pub port_value: HWND,
    pub pref_head: HWND,
    pub open_label: HWND,
    pub open: HWND,
    pub decor_label: HWND,
    pub decor: HWND,
    pub notes_head: HWND,
    pub notes: HWND,
    pub empty: HWND,
}

impl Detail {
    pub fn create(parent: HWND) -> Self {
        Self {
            icon: stat(parent, "Icon"),
            title: stat(parent, "Title"),
            subtitle: stat(parent, "Subtitle"),
            state: stat(parent, "Stopped"),
            pin: button(parent, PIN_ID, "Unpin"),
            edit: button(parent, EDIT_ID, "Edit"),
            start: button(parent, START_ID, "Start unavailable"),
            focus: button(parent, FOCUS_ID, "Focus"),
            stop: button(parent, STOP_ID, "Stop"),
            tags_head: stat(parent, "Tags"),
            tag: stat(parent, "Work"),
            manage: button(parent, TAGS_ID, "Manage tags"),
            conn_head: stat(parent, "Connection"),
            type_label: stat(parent, "Type"),
            type_value: stat(parent, ""),
            kind_label: stat(parent, "Kind"),
            kind_value: stat(parent, ""),
            scope_label: stat(parent, "Scope"),
            scope_value: stat(parent, ""),
            host_label: stat(parent, "Host"),
            host_value: stat(parent, ""),
            user_label: stat(parent, "User"),
            user_value: stat(parent, ""),
            port_label: stat(parent, "Port"),
            port_value: stat(parent, ""),
            pref_head: stat(parent, "Session preferences"),
            open_label: stat(parent, "Open in"),
            open: combo(parent, OPEN_ID),
            decor_label: stat(parent, "Decorations"),
            decor: combo(parent, DECOR_ID),
            notes_head: stat(parent, "Notes"),
            notes: notes(parent),
            empty: stat(parent, "Select a machine"),
        }
    }

    pub fn apply_fonts(&self, fonts: &Fonts) {
        for hwnd in self.all() {
            unsafe {
                SendMessageW(hwnd, WM_SETFONT, fonts.ui as usize, 1);
            }
        }
        unsafe {
            SendMessageW(self.title, WM_SETFONT, fonts.title as usize, 1);
            SendMessageW(self.tags_head, WM_SETFONT, fonts.group as usize, 1);
            SendMessageW(self.conn_head, WM_SETFONT, fonts.group as usize, 1);
            SendMessageW(self.pref_head, WM_SETFONT, fonts.group as usize, 1);
            SendMessageW(self.notes_head, WM_SETFONT, fonts.group as usize, 1);
            SendMessageW(self.icon, WM_SETFONT, fonts.glyph as usize, 1);
        }
    }

    pub fn show(&self, machine: Option<&Machine>, fonts: &Fonts, area: RECT) {
        let Some(machine) = machine else {
            for hwnd in self.all() {
                unsafe { ShowWindow(hwnd, SW_HIDE) };
            }
            unsafe {
                ShowWindow(self.empty, SW_SHOW);
                MoveWindow(self.empty, area.left + 20, area.top + 20, 240, fonts.ui_px + 8, 1);
            }
            return;
        };
        unsafe { ShowWindow(self.empty, SW_HIDE) };
        for hwnd in self.all() {
            if hwnd != self.empty {
                unsafe { ShowWindow(hwnd, SW_SHOW) };
            }
        }
        set_text(self.icon, glyph_for(machine.icon));
        set_text(self.title, machine.name);
        set_text(self.subtitle, machine.subtitle);
        set_text(self.state, "Stopped");
        set_text(self.pin, if machine.pinned { "Unpin" } else { "Pin" });
        set_text(self.tag, machine.tag);
        set_text(self.type_value, machine.machine_type);
        set_text(self.kind_value, machine.kind);
        set_text(self.scope_value, machine.scope);
        set_text(self.host_value, machine.host);
        set_text(self.user_value, machine.user);
        set_text(self.port_value, machine.port);
        set_text(self.notes, machine.notes);
        combo_select(self.open, machine.open_in, &["Default", "Window", "Tab"]);
        combo_select(
            self.decor,
            machine.decorations,
            &["Default", "Client-side", "Server-side"],
        );
        unsafe {
            EnableWindow(self.start, 0);
            EnableWindow(self.focus, 0);
            EnableWindow(self.stop, 0);
        }
        self.layout(fonts, area, !machine.host.is_empty());
    }

    fn layout(&self, fonts: &Fonts, area: RECT, remote: bool) {
        let pad = 20;
        let row = fonts.ui_px + 10;
        let mut y = area.top + 16;
        let left = area.left + pad;
        let right = area.right - pad;
        let width = (right - left).max(120);
        unsafe {
            MoveWindow(self.icon, left, y, 32, 32, 1);
            MoveWindow(self.pin, right - 168, y, 80, 28, 1);
            MoveWindow(self.edit, right - 80, y, 80, 28, 1);
            MoveWindow(self.title, left + 40, y, (width - 220).max(80), fonts.title_px + 4, 1);
            MoveWindow(self.subtitle, left + 40, y + fonts.title_px + 2, (width - 220).max(80), row, 1);
            MoveWindow(self.state, left + 40, y + fonts.title_px + row, 120, row, 1);
        }
        y += fonts.title_px + row * 2 + 12;
        unsafe {
            MoveWindow(self.start, left, y, 140, 28, 1);
            MoveWindow(self.focus, left + 148, y, 72, 28, 1);
            MoveWindow(self.stop, left + 228, y, 72, 28, 1);
        }
        y += 44;
        unsafe {
            MoveWindow(self.tags_head, left, y, 120, row, 1);
        }
        y += row + 4;
        unsafe {
            MoveWindow(self.tag, left, y, 120, row, 1);
            MoveWindow(self.manage, left + 128, y - 2, 112, 28, 1);
        }
        y += 40;
        unsafe {
            MoveWindow(self.conn_head, left, y, 200, row, 1);
        }
        y += row + 4;
        y = pair(self.type_label, self.type_value, left, y, width, row);
        y = pair(self.kind_label, self.kind_value, left, y, width, row);
        y = pair(self.scope_label, self.scope_value, left, y, width, row);
        let host_show = if remote { SW_SHOW } else { SW_HIDE };
        unsafe {
            ShowWindow(self.host_label, host_show);
            ShowWindow(self.host_value, host_show);
            ShowWindow(self.user_label, host_show);
            ShowWindow(self.user_value, host_show);
            ShowWindow(self.port_label, host_show);
            ShowWindow(self.port_value, host_show);
        }
        if remote {
            y = pair(self.host_label, self.host_value, left, y, width, row);
            y = pair(self.user_label, self.user_value, left, y, width, row);
            y = pair(self.port_label, self.port_value, left, y, width, row);
        }
        y += 8;
        unsafe {
            MoveWindow(self.pref_head, left, y, 220, row, 1);
        }
        y += row + 4;
        unsafe {
            MoveWindow(self.open_label, left, y + 4, 140, row, 1);
            MoveWindow(self.open, right - 160, y, 160, 120, 1);
        }
        y += 32;
        unsafe {
            MoveWindow(self.decor_label, left, y + 4, 140, row, 1);
            MoveWindow(self.decor, right - 160, y, 160, 140, 1);
        }
        y += 40;
        unsafe {
            MoveWindow(self.notes_head, left, y, 120, row, 1);
        }
        y += row + 4;
        let notes_h = (area.bottom - y - 16).max(72);
        unsafe {
            MoveWindow(self.notes, left, y, width, notes_h, 1);
        }
    }

    pub fn destroy(&self) {
        for hwnd in self.all() {
            unsafe { DestroyWindow(hwnd) };
        }
    }

    fn all(&self) -> [HWND; 34] {
        [
            self.icon,
            self.title,
            self.subtitle,
            self.state,
            self.pin,
            self.edit,
            self.start,
            self.focus,
            self.stop,
            self.tags_head,
            self.tag,
            self.manage,
            self.conn_head,
            self.type_label,
            self.type_value,
            self.kind_label,
            self.kind_value,
            self.scope_label,
            self.scope_value,
            self.host_label,
            self.host_value,
            self.user_label,
            self.user_value,
            self.port_label,
            self.port_value,
            self.pref_head,
            self.open_label,
            self.open,
            self.decor_label,
            self.decor,
            self.notes_head,
            self.notes,
            self.empty,
            self.empty,
        ]
    }
}

fn pair(label: HWND, value: HWND, left: i32, y: i32, width: i32, row: i32) -> i32 {
    unsafe {
        MoveWindow(label, left, y, 120, row, 1);
        MoveWindow(value, left + 128, y, (width - 128).max(80), row, 1);
    }
    y + row
}

fn stat(parent: HWND, text: &str) -> HWND {
    let wide = theme::wide(text);
    unsafe {
        CreateWindowExW(
            0,
            windows_sys::w!("STATIC"),
            wide.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            parent,
            null_mut(),
            null_mut(),
            null(),
        )
    }
}

fn button(parent: HWND, id: isize, text: &str) -> HWND {
    let wide = theme::wide(text);
    unsafe {
        CreateWindowExW(
            0,
            windows_sys::w!("BUTTON"),
            wide.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPSIBLINGS | BS_PUSHBUTTON as u32,
            0,
            0,
            0,
            0,
            parent,
            id as _,
            null_mut(),
            null(),
        )
    }
}

fn combo(parent: HWND, id: isize) -> HWND {
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            windows_sys::w!("COMBOBOX"),
            windows_sys::w!(""),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
            0,
            0,
            0,
            0,
            parent,
            id as _,
            null_mut(),
            null(),
        )
    };
    hwnd
}

fn notes(parent: HWND) -> HWND {
    unsafe {
        CreateWindowExW(
            WS_EX_CLIENTEDGE,
            windows_sys::w!("EDIT"),
            windows_sys::w!(""),
            WS_CHILD
                | WS_VISIBLE
                | WS_TABSTOP
                | WS_VSCROLL
                | ES_MULTILINE as u32
                | ES_AUTOVSCROLL as u32
                | ES_WANTRETURN as u32,
            0,
            0,
            0,
            0,
            parent,
            NOTES_ID as _,
            null_mut(),
            null(),
        )
    }
}

fn set_text(hwnd: HWND, text: &str) {
    let wide = theme::wide(text);
    unsafe {
        SetWindowTextW(hwnd, wide.as_ptr());
    }
}

fn combo_select(hwnd: HWND, value: &str, items: &[&str]) {
    unsafe {
        SendMessageW(hwnd, 0x014B, 0, 0); // CB_RESETCONTENT
        for item in items {
            let wide = theme::wide(item);
            SendMessageW(hwnd, 0x0143, 0, wide.as_ptr() as isize); // CB_ADDSTRING
        }
        let index = items.iter().position(|item| *item == value).unwrap_or(0);
        SendMessageW(hwnd, 0x014E, index, 0); // CB_SETCURSEL
    }
}

fn glyph_for(icon: i32) -> &'static str {
    match icon {
        0 => "\u{E80F}",
        1 => "\u{E71B}",
        2 => "\u{E7F4}",
        _ => "\u{E8EC}",
    }
}
