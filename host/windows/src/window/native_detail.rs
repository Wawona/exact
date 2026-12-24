//! Native Win32 buttons, selects, notes, and detail scroll.
//!
//! The contract keeps the controls. This module places a real `BUTTON` on each
//! shown text button outside the Machines sidebar, a `COMBOBOX` on each shown
//! select outside Settings, a multiline `EDIT` on each shown textarea, and a
//! `SCROLLBAR` when the Machines detail pane overflows. Identity stays on the
//! contract view id.

use exact_kernel::{NodeType, PropId, ViewId};
use exact_painted::Presenter;
use exact_runner::DataSource;
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{DeleteObject, InvalidateRect, MapWindowPoints, RedrawWindow, HFONT},
    UI::{
        Controls::{SetWindowTheme, DRAWITEMSTRUCT},
        Input::KeyboardAndMouse::{
            EnableWindow, GetFocus, GetKeyState, IsWindowEnabled, SetFocus, VK_SHIFT, VK_TAB,
        },
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetClientRect, GetParent, GetWindowRect,
            GetWindowTextLengthW, GetWindowTextW, IsWindowVisible, MoveWindow, SendMessageW,
            SetWindowTextW, ShowWindow, BN_CLICKED, BS_OWNERDRAW, CBN_SELCHANGE, CBS_DROPDOWNLIST,
            CB_ADDSTRING, CB_GETCURSEL, CB_RESETCONTENT, CB_SETCURSEL, CB_SETITEMHEIGHT, EN_CHANGE,
            ES_AUTOVSCROLL, ES_MULTILINE, ES_WANTRETURN, MSG, SW_HIDE, SW_SHOW, WM_CHAR,
            WM_KEYDOWN, WM_SETFONT, WM_SETTEXT, WS_CHILD, WS_CLIPSIBLINGS, WS_EX_CLIENTEDGE,
            WS_TABSTOP, WS_VISIBLE,
        },
    },
};

const BUTTON_ID: isize = 0xE840;
const COMBO_ID: isize = 0xE860;
const EDIT_ID: isize = 0xE870;
const SCROLL_ID: isize = 0xE880;
const MAX_BUTTONS: usize = 16;
const MAX_COMBOS: usize = 8;
const MAX_EDITS: usize = 4;
const SB_LINEUP: i32 = 0;
const SB_LINEDOWN: i32 = 1;
const SB_PAGEUP: i32 = 2;
const SB_PAGEDOWN: i32 = 3;
const SB_THUMBTRACK: i32 = 5;
const SB_CTL: i32 = 2;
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
    static STATE: RefCell<Detail> = const { RefCell::new(Detail::empty()) };
    static QUEUE: RefCell<Vec<Notice>> = const { RefCell::new(Vec::new()) };
    static SYNCING: Cell<bool> = const { Cell::new(false) };
    static REPAINT: Cell<bool> = const { Cell::new(false) };
    static FONT: Cell<HFONT> = const { Cell::new(null_mut()) };
    static GLYPH: Cell<HFONT> = const { Cell::new(null_mut()) };
    static EDIT_HWNDS: Cell<[HWND; 4]> = const { Cell::new([null_mut(); 4]) };
    static WAKE: RefCell<Option<winit::event_loop::EventLoopProxy<crate::accessibility::Event>>> =
        const { RefCell::new(None) };
}

enum Notice {
    Press(ViewId),
    Combo(ViewId, String),
    Notes(ViewId, String),
    Scroll(ViewId, f32),
}

struct Slot {
    hwnd: HWND,
    id: ViewId,
    control: isize,
}

struct ComboSlot {
    hwnd: HWND,
    id: ViewId,
    control: isize,
    values: Vec<String>,
    labels: Vec<String>,
}

struct Detail {
    parent: HWND,
    buttons: Vec<Slot>,
    combos: Vec<ComboSlot>,
    edits: Vec<Slot>,
    scroll: HWND,
    scroll_id: ViewId,
    scroll_rect: (f32, f32, f32, f32),
    scroll_pos: f32,
    font: HFONT,
    glyph: HFONT,
    font_px: i32,
    dark: bool,
}

