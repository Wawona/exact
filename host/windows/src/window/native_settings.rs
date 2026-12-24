//! Native Win32 Settings navigation and Display controls.
//!
//! The contract keeps the section buttons, the Display checkboxes, and the
//! Display Backend select. This module shows a `SysTreeView32` for the
//! sections, a `BUTTON` checkbox for each Display switch, a `COMBOBOX`, and a
//! `SCROLLBAR` when the section content is taller than the pane. Identity
//! stays on the contract view id.

use exact_kernel::{PropId, ViewId};
use exact_painted::Presenter;
use exact_runner::DataSource;
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{
        CreateFontIndirectW, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, FillRect,
        InvalidateRect, MapWindowPoints, SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY,
        DEFAULT_CHARSET, DT_END_ELLIPSIS, DT_SINGLELINE, DT_VCENTER, FW_NORMAL, FW_SEMIBOLD,
        HBRUSH, HFONT, LOGFONTW, TRANSPARENT,
    },
    UI::{
        Controls::{
            SetWindowTheme, CDDS_ITEMPREPAINT, CDDS_PREPAINT, CDIS_FOCUS, CDIS_SELECTED,
            CDRF_NOTIFYITEMDRAW, CDRF_SKIPDEFAULT, HTREEITEM, NMHDR, NMTREEVIEWW, NMTVCUSTOMDRAW,
            NM_CUSTOMDRAW, TVC_BYKEYBOARD, TVC_BYMOUSE, TVGN_CARET, TVIF_PARAM, TVIF_TEXT,
            TVINSERTSTRUCTW, TVITEMW, TVI_LAST, TVI_ROOT, TVM_DELETEITEM, TVM_GETNEXTITEM,
            TVM_INSERTITEMW, TVM_SELECTITEM, TVM_SETBKCOLOR, TVM_SETITEMHEIGHT, TVM_SETTEXTCOLOR,
            TVN_SELCHANGEDW, TVS_FULLROWSELECT, TVS_NOHSCROLL, TVS_SHOWSELALWAYS,
        },
        Input::KeyboardAndMouse::{GetFocus, GetKeyState, SetFocus, VK_ESCAPE, VK_SHIFT, VK_TAB},
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetClientRect, GetParent, GetSystemMetrics,
            GetWindowLongW, GetWindowRect, IsWindowVisible, MoveWindow, SendMessageW,
            SetWindowLongW, SetWindowTextW, ShowWindow, SystemParametersInfoW, BM_GETCHECK,
            BM_SETCHECK, BN_CLICKED, BS_AUTOCHECKBOX, CBN_SELCHANGE, CBS_DROPDOWNLIST,
            CB_ADDSTRING, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL, GWL_STYLE, MSG,
            NONCLIENTMETRICSW, SM_CXMENUCHECK, SM_CYMENUCHECK, SPI_GETNONCLIENTMETRICS, SW_HIDE,
            SW_SHOW, WM_ERASEBKGND, WM_KEYDOWN, WM_NOTIFY, WM_SETFONT, WS_CHILD, WS_CLIPSIBLINGS,
            WS_TABSTOP, WS_VISIBLE,
            WS_VSCROLL,
        },
    },
};

const NAV_ID: isize = 0xE810;
const CHECK_ID: isize = 0xE820;
const COMBO_ID: isize = 0xE812;
const MAX_CHECKS: usize = 12;
const SCROLL_ID: isize = 0xE813;
const BST_CHECKED: usize = 1;
const SB_CTL: i32 = 2;
const SB_LINEUP: i32 = 0;
const SB_LINEDOWN: i32 = 1;
const SB_PAGEUP: i32 = 2;
const SB_PAGEDOWN: i32 = 3;
const SB_THUMBTRACK: i32 = 5;
const SIF_ALL: u32 = 0x17;

#[repr(C)]
struct ScrollInfo {
    cb_size: u32,
    f_mask: u32,
    n_min: i32,
    n_max: i32,
    n_page: u32,
    n_pos: i32,
    n_track_pos: i32,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn SetScrollInfo(hwnd: HWND, bar: i32, info: *const ScrollInfo, redraw: i32) -> i32;
    fn GetScrollInfo(hwnd: HWND, bar: i32, info: *mut ScrollInfo) -> i32;
}

thread_local! {
    static QUEUE: RefCell<Vec<Notice>> = const { RefCell::new(Vec::new()) };
    static SYNCING: Cell<bool> = const { Cell::new(false) };
    static REPAINT: Cell<bool> = const { Cell::new(false) };
    static STATE: RefCell<Settings> = const { RefCell::new(Settings::empty()) };
}

enum Notice {
    Section(ViewId),
    Check(ViewId, bool),
    Combo(String),
    Scroll(ViewId, f32),
    Escape,
}

struct Row {
    id: ViewId,
    title: String,
    selected: bool,
}

struct CheckSlot {
    hwnd: HWND,
    id: ViewId,
    control: isize,
}

struct Settings {
    parent: HWND,
    nav: HWND,
    checks: Vec<CheckSlot>,
    combo: HWND,
    scroll: HWND,
    font: HFONT,
    bold: HFONT,
    glyph: HFONT,
    brush: HBRUSH,
    font_px: i32,
    dark: bool,
    signature: String,
    rows: Vec<Row>,
    combo_id: ViewId,
    combo_values: Vec<String>,
    scroll_id: ViewId,
    scroll_rect: (f32, f32, f32, f32),
    scroll_pos: f32,
}

