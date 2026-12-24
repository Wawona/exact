//! Shared Windows visual-style helpers for native controls.
//!
//! The executable manifest already loads Common-Controls 6, so Server 2022
//! draws Aero (`Aero.msstyles`). Documented Win32 dark mode covers the title
//! bar (`DWMWA_USE_IMMERSIVE_DARK_MODE`) and edit colors (`WM_CTLCOLOREDIT`).
//! Themed push buttons and combo boxes stay on the current visual style.
//! Windows 11 system backdrop needs build 22621. WinUI 3 needs the Windows
//! App SDK runtime, which this host does not load.

use std::{
    cell::Cell,
    ptr::{null, null_mut},
};
use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND as WinHwnd;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Accessibility::{IAccPropServices, Name_Property_GUID, PROPID_ACC_NAME};
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::{
        Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE},
        Gdi::{
            CreateFontIndirectW, CreateFontW, CreateSolidBrush, DeleteObject, DrawFocusRect,
            DrawTextW, FillRect, GetSysColor, GetSysColorBrush, SelectObject, SetBkColor,
            SetBkMode, SetTextColor, CLEARTYPE_QUALITY, COLOR_BTNTEXT, COLOR_GRAYTEXT,
            COLOR_WINDOW, COLOR_WINDOWTEXT, DEFAULT_CHARSET, DT_CENTER, DT_SINGLELINE, DT_VCENTER,
            FW_NORMAL, HFONT, LOGFONTW, TRANSPARENT,
        },
    },
    UI::{
        Controls::{
            CloseThemeData, DrawThemeBackground, OpenThemeData, DRAWITEMSTRUCT, ODS_DISABLED,
            ODS_FOCUS, ODS_HOTLIGHT, ODS_SELECTED,
        },
        WindowsAndMessaging::{
            GetWindowTextLengthW, GetWindowTextW, SystemParametersInfoW, NONCLIENTMETRICSW,
            SPI_GETNONCLIENTMETRICS,
        },
    },
};

const CLSID_ACC_PROP_SERVICES: windows::core::GUID =
    windows::core::GUID::from_u128(0xb5f8350b_0548_48b1_a6ee_88bd00b4a5e7);

thread_local! {
    static EDIT_BRUSH: Cell<isize> = const { Cell::new(0) };
    static COM_READY: Cell<bool> = const { Cell::new(false) };
}

/// Message font from the system, at least 14 px so native fields match search.
pub(super) fn ui_logfont(scale: f64) -> (LOGFONTW, i32) {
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
    }
    let floor = (14.0 * scale).round() as i32;
    let mut px = face.lfHeight.unsigned_abs() as i32;
    if px < floor {
        px = floor;
    }
    face.lfHeight = -px.max(12);
    face.lfWeight = FW_NORMAL as i32;
    (face, px.max(12))
}

pub(super) fn ui_font(scale: f64) -> (HFONT, i32) {
    let (face, px) = ui_logfont(scale);
    (unsafe { CreateFontIndirectW(&face) }, px)
}

pub(super) fn glyph_font(px: i32) -> HFONT {
    let fluent = unsafe { font_face("Segoe Fluent Icons", px) };
    if face_is(fluent, "Segoe Fluent Icons") {
        fluent
    } else {
        unsafe { DeleteObject(fluent) };
        unsafe { font_face("Segoe MDL2 Assets", px) }
    }
}

/// Documented dark title bar. Common controls keep the visual style.
pub(super) fn apply_titlebar(hwnd: HWND, dark: bool) {
    if hwnd.is_null() {
        return;
    }
    let value: i32 = if dark { 1 } else { 0 };
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &value as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );
    }
}

/// `WM_CTLCOLOREDIT` / `WM_CTLCOLORSTATIC` colors for a native edit.
pub(super) fn color_edit(hdc: usize, dark: bool) -> isize {
    let high_contrast = crate::appearance::contrast().is_some();
    let (back, text) = if high_contrast || !dark {
        unsafe { (GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT)) }
    } else {
        (0x0020_2020, 0x00F0_F0F0)
    };
    unsafe {
        SetTextColor(hdc as _, text);
        SetBkColor(hdc as _, back);
    }
    let previous = EDIT_BRUSH.replace(0);
    if previous != 0 {
        unsafe { DeleteObject(previous as _) };
    }
    if high_contrast || !dark {
        return unsafe { GetSysColorBrush(COLOR_WINDOW) as isize };
    }
    let brush = unsafe { CreateSolidBrush(back) } as isize;
    EDIT_BRUSH.set(brush);
    brush
}

