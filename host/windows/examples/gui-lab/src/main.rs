//! Standalone Win32 Machines GUI lab. No Exact runtime, Wawona, or webview.

#![windows_subsystem = "windows"]

mod detail;
mod fixture;
mod sidebar;
mod theme;

use detail::Detail;
use fixture::{machines, Machine};
use sidebar::{Kind, Sidebar};
use std::ptr::{null, null_mut};
use theme::Fonts;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{BeginPaint, EndPaint, FillRect, InvalidateRect, PAINTSTRUCT},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{
            InitCommonControlsEx, ICC_BAR_CLASSES, ICC_STANDARD_CLASSES, ICC_TAB_CLASSES,
            ICC_WIN95_CLASSES, INITCOMMONCONTROLSEX, TCIF_TEXT, TCITEMW, TCM_INSERTITEMW,
            TCM_SETCURSEL, TCN_SELCHANGE, NMHDR,
        },
        Input::KeyboardAndMouse::SetFocus,
        WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
            GetMessageW, GetWindowTextLengthW, GetWindowTextW, LoadCursorW, MoveWindow,
            PostQuitMessage, RegisterClassW, SendMessageW, SetWindowTextW, ShowWindow,
            TranslateMessage, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, IDC_ARROW, MSG, SW_SHOW,
            WM_COMMAND, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DESTROY, WM_NOTIFY, WM_PAINT,
            WM_SIZE, WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW, WS_TABSTOP,
            WS_VISIBLE, EN_CHANGE, BS_PUSHBUTTON,
        },
    },
};

const SEARCH_ID: isize = 100;
const CLEAR_ID: isize = 101;
const MAG_ID: isize = 102;
const TOGGLE_ID: isize = 103;
const SETTINGS_ID: isize = 104;
const ADD_ID: isize = 105;
const TAB_ID: isize = 106;
const TREE_CMD: isize = 107;
const LIST_CMD: isize = 108;
const EM_SETCUEBANNER: u32 = 0x1501;

struct App {
    hwnd: HWND,
    fonts: Fonts,
    sidebar: Sidebar,
    detail: Detail,
    machines: Vec<Machine>,
    selected: String,
    query: String,
    tag: String,
    tab: i32,
    dark: bool,
    search: HWND,
    clear: HWND,
    mag: HWND,
    toggle: HWND,
    settings: HWND,
    add: HWND,
    tabs: HWND,
    session: HWND,
    sidebar_on: bool,
}

static mut APP: Option<App> = None;