impl Settings {
    const fn empty() -> Self {
        Self {
            parent: null_mut(),
            nav: null_mut(),
            checks: Vec::new(),
            combo: null_mut(),
            scroll: null_mut(),
            font: null_mut(),
            bold: null_mut(),
            glyph: null_mut(),
            brush: null_mut(),
            font_px: 0,
            dark: false,
            signature: String::new(),
            rows: Vec::new(),
            combo_id: 0,
            combo_values: Vec::new(),
            scroll_id: 0,
            scroll_rect: (0., 0., 0., 0.),
            scroll_pos: 0.,
        }
    }
}

/// Remember the app window that owns the Settings controls.
pub(super) fn install(parent: isize) {
    STATE.with(|state| state.borrow_mut().parent = parent as HWND);
}

/// Move Tab among the Settings controls before the window loop sees the key.
pub(super) fn hook_tab(message: *const std::ffi::c_void) -> bool {
    let Some(message) = (unsafe { message.cast::<MSG>().as_ref() }) else {
        return false;
    };
    if message.message != WM_KEYDOWN || message.wParam != VK_TAB as usize {
        return false;
    }
    let ours = STATE.with(|state| {
        let Ok(state) = state.try_borrow() else {
            return false;
        };
        message.hwnd == state.nav
            || message.hwnd == state.combo
            || state.checks.iter().any(|slot| slot.hwnd == message.hwnd)
    });
    if !ours {
        return false;
    }
    focus_next(message.hwnd);
    true
}

/// Place the Settings controls on the latest layout.
pub(super) fn sync<D: DataSource>(presenter: &mut Presenter<D>, scale: f64, dark: bool) {
    let nav = nav_port(presenter);
    let checks = visible_switches(presenter);
    let combo = control_rect(presenter, "select-compositorBackend");
    let content = content_port(presenter);
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.parent.is_null() {
            return;
        }
        ensure_fonts(&mut state, scale, dark);
        state.dark = dark;
        SYNCING.set(true);
        place_nav(&mut state, presenter, nav, scale, dark);
        let display = state
            .rows
            .iter()
            .any(|row| row.title == "Display" && row.selected);
        let settings_open = content.is_some();
        place_checks(
            &mut state,
            presenter,
            if settings_open { checks.as_slice() } else { &[] },
            scale,
        );
        place_combo(
            &mut state,
            presenter,
            if display { combo } else { None },
            scale,
        );
        place_scroll(&mut state, presenter, content, scale);
        SYNCING.set(false);
    });
    if REPAINT.replace(false) {
        presenter.repaint();
        wake();
    }
}

/// Apply queued Settings edits by view id.
pub(super) fn apply<D: DataSource>(presenter: &mut Presenter<D>) -> bool {
    let notices = QUEUE.with(|queue| queue.borrow_mut().drain(..).collect::<Vec<_>>());
    if notices.is_empty() {
        return false;
    }
    let mut changed = false;
    for notice in notices {
        match notice {
            Notice::Section(id) => {
                if presenter.host().kernel().node(id).is_some() {
                    let _ = presenter.tap(id);
                    changed = true;
                }
            }
            Notice::Check(id, on) => {
                if id != 0 {
                    let _ = presenter.set_control_value(id, if on { "true" } else { "false" });
                    changed = true;
                }
            }
            Notice::Combo(value) => {
                let id = STATE.with(|state| state.borrow().combo_id);
                if id != 0 {
                    let _ = presenter.set_control_value(id, &value);
                    changed = true;
                }
            }
            Notice::Scroll(id, dy) => {
                let _ = presenter.wheel(id, 0., dy);
                changed = true;
            }
            Notice::Escape => {
                if let Some(id) = button_id(presenter, "settings-section-back")
                    .or_else(|| button_id(presenter, "settings-section-close"))
                    .or_else(|| button_id(presenter, "settings-close"))
                {
                    let _ = presenter.tap(id);
                    changed = true;
                }
            }
        }
    }
    changed
}

/// Hear Settings commands and custom draw from the app window.
pub(super) fn command(wparam: WPARAM, lparam: LPARAM) -> bool {
    if SYNCING.get() {
        return false;
    }
    let code = ((wparam >> 16) & 0xffff) as u32;
    let id = (wparam & 0xffff) as isize;
    if code == BN_CLICKED && (CHECK_ID..CHECK_ID + MAX_CHECKS as isize).contains(&id) {
        let notice = STATE.with(|state| {
            let Ok(state) = state.try_borrow() else {
                return None;
            };
            let slot = state.checks.iter().find(|slot| slot.control == id)?;
            if slot.hwnd.is_null() || slot.id == 0 {
                return None;
            }
            let on = unsafe { SendMessageW(slot.hwnd, BM_GETCHECK, 0, 0) as usize == BST_CHECKED };
            Some((slot.id, on))
        });
        if let Some((view, on)) = notice {
            QUEUE.with(|queue| queue.borrow_mut().push(Notice::Check(view, on)));
            wake();
        }
        return true;
    }
    if id == COMBO_ID && code == CBN_SELCHANGE {
        let value = STATE.with(|state| {
            let Ok(state) = state.try_borrow() else {
                return None;
            };
            if state.combo.is_null() {
                return None;
            }
            let index = unsafe { SendMessageW(state.combo, CB_GETCURSEL, 0, 0) } as i32;
            state.combo_values.get(index.max(0) as usize).cloned()
        });
        if let Some(value) = value {
            QUEUE.with(|queue| queue.borrow_mut().push(Notice::Combo(value)));
            wake();
        }
        return true;
    }
    let _ = lparam;
    false
}

