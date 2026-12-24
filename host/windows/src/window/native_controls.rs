//! Native Win32 search fields and Settings buttons over the painted window.
//!
//! The contract stays host-independent. This module places a real `EDIT` on
//! each shown `input type="search"` and a real `BUTTON` on each shown button
//! whose face is `symbol:settings`. Edits and the button press reach the
//! presenter by node id: focus, value, and press. The painted search stays in
//! the tree for layout and is not shown beside the native field.

use exact_kernel::{NodeType, PropId, ViewId};
use exact_painted::Presenter;
use exact_runner::DataSource;
use std::{
    cell::{Cell, RefCell},
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{
        CreateFontW, CreateSolidBrush, DeleteObject, FillRect, GetStockObject, GetSysColor,
        SelectObject, SetBkColor, SetBkMode, SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS,
        COLOR_BTNTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT, DEFAULT_CHARSET, DEFAULT_PITCH, FF_DONTCARE,
        FW_NORMAL, HFONT, OUT_DEFAULT_PRECIS, TRANSPARENT,
    },
    UI::{
        Controls::{
            CloseThemeData, DrawThemeBackground, InitCommonControlsEx, OpenThemeData,
            SetWindowTheme, DRAWITEMSTRUCT, ICC_STANDARD_CLASSES, ICC_TREEVIEW_CLASSES,
            ICC_WIN95_CLASSES, INITCOMMONCONTROLSEX, ODS_DISABLED, ODS_FOCUS, ODS_HOTLIGHT,
            ODS_SELECTED,
        },
        Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetClientRect, GetWindowLongW, GetWindowTextLengthW,
            GetWindowTextW, IsWindowVisible, MoveWindow, SendMessageW, SetWindowLongW,
            SetWindowTextW, ShowWindow, BN_CLICKED, BS_OWNERDRAW, EN_CHANGE, EN_SETFOCUS,
            ES_AUTOHSCROLL, GWL_STYLE, SW_HIDE, SW_SHOW, WM_COMMAND, WM_CTLCOLOREDIT, WM_DRAWITEM,
            WM_NCDESTROY, WM_NOTIFY, WM_SETFONT, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
            WS_EX_CLIENTEDGE, WS_TABSTOP, WS_VISIBLE,
        },
    },
};
use winit::event_loop::EventLoopProxy;

const SEARCH_ID: isize = 0xE801;
const SETTINGS_ID: isize = 0xE802;
const CLEAR_ID: isize = 0xE804;
const ADD_ID: isize = 0xE805;
const TOGGLE_ID: isize = 0xE806;
const EM_SETCUEBANNER: u32 = 0x1501;
const SETTINGS_GLYPH: u16 = 0xE713;
const CLEAR_GLYPH: u16 = 0xE711;
const ADD_GLYPH: u16 = 0xE710;
const MENU_GLYPH: u16 = 0xE700;
const SUBCLASS_ID: usize = 0xE800;

thread_local! {
    static QUEUE: RefCell<Vec<Notice>> = const { RefCell::new(Vec::new()) };
    static SYNCING: Cell<bool> = const { Cell::new(false) };
    static STATE: RefCell<Controls> = const { RefCell::new(Controls::empty()) };
    static WAKE: RefCell<Option<EventLoopProxy<crate::accessibility::Event>>> = const { RefCell::new(None) };
    static GLYPH_FONT: Cell<HFONT> = const { Cell::new(null_mut()) };
    static SEARCH_HELD: Cell<bool> = const { Cell::new(false) };
    static DARK: Cell<bool> = const { Cell::new(false) };
    static SEARCH_BRUSH: Cell<isize> = const { Cell::new(0) };
    static JOURNAL_SEEN: Cell<usize> = const { Cell::new(0) };
    static SEARCH_HWND: Cell<isize> = const { Cell::new(0) };
}

enum Notice {
    Search(String),
    SearchFocus,
    Settings,
    Add,
    Toggle,
}

