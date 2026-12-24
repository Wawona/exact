//! Native Win32 search fields and Settings buttons over the painted window.
//!
//! The contract stays host-independent. This module places a real `EDIT` on
//! each shown `input type="search"` and a real `BUTTON` on each shown button
//! whose face is `symbol:settings`. Typing and the button press stay in those
//! controls, then reach the presenter as the same focus and key path a person
//! uses on the painted field.

use exact_kernel::{NodeType, PropId};
use exact_painted::Presenter;
use exact_runner::DataSource;
use std::{
    cell::{Cell, RefCell},
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::{
        CreateFontW, DeleteObject, GetStockObject, SelectObject, SetBkMode, SetTextColor,
        CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, FF_DONTCARE,
        FW_NORMAL, HFONT, OUT_DEFAULT_PRECIS, TRANSPARENT,
    },
    UI::{
        Controls::{
            CloseThemeData, DrawThemeBackground, InitCommonControlsEx, OpenThemeData,
            SetWindowTheme, DRAWITEMSTRUCT, ICC_STANDARD_CLASSES, ICC_WIN95_CLASSES,
            INITCOMMONCONTROLSEX, ODS_DISABLED, ODS_FOCUS, ODS_HOTLIGHT, ODS_SELECTED,
        },
        Input::KeyboardAndMouse::EnableWindow,
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetWindowLongW, GetWindowTextW, MoveWindow,
            SendMessageW, SetWindowLongW, SetWindowTextW, ShowWindow, BN_CLICKED, BS_OWNERDRAW,
            EN_CHANGE, EN_SETFOCUS, ES_AUTOHSCROLL, GWL_STYLE, SW_HIDE, SW_SHOW, WM_COMMAND,
            WM_DRAWITEM, WM_NCDESTROY, WM_SETFONT, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
            WS_EX_CLIENTEDGE, WS_TABSTOP, WS_VISIBLE,
        },
    },
};
use winit::event_loop::EventLoopProxy;

const SEARCH_ID: isize = 0xE801;
const SETTINGS_ID: isize = 0xE802;
const EM_SETCUEBANNER: u32 = 0x1501;
const SETTINGS_GLYPH: u16 = 0xE713;
const SUBCLASS_ID: usize = 0xE800;

thread_local! {
    static QUEUE: RefCell<Vec<Notice>> = const { RefCell::new(Vec::new()) };
    static SYNCING: Cell<bool> = const { Cell::new(false) };
    static STATE: RefCell<Controls> = const { RefCell::new(Controls::empty()) };
    static WAKE: RefCell<Option<EventLoopProxy<crate::accessibility::Event>>> = const { RefCell::new(None) };
}

enum Notice {
    Search(String),
    SearchFocus,
    Settings,
}

struct Controls {
    parent: HWND,
    search: HWND,
    settings: HWND,
    search_id: Option<exact_kernel::ViewId>,
    settings_id: Option<exact_kernel::ViewId>,
    search_box: (f32, f32, f32, f32),
    settings_box: (f32, f32, f32, f32),
    ui_font: HFONT,
    glyph_font: HFONT,
    glyph_face: &'static str,
}

impl Controls {
    const fn empty() -> Self {
        Self {
            parent: null_mut(),
            search: null_mut(),
            settings: null_mut(),
            search_id: None,
            settings_id: None,
            search_box: (0., 0., 0., 0.),
            settings_box: (0., 0., 0., 0.),
            ui_font: null_mut(),
            glyph_font: null_mut(),
            glyph_face: "",
        }
    }
}

/// Hear child-control commands on the app window.
pub(super) fn install(window: isize, proxy: EventLoopProxy<crate::accessibility::Event>) {
    let window = window as HWND;
    WAKE.with(|wake| *wake.borrow_mut() = Some(proxy));
    unsafe {
        InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES | ICC_WIN95_CLASSES,
        });
        let style = GetWindowLongW(window, GWL_STYLE) as u32 | WS_CLIPCHILDREN;
        SetWindowLongW(window, GWL_STYLE, style as i32);
        SetWindowSubclass(window, Some(heard), SUBCLASS_ID, 0);
    }
    STATE.with(|state| state.borrow_mut().parent = window);
}

/// Place the native controls on the latest painted boxes.
pub(super) fn sync<D: DataSource>(presenter: &mut Presenter<D>, scale: f64) {
    let found = find_targets(presenter);
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.parent.is_null() {
            return;
        }
        ensure_fonts(&mut state, scale);
        place_search(&mut state, presenter, found.search, scale);
        place_settings(&mut state, found.settings, scale);
        if found.search_focused {
            if !state.search.is_null() {
                unsafe {
                    windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(state.search);
                };
            }
        }
    });
}