/// Hear the Settings tree selection.
pub(super) fn notify(lparam: LPARAM) -> Option<LRESULT> {
    if lparam == 0 {
        return None;
    }
    let header = unsafe { &*(lparam as *const NMHDR) };
    let nav = STATE.with(|state| {
        state
            .try_borrow()
            .map(|state| state.nav)
            .unwrap_or(null_mut())
    });
    if nav.is_null() || header.hwndFrom != nav {
        return None;
    }
    if header.code == NM_CUSTOMDRAW {
        return Some(custom_draw(lparam));
    }
    if SYNCING.get() {
        return Some(0);
    }
    if header.code == TVN_SELCHANGEDW {
        let notice = unsafe { &*(lparam as *const NMTREEVIEWW) };
        if notice.action == TVC_BYMOUSE || notice.action == TVC_BYKEYBOARD {
            if let Some(id) = item_view(nav, notice.itemNew.hItem) {
                QUEUE.with(|queue| queue.borrow_mut().push(Notice::Section(id)));
                wake();
            }
        }
        return Some(0);
    }
    None
}

/// Hear the native Settings scrollbar.
pub(super) fn vscroll(wparam: WPARAM, lparam: LPARAM) -> bool {
    let bar = lparam as HWND;
    let Some((scroll, id, rect)) = STATE.with(|state| {
        state
            .try_borrow()
            .ok()
            .map(|state| (state.scroll, state.scroll_id, state.scroll_rect))
    }) else {
        return false;
    };
    if scroll.is_null() || bar != scroll || id == 0 {
        return false;
    }
    let code = (wparam & 0xffff) as i32;
    let page = rect.3.max(40.);
    let dy = match code {
        SB_LINEUP => -40.,
        SB_LINEDOWN => 40.,
        SB_PAGEUP => -page,
        SB_PAGEDOWN => page,
        SB_THUMBTRACK => {
            let mut info = ScrollInfo {
                cb_size: std::mem::size_of::<ScrollInfo>() as u32,
                f_mask: SIF_ALL,
                n_min: 0,
                n_max: 0,
                n_page: 0,
                n_pos: 0,
                n_track_pos: 0,
            };
            unsafe { GetScrollInfo(scroll, SB_CTL, &mut info) };
            let current = STATE.with(|state| {
                state
                    .try_borrow()
                    .map(|state| state.scroll_pos)
                    .unwrap_or(0.)
            });
            (info.n_track_pos as f32) - current
        }
        _ => return true,
    };
    QUEUE.with(|queue| queue.borrow_mut().push(Notice::Scroll(id, dy)));
    wake();
    true
}

/// Leave checkbox and combo colors to the system theme.
pub(super) fn ctl_color(message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    let _ = (message, wparam, lparam);
    None
}

/// Drop the Settings controls with the app window.
pub(super) fn destroy() {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        unsafe {
            for hwnd in [state.nav, state.combo, state.scroll] {
                if !hwnd.is_null() {
                    DestroyWindow(hwnd);
                }
            }
            for slot in &state.checks {
                if !slot.hwnd.is_null() {
                    DestroyWindow(slot.hwnd);
                }
            }
            if !state.font.is_null() {
                DeleteObject(state.font);
            }
            if !state.bold.is_null() {
                DeleteObject(state.bold);
            }
            if !state.glyph.is_null() {
                DeleteObject(state.glyph);
            }
            if !state.brush.is_null() {
                DeleteObject(state.brush);
            }
        }
        *state = Settings::empty();
    });
}

fn place_nav<D: DataSource>(
    state: &mut Settings,
    presenter: &Presenter<D>,
    nav: Option<(ViewId, (f32, f32, f32, f32))>,
    scale: f64,
    dark: bool,
) {
    let Some((scroll, rect)) = nav else {
        hide(state.nav);
        return;
    };
    if state.nav.is_null() {
        state.nav = unsafe { create_nav(state.parent) };
        if !state.nav.is_null() {
            unsafe {
                SetWindowSubclass(state.nav, Some(nav_keys), 1, 0);
                SendMessageW(
                    state.nav,
                    windows_sys::Win32::UI::Controls::TVM_SETEXTENDEDSTYLE,
                    windows_sys::Win32::UI::Controls::TVS_EX_DOUBLEBUFFER as usize,
                    windows_sys::Win32::UI::Controls::TVS_EX_DOUBLEBUFFER as LPARAM,
                );
            }
        }
    }
    if state.nav.is_null() || !place(state.parent, state.nav, rect, scale) {
        hide(state.nav);
        return;
    }
    let rows = collect(presenter, scroll);
    let (back, text) = colors(dark);
    unsafe {
        SendMessageW(state.nav, TVM_SETBKCOLOR, 0, back as LPARAM);
        SendMessageW(state.nav, TVM_SETTEXTCOLOR, 0, text as LPARAM);
        let row = (state.font_px + (16.0 * scale).round() as i32).max((32.0 * scale).round() as i32);
        SendMessageW(state.nav, TVM_SETITEMHEIGHT, row as usize, 0);
        SendMessageW(state.nav, WM_SETFONT, state.font as usize, 1);
    }
    let signature = rows
        .iter()
        .map(|row| format!("{}:{}", row.id, row.title))
        .collect::<Vec<_>>()
        .join("|");
    if signature != state.signature {
        rebuild(state.nav, &rows);
        state.signature = signature;
    }
    if let Some(selected) = rows.iter().find(|row| row.selected) {
        select_id(state.nav, selected.id);
    }
    state.rows = rows;
    state.dark = dark;
    unsafe {
        ShowWindow(state.nav, SW_SHOW);
        windows_sys::Win32::Graphics::Gdi::InvalidateRect(state.nav, null(), 1);
    }
}