pub(super) fn set_name(hwnd: HWND, name: &str) {
    if hwnd.is_null() || name.is_empty() {
        return;
    }
    if !COM_READY.get() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        COM_READY.set(true);
    }
    let wide = wide(name);
    // SAFETY: hwnd is a live control owned by this process. The wide name stays
    // alive for both annotation calls. COM is initialized on this UI thread.
    unsafe {
        let Ok(svc) = CoCreateInstance::<_, IAccPropServices>(
            &CLSID_ACC_PROP_SERVICES,
            None,
            CLSCTX_INPROC_SERVER,
        ) else {
            return;
        };
        let hwnd = WinHwnd(hwnd);
        let text = PCWSTR(wide.as_ptr());
        let _ = svc.SetHwndPropStr(hwnd, 0xFFFFFFFC, 0, PROPID_ACC_NAME, text);
        let _ = svc.SetHwndPropStr(hwnd, 0xFFFFFFFC, 0, Name_Property_GUID, text);
    }
}

pub(super) fn draw_button(
    item: &DRAWITEMSTRUCT,
    glyph: Option<u16>,
    font: HFONT,
    glyph_font: HFONT,
) {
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
        if crate::appearance::contrast().is_some() || theme == 0 {
            let face = GetSysColorBrush(windows_sys::Win32::Graphics::Gdi::COLOR_BTNFACE);
            FillRect(item.hDC, &item.rcItem, face);
            let edge = GetSysColorBrush(COLOR_BTNTEXT);
            let mut border = item.rcItem;
            windows_sys::Win32::Graphics::Gdi::FrameRect(item.hDC, &border, edge);
            if item.itemState & ODS_SELECTED != 0 {
                border.left += 1;
                border.top += 1;
                border.right -= 1;
                border.bottom -= 1;
                windows_sys::Win32::Graphics::Gdi::FrameRect(item.hDC, &border, edge);
            }
        } else {
            DrawThemeBackground(theme, item.hDC, 1, state, &item.rcItem, null());
        }
        if theme != 0 {
            CloseThemeData(theme);
        }
        let disabled = item.itemState & ODS_DISABLED != 0;
        let color = GetSysColor(if disabled {
            COLOR_GRAYTEXT
        } else {
            COLOR_BTNTEXT
        });
        SetBkMode(item.hDC, TRANSPARENT as i32);
        SetTextColor(item.hDC, color);
        let text = window_text(item.hwndItem);
        let mut rect = item.rcItem;
        if let Some(code) = glyph {
            if !glyph_font.is_null() {
                let previous = SelectObject(item.hDC, glyph_font);
                let mut mark = [code, 0];
                let mut icon = rect;
                icon.right = icon.left + (rect.bottom - rect.top);
                DrawTextW(
                    item.hDC,
                    mark.as_mut_ptr(),
                    1,
                    &mut icon,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                SelectObject(item.hDC, previous);
                rect.left = icon.right;
            }
        }
        let face = if font.is_null() {
            windows_sys::Win32::Graphics::Gdi::GetStockObject(
                windows_sys::Win32::Graphics::Gdi::DEFAULT_GUI_FONT,
            )
        } else {
            font
        };
        let previous = SelectObject(item.hDC, face);
        let mut wide_text = wide(&text);
        DrawTextW(
            item.hDC,
            wide_text.as_mut_ptr(),
            (wide_text.len() - 1) as i32,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        SelectObject(item.hDC, previous);
        if item.itemState & ODS_FOCUS != 0 {
            let mut focus = item.rcItem;
            focus.left += 3;
            focus.top += 3;
            focus.right -= 3;
            focus.bottom -= 3;
            DrawFocusRect(item.hDC, &focus);
        }
        let _ = text;
    }
}

pub(super) fn button_glyph(label: &str) -> Option<u16> {
    match label {
        "Add" => Some(0xE710),
        "Edit" => Some(0xE70F),
        "Pin" => Some(0xE718),
        "Unpin" => Some(0xE77A),
        _ => None,
    }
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

unsafe fn font_face(face: &str, px: i32) -> HFONT {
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
        0,
        0,
        CLEARTYPE_QUALITY as u32,
        0,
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