struct Controls {
    parent: HWND,
    search: HWND,
    mag: HWND,
    clear: HWND,
    settings: HWND,
    add: HWND,
    toggle: HWND,
    ui_font: HFONT,
    glyph_font: HFONT,
    font_px: i32,
}

impl Controls {
    const fn empty() -> Self {
        Self {
            parent: null_mut(),
            search: null_mut(),
            mag: null_mut(),
            clear: null_mut(),
            settings: null_mut(),
            add: null_mut(),
            toggle: null_mut(),
            ui_font: null_mut(),
            glyph_font: null_mut(),
            font_px: 0,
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
            dwICC: ICC_STANDARD_CLASSES | ICC_WIN95_CLASSES | ICC_TREEVIEW_CLASSES,
        });
        let style = GetWindowLongW(window, GWL_STYLE) as u32 | WS_CLIPCHILDREN;
        SetWindowLongW(window, GWL_STYLE, style as i32);
        SetWindowSubclass(window, Some(heard), SUBCLASS_ID, 0);
    }
    STATE.with(|state| state.borrow_mut().parent = window);
    super::native_sidebar::install(window as isize);
    super::native_settings::install(window as isize);
    super::native_detail::install(
        window as isize,
        WAKE.with(|wake| wake.borrow().clone()).unwrap(),
    );
}

/// Place the native controls on the latest layout, clipped to the window.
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
        let parent = state.parent;
        let glyph = state.glyph_font;
        let add_rect = test_rect(presenter, "machine-add");
        let toggle_rect = test_rect(presenter, "toolbar-sidebar");
        place_glyph_button(
            &mut state.add,
            parent,
            glyph,
            ADD_ID,
            add_rect,
            scale,
            "Add machine",
        );
        place_glyph_button(
            &mut state.toggle,
            parent,
            glyph,
            TOGGLE_ID,
            toggle_rect,
            scale,
            "Toggle sidebar",
        );
        let want_focus = found.search_focused && found.search.is_some();
        if want_focus && !SEARCH_HELD.get() && !state.search.is_null() {
            unsafe { SetFocus(state.search) };
        }
        SEARCH_HELD.set(want_focus);
        SEARCH_HWND.set(state.search as isize);
    });
    let settings = STATE.with(|state| state.borrow().settings);
    if !settings.is_null() && unsafe { IsWindowVisible(settings) } != 0 {
        unsafe {
            windows_sys::Win32::Graphics::Gdi::RedrawWindow(
                settings,
                null(),
                null_mut(),
                0x0001 | 0x0100,
            );
        }
    }
    let dark = presenter.dark();
    DARK.set(dark);
    super::native_sidebar::sync(presenter, scale, dark);
    super::native_settings::sync(presenter, scale, dark);
    super::native_detail::sync(presenter, scale, dark);
    super::native_theme::apply_titlebar(STATE.with(|state| state.borrow().parent), dark);
    say_store(presenter);
}

fn say_store<D: DataSource>(presenter: &Presenter<D>) {
    let runner = presenter.host().runner();
    let lines = runner.journal().map(str::to_string).collect::<Vec<_>>();
    let seen = JOURNAL_SEEN.get().min(lines.len());
    for line in lines.iter().skip(seen) {
        if line.contains("persisted state") || (line.contains("store ") && line.contains("failed"))
        {
            eprintln!("exact: {line}");
        }
    }
    JOURNAL_SEEN.set(lines.len());
    for line in exact_painted::host::take_store_warnings(runner.data_ref().app_id()) {
        eprintln!("exact: {line}");
    }
}