fn place_checks<D: DataSource>(
    state: &mut Settings,
    presenter: &Presenter<D>,
    targets: &[(ViewId, (f32, f32, f32, f32))],
    scale: f64,
) {
    while state.checks.len() < targets.len() {
        let control = CHECK_ID + state.checks.len() as isize;
        let hwnd = unsafe { create_check(state.parent, control) };
        state.checks.push(CheckSlot {
            hwnd,
            id: 0,
            control,
        });
    }
    for (index, slot) in state.checks.iter_mut().enumerate() {
        let Some((id, rect)) = targets.get(index).copied() else {
            hide(slot.hwnd);
            slot.id = 0;
            continue;
        };
        let box_w = unsafe { GetSystemMetrics(SM_CXMENUCHECK) }.max(13) as f32 / scale as f32;
        let box_h = unsafe { GetSystemMetrics(SM_CYMENUCHECK) }.max(13) as f32 / scale as f32;
        let box_rect = (
            rect.0 + rect.2 - box_w,
            rect.1 + ((rect.3 - box_h) * 0.5).max(0.),
            box_w,
            box_h.max(rect.3.min(box_h + 4.)),
        );
        if slot.hwnd.is_null() || !place(state.parent, slot.hwnd, box_rect, scale) {
            hide(slot.hwnd);
            slot.id = 0;
            continue;
        }
        let on = presenter
            .host()
            .kernel()
            .node(id)
            .and_then(|node| node.props.bool(PropId::Checked))
            .unwrap_or(false);
        let label = presenter
            .host()
            .kernel()
            .node(id)
            .and_then(|node| node.props.str(PropId::AccessibilityLabel))
            .unwrap_or("");
        let wide_label = wide(label);
        unsafe {
            SendMessageW(slot.hwnd, WM_SETFONT, state.font as usize, 1);
            SetWindowTextW(slot.hwnd, wide_label.as_ptr());
            SendMessageW(
                slot.hwnd,
                BM_SETCHECK,
                if on { BST_CHECKED } else { 0 },
                0,
            );
            ShowWindow(slot.hwnd, SW_SHOW);
        }
        slot.id = id;
    }
}

fn place_combo<D: DataSource>(
    state: &mut Settings,
    presenter: &Presenter<D>,
    target: Option<(ViewId, (f32, f32, f32, f32))>,
    scale: f64,
) {
    let Some((id, rect)) = target else {
        hide(state.combo);
        state.combo_id = 0;
        return;
    };
    if state.combo.is_null() {
        state.combo = unsafe { create_combo(state.parent) };
    }
    let mut box_rect = rect;
    if box_rect.2 < 96. {
        box_rect.2 = 96.;
    }
    if box_rect.3 < 32. {
        box_rect.3 = 32.;
    }
    if state.combo.is_null() || !place(state.parent, state.combo, box_rect, scale) {
        hide(state.combo);
        return;
    }
    let choices = presenter.host().kernel().select_choices(id);
    let values = choices
        .iter()
        .map(|choice| choice.value.clone())
        .collect::<Vec<_>>();
    let labels = choices
        .iter()
        .map(|choice| choice.label.clone())
        .collect::<Vec<_>>();
    let current = presenter
        .host()
        .kernel()
        .node(id)
        .and_then(|node| node.props.str(PropId::Value))
        .unwrap_or("")
        .to_string();
    if values != state.combo_values {
        unsafe { SendMessageW(state.combo, CB_RESETCONTENT, 0, 0) };
        for label in &labels {
            let wide = wide(label);
            unsafe { SendMessageW(state.combo, CB_ADDSTRING, 0, wide.as_ptr() as LPARAM) };
        }
        state.combo_values = values.clone();
    }
    if let Some(index) = values.iter().position(|value| value == &current) {
        unsafe { SendMessageW(state.combo, CB_SETCURSEL, index, 0) };
    }
    let label = presenter
        .host()
        .kernel()
        .node(id)
        .and_then(|node| node.props.str(PropId::AccessibilityLabel))
        .unwrap_or("Display Backend");
    let wide_label = wide(label);
    unsafe {
        SendMessageW(state.combo, WM_SETFONT, state.font as usize, 1);
        SetWindowTextW(state.combo, wide_label.as_ptr());
        ShowWindow(state.combo, SW_SHOW);
        super::native_theme::set_name(state.combo, label);
    }
    state.combo_id = id;
}