impl Detail {
    const fn empty() -> Self {
        Self {
            parent: null_mut(),
            buttons: Vec::new(),
            combos: Vec::new(),
            edits: Vec::new(),
            scroll: null_mut(),
            scroll_id: 0,
            scroll_rect: (0., 0., 0., 0.),
            scroll_pos: 0.,
            font: null_mut(),
            glyph: null_mut(),
            font_px: 0,
            dark: false,
        }
    }
}

/// Remember the app window. The parent subclass lives in `native_controls`.
pub(super) fn install(
    parent: isize,
    proxy: winit::event_loop::EventLoopProxy<crate::accessibility::Event>,
) {
    STATE.with(|state| state.borrow_mut().parent = parent as HWND);
    WAKE.with(|wake| *wake.borrow_mut() = Some(proxy));
}

/// Move Tab among the detail controls before the window loop sees the key.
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
        state
            .buttons
            .iter()
            .chain(state.edits.iter())
            .any(|slot| slot.hwnd == message.hwnd)
            || state.combos.iter().any(|slot| slot.hwnd == message.hwnd)
    });
    if !ours {
        return false;
    }
    focus_next(message.hwnd);
    true
}

/// Place the detail controls on the latest layout.
pub(super) fn sync<D: DataSource>(presenter: &mut Presenter<D>, scale: f64, dark: bool) {
    let buttons = find_buttons(presenter);
    let combos = find_combos(presenter);
    let edits = find_edits(presenter);
    let scroll = find_scroll(presenter);
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.parent.is_null() {
            return;
        }
        ensure_font(&mut state, scale);
        state.dark = dark;
        SYNCING.set(true);
        place_buttons(&mut state, &buttons, scale);
        place_combos(&mut state, presenter, &combos, scale);
        queue_edited_notes(&state, presenter);
        place_edits(&mut state, presenter, &edits, scale);
        place_scroll(&mut state, presenter, scroll, scale);
        SYNCING.set(false);
    });
    if REPAINT.replace(false) {
        presenter.repaint();
        wake();
    }
    redraw_children();
}

/// Apply queued detail edits by view id.
pub(super) fn apply<D: DataSource>(presenter: &mut Presenter<D>) -> bool {
    let notices = QUEUE.with(|queue| queue.borrow_mut().drain(..).collect::<Vec<_>>());
    if notices.is_empty() {
        return false;
    }
    let mut changed = false;
    for notice in notices {
        match notice {
            Notice::Press(id) => {
                if presenter.host().kernel().node(id).is_some() {
                    let _ = presenter.tap(id);
                    changed = true;
                }
            }
            Notice::Combo(id, value) => {
                if presenter.host().kernel().node(id).is_some() {
                    let _ = presenter.set_control_value(id, &value);
                    changed = true;
                }
            }
            Notice::Notes(id, text) => {
                if presenter.host().kernel().node(id).is_some() {
                    if let Err(error) = presenter.type_text(id, &text) {
                        eprintln!("exact: notes {error}");
                    }
                    changed = true;
                }
            }
            Notice::Scroll(id, dy) => {
                let _ = presenter.wheel(id, 0., dy);
                changed = true;
            }
        }
    }
    changed
}