/// Apply queued native edits and the Settings press by node id.
pub(super) fn apply<D: DataSource>(presenter: &mut Presenter<D>) -> bool {
    let sidebar = super::native_sidebar::apply(presenter)
        | super::native_settings::apply(presenter)
        | super::native_detail::apply(presenter);
    let notices = QUEUE.with(|queue| queue.borrow_mut().drain(..).collect::<Vec<_>>());
    if notices.is_empty() {
        return sidebar;
    }
    let mut search_text = None;
    let mut search_focus = false;
    let mut settings = false;
    let mut add = false;
    let mut toggle = false;
    for notice in notices {
        match notice {
            Notice::Search(text) => search_text = Some(text),
            Notice::SearchFocus => search_focus = true,
            Notice::Settings => settings = true,
            Notice::Add => add = true,
            Notice::Toggle => toggle = true,
        }
    }
    let found = find_targets(presenter);
    let mut changed = false;
    if search_focus {
        if let Some((id, _)) = found.search {
            focus_view(presenter, id);
            changed = true;
        }
    }
    if let Some(text) = search_text {
        if let Some((id, _)) = found.search {
            let _ = presenter.type_text(id, &text);
            changed = true;
        }
    }
    if settings {
        if let Some((id, _)) = found.settings {
            let _ = presenter.tap(id);
            changed = true;
        }
    }
    if add {
        if let Some(id) = view_by_test_id(presenter, "machine-add") {
            let _ = presenter.tap(id);
            changed = true;
        }
    }
    if toggle {
        if let Some(id) = view_by_test_id(presenter, "toolbar-sidebar") {
            let _ = presenter.tap(id);
            changed = true;
        }
    }
    sidebar || changed
}

fn focus_view<D: DataSource>(presenter: &mut Presenter<D>, id: ViewId) {
    let access = presenter
        .access_told()
        .iter()
        .find(|node| node.view == id)
        .map(|node| node.id);
    if let Some(access) = access {
        let now = presenter.host().now();
        presenter.access_focus_node(access, now);
    }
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
            let rect = clip_to_ancestors(presenter, id, rect);
            if rect.2 > 1. && rect.3 > 1. {
                found.search = Some((id, rect));
                found.search_focused = focused == Some(id);
            }
        }
    }
    if let Some(id) = settings {
        if let Some(rect) = presenter.rect_of(id) {
            let rect = clip_to_ancestors(presenter, id, rect);
            if rect.2 > 1. && rect.3 > 1. {
                found.settings = Some((id, rect));
            }
        }
    }
    found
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

#[derive(Default)]
struct Found {
    search: Option<(ViewId, (f32, f32, f32, f32))>,
    settings: Option<(ViewId, (f32, f32, f32, f32))>,
    search_focused: bool,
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

fn place_search<D: DataSource>(
    state: &mut Controls,
    presenter: &mut Presenter<D>,
    target: Option<(ViewId, (f32, f32, f32, f32))>,
    scale: f64,
) {
    let Some((id, rect)) = target else {
        hide(state.search);
        hide(state.mag);
        hide(state.clear);
        SEARCH_HELD.set(false);
        return;
    };
    if state.search.is_null() {
        state.search = unsafe { create_search(state.parent, state.ui_font) };
        SEARCH_HWND.set(state.search as isize);
    }
    if state.mag.is_null() {
        state.mag = unsafe { create_mag(state.parent, state.glyph_font) };
    }
    if state.clear.is_null() {
        state.clear = unsafe { create_glyph_button(state.parent, state.glyph_font, CLEAR_ID, "Clear search") };
    }
    let mag_w = 22.0;
    let clear_w = 24.0;
    let mut full = rect;
    if let Some((_, side)) = sidebar_rect(presenter) {
        full.2 = (side.0 + side.2 - rect.0 - 8.0).max(rect.2);
    }
    let search_rect = (
        full.0 + mag_w,
        full.1,
        (full.2 - mag_w - clear_w).max(8.),
        full.3,
    );
    let rect = full;
    let _ = place(
        state.parent,
        state.mag,
        (rect.0, rect.1, mag_w, rect.3),
        scale,
    );
    if !place(state.parent, state.search, search_rect, scale) {
        hide(state.search);
        hide(state.mag);
        hide(state.clear);
        return;
    }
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
        super::native_theme::set_name(state.search, "Search machines");
        if GetFocus() != state.search && window_text(state.search) != value {
            SYNCING.set(true);
            SetWindowTextW(state.search, wide(&value).as_ptr());
            SYNCING.set(false);
        }
        ShowWindow(state.search, SW_SHOW);
        ShowWindow(state.mag, SW_SHOW);
        if window_text(state.search).is_empty() {
            ShowWindow(state.clear, SW_HIDE);
        } else {
            let _ = place(
                state.parent,
                state.clear,
                (rect.0 + rect.2 - clear_w, rect.1, clear_w, rect.3),
                scale,
            );
            ShowWindow(state.clear, SW_SHOW);
        }
    }
}