fn place_scroll<D: DataSource>(
    state: &mut Settings,
    presenter: &mut Presenter<D>,
    content: Option<(ViewId, (f32, f32, f32, f32))>,
    scale: f64,
) {
    let Some((id, rect)) = content else {
        hide(state.scroll);
        state.scroll_id = 0;
        return;
    };
    let overflow = content_overflow(presenter, id, rect);
    if overflow <= 1. {
        hide(state.scroll);
        state.scroll_id = 0;
        return;
    }
    if state.scroll.is_null() {
        state.scroll = unsafe { create_scroll(state.parent) };
    }
    let bar = (rect.0 + rect.2 - 16., rect.1, 16., rect.3);
    if state.scroll.is_null() || !place(state.parent, state.scroll, bar, scale) {
        hide(state.scroll);
        return;
    }
    let pos = presenter.scroll_of(id).1.max(0.) as i32;
    let info = ScrollInfo {
        cb_size: std::mem::size_of::<ScrollInfo>() as u32,
        f_mask: SIF_ALL,
        n_min: 0,
        n_max: (overflow + rect.3) as i32,
        n_page: rect.3.max(1.) as u32,
        n_pos: pos,
        n_track_pos: 0,
    };
    unsafe {
        SetScrollInfo(state.scroll, SB_CTL, &info, 1);
        ShowWindow(state.scroll, SW_SHOW);
    }
    state.scroll_id = id;
    state.scroll_rect = rect;
    state.scroll_pos = pos as f32;
}

fn nav_port<D: DataSource>(presenter: &mut Presenter<D>) -> Option<(ViewId, (f32, f32, f32, f32))> {
    find_rect(presenter, "wawona-windows-settings-nav")
}

fn content_port<D: DataSource>(
    presenter: &mut Presenter<D>,
) -> Option<(ViewId, (f32, f32, f32, f32))> {
    for section in [
        "display",
        "input",
        "graphics",
        "environment",
        "permissions",
        "bridge",
        "ssh",
        "about",
        "dependencies",
    ] {
        if let Some(found) = find_rect(presenter, &format!("wawona-settings-{section}")) {
            return Some(found);
        }
    }
    None
}

fn visible_switches<D: DataSource>(
    presenter: &mut Presenter<D>,
) -> Vec<(ViewId, (f32, f32, f32, f32))> {
    let mut found = Vec::new();
    let mut ids = Vec::new();
    let rows = presenter.host().kernel().rows(None).unwrap_or_default();
    for row in rows {
        let Some(node) = presenter.host().kernel().node(row.id) else {
            continue;
        };
        let Some(test_id) = node.props.str(PropId::TestId) else {
            continue;
        };
        if test_id.starts_with("switch-") {
            ids.push(test_id.to_string());
        }
        if ids.len() == MAX_CHECKS {
            break;
        }
    }
    for test_id in ids {
        if let Some(rect) = control_rect(presenter, &test_id) {
            found.push(rect);
        }
    }
    found
}

fn control_rect<D: DataSource>(
    presenter: &mut Presenter<D>,
    test_id: &str,
) -> Option<(ViewId, (f32, f32, f32, f32))> {
    find_rect(presenter, test_id)
}

fn find_rect<D: DataSource>(
    presenter: &mut Presenter<D>,
    test_id: &str,
) -> Option<(ViewId, (f32, f32, f32, f32))> {
    let keys = presenter.host().kernel().find_by_test_id(test_id);
    let key = *keys.first()?;
    let id = presenter.host().kernel().node_by_key(key)?.id;
    let rect = presenter.rect_of(id)?;
    (rect.2 > 4. && rect.3 > 4.).then_some((id, rect))
}

fn collect<D: DataSource>(presenter: &Presenter<D>, scroll: ViewId) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut ids = Vec::new();
    gather_ids(presenter, scroll, &mut ids);
    for id in ids {
        let Some(node) = presenter.host().kernel().node(id) else {
            continue;
        };
        let Some(test_id) = node.props.str(PropId::TestId) else {
            continue;
        };
        if !test_id.starts_with("settings-section-")
            || test_id == "settings-section-back"
            || test_id == "settings-section-close"
        {
            continue;
        }
        let title = texts_of(presenter, node.id)
            .into_iter()
            .next()
            .unwrap_or_else(|| test_id.trim_start_matches("settings-section-").to_string());
        rows.push(Row {
            id: node.id,
            title,
            selected: node.props.bool(PropId::AccessibilitySelected) == Some(true),
        });
    }
    rows
}

fn gather_ids<D: DataSource>(presenter: &Presenter<D>, id: ViewId, out: &mut Vec<ViewId>) {
    let Some(node) = presenter.host().kernel().node(id) else {
        return;
    };
    out.push(id);
    for child in node.children() {
        gather_ids(presenter, child, out);
    }
}

fn texts_of<D: DataSource>(presenter: &Presenter<D>, id: ViewId) -> Vec<String> {
    let mut texts = Vec::new();
    gather_text(presenter, id, &mut texts);
    texts
}

fn gather_text<D: DataSource>(presenter: &Presenter<D>, id: ViewId, out: &mut Vec<String>) {
    let Some(node) = presenter.host().kernel().node(id) else {
        return;
    };
    if let Some(text) = node.props.str(PropId::Text) {
        if !text.is_empty() {
            out.push(text.to_string());
        }
    }
    for child in node.children() {
        gather_text(presenter, child, out);
    }
}

fn content_overflow<D: DataSource>(
    presenter: &mut Presenter<D>,
    id: ViewId,
    rect: (f32, f32, f32, f32),
) -> f32 {
    let under = presenter.scrollers_at(rect.0 + rect.2 * 0.5, rect.1 + 8.0);
    if let Some(scroller) = under.chain.iter().find(|scroller| scroller.id == id) {
        return scroller.max.1.max(0.);
    }
    let mut ids = Vec::new();
    gather_ids_mut(presenter, id, &mut ids);
    let mut bottom = rect.1 + rect.3;
    for child in ids {
        if let Some(child_rect) = presenter.rect_of(child) {
            bottom = bottom.max(child_rect.1 + child_rect.3);
        }
    }
    (bottom - (rect.1 + rect.3)).max(0.)
}