/// Hear detail commands from the app window.
pub(super) fn command(wparam: WPARAM, lparam: LPARAM) -> bool {
    if SYNCING.get() {
        return false;
    }
    let code = ((wparam >> 16) & 0xffff) as u32;
    let id = (wparam & 0xffff) as isize;
    if code == BN_CLICKED && (BUTTON_ID..BUTTON_ID + MAX_BUTTONS as isize).contains(&id) {
        let view = STATE.with(|state| {
            state
                .try_borrow()
                .ok()
                .and_then(|state| {
                    state
                        .buttons
                        .iter()
                        .find(|slot| slot.control == id)
                        .map(|slot| slot.id)
                })
                .unwrap_or(0)
        });
        if view != 0 {
            QUEUE.with(|queue| queue.borrow_mut().push(Notice::Press(view)));
            wake();
        }
        return view != 0;
    }
    if code == CBN_SELCHANGE && (COMBO_ID..COMBO_ID + MAX_COMBOS as isize).contains(&id) {
        let notice = STATE.with(|state| {
            let Ok(state) = state.try_borrow() else {
                return None;
            };
            let slot = state.combos.iter().find(|slot| slot.control == id)?;
            if slot.hwnd.is_null() || slot.id == 0 {
                return None;
            }
            let index = unsafe { SendMessageW(slot.hwnd, CB_GETCURSEL, 0, 0) } as i32;
            let value = slot.values.get(index.max(0) as usize)?.clone();
            Some((slot.id, value))
        });
        if let Some((view, value)) = notice {
            QUEUE.with(|queue| queue.borrow_mut().push(Notice::Combo(view, value)));
            wake();
        }
        return true;
    }
    if code == EN_CHANGE && (EDIT_ID..EDIT_ID + MAX_EDITS as isize).contains(&id) {
        let notice = STATE.with(|state| {
            let Ok(state) = state.try_borrow() else {
                return None;
            };
            let slot = state.edits.iter().find(|slot| slot.control == id)?;
            if slot.hwnd.is_null() || slot.id == 0 {
                return None;
            }
            Some((slot.id, window_text(slot.hwnd)))
        });
        if let Some((view, text)) = notice {
            QUEUE.with(|queue| queue.borrow_mut().push(Notice::Notes(view, text)));
            wake();
        }
        return true;
    }
    let _ = lparam;
    false
}

/// Scroll the detail pane from the native bar.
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

/// Drop the detail controls with the app window.
pub(super) fn destroy() {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        unsafe {
            for slot in state.buttons.iter().chain(state.edits.iter()) {
                if !slot.hwnd.is_null() {
                    DestroyWindow(slot.hwnd);
                }
            }
            for slot in &state.combos {
                if !slot.hwnd.is_null() {
                    DestroyWindow(slot.hwnd);
                }
            }
            if !state.scroll.is_null() {
                DestroyWindow(state.scroll);
            }
            if !state.font.is_null() {
                DeleteObject(state.font);
            }
            if !state.glyph.is_null() {
                DeleteObject(state.glyph);
            }
        }
        FONT.set(null_mut());
        GLYPH.set(null_mut());
        EDIT_HWNDS.set([null_mut(); 4]);
        *state = Detail::empty();
    });
}

fn queue_edited_notes<D: DataSource>(state: &Detail, presenter: &Presenter<D>) {
    for slot in &state.edits {
        if slot.hwnd.is_null() || slot.id == 0 {
            continue;
        }
        if unsafe { GetFocus() } != slot.hwnd {
            continue;
        }
        let shown = window_text(slot.hwnd);
        let model = presenter
            .host()
            .kernel()
            .node(slot.id)
            .and_then(|node| node.props.str(PropId::Value))
            .unwrap_or("");
        if shown != model {
            QUEUE.with(|queue| queue.borrow_mut().push(Notice::Notes(slot.id, shown)));
            wake();
        }
    }
}

fn ids<D: DataSource>(presenter: &Presenter<D>) -> Vec<ViewId> {
    presenter
        .host()
        .kernel()
        .rows(None)
        .unwrap_or_default()
        .into_iter()
        .map(|row| row.id)
        .collect()
}

fn find_buttons<D: DataSource>(
    presenter: &mut Presenter<D>,
) -> Vec<(ViewId, (f32, f32, f32, f32), String, bool)> {
    let mut found = Vec::new();
    for id in ids(presenter) {
        let is_button = presenter
            .host()
            .kernel()
            .node(id)
            .is_some_and(|node| node.is_button_element());
        if !is_button
            || settings_face(presenter, id)
            || under_test_id(presenter, id, "wawona-windows-sidebar")
            || under_test_id(presenter, id, "wawona-windows-settings-nav")
        {
            continue;
        }
        let label = button_label(presenter, id);
        if label.is_empty() {
            continue;
        }
        let disabled = presenter
            .host()
            .kernel()
            .node(id)
            .and_then(|node| node.props.bool(PropId::Disabled))
            == Some(true);
        let Some(rect) = visible_rect(presenter, id) else {
            continue;
        };
        found.push((id, rect, label, disabled));
        if found.len() == MAX_BUTTONS {
            break;
        }
    }
    found
}