fn view_by_test_id<D: DataSource>(presenter: &Presenter<D>, name: &str) -> Option<ViewId> {
    let key = *presenter.host().kernel().find_by_test_id(name).first()?;
    presenter.host().kernel().node_by_key(key).map(|node| node.id)
}

fn sidebar_rect<D: DataSource>(
    presenter: &mut Presenter<D>,
) -> Option<(ViewId, (f32, f32, f32, f32))> {
    let id = view_by_test_id(presenter, "wawona-windows-sidebar")?;
    let rect = presenter.rect_of(id)?;
    Some((id, rect))
}

fn test_rect<D: DataSource>(
    presenter: &mut Presenter<D>,
    name: &str,
) -> Option<(f32, f32, f32, f32)> {
    let id = view_by_test_id(presenter, name)?;
    let rect = presenter.rect_of(id)?;
    (rect.2 > 8. && rect.3 > 8.).then_some(rect)
}

fn place_glyph_button(
    hwnd: &mut HWND,
    parent: HWND,
    font: HFONT,
    id: isize,
    rect: Option<(f32, f32, f32, f32)>,
    scale: f64,
    name: &str,
) {
    let Some(rect) = rect else {
        hide(*hwnd);
        return;
    };
    if hwnd.is_null() {
        *hwnd = unsafe { create_glyph_button(parent, font, id, name) };
    }
    if !place(parent, *hwnd, rect, scale) {
        hide(*hwnd);
        return;
    }
    unsafe {
        super::native_theme::set_name(*hwnd, name);
        ShowWindow(*hwnd, SW_SHOW);
    }
}

fn place_settings(
    state: &mut Controls,
    target: Option<(ViewId, (f32, f32, f32, f32))>,
    scale: f64,
) {
    let Some((_, rect)) = target else {
        hide(state.settings);
        return;
    };
    if state.settings.is_null() {
        state.settings = unsafe { create_settings(state.parent, state.glyph_font) };
    }
    if !place(state.parent, state.settings, rect, scale) {
        hide(state.settings);
        return;
    }
    unsafe {
        SendMessageW(state.settings, WM_SETFONT, state.glyph_font as usize, 1);
        super::native_theme::set_name(state.settings, "Settings");
        ShowWindow(state.settings, SW_SHOW);
        windows_sys::Win32::Graphics::Gdi::RedrawWindow(
            state.settings,
            null(),
            null_mut(),
            0x0001 | 0x0100,
        );
    }
}

fn ensure_fonts(state: &mut Controls, scale: f64) {
    let (ui, px) = super::native_theme::ui_font(scale);
    if !state.ui_font.is_null() && state.font_px == px {
        unsafe { DeleteObject(ui) };
        return;
    }
    unsafe {
        if !state.ui_font.is_null() {
            DeleteObject(state.ui_font);
        }
        if !state.glyph_font.is_null() {
            DeleteObject(state.glyph_font);
        }
    }
    state.ui_font = ui;
    let glyph_px = (18.0 * scale).round() as i32;
    state.glyph_font = super::native_theme::glyph_font(glyph_px);
    state.font_px = px;
    GLYPH_FONT.set(state.glyph_font);
    if !state.search.is_null() {
        unsafe { SendMessageW(state.search, WM_SETFONT, state.ui_font as usize, 1) };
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
        let cue = wide("Search machines");
        SendMessageW(hwnd, EM_SETCUEBANNER, 1, cue.as_ptr() as isize);
        super::native_theme::set_name(hwnd, "Search machines");
    }
    hwnd
}