fn gather_ids_mut<D: DataSource>(presenter: &Presenter<D>, id: ViewId, out: &mut Vec<ViewId>) {
    gather_ids(presenter, id, out);
}

fn button_id<D: DataSource>(presenter: &Presenter<D>, test_id: &str) -> Option<ViewId> {
    let keys = presenter.host().kernel().find_by_test_id(test_id);
    let key = *keys.first()?;
    presenter
        .host()
        .kernel()
        .node_by_key(key)
        .map(|node| node.id)
}

fn rebuild(tree: HWND, rows: &[Row]) {
    unsafe { SendMessageW(tree, TVM_DELETEITEM, 0, TVI_ROOT as LPARAM) };
    for row in rows {
        let mut text = wide(&row.title);
        let item = TVITEMW {
            mask: TVIF_TEXT | TVIF_PARAM,
            hItem: 0,
            state: 0,
            stateMask: 0,
            pszText: text.as_mut_ptr(),
            cchTextMax: text.len() as i32,
            iImage: 0,
            iSelectedImage: 0,
            cChildren: 0,
            lParam: row.id as isize,
        };
        let insert = TVINSERTSTRUCTW {
            hParent: TVI_ROOT,
            hInsertAfter: TVI_LAST,
            Anonymous: windows_sys::Win32::UI::Controls::TVINSERTSTRUCTW_0 { item },
        };
        unsafe { SendMessageW(tree, TVM_INSERTITEMW, 0, &insert as *const _ as LPARAM) };
    }
}

fn select_id(tree: HWND, id: ViewId) {
    if let Some(item) = find_item(tree, id) {
        unsafe { SendMessageW(tree, TVM_SELECTITEM, TVGN_CARET as usize, item as LPARAM) };
    }
}

fn find_item(tree: HWND, id: ViewId) -> Option<HTREEITEM> {
    let mut item = unsafe { SendMessageW(tree, TVM_GETNEXTITEM, 0, 0) } as HTREEITEM;
    while item != 0 {
        if item_view(tree, item) == Some(id) {
            return Some(item);
        }
        item = unsafe { SendMessageW(tree, TVM_GETNEXTITEM, 1, item as LPARAM) } as HTREEITEM;
    }
    None
}

fn item_view(tree: HWND, item: HTREEITEM) -> Option<ViewId> {
    if item == 0 {
        return None;
    }
    let mut info = TVITEMW {
        mask: TVIF_PARAM,
        hItem: item,
        state: 0,
        stateMask: 0,
        pszText: null_mut(),
        cchTextMax: 0,
        iImage: 0,
        iSelectedImage: 0,
        cChildren: 0,
        lParam: 0,
    };
    let ok = unsafe {
        SendMessageW(
            tree,
            windows_sys::Win32::UI::Controls::TVM_GETITEMW,
            0,
            &mut info as *mut _ as LPARAM,
        )
    };
    (ok != 0).then_some(info.lParam as ViewId)
}

fn custom_draw(lparam: LPARAM) -> LRESULT {
    let draw = unsafe { &*(lparam as *const NMTVCUSTOMDRAW) };
    match draw.nmcd.dwDrawStage {
        CDDS_PREPAINT => {
            let dark = STATE.with(|state| state.try_borrow().map(|state| state.dark).unwrap_or(false));
            let (back, _, _) = palette(dark);
            let brush = unsafe { CreateSolidBrush(back) };
            unsafe {
                FillRect(draw.nmcd.hdc, &draw.nmcd.rc, brush);
                DeleteObject(brush);
            }
            CDRF_NOTIFYITEMDRAW as LRESULT
        }
        CDDS_ITEMPREPAINT => {
            let dark =
                STATE.with(|state| state.try_borrow().map(|state| state.dark).unwrap_or(false));
            let (back, text, selected) = palette(dark);
            let selected_row = draw.nmcd.uItemState & CDIS_SELECTED != 0;
            let fill = if selected_row { selected } else { back };
            let brush = unsafe { CreateSolidBrush(fill) };
            unsafe {
                FillRect(draw.nmcd.hdc, &draw.nmcd.rc, brush);
                DeleteObject(brush);
                SetBkMode(draw.nmcd.hdc, TRANSPARENT as i32);
                SetTextColor(draw.nmcd.hdc, text);
            }
            let id = draw.nmcd.lItemlParam as ViewId;
            let title = STATE.with(|state| {
                state
                    .try_borrow()
                    .ok()
                    .and_then(|state| {
                        state
                            .rows
                            .iter()
                            .find(|row| row.id == id)
                            .map(|row| row.title.clone())
                    })
                    .unwrap_or_default()
            });
            let font = STATE.with(|state| {
                state
                    .try_borrow()
                    .map(|state| if selected_row { state.bold } else { state.font })
                    .unwrap_or(null_mut())
            });
            if !font.is_null() {
                unsafe { SelectObject(draw.nmcd.hdc, font) };
            }
            let glyph = section_glyph(&title);
            let mut mark = wide(glyph);
            let mut icon = draw.nmcd.rc;
            icon.left += 8;
            icon.right = icon.left + (state_font_px() + 6).max(20);
            let glyph_font = STATE.with(|state| {
                state
                    .try_borrow()
                    .map(|state| state.glyph)
                    .unwrap_or(null_mut())
            });
            if !glyph_font.is_null() {
                unsafe { SelectObject(draw.nmcd.hdc, glyph_font) };
            }
            unsafe {
                DrawTextW(
                    draw.nmcd.hdc,
                    mark.as_mut_ptr(),
                    -1,
                    &mut icon,
                    DT_SINGLELINE | DT_VCENTER,
                );
            }
            if !font.is_null() {
                unsafe { SelectObject(draw.nmcd.hdc, font) };
            }
            let mut label = wide(&title);
            let mut rc = draw.nmcd.rc;
            rc.left += (state_font_px() + 18).max(32);
            unsafe {
                DrawTextW(
                    draw.nmcd.hdc,
                    label.as_mut_ptr(),
                    -1,
                    &mut rc,
                    DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
                );
            }
            if draw.nmcd.uItemState & CDIS_FOCUS != 0 {
                unsafe {
                    windows_sys::Win32::Graphics::Gdi::DrawFocusRect(draw.nmcd.hdc, &draw.nmcd.rc);
                }
            }
            CDRF_SKIPDEFAULT as LRESULT
        }
        _ => 0,
    }
}