fn main() {
    theme::enable_pmv2();
    unsafe {
        InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES
                | ICC_WIN95_CLASSES
                | ICC_TAB_CLASSES
                | ICC_BAR_CLASSES,
        });
    }
    let args: Vec<String> = std::env::args().collect();
    let kind = if args.iter().any(|arg| arg == "list") {
        Kind::List
    } else {
        Kind::Tree
    };
    let width = arg_num(&args, "--width").unwrap_or(1024);
    let height = arg_num(&args, "--height").unwrap_or(728);
    let class = windows_sys::w!("ExactGuiLab");
    let instance = unsafe { GetModuleHandleW(null()) };
    let wnd = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wndproc),
        hInstance: instance,
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        lpszClassName: class,
        ..unsafe { std::mem::zeroed() }
    };
    unsafe { RegisterClassW(&wnd) };
    let hwnd = unsafe {
        CreateWindowExW(
            0,
            class,
            windows_sys::w!("Wawona GUI lab"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            width,
            height,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    if hwnd.is_null() {
        return;
    }
    unsafe {
        APP = Some(App::create(hwnd, kind));
        ShowWindow(hwnd, SW_SHOW);
        if args.iter().any(|arg| arg == "--dump") {
            dump(hwnd);
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

impl App {
    fn create(hwnd: HWND, kind: Kind) -> Self {
        let fonts = Fonts::load(hwnd);
        let dark = theme::apps_dark();
        theme::apply_titlebar(hwnd, dark);
        let search = child(hwnd, "EDIT", SEARCH_ID, WS_TABSTOP | 0x0080); // ES_AUTOHSCROLL
        let cue = theme::wide("Search machines");
        unsafe {
            SendMessageW(search, EM_SETCUEBANNER, 1, cue.as_ptr() as isize);
        }
        let mag = child(hwnd, "STATIC", MAG_ID, 0);
        set_text(mag, "\u{E721}");
        let clear = button(hwnd, CLEAR_ID, "\u{E711}");
        let toggle = button(hwnd, TOGGLE_ID, "\u{E700}");
        let settings = button(hwnd, SETTINGS_ID, "\u{E713}");
        let add = button(hwnd, ADD_ID, "\u{E710}");
        let tabs = unsafe {
            CreateWindowExW(
                0,
                windows_sys::w!("SysTabControl32"),
                windows_sys::w!("Sections"),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_CLIPCHILDREN,
                0,
                0,
                0,
                0,
                hwnd,
                TAB_ID as _,
                null_mut(),
                null(),
            )
        };
        for (index, label) in ["Wawona", "Ports", "GTK"].iter().enumerate() {
            let mut text = theme::wide(label);
            let item = TCITEMW {
                mask: TCIF_TEXT,
                pszText: text.as_mut_ptr(),
                ..unsafe { std::mem::zeroed() }
            };
            unsafe {
                SendMessageW(tabs, TCM_INSERTITEMW, index, &item as *const _ as isize);
            }
        }
        unsafe { SendMessageW(tabs, TCM_SETCURSEL, 0, 0) };
        let session = child(hwnd, "STATIC", 109, 0);
        set_text(session, "No client session. Start stays unavailable.");
        let mut sidebar = Sidebar::create(hwnd, kind, &fonts);
        let detail = Detail::create(hwnd);
        let machines = machines();
        sidebar.fill(&machines, "", "", "fixture-native");
        let mut app = Self {
            hwnd,
            fonts,
            sidebar,
            detail,
            machines,
            selected: "fixture-native".into(),
            query: String::new(),
            tag: String::new(),
            tab: 0,
            dark,
            search,
            clear,
            mag,
            toggle,
            settings,
            add,
            tabs,
            session,
            sidebar_on: true,
        };
        app.apply_fonts();
        app.layout();
        app.refresh_detail();
        app
    }

    fn apply_fonts(&self) {
        for hwnd in [
            self.search,
            self.clear,
            self.toggle,
            self.settings,
            self.add,
            self.tabs,
            self.session,
        ] {
            unsafe { SendMessageW(hwnd, 0x0030, self.fonts.ui as usize, 1) };
        }
        unsafe {
            SendMessageW(self.mag, 0x0030, self.fonts.glyph as usize, 1);
            SendMessageW(self.clear, 0x0030, self.fonts.glyph as usize, 1);
            SendMessageW(self.toggle, 0x0030, self.fonts.glyph as usize, 1);
            SendMessageW(self.settings, 0x0030, self.fonts.glyph as usize, 1);
            SendMessageW(self.add, 0x0030, self.fonts.glyph as usize, 1);
        }
        self.detail.apply_fonts(&self.fonts);
    }

    fn layout(&self) {
        let mut client = RECT::default();
        unsafe { GetClientRect(self.hwnd, &mut client) };
        let w = client.right;
        let h = client.bottom;
        let header = 40;
        unsafe {
            MoveWindow(self.toggle, 8, 6, 32, 28, 1);
            MoveWindow(self.tabs, 44, 4, 260, 32, 1);
            MoveWindow(self.settings, w - 76, 6, 32, 28, 1);
            MoveWindow(self.add, w - 40, 6, 32, 28, 1);
        }
        let side = if self.sidebar_on { 280.min(w * 38 / 100).max(220) } else { 0 };
        if self.sidebar_on {
            unsafe {
                MoveWindow(self.mag, 10, header + 10, 20, 22, 1);
                MoveWindow(self.search, 32, header + 8, side - 70, 24, 1);
                MoveWindow(self.clear, side - 34, header + 8, 24, 24, 1);
            }
            self.sidebar
                .place(8, header + 40, side - 16, h - header - 48, &self.fonts, self.dark);
        }
        let detail = RECT {
            left: side + 1,
            top: header,
            right: w,
            bottom: h,
        };
        if self.tab == 0 {
            unsafe { ShowWindow(self.session, 0) };
            self.detail.show(self.current(), &self.fonts, detail);
        } else {
            self.detail.show(None, &self.fonts, detail);
            unsafe {
                ShowWindow(self.detail.empty, 0);
                ShowWindow(self.session, SW_SHOW);
                MoveWindow(self.session, detail.left + 20, detail.top + 20, 420, 24, 1);
            }
        }
    }

    fn current(&self) -> Option<&Machine> {
        self.machines.iter().find(|machine| machine.id == self.selected)
    }

    fn refresh_detail(&self) {
        self.layout();
    }

    fn filter(&mut self) {
        let mut buf = [0u16; 128];
        let len = unsafe { GetWindowTextW(self.search, buf.as_mut_ptr(), 128) };
        self.query = String::from_utf16_lossy(&buf[..len as usize]);
        self.sidebar
            .fill(&self.machines, &self.query, &self.tag, &self.selected);
        self.layout();
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_SIZE => {
            if let Some(app) = APP.as_mut() {
                app.layout();
            }
            0
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as isize;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            if let Some(app) = APP.as_mut() {
                if id == SEARCH_ID && code == EN_CHANGE {
                    app.filter();
                } else if id == CLEAR_ID {
                    SetWindowTextW(app.search, windows_sys::w!(""));
                    SetFocus(app.search);
                } else if id == TOGGLE_ID {
                    app.sidebar_on = !app.sidebar_on;
                    app.layout();
                } else if id == TREE_CMD {
                    app.sidebar.set_kind(Kind::Tree);
                    app.layout();
                } else if id == LIST_CMD {
                    app.sidebar.set_kind(Kind::List);
                    app.layout();
                } else if id == detail::PIN_ID {
                    if let Some(machine) = app.machines.iter_mut().find(|m| m.id == app.selected) {
                        machine.pinned = !machine.pinned;
                    }
                    app.sidebar
                        .fill(&app.machines, &app.query, &app.tag, &app.selected);
                    app.layout();
                }
            }
            0
        }
        WM_NOTIFY => {
            if let Some(app) = APP.as_mut() {
                let header = &*(lparam as *const NMHDR);
                if header.hwndFrom == app.tabs && header.code == TCN_SELCHANGE {
                    app.tab = SendMessageW(app.tabs, 0x1300 + 11, 0, 0) as i32; // TCM_GETCURSEL
                    app.layout();
                } else if let Some(result) = sidebar::draw(&app.sidebar, &app.fonts, app.dark, lparam) {
                    return result;
                } else if let Some(id) = sidebar::notify(&app.sidebar, lparam) {
                    app.selected = id.to_string();
                    app.layout();
                } else if header.hwndFrom == app.sidebar.hwnd() {
                    if let Some(id) = app.sidebar.selected_machine() {
                        app.selected = id.to_string();
                        app.layout();
                    } else {
                        // Tag rows: title is the filter, All Tags clears it.
                        // Selection of a tag is handled by reading the caret title below.
                    }
                }
            }
            0
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            if let Some(app) = APP.as_ref() {
                return theme::color_edit(wparam as isize, app.dark);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut paint);
            let mut client = RECT::default();
            GetClientRect(hwnd, &mut client);
            if let Some(app) = APP.as_ref() {
                let (back, _) = theme::page_colors(app.dark);
                let brush = windows_sys::Win32::Graphics::Gdi::CreateSolidBrush(back);
                FillRect(hdc, &client, brush);
                windows_sys::Win32::Graphics::Gdi::DeleteObject(brush);
                let side = if app.sidebar_on {
                    280.min(client.right * 38 / 100).max(220)
                } else {
                    0
                };
                if side > 0 {
                    let (side_back, _) = theme::sidebar_colors(app.dark);
                    let brush = windows_sys::Win32::Graphics::Gdi::CreateSolidBrush(side_back);
                    let rect = RECT {
                        left: 0,
                        top: 40,
                        right: side,
                        bottom: client.bottom,
                    };
                    FillRect(hdc, &rect, brush);
                    windows_sys::Win32::Graphics::Gdi::DeleteObject(brush);
                }
            }
            EndPaint(hwnd, &paint);
            0
        }
        WM_DESTROY => {
            if let Some(mut app) = APP.take() {
                app.sidebar.destroy();
                app.detail.destroy();
                app.fonts.destroy();
            }
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn child(parent: HWND, class: &str, id: isize, extra: u32) -> HWND {
    let class = theme::wide(class);
    unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            windows_sys::w!(""),
            WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | extra,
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

fn button(parent: HWND, id: isize, text: &str) -> HWND {
    let wide = theme::wide(text);
    unsafe {
        CreateWindowExW(
            0,
            windows_sys::w!("BUTTON"),
            wide.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON as u32,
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

fn set_text(hwnd: HWND, text: &str) {
    let wide = theme::wide(text);
    unsafe { SetWindowTextW(hwnd, wide.as_ptr()) };
}

fn arg_num(args: &[String], name: &str) -> Option<i32> {
    args.windows(2)
        .find(|pair| pair[0] == name)
        .and_then(|pair| pair[1].parse().ok())
}

fn dump(hwnd: HWND) {
    // Console dump is requested with --dump. The GUI subsystem has no console,
    // so the inventory is written beside the executable.
    let mut lines = Vec::new();
    lines.push(format!("hwnd={hwnd:?}"));
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::EnumChildWindows(
            hwnd,
            Some(enum_child),
            &mut lines as *mut _ as isize,
        );
    }
    let path = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|dir| dir.join("gui-lab-dump.txt")))
        .unwrap_or_else(|| std::path::PathBuf::from("gui-lab-dump.txt"));
    let _ = std::fs::write(path, lines.join("\n"));
}

unsafe extern "system" fn enum_child(hwnd: HWND, lparam: LPARAM) -> i32 {
    let lines = &mut *(lparam as *mut Vec<String>);
    let mut class = [0u16; 64];
    let n = windows_sys::Win32::UI::WindowsAndMessaging::GetClassNameW(hwnd, class.as_mut_ptr(), 64);
    let class = String::from_utf16_lossy(&class[..n as usize]);
    let mut rect = RECT::default();
    windows_sys::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut rect);
    let len = GetWindowTextLengthW(hwnd);
    let mut text = vec![0u16; (len + 1) as usize];
    GetWindowTextW(hwnd, text.as_mut_ptr(), len + 1);
    let text = String::from_utf16_lossy(&text[..len as usize]);
    lines.push(format!(
        "class={class} text={text} rect={},{},{},{}",
        rect.left, rect.top, rect.right, rect.bottom
    ));
    1
}

#[allow(dead_code)]
fn unused() {
    let _ = (DestroyWindow as usize, InvalidateRect as usize, null::<u8>());
}