/// Apply queued native edits and the Settings press.
pub(super) fn apply<D: DataSource>(presenter: &mut Presenter<D>) -> bool {
    let notices = QUEUE.with(|queue| queue.borrow_mut().drain(..).collect::<Vec<_>>());
    if notices.is_empty() {
        return false;
    }
    let mut search_text = None;
    let mut search_focus = false;
    let mut settings = false;
    for notice in notices {
        match notice {
            Notice::Search(text) => search_text = Some(text),
            Notice::SearchFocus => search_focus = true,
            Notice::Settings => settings = true,
        }
    }
    let notices = search_focus
        .then_some(Notice::SearchFocus)
        .into_iter()
        .chain(search_text.map(Notice::Search))
        .chain(settings.then_some(Notice::Settings));
    let (search_id, settings_id, search_box, settings_box) = STATE.with(|state| {
        let state = state.borrow();
        (
            state.search_id,
            state.settings_id,
            state.search_box,
            state.settings_box,
        )
    });
    let mut changed = false;
    for notice in notices {
        match notice {
            Notice::SearchFocus => {
                if search_id.is_some() {
                    click(presenter, search_box);
                    changed = true;
                }
            }
            Notice::Search(text) => {
                if search_id.is_some() {
                    click(presenter, search_box);
                    replace_search(presenter, &text);
                    changed = true;
                }
            }
            Notice::Settings => {
                if settings_id.is_some() {
                    click(presenter, settings_box);
                    changed = true;
                }
            }
        }
    }
    changed
}

fn find_targets<D: DataSource>(presenter: &mut Presenter<D>) -> Found {
    let mut found = Found::default();
    let focused = presenter.focus();
    let rows = presenter.host().kernel().rows(None).unwrap_or_default();
    let mut search = None;
    let mut settings = None;
    for row in rows {
        let Some(node) = presenter.host().kernel().node(row.id) else {
            continue;
        };
        if search.is_none()
            && node.node_type == NodeType::TextInput
            && node.props.str(PropId::Type) == Some("search")
        {
            search = Some(node.id);
        }
        if settings.is_none() && node.is_button_element() && settings_face(presenter, node.id) {
            settings = Some(node.id);
        }
    }
    if let Some(id) = search {
        if let Some(rect) = presenter.rect_of(id) {
            if rect.2 > 1. && rect.3 > 1. {
                found.search = Some((id, (rect.0, rect.1, rect.2, rect.3)));
                found.search_focused = focused == Some(id);
            }
        }
    }
    if let Some(id) = settings {
        if let Some(rect) = presenter.rect_of(id) {
            if rect.2 > 1. && rect.3 > 1. {
                found.settings = Some((id, (rect.0, rect.1, rect.2, rect.3)));
            }
        }
    }
    found
}

#[derive(Default)]
struct Found {
    search: Option<(exact_kernel::ViewId, (f32, f32, f32, f32))>,
    settings: Option<(exact_kernel::ViewId, (f32, f32, f32, f32))>,
    search_focused: bool,
}