unsafe extern "system" fn nav_keys(
    hwnd: HWND,
    message: u32,
    wparam: usize,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_ERASEBKGND {
        let dark = STATE.with(|state| state.try_borrow().map(|state| state.dark).unwrap_or(false));
        let (back, _, _) = palette(dark);
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        unsafe {
            GetClientRect(hwnd, &mut rect);
            let brush = CreateSolidBrush(back);
            FillRect(wparam as _, &rect, brush);
            DeleteObject(brush);
        }
        return 1;
    }
    if message == WM_KEYDOWN && wparam == VK_ESCAPE as usize {
        QUEUE.with(|queue| queue.borrow_mut().push(Notice::Escape));
        wake();
        return 0;
    }
    if message == WM_KEYDOWN && wparam == VK_TAB as usize {
        focus_next(hwnd);
        return 0;
    }
    DefSubclassProc(hwnd, message, wparam, lparam)
}

unsafe extern "system" fn control_keys(
    hwnd: HWND,
    message: u32,
    wparam: usize,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_KEYDOWN && wparam == VK_ESCAPE as usize {
        QUEUE.with(|queue| queue.borrow_mut().push(Notice::Escape));
        wake();
        return 0;
    }
    if message == WM_KEYDOWN && wparam == VK_TAB as usize {
        focus_next(hwnd);
        return 0;
    }
    DefSubclassProc(hwnd, message, wparam, lparam)
}

fn focus_next(from: HWND) {
    let back = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
    let next = STATE.with(|state| {
        let Ok(state) = state.try_borrow() else {
            return null_mut();
        };
        let mut order = [null_mut(); 8];
        let mut count = 0;
        let mut push = |hwnd: HWND, order: &mut [HWND; 8], count: &mut usize| {
            if !hwnd.is_null() && unsafe { IsWindowVisible(hwnd) } != 0 && *count < order.len() {
                order[*count] = hwnd;
                *count += 1;
            }
        };
        push(state.nav, &mut order, &mut count);
        for slot in &state.checks {
            push(slot.hwnd, &mut order, &mut count);
        }
        push(state.combo, &mut order, &mut count);
        if count == 0 {
            return null_mut();
        }
        let index = order[..count]
            .iter()
            .position(|hwnd| *hwnd == from)
            .unwrap_or(0);
        let step = if back { count - 1 } else { 1 };
        order[(index + step) % count]
    });
    if !next.is_null() {
        unsafe { SetFocus(next) };
    }
}

fn ensure_fonts(state: &mut Settings, scale: f64, dark: bool) {
    let (message, px) = super::native_theme::ui_logfont(scale);
    if state.font_px != px || state.font.is_null() {
        unsafe {
            if !state.font.is_null() {
                DeleteObject(state.font);
            }
            if !state.bold.is_null() {
                DeleteObject(state.bold);
            }
            if !state.glyph.is_null() {
                DeleteObject(state.glyph);
            }
        }
        state.font = unsafe { CreateFontIndirectW(&message) };
        let mut bold = message;
        bold.lfWeight = FW_SEMIBOLD as i32;
        state.bold = unsafe { CreateFontIndirectW(&bold) };
        if state.font.is_null() {
            state.font = unsafe { font(px, FW_NORMAL as i32, "Segoe UI") };
        }
        if state.bold.is_null() {
            state.bold = unsafe { font(px, FW_SEMIBOLD as i32, "Segoe UI") };
        }
        state.glyph = unsafe { font(px, FW_NORMAL as i32, "Segoe MDL2 Assets") };
        state.font_px = px;
    }
    let (back, _) = colors(dark);
    unsafe {
        if !state.brush.is_null() {
            DeleteObject(state.brush);
        }
        state.brush = CreateSolidBrush(back);
    }
    state.dark = dark;
}

fn colors(dark: bool) -> (COLORREF, COLORREF) {
    let (back, text, _) = palette(dark);
    (back, text)
}

fn palette(dark: bool) -> (COLORREF, COLORREF, COLORREF) {
    super::native_sidebar_draw::settings_palette(dark)
}

fn section_glyph(title: &str) -> &'static str {
    match title {
        "Display" => "\u{E7F4}",
        "Input" => "\u{E765}",
        "Graphics" => "\u{E7F8}",
        "Permissions" => "\u{E72E}",
        "Bridge" => "\u{E71B}",
        "SSH" => "\u{E8D7}",
        "About" => "\u{E946}",
        _ => "\u{E713}",
    }
}