unsafe fn create_mag(parent: HWND, font: HFONT) -> HWND {
    let hwnd = CreateWindowExW(
        0,
        windows_sys::w!("STATIC"),
        windows_sys::w!("\u{E721}"),
        WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
        0,
        0,
        0,
        0,
        parent,
        null_mut(),
        null_mut(),
        null(),
    );
    if !hwnd.is_null() && !font.is_null() {
        SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
        super::native_theme::set_name(hwnd, "Search");
    }
    hwnd
}

unsafe fn create_glyph_button(parent: HWND, font: HFONT, id: isize, name: &str) -> HWND {
    let wide = wide(name);
    let hwnd = CreateWindowExW(
        0,
        windows_sys::w!("BUTTON"),
        wide.as_ptr(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPSIBLINGS | BS_OWNERDRAW as u32,
        0,
        0,
        0,
        0,
        parent,
        id as _,
        null_mut(),
        null(),
    );
    if !hwnd.is_null() {
        if !font.is_null() {
            SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
        }
        super::native_theme::set_name(hwnd, name);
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
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let count = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..count.max(0) as usize])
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
            } else if id == CLEAR_ID && code == BN_CLICKED {
                let search = SEARCH_HWND.get() as HWND;
                if !search.is_null() {
                    SetWindowTextW(search, wide("").as_ptr());
                    SetFocus(search);
                }
                QUEUE.with(|queue| queue.borrow_mut().push(Notice::Search(String::new())));
                wake();
            } else if id == ADD_ID && code == BN_CLICKED {
                QUEUE.with(|queue| queue.borrow_mut().push(Notice::Add));
                wake();
            } else if id == TOGGLE_ID && code == BN_CLICKED {
                QUEUE.with(|queue| queue.borrow_mut().push(Notice::Toggle));
                wake();
            } else if super::native_settings::command(wparam, lparam)
                || super::native_detail::command(wparam, lparam)
            {
                return 0;
            }
        }
        WM_NOTIFY => {
            if let Some(result) = super::native_sidebar::notify(lparam) {
                return result;
            }
            if let Some(result) = super::native_settings::notify(lparam) {
                return result;
            }
        }
        windows_sys::Win32::UI::WindowsAndMessaging::WM_VSCROLL => {
            if super::native_settings::vscroll(wparam, lparam)
                || super::native_detail::vscroll(wparam, lparam)
            {
                return 0;
            }
        }
        WM_CTLCOLOREDIT | windows_sys::Win32::UI::WindowsAndMessaging::WM_CTLCOLORSTATIC => {
            let edit = lparam as HWND;
            let search = SEARCH_HWND.get() as HWND;
            if !search.is_null() && edit == search {
                return super::native_theme::color_edit(wparam, DARK.get());
            }
            let mag = STATE.with(|state| state.borrow().mag);
            if !mag.is_null() && edit == mag {
                return super::native_theme::color_edit(wparam, DARK.get());
            }
            if super::native_detail::owns_edit(edit) {
                return super::native_theme::color_edit(wparam, DARK.get());
            }
        }
        windows_sys::Win32::UI::WindowsAndMessaging::WM_CTLCOLORBTN
        | windows_sys::Win32::UI::WindowsAndMessaging::WM_CTLCOLORLISTBOX => {
            if let Some(result) = super::native_settings::ctl_color(message, wparam, lparam) {
                return result;
            }
        }
        WM_DRAWITEM => {
            let item = unsafe { &*(lparam as *const DRAWITEMSTRUCT) };
            if item.CtlID as isize == SETTINGS_ID {
                draw_glyph(item, SETTINGS_GLYPH);
                return 1;
            }
            if item.CtlID as isize == CLEAR_ID {
                draw_glyph(item, CLEAR_GLYPH);
                return 1;
            }
            if item.CtlID as isize == ADD_ID {
                draw_glyph(item, ADD_GLYPH);
                return 1;
            }
            if item.CtlID as isize == TOGGLE_ID {
                draw_glyph(item, MENU_GLYPH);
                return 1;
            }
            if super::native_detail::draw_item(item) {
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
                if !state.mag.is_null() {
                    DestroyWindow(state.mag);
                }
                if !state.clear.is_null() {
                    DestroyWindow(state.clear);
                }
                if !state.settings.is_null() {
                    DestroyWindow(state.settings);
                }
                if !state.add.is_null() {
                    DestroyWindow(state.add);
                }
                if !state.toggle.is_null() {
                    DestroyWindow(state.toggle);
                }
                if !state.ui_font.is_null() {
                    DeleteObject(state.ui_font);
                }
                if !state.glyph_font.is_null() {
                    DeleteObject(state.glyph_font);
                }
                *state = Controls::empty();
            });
            GLYPH_FONT.set(null_mut());
            SEARCH_HELD.set(false);
            SEARCH_HWND.set(0);
            super::native_sidebar::destroy();
            super::native_settings::destroy();
            super::native_detail::destroy();
            let brush = SEARCH_BRUSH.replace(0);
            if brush != 0 {
                DeleteObject(brush as _);
            }
        },
        _ => {}
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

