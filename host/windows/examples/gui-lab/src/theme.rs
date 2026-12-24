//! System font, DPI, visual-style colors, and documented dark-mode limits.

use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::{COLORREF, HWND, RECT},
    Graphics::{
        Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE},
        Gdi::{
            CreateFontIndirectW, CreateFontW, CreateSolidBrush, DeleteObject, FillRect, GetSysColor,
            GetSysColorBrush, SelectObject, SetBkColor, SetBkMode, SetTextColor, CLEARTYPE_QUALITY,
            COLOR_BTNFACE, COLOR_BTNTEXT, COLOR_GRAYTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT,
            COLOR_WINDOW, COLOR_WINDOWTEXT, DEFAULT_CHARSET, FW_NORMAL, FW_SEMIBOLD, HBRUSH, HFONT,
            LOGFONTW, TRANSPARENT,
        },
    },
    UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        HiDpi::{GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2},
        WindowsAndMessaging::{
            GetSystemMetrics, SystemParametersInfoW, NONCLIENTMETRICSW, SM_CXSMICON,
            SPI_GETHIGHCONTRAST, SPI_GETNONCLIENTMETRICS,
        },
    },
};

pub struct Fonts {
    pub ui: HFONT,
    pub ui_px: i32,
    pub title: HFONT,
    pub title_px: i32,
    pub subtitle: HFONT,
    pub group: HFONT,
    pub glyph: HFONT,
    pub glyph_px: i32,
    pub face: String,
}

impl Fonts {
    pub fn load(hwnd: HWND) -> Self {
        let scale = dpi_scale(hwnd);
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
            face.lfWeight = FW_NORMAL as i32;
            face.lfHeight = -((12.0 * scale).round() as i32);
        }
        let ui_px = face.lfHeight.unsigned_abs() as i32;
        let title_px = ((ui_px as f64) * 1.35).round() as i32;
        let glyph_px = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
        let face_name = utf16_trim(&face.lfFaceName);
        Self {
            ui: unsafe { CreateFontIndirectW(&face) },
            ui_px: ui_px.max(12),
            title: font_face(&face_name, title_px, FW_SEMIBOLD as i32),
            title_px,
            subtitle: font_face(&face_name, (ui_px - 1).max(11), FW_NORMAL as i32),
            group: font_face(&face_name, ui_px, FW_SEMIBOLD as i32),
            // Server 2022 ships Segoe MDL2 Assets. Segoe Fluent Icons is absent.
            glyph: font_face("Segoe MDL2 Assets", glyph_px, FW_NORMAL as i32),
            glyph_px,
            face: face_name,
        }
    }

    pub fn destroy(&mut self) {
        unsafe {
            for font in [self.ui, self.title, self.subtitle, self.group, self.glyph] {
                if !font.is_null() {
                    DeleteObject(font);
                }
            }
        }
        self.ui = null_mut();
        self.title = null_mut();
        self.subtitle = null_mut();
        self.group = null_mut();
        self.glyph = null_mut();
    }
}

pub fn enable_pmv2() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn dpi_scale(hwnd: HWND) -> f64 {
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    if dpi == 0 {
        1.0
    } else {
        dpi as f64 / 96.0
    }
}

pub fn high_contrast() -> bool {
    let mut hc = HIGHCONTRASTW {
        cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
        ..unsafe { std::mem::zeroed() }
    };
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            &mut hc as *mut _ as *mut _,
            0,
        )
    };
    ok != 0 && hc.dwFlags & HCF_HIGHCONTRASTON != 0
}

pub fn apps_dark() -> bool {
    if high_contrast() {
        return false;
    }
    let mut value: u32 = 1;
    let mut size = 4u32;
    let key = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let name = wide("AppsUseLightTheme");
    let status = unsafe {
        windows_sys::Win32::System::Registry::RegGetValueW(
            windows_sys::Win32::System::Registry::HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            windows_sys::Win32::System::Registry::RRF_RT_REG_DWORD,
            null_mut(),
            &mut value as *mut _ as *mut _,
            &mut size,
        )
    };
    status == 0 && value == 0
}

pub fn apply_titlebar(hwnd: HWND, dark: bool) {
    let value: i32 = if dark { 1 } else { 0 };
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &value as *const _ as *const _,
            4,
        );
    }
}

pub fn page_colors(dark: bool) -> (COLORREF, COLORREF) {
    if high_contrast() || !dark {
        unsafe { (GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT)) }
    } else {
        (0x0020_2020, 0x00F0_F0F0)
    }
}

pub fn sidebar_colors(dark: bool) -> (COLORREF, COLORREF) {
    if high_contrast() {
        unsafe { (GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT)) }
    } else if dark {
        (0x002B_2B2B, 0x00F0_F0F0)
    } else {
        (0x00F3_F3F3, 0x001A_1A1A)
    }
}

pub fn muted(dark: bool) -> COLORREF {
    if high_contrast() {
        unsafe { GetSysColor(COLOR_GRAYTEXT) }
    } else if dark {
        0x00B0_B0B0
    } else {
        0x0066_6666
    }
}

pub fn select_colors() -> (COLORREF, COLORREF) {
    unsafe { (GetSysColor(COLOR_HIGHLIGHT), GetSysColor(COLOR_HIGHLIGHTTEXT)) }
}

pub fn fill(hdc: isize, rect: &RECT, color: COLORREF) {
    unsafe {
        let brush = CreateSolidBrush(color);
        FillRect(hdc as _, rect, brush);
        DeleteObject(brush);
    }
}

pub fn paint_text(hdc: isize, font: HFONT, color: COLORREF) {
    unsafe {
        SelectObject(hdc as _, font);
        SetBkMode(hdc as _, TRANSPARENT as i32);
        SetTextColor(hdc as _, color);
    }
}

pub fn color_edit(hdc: isize, dark: bool) -> isize {
    let (back, text) = page_colors(dark);
    unsafe {
        SetTextColor(hdc as _, text);
        SetBkColor(hdc as _, back);
    }
    if high_contrast() || !dark {
        unsafe { GetSysColorBrush(COLOR_WINDOW) as isize }
    } else {
        unsafe { CreateSolidBrush(back) as isize }
    }
}

pub fn color_static(hdc: isize, dark: bool) -> isize {
    let (back, text) = page_colors(dark);
    unsafe {
        SetBkMode(hdc as _, TRANSPARENT as i32);
        SetTextColor(hdc as _, text);
        SetBkColor(hdc as _, back);
    }
    if high_contrast() || !dark {
        unsafe { GetSysColorBrush(COLOR_WINDOW) as isize }
    } else {
        unsafe { CreateSolidBrush(back) as isize }
    }
}

pub fn button_face() -> (COLORREF, COLORREF) {
    unsafe { (GetSysColor(COLOR_BTNFACE), GetSysColor(COLOR_BTNTEXT)) }
}

fn font_face(face: &str, px: i32, weight: i32) -> HFONT {
    let name = wide(face);
    unsafe {
        CreateFontW(
            -px,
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
            name.as_ptr(),
        )
    }
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn utf16_trim(buf: &[u16]) -> String {
    let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn brush_or_null(brush: HBRUSH) -> isize {
    brush as isize
}

#[allow(dead_code)]
fn unused_null() {
    let _ = null::<u8>();
}