fn settings_face<D: DataSource>(presenter: &Presenter<D>, id: exact_kernel::ViewId) -> bool {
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

fn place_search<D: DataSource>(
    state: &mut Controls,
    presenter: &Presenter<D>,
    target: Option<(exact_kernel::ViewId, (f32, f32, f32, f32))>,
    scale: f64,
) {
    let Some((id, rect)) = target else {
        hide(state.search);
        state.search_id = None;
        return;
    };
    if state.search.is_null() {
        state.search = unsafe { create_search(state.parent, state.ui_font) };
    }
    state.search_id = Some(id);
    state.search_box = rect;
    place(state.search, rect, scale);
    let value = presenter
        .host()
        .kernel()
        .node(id)
        .and_then(|node| node.props.str(PropId::Value))
        .unwrap_or("")
        .to_string();
    let placeholder = presenter
        .host()
        .kernel()
        .node(id)
        .and_then(|node| node.props.str(PropId::Placeholder))
        .unwrap_or("Search")
        .to_string();
    unsafe {
        SendMessageW(state.search, WM_SETFONT, state.ui_font as usize, 1);
        let cue = wide(&placeholder);
        SendMessageW(state.search, EM_SETCUEBANNER, 1, cue.as_ptr() as isize);
        if windows_sys::Win32::UI::Input::KeyboardAndMouse::GetFocus() != state.search
            && window_text(state.search) != value
        {
            SYNCING.set(true);
            SetWindowTextW(state.search, wide(&value).as_ptr());
            SYNCING.set(false);
        }
        ShowWindow(state.search, SW_SHOW);
    }
}

fn place_settings(
    state: &mut Controls,
    target: Option<(exact_kernel::ViewId, (f32, f32, f32, f32))>,
    scale: f64,
) {
    let Some((id, rect)) = target else {
        hide(state.settings);
        state.settings_id = None;
        return;
    };
    if state.settings.is_null() {
        state.settings = unsafe { create_settings(state.parent, state.glyph_font) };
    }
    state.settings_id = Some(id);
    state.settings_box = rect;
    place(state.settings, rect, scale);
    unsafe { ShowWindow(state.settings, SW_SHOW) };
}

fn click<D: DataSource>(presenter: &mut Presenter<D>, rect: (f32, f32, f32, f32)) {
    let x = rect.0 + rect.2 / 2.;
    let y = rect.1 + rect.3 / 2.;
    let now = presenter.host().now();
    let _ = presenter.pointer_down(x, y, now);
    let _ = presenter.pointer_up(x, y, now + 1.);
}

fn replace_search<D: DataSource>(presenter: &mut Presenter<D>, text: &str) {
    let current = presenter
        .focus()
        .and_then(|id| presenter.host().kernel().node(id))
        .and_then(|node| node.props.str(PropId::Value))
        .unwrap_or("")
        .to_string();
    if current == text {
        return;
    }
    let now = presenter.host().now();
    if let Some(suffix) = text.strip_prefix(&current) {
        for (index, ch) in suffix.chars().enumerate() {
            presenter.key(Some(ch), false, now + index as f64);
        }
        return;
    }
    for index in 0..current.chars().count() {
        presenter.key(None, true, now + index as f64);
    }
    let start = now + current.chars().count() as f64 + 1.;
    for (index, ch) in text.chars().enumerate() {
        presenter.key(Some(ch), false, start + index as f64);
    }
}

fn ensure_fonts(state: &mut Controls, scale: f64) {
    if !state.ui_font.is_null() {
        return;
    }
    let px = (14.0 * scale).round() as i32;
    state.ui_font = unsafe { font("Segoe UI", px) };
    let glyph_px = (16.0 * scale).round() as i32;
    let fluent = unsafe { font("Segoe Fluent Icons", glyph_px) };
    if face_is(fluent, "Segoe Fluent Icons") {
        state.glyph_font = fluent;
        state.glyph_face = "Segoe Fluent Icons";
    } else {
        unsafe { DeleteObject(fluent) };
        state.glyph_font = unsafe { font("Segoe MDL2 Assets", glyph_px) };
        state.glyph_face = "Segoe MDL2 Assets";
    }
}

fn place(hwnd: HWND, rect: (f32, f32, f32, f32), scale: f64) {
    if hwnd.is_null() {
        return;
    }
    let x = (rect.0 as f64 * scale).round() as i32;
    let y = (rect.1 as f64 * scale).round() as i32;
    let w = (rect.2 as f64 * scale).round().max(1.) as i32;
    let h = (rect.3 as f64 * scale).round().max(1.) as i32;
    unsafe {
        MoveWindow(hwnd, x, y, w, h, 1);
    }
}

fn hide(hwnd: HWND) {
    if !hwnd.is_null() {
        unsafe { ShowWindow(hwnd, SW_HIDE) };
    }
}

unsafe fn create_search(parent: HWND, font: HFONT) -> HWND {
    let hwnd = CreateWindowExW(
        WS_EX_CLIENTEDGE,
        windows_sys::w!("EDIT"),
        windows_sys::w!(""),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPSIBLINGS | ES_AUTOHSCROLL as u32,
        0,
        0,
        0,
        0,
        parent,
        SEARCH_ID as _,
        null_mut(),
        null(),
    );
    if !hwnd.is_null() {
        SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
        SetWindowTheme(hwnd, windows_sys::w!("Explorer"), null());
        let cue = wide("Search");
        SendMessageW(hwnd, EM_SETCUEBANNER, 1, cue.as_ptr() as isize);
    }
    hwnd
}

unsafe fn create_settings(parent: HWND, font: HFONT) -> HWND {
    let hwnd = CreateWindowExW(
        0,
        windows_sys::w!("BUTTON"),
        windows_sys::w!("Settings"),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPSIBLINGS | BS_OWNERDRAW as u32,
        0,
        0,
        0,
        0,
        parent,
        SETTINGS_ID as _,
        null_mut(),
        null(),
    );
    if !hwnd.is_null() {
        EnableWindow(hwnd, 1);
        if !font.is_null() {
            SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
        }
    }
    hwnd
}

unsafe fn font(face: &str, px: i32) -> HFONT {
    CreateFontW(
        -px.max(1),
        0,
        0,
        0,
        FW_NORMAL as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        (DEFAULT_PITCH | FF_DONTCARE) as u32,
        wide(face).as_ptr(),
    )
}

fn face_is(font: HFONT, face: &str) -> bool {
    if font.is_null() {
        return false;
    }
    unsafe {
        let hdc = windows_sys::Win32::Graphics::Gdi::GetDC(null_mut());
        if hdc.is_null() {
            return false;
        }
        let previous = SelectObject(hdc, font);
        let mut name = [0u16; 64];
        let count = windows_sys::Win32::Graphics::Gdi::GetTextFaceW(
            hdc,
            name.len() as i32,
            name.as_mut_ptr(),
        );
        SelectObject(hdc, previous);
        windows_sys::Win32::Graphics::Gdi::ReleaseDC(null_mut(), hdc);
        count > 0 && String::from_utf16_lossy(&name[..count as usize - 1]) == face
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn window_text(hwnd: HWND) -> String {
    unsafe {
        let mut buf = [0u16; 512];
        let count = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..count as usize])
    }
}

unsafe extern "system" fn heard(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    _data: usize,
) -> LRESULT {
    match message {
        WM_COMMAND if !SYNCING.get() => {
            let code = ((wparam >> 16) & 0xffff) as u32;
            let id = (wparam & 0xffff) as isize;
            if id == SEARCH_ID && code == EN_CHANGE {
                QUEUE.with(|queue| {
                    queue
                        .borrow_mut()
                        .push(Notice::Search(window_text(lparam as HWND)))
                });
                wake();
            } else if id == SEARCH_ID && code == EN_SETFOCUS {
                QUEUE.with(|queue| queue.borrow_mut().push(Notice::SearchFocus));
                wake();
            } else if id == SETTINGS_ID && code == BN_CLICKED {
                QUEUE.with(|queue| queue.borrow_mut().push(Notice::Settings));
                wake();
            }
        }
        WM_DRAWITEM => {
            let item = unsafe { &*(lparam as *const DRAWITEMSTRUCT) };
            if item.CtlID as isize == SETTINGS_ID {
                draw_settings(item);
                return 1;
            }
        }
        WM_NCDESTROY => unsafe {
            RemoveWindowSubclass(window, Some(heard), subclass);
            STATE.with(|state| {
                let mut state = state.borrow_mut();
                if !state.search.is_null() {
                    DestroyWindow(state.search);
                }
                if !state.settings.is_null() {
                    DestroyWindow(state.settings);
                }
                if !state.ui_font.is_null() {
                    DeleteObject(state.ui_font);
                }
                if !state.glyph_font.is_null() {
                    DeleteObject(state.glyph_font);
                }
                *state = Controls::empty();
            });
        },
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

fn draw_settings(item: &DRAWITEMSTRUCT) {
    unsafe {
        let theme = OpenThemeData(item.hwndItem, windows_sys::w!("BUTTON"));
        let state = if item.itemState & ODS_DISABLED != 0 {
            4
        } else if item.itemState & ODS_SELECTED != 0 {
            3
        } else if item.itemState & ODS_HOTLIGHT != 0 {
            2
        } else {
            1
        };
        if theme != 0 {
            DrawThemeBackground(theme, item.hDC, 1, state, &item.rcItem, null());
            CloseThemeData(theme);
        }
        let font = STATE.with(|state| state.borrow().glyph_font);
        let previous = if font.is_null() {
            SelectObject(
                item.hDC,
                GetStockObject(windows_sys::Win32::Graphics::Gdi::DEFAULT_GUI_FONT),
            )
        } else {
            SelectObject(item.hDC, font)
        };
        SetBkMode(item.hDC, TRANSPARENT as i32);
        SetTextColor(item.hDC, 0x000000);
        let mut rect = item.rcItem;
        let glyph = [SETTINGS_GLYPH, 0];
        windows_sys::Win32::Graphics::Gdi::DrawTextW(
            item.hDC,
            glyph.as_ptr(),
            1,
            &mut rect,
            windows_sys::Win32::Graphics::Gdi::DT_CENTER
                | windows_sys::Win32::Graphics::Gdi::DT_VCENTER
                | windows_sys::Win32::Graphics::Gdi::DT_SINGLELINE,
        );
        SelectObject(item.hDC, previous);
        if item.itemState & ODS_FOCUS != 0 {
            let mut focus = item.rcItem;
            focus.left += 3;
            focus.top += 3;
            focus.right -= 3;
            focus.bottom -= 3;
            windows_sys::Win32::Graphics::Gdi::DrawFocusRect(item.hDC, &focus);
        }
    }
}

fn wake() {
    WAKE.with(|wake| {
        if let Some(proxy) = wake.borrow().as_ref() {
            let _ = proxy.send_event(crate::accessibility::Event::Wake);
        }
    });
}