fn place(parent: HWND, hwnd: HWND, rect: (f32, f32, f32, f32), scale: f64) -> bool {
    if hwnd.is_null() {
        return false;
    }
    let mut x = (rect.0 as f64 * scale).round() as i32;
    let mut y = (rect.1 as f64 * scale).round() as i32;
    let mut w = (rect.2 as f64 * scale).round().max(1.) as i32;
    let mut h = (rect.3 as f64 * scale).round().max(1.) as i32;
    let mut client = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    unsafe {
        if GetClientRect(parent, &mut client) != 0 {
            let left = x.max(client.left);
            let top = y.max(client.top);
            let right = (x + w).min(client.right);
            let bottom = (y + h).min(client.bottom);
            x = left;
            y = top;
            w = right - left;
            h = bottom - top;
        }
        if w < 8 || h < 8 {
            return false;
        }
        MoveWindow(hwnd, x, y, w, h, 1);
    }
    true
}

fn hide(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    unsafe {
        let was_visible = IsWindowVisible(hwnd);
        let parent = GetParent(hwnd);
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let mapped = if !parent.is_null() && GetWindowRect(hwnd, &mut rect) != 0 {
            MapWindowPoints(null_mut(), parent, &mut rect as *mut RECT as *mut _, 2);
            true
        } else {
            false
        };
        ShowWindow(hwnd, SW_HIDE);
        if mapped {
            InvalidateRect(parent, &rect, 1);
        }
        if was_visible != 0 {
            REPAINT.set(true);
        }
    }
}

unsafe fn create_nav(parent: HWND) -> HWND {
    CreateWindowExW(
        0,
        windows_sys::w!("SysTreeView32"),
        windows_sys::w!("Settings"),
        WS_CHILD
            | WS_VISIBLE
            | WS_TABSTOP
            | WS_CLIPSIBLINGS
            | TVS_SHOWSELALWAYS
            | TVS_FULLROWSELECT
            | TVS_NOHSCROLL,
        0,
        0,
        0,
        0,
        parent,
        NAV_ID as _,
        null_mut(),
        null(),
    )
}

unsafe fn create_check(parent: HWND, control: isize) -> HWND {
    let hwnd = CreateWindowExW(
        0,
        windows_sys::w!("BUTTON"),
        windows_sys::w!(""),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPSIBLINGS | BS_AUTOCHECKBOX as u32,
        0,
        0,
        0,
        0,
        parent,
        control as _,
        null_mut(),
        null(),
    );
    if !hwnd.is_null() {
        SetWindowTheme(hwnd, windows_sys::w!("Explorer"), null());
        unsafe { SetWindowSubclass(hwnd, Some(control_keys), 2, 0) };
    }
    hwnd
}

unsafe fn create_combo(parent: HWND) -> HWND {
    let hwnd = CreateWindowExW(
        0,
        windows_sys::w!("COMBOBOX"),
        windows_sys::w!(""),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPSIBLINGS | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
        0,
        0,
        160,
        200,
        parent,
        COMBO_ID as _,
        null_mut(),
        null(),
    );
    if !hwnd.is_null() {
        SetWindowTheme(hwnd, windows_sys::w!("Explorer"), null());
        unsafe { SetWindowSubclass(hwnd, Some(control_keys), 2, 0) };
    }
    hwnd
}

unsafe fn create_scroll(parent: HWND) -> HWND {
    CreateWindowExW(
        0,
        windows_sys::w!("SCROLLBAR"),
        windows_sys::w!(""),
        WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | 0x0001,
        0,
        0,
        0,
        0,
        parent,
        SCROLL_ID as _,
        null_mut(),
        null(),
    )
}

fn state_font_px() -> i32 {
    STATE.with(|state| {
        state
            .try_borrow()
            .map(|state| state.font_px)
            .unwrap_or(16)
    })
}

fn system_message_font(scale: f64) -> (LOGFONTW, i32) {
    let mut metrics = NONCLIENTMETRICSW {
        cbSize: std::mem::size_of::<NONCLIENTMETRICSW>() as u32,
        ..unsafe { std::mem::zeroed() }
    };
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETNONCLIENTMETRICS,
            metrics.cbSize,
            &mut metrics as *mut _ as *mut _,
            0,
        )
    };
    let mut face = metrics.lfMessageFont;
    if ok == 0 || face.lfFaceName[0] == 0 {
        face = unsafe { std::mem::zeroed() };
        let name = wide("Segoe UI");
        face.lfFaceName[..name.len()].copy_from_slice(&name);
        face.lfHeight = -((12.0 * scale).round() as i32).max(12);
        face.lfWeight = FW_NORMAL as i32;
    }
    let px = face.lfHeight.unsigned_abs() as i32;
    let px = if px < 12 { 12 } else { px };
    if face.lfHeight < 0 {
        face.lfHeight = -px;
    } else {
        face.lfHeight = px;
    }
    (face, px)
}

unsafe fn font(px: i32, weight: i32, face_name: &str) -> HFONT {
    let face = wide(face_name);
    CreateFontW(
        -px.max(1),
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        0,
        0,
        CLEARTYPE_QUALITY as u32,
        0,
        face.as_ptr(),
    )
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn wake() {
    super::native_controls::wake_sidebar();
}

#[allow(dead_code)]
fn unused() {
    let _ = (
        GetFocus,
        SetFocus,
        GetWindowLongW,
        SetWindowLongW,
        GWL_STYLE,
        SetWindowTextW,
        WM_NOTIFY,
    );
}