fn find_combos<D: DataSource>(presenter: &mut Presenter<D>) -> Vec<(ViewId, (f32, f32, f32, f32))> {
    let mut found = Vec::new();
    for id in ids(presenter) {
        let is_select = presenter.host().kernel().node(id).is_some_and(|node| {
            node.node_type == NodeType::Control
                && node.props.str(PropId::Type) == Some("select")
                && matches!(
                    node.props.str(PropId::TestId),
                    Some("select-open-in" | "select-decorations")
                )
        });
        if !is_select || under_settings(presenter, id) {
            continue;
        }
        let Some(rect) = visible_rect(presenter, id) else {
            continue;
        };
        if let Some((_, detail)) = find_scroll(presenter) {
            let cx = rect.0 + rect.2 * 0.5;
            let cy = rect.1 + rect.3 * 0.5;
            if cx < detail.0
                || cy < detail.1
                || cx > detail.0 + detail.2
                || cy > detail.1 + detail.3
            {
                continue;
            }
        }
        found.push((id, rect));
        if found.len() == MAX_COMBOS {
            break;
        }
    }
    found
}

fn find_edits<D: DataSource>(presenter: &mut Presenter<D>) -> Vec<(ViewId, (f32, f32, f32, f32))> {
    let mut found = Vec::new();
    for id in ids(presenter) {
        let is_notes = presenter.host().kernel().node(id).is_some_and(|node| {
            node.node_type == NodeType::TextInput
                && node.props.str(PropId::SemanticTag) == Some("textarea")
                && node.props.str(PropId::TestId) == Some("input-notes")
        });
        if !is_notes {
            continue;
        }
        let Some(rect) = visible_rect(presenter, id) else {
            continue;
        };
        found.push((id, rect));
        if found.len() == MAX_EDITS {
            break;
        }
    }
    found
}

fn find_scroll<D: DataSource>(
    presenter: &mut Presenter<D>,
) -> Option<(ViewId, (f32, f32, f32, f32))> {
    let keys = presenter
        .host()
        .kernel()
        .find_by_test_id("wawona-windows-detail-scroll");
    let key = *keys.first()?;
    let id = presenter.host().kernel().node_by_key(key)?.id;
    let rect = presenter.rect_of(id)?;
    (rect.2 > 4. && rect.3 > 4.).then_some((id, rect))
}

fn place_buttons(
    state: &mut Detail,
    targets: &[(ViewId, (f32, f32, f32, f32), String, bool)],
    scale: f64,
) {
    while state.buttons.len() < targets.len() {
        let control = BUTTON_ID + state.buttons.len() as isize;
        let hwnd = unsafe { create_button(state.parent, control) };
        state.buttons.push(Slot {
            hwnd,
            id: 0,
            control,
        });
    }
    for (index, slot) in state.buttons.iter_mut().enumerate() {
        let Some((id, rect, label, disabled)) = targets.get(index) else {
            hide(slot.hwnd);
            slot.id = 0;
            continue;
        };
        let mut box_rect = *rect;
        if box_rect.2 < 64. {
            box_rect.2 = 64.;
        }
        if box_rect.3 < 32. {
            box_rect.3 = 32.;
        }
        if slot.hwnd.is_null() || !place(state.parent, slot.hwnd, box_rect, scale) {
            hide(slot.hwnd);
            slot.id = 0;
            continue;
        }
        let wide = wide(label);
        unsafe {
            SetWindowTextW(slot.hwnd, wide.as_ptr());
            SendMessageW(slot.hwnd, WM_SETFONT, state.font as usize, 1);
            EnableWindow(slot.hwnd, if *disabled { 0 } else { 1 });
            ShowWindow(slot.hwnd, SW_SHOW);
            RedrawWindow(slot.hwnd, null(), null_mut(), 0x0001 | 0x0100);
        }
        super::native_theme::set_name(slot.hwnd, label);
        slot.id = *id;
    }
}