fn draw_glyph(item: &DRAWITEMSTRUCT, glyph_code: u16) {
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
        let dark = DARK.get() && crate::appearance::contrast().is_none();
        if dark {
            let brush = CreateSolidBrush(0x002D_2D2D);
            FillRect(item.hDC, &item.rcItem, brush);
            DeleteObject(brush);
        } else if theme != 0 {
            DrawThemeBackground(theme, item.hDC, 1, state, &item.rcItem, null());
            CloseThemeData(theme);
        }
        let font = GLYPH_FONT.get();
        let previous = if font.is_null() {
            SelectObject(
                item.hDC,
                GetStockObject(windows_sys::Win32::Graphics::Gdi::DEFAULT_GUI_FONT),
            )
        } else {
            SelectObject(item.hDC, font)
        };
        SetBkMode(item.hDC, TRANSPARENT as i32);
        let glyph_color = if dark {
            0x00F0_F0F0
        } else {
            GetSysColor(COLOR_BTNTEXT)
        };
        SetTextColor(item.hDC, glyph_color);
        let mut rect = item.rcItem;
        let glyph = [glyph_code, 0];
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

fn color_search(hdc: WPARAM) -> LRESULT {
    let high_contrast = crate::appearance::contrast().is_some();
    let dark = DARK.get() && !high_contrast;
    let (back, text) = if high_contrast {
        unsafe { (GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT)) }
    } else if dark {
        (0x0020_2020, 0x00F0_F0F0)
    } else {
        unsafe { (GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT)) }
    };
    unsafe {
        SetTextColor(hdc as _, text);
        SetBkColor(hdc as _, back);
    }
    let brush = SEARCH_BRUSH.get();
    if brush != 0 {
        unsafe { DeleteObject(brush as _) };
    }
    let brush = unsafe { CreateSolidBrush(back) } as isize;
    SEARCH_BRUSH.set(brush);
    brush
}

pub(super) fn wake_sidebar() {
    wake();
}

fn wake() {
    WAKE.with(|wake| {
        if let Some(proxy) = wake.borrow().as_ref() {
            let _ = proxy.send_event(crate::accessibility::Event::Wake);
        }
    });
}