fn place_combos<D: DataSource>(
    state: &mut Detail,
    presenter: &Presenter<D>,
    targets: &[(ViewId, (f32, f32, f32, f32))],
    scale: f64,
) {
    for slot in &mut state.combos {
        if slot.id != 0 && !targets.iter().any(|(id, _)| *id == slot.id) {
            hide(slot.hwnd);
            slot.id = 0;
        }
    }
    for (id, rect) in targets.iter().copied() {
        let index = state
            .combos
            .iter()
            .position(|slot| slot.id == id)
            .or_else(|| state.combos.iter().position(|slot| slot.id == 0));
        let index = if let Some(index) = index {
            index
        } else if state.combos.len() < MAX_COMBOS {
            let control = COMBO_ID + state.combos.len() as isize;
            let hwnd = unsafe { create_combo(state.parent, control) };
            state.combos.push(ComboSlot {
                hwnd,
                id: 0,
                control,
                values: Vec::new(),
                labels: Vec::new(),
            });
            state.combos.len() - 1
        } else {
            continue;
        };
        let slot = &mut state.combos[index];
        let mut box_rect = rect;
        if box_rect.2 < 120. {
            box_rect.2 = 120.;
        }
        if box_rect.3 < 32. {
            box_rect.3 = 32.;
        }
        if slot.hwnd.is_null() || !place(state.parent, slot.hwnd, box_rect, scale) {
            hide(slot.hwnd);
            slot.id = 0;
            continue;
        }
        unsafe {
            SendMessageW(slot.hwnd, CB_SETITEMHEIGHT, usize::MAX, 26);
            SendMessageW(slot.hwnd, CB_SETITEMHEIGHT, 0, 26);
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
        if slot.values != values || slot.labels != labels {
            unsafe { SendMessageW(slot.hwnd, CB_RESETCONTENT, 0, 0) };
            for label in &labels {
                let wide = wide(label);
                unsafe { SendMessageW(slot.hwnd, CB_ADDSTRING, 0, wide.as_ptr() as LPARAM) };
            }
            slot.values = values.clone();
            slot.labels = labels;
        }
        let current = presenter
            .host()
            .kernel()
            .node(id)
            .and_then(|node| node.props.str(PropId::Value))
            .unwrap_or("")
            .to_string();
        if let Some(index) = values.iter().position(|value| value == &current) {
            unsafe { SendMessageW(slot.hwnd, CB_SETCURSEL, index, 0) };
        }
        let name = presenter
            .host()
            .kernel()
            .node(id)
            .and_then(|node| node.props.str(PropId::AccessibilityLabel))
            .unwrap_or("")
            .to_string();
        unsafe {
            SendMessageW(slot.hwnd, WM_SETFONT, state.font as usize, 1);
            if !name.is_empty() {
                SetWindowTextW(slot.hwnd, wide(&name).as_ptr());
            }
            ShowWindow(slot.hwnd, SW_SHOW);
        }
        super::native_theme::set_name(slot.hwnd, &name);
        slot.id = id;
    }
}

fn place_edits<D: DataSource>(
    state: &mut Detail,
    presenter: &Presenter<D>,
    targets: &[(ViewId, (f32, f32, f32, f32))],
    scale: f64,
) {
    while state.edits.len() < targets.len() {
        let control = EDIT_ID + state.edits.len() as isize;
        let hwnd = unsafe { create_edit(state.parent, control) };
        state.edits.push(Slot {
            hwnd,
            id: 0,
            control,
        });
    }
    for (index, slot) in state.edits.iter_mut().enumerate() {
        let Some((id, rect)) = targets.get(index).copied() else {
            hide(slot.hwnd);
            slot.id = 0;
            continue;
        };
        let mut box_rect = rect;
        if box_rect.3 < 72. {
            box_rect.3 = 72.;
        }
        if slot.hwnd.is_null() || !place(state.parent, slot.hwnd, box_rect, scale) {
            hide(slot.hwnd);
            slot.id = 0;
            continue;
        }
        let value = presenter
            .host()
            .kernel()
            .node(id)
            .and_then(|node| node.props.str(PropId::Value))
            .unwrap_or("")
            .to_string();
        let focused = unsafe { GetFocus() } == slot.hwnd;
        let rebound = slot.id != 0 && slot.id != id;
        if ((!focused || rebound) && window_text(slot.hwnd) != value) || rebound {
            let wide = wide(&value);
            unsafe { SetWindowTextW(slot.hwnd, wide.as_ptr()) };
        }
        let name = presenter
            .host()
            .kernel()
            .node(id)
            .and_then(|node| node.props.str(PropId::AccessibilityLabel))
            .unwrap_or("Notes")
            .to_string();
        unsafe {
            SendMessageW(slot.hwnd, WM_SETFONT, state.font as usize, 1);
            ShowWindow(slot.hwnd, SW_SHOW);
        }
        super::native_theme::set_name(slot.hwnd, &name);
        slot.id = id;
    }
    let mut hwnds = [null_mut(); 4];
    for (index, slot) in state.edits.iter().enumerate().take(4) {
        hwnds[index] = slot.hwnd;
    }
    EDIT_HWNDS.set(hwnds);
}

fn place_scroll<D: DataSource>(
    state: &mut Detail,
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

fn content_overflow<D: DataSource>(
    presenter: &mut Presenter<D>,
    id: ViewId,
    rect: (f32, f32, f32, f32),
) -> f32 {
    let under = presenter.scrollers_at(rect.0 + rect.2 * 0.5, rect.1 + 8.0);
    if let Some(scroller) = under.chain.iter().find(|scroller| scroller.id == id) {
        return scroller.max.1.max(0.);
    }
    0.
}

fn visible_rect<D: DataSource>(
    presenter: &mut Presenter<D>,
    id: ViewId,
) -> Option<(f32, f32, f32, f32)> {
    let rect = presenter.rect_of(id)?;
    let rect = clip_to_ancestors(presenter, id, rect);
    (rect.2 > 8. && rect.3 > 8.).then_some(rect)
}

fn clip_to_ancestors<D: DataSource>(
    presenter: &mut Presenter<D>,
    id: ViewId,
    mut rect: (f32, f32, f32, f32),
) -> (f32, f32, f32, f32) {
    let mut parent = presenter
        .host()
        .kernel()
        .node(id)
        .and_then(|node| node.parent);
    while let Some(parent_id) = parent {
        if let Some(bound) = presenter.rect_of(parent_id) {
            rect = intersect(rect, bound);
        }
        parent = presenter
            .host()
            .kernel()
            .node(parent_id)
            .and_then(|node| node.parent);
    }
    rect
}

fn intersect(rect: (f32, f32, f32, f32), bound: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    let left = rect.0.max(bound.0);
    let top = rect.1.max(bound.1);
    let right = (rect.0 + rect.2).min(bound.0 + bound.2);
    let bottom = (rect.1 + rect.3).min(bound.1 + bound.3);
    (left, top, (right - left).max(0.), (bottom - top).max(0.))
}

fn under_test_id<D: DataSource>(presenter: &Presenter<D>, id: ViewId, test_id: &str) -> bool {
    let mut current = Some(id);
    while let Some(view) = current {
        let Some(node) = presenter.host().kernel().node(view) else {
            break;
        };
        if node.props.str(PropId::TestId) == Some(test_id) {
            return true;
        }
        current = node.parent;
    }
    false
}

fn under_settings<D: DataSource>(presenter: &Presenter<D>, id: ViewId) -> bool {
    let mut current = Some(id);
    while let Some(view) = current {
        let Some(node) = presenter.host().kernel().node(view) else {
            break;
        };
        if let Some(test_id) = node.props.str(PropId::TestId) {
            if test_id.starts_with("wawona-settings")
                || test_id.starts_with("wawona-windows-settings")
            {
                return true;
            }
        }
        current = node.parent;
    }
    false
}

fn settings_face<D: DataSource>(presenter: &Presenter<D>, id: ViewId) -> bool {
    let Some(node) = presenter.host().kernel().node(id) else {
        return false;
    };
    node.children().into_iter().any(|child| {
        presenter.host().kernel().node(child).is_some_and(|node| {
            node.node_type == NodeType::Image
                && node.props.str(PropId::ImageSource) == Some("symbol:settings")
        })
    })
}

fn button_label<D: DataSource>(presenter: &Presenter<D>, id: ViewId) -> String {
    let mut texts = Vec::new();
    gather_text(presenter, id, &mut texts);
    texts.join(" ")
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
        let mut current = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(hwnd, &mut current) != 0 {
            let mut points = [
                POINT {
                    x: current.left,
                    y: current.top,
                },
                POINT {
                    x: current.right,
                    y: current.bottom,
                },
            ];
            MapWindowPoints(null_mut(), parent, points.as_mut_ptr(), 2);
            if points[0].x == x
                && points[0].y == y
                && points[1].x - points[0].x == w
                && points[1].y - points[0].y == h
                && IsWindowVisible(hwnd) != 0
            {
                return true;
            }
            REPAINT.set(true);
        }
        invalidate_child(parent, hwnd);
        MoveWindow(hwnd, x, y, w, h, 1);
        invalidate_child(parent, hwnd);
    }
    true
}

fn hide(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    unsafe {
        let parent = GetParent(hwnd);
        if !parent.is_null() {
            invalidate_child(parent, hwnd);
        }
        if IsWindowVisible(hwnd) != 0 {
            REPAINT.set(true);
        }
        ShowWindow(hwnd, SW_HIDE);
    }
}

fn redraw_children() {
    STATE.with(|state| {
        let Ok(state) = state.try_borrow() else {
            return;
        };
        if state.parent.is_null() {
            return;
        }
        unsafe {
            RedrawWindow(state.parent, null(), null_mut(), 0x0001 | 0x0080 | 0x0100);
            for slot in &state.buttons {
                if !slot.hwnd.is_null() {
                    RedrawWindow(slot.hwnd, null(), null_mut(), 0x0001 | 0x0100 | 0x0004);
                }
            }
        }
    });
}

fn invalidate_child(parent: HWND, hwnd: HWND) {
    unsafe {
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetWindowRect(hwnd, &mut rect) == 0 {
            return;
        }
        let mut points = [
            POINT {
                x: rect.left,
                y: rect.top,
            },
            POINT {
                x: rect.right,
                y: rect.bottom,
            },
        ];
        MapWindowPoints(null_mut(), parent, points.as_mut_ptr(), 2);
        rect.left = points[0].x;
        rect.top = points[0].y;
        rect.right = points[1].x;
        rect.bottom = points[1].y;
        InvalidateRect(parent, &rect, 1);
    }
}

fn ensure_font(state: &mut Detail, scale: f64) {
    let (font, px) = super::native_theme::ui_font(scale);
    if !state.font.is_null() && state.font_px == px {
        FONT.set(state.font);
        GLYPH.set(state.glyph);
        unsafe { DeleteObject(font) };
        return;
    }
    let previous_font = state.font;
    let previous_glyph = state.glyph;
    let glyph = super::native_theme::glyph_font((18.0 * scale).round() as i32);
    state.font = font;
    state.glyph = glyph;
    FONT.set(font);
    GLYPH.set(glyph);
    unsafe {
        if !previous_font.is_null() {
            DeleteObject(previous_font);
        }
        if !previous_glyph.is_null() {
            DeleteObject(previous_glyph);
        }
    }
    state.font_px = px;
    REPAINT.set(true);
}

pub(super) fn owns_edit(hwnd: HWND) -> bool {
    !hwnd.is_null() && EDIT_HWNDS.get().iter().any(|slot| *slot == hwnd)
}

pub(super) fn draw_item(item: &DRAWITEMSTRUCT) -> bool {
    let id = item.CtlID as isize;
    if !(BUTTON_ID..BUTTON_ID + MAX_BUTTONS as isize).contains(&id) {
        return false;
    }
    let font = FONT.get();
    let glyph = GLYPH.get();
    let label = window_text(item.hwndItem);
    super::native_theme::draw_button(item, super::native_theme::button_glyph(&label), font, glyph);
    true
}

unsafe fn create_button(parent: HWND, control: isize) -> HWND {
    let hwnd = CreateWindowExW(
        0,
        windows_sys::w!("BUTTON"),
        windows_sys::w!(""),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPSIBLINGS | BS_OWNERDRAW as u32,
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
        SetWindowSubclass(hwnd, Some(control_keys), 3, 0);
    }
    hwnd
}

unsafe fn create_combo(parent: HWND, control: isize) -> HWND {
    let hwnd = CreateWindowExW(
        0,
        windows_sys::w!("COMBOBOX"),
        windows_sys::w!(""),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPSIBLINGS | CBS_DROPDOWNLIST as u32,
        0,
        0,
        160,
        200,
        parent,
        control as _,
        null_mut(),
        null(),
    );
    if !hwnd.is_null() {
        SetWindowTheme(hwnd, windows_sys::w!("Explorer"), null());
        SetWindowSubclass(hwnd, Some(control_keys), 3, 0);
    }
    hwnd
}

unsafe fn create_edit(parent: HWND, control: isize) -> HWND {
    let hwnd = CreateWindowExW(
        WS_EX_CLIENTEDGE,
        windows_sys::w!("EDIT"),
        windows_sys::w!(""),
        WS_CHILD
            | WS_VISIBLE
            | WS_TABSTOP
            | WS_CLIPSIBLINGS
            | ES_MULTILINE as u32
            | ES_AUTOVSCROLL as u32
            | ES_WANTRETURN as u32,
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
        SetWindowSubclass(hwnd, Some(edit_keys), 4, 0);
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

unsafe extern "system" fn edit_keys(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: usize,
    _data: usize,
) -> LRESULT {
    let result = DefSubclassProc(window, message, wparam, lparam);
    if !SYNCING.get() && (message == WM_CHAR || message == WM_SETTEXT || message == WM_KEYDOWN) {
        let view = STATE.with(|state| {
            state
                .try_borrow()
                .ok()
                .and_then(|state| {
                    state
                        .edits
                        .iter()
                        .find(|slot| slot.hwnd == window)
                        .map(|slot| slot.id)
                })
                .unwrap_or(0)
        });
        if view != 0 {
            QUEUE.with(|queue| {
                queue
                    .borrow_mut()
                    .push(Notice::Notes(view, window_text(window)))
            });
            wake();
        }
    }
    result
}

unsafe extern "system" fn control_keys(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass: usize,
    _data: usize,
) -> LRESULT {
    if message == WM_KEYDOWN && wparam == VK_TAB as usize {
        focus_next(window);
        return 0;
    }
    DefSubclassProc(window, message, wparam, lparam)
}

fn focus_next(from: HWND) {
    let order = STATE.with(|state| {
        let Ok(state) = state.try_borrow() else {
            return Vec::new();
        };
        let mut order = Vec::new();
        for slot in state
            .buttons
            .iter()
            .map(|slot| slot.hwnd)
            .chain(state.combos.iter().map(|slot| slot.hwnd))
            .chain(state.edits.iter().map(|slot| slot.hwnd))
        {
            if !slot.is_null()
                && unsafe { IsWindowVisible(slot) } != 0
                && unsafe { IsWindowEnabled(slot) } != 0
            {
                order.push(slot);
            }
        }
        order
    });
    if order.is_empty() {
        return;
    }
    let back = unsafe { GetKeyState(VK_SHIFT as i32) } < 0;
    let index = order.iter().position(|hwnd| *hwnd == from).unwrap_or(0);
    let next = if back {
        if index == 0 {
            order.len() - 1
        } else {
            index - 1
        }
    } else {
        (index + 1) % order.len()
    };
    unsafe { SetFocus(order[next]) };
}

fn window_text(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let read = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..read.max(0) as usize])
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wake() {
    WAKE.with(|wake| {
        if let Some(proxy) = wake.borrow().as_ref() {
            let _ = proxy.send_event(crate::accessibility::Event::Wake);
        }
    });
}
