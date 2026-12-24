//! Custom draw and image list for the native Machines tree.
//!
//! The tree stays a `SysTreeView32`. This module paints the rows: group
//! headings, expand marks, machine icons, title and subtitle, and tag marks.

use super::native_sidebar::PaintRow;
use exact_kernel::ViewId;
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT},
    Graphics::Gdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreateSolidBrush, DeleteDC,
        DeleteObject, DrawTextW, FillRect, GetDC, ReleaseDC, SelectObject, SetBkMode,
        SetTextColor, CLEARTYPE_QUALITY, DEFAULT_CHARSET, DT_END_ELLIPSIS, DT_SINGLELINE,
        DT_VCENTER, FW_NORMAL, FW_SEMIBOLD, HBITMAP, HDC, HFONT, TRANSPARENT,
    },
    UI::Controls::{
        CloseThemeData, DrawThemeBackground, ImageList_Add, ImageList_Create, ImageList_Destroy,
        OpenThemeData, CDDS_ITEMPREPAINT, CDDS_PREPAINT, CDIS_FOCUS, CDIS_HOT, CDIS_SELECTED,
        CDRF_NOTIFYITEMDRAW, CDRF_SKIPDEFAULT, GLPS_CLOSED, GLPS_OPENED, HIMAGELIST, ILC_COLOR32,
        NMHDR, NMTVCUSTOMDRAW, NMTVGETINFOTIPW, NM_CUSTOMDRAW, TVN_GETINFOTIPW, TVP_GLYPH,
    },
};

const ICON: i32 = 20;

#[derive(Clone, Copy)]
pub(super) struct Images {
    pub list: HIMAGELIST,
    title: HFONT,
    subtitle: HFONT,
    group: HFONT,
    glyph: HFONT,
    px: i32,
}

impl Images {
    pub const fn empty() -> Self {
        Self {
            list: 0,
            title: null_mut(),
            subtitle: null_mut(),
            group: null_mut(),
            glyph: null_mut(),
            px: 0,
        }
    }
}

pub(super) fn ensure(images: &mut Images, scale: f64) {
    let px = (14.0 * scale).round() as i32;
    if images.px == px && images.list != 0 {
        return;
    }
    destroy(images);
    images.px = px;
    images.title = font(px, FW_NORMAL as i32, "Segoe UI");
    images.subtitle = font((px - 2).max(11), FW_NORMAL as i32, "Segoe UI");
    images.group = font(px, FW_SEMIBOLD as i32, "Segoe UI");
    images.glyph = font(ICON, FW_NORMAL as i32, "Segoe MDL2 Assets");
    images.list = unsafe { ImageList_Create(ICON, ICON, ILC_COLOR32, 4, 1) };
    if images.list == 0 {
        return;
    }
    for glyph in ['\u{E80F}', '\u{E71B}', '\u{E7F4}', '\u{E8EC}'] {
        if let Some(bitmap) = glyph_bitmap(images.glyph, glyph) {
            unsafe {
                ImageList_Add(images.list, bitmap, null_mut());
                DeleteObject(bitmap);
            }
        }
    }
}

pub(super) fn destroy(images: &mut Images) {
    unsafe {
        if images.list != 0 {
            ImageList_Destroy(images.list);
        }
        for font in [images.title, images.subtitle, images.group, images.glyph] {
            if !font.is_null() {
                DeleteObject(font);
            }
        }
    }
    *images = Images::empty();
}

pub(super) fn colors(dark: bool) -> (COLORREF, COLORREF) {
    let (back, text, _, _, _) = palette(dark);
    (back, text)
}

pub(super) fn settings_palette(dark: bool) -> (COLORREF, COLORREF, COLORREF) {
    let (back, text, _, select, _) = palette(dark);
    (back, text, select)
}

pub(super) fn notify(lparam: LPARAM, rows: &[PaintRow], images: &Images, dark: bool) -> Option<LRESULT> {
    if lparam == 0 {
        return None;
    }
    let header = unsafe { &*(lparam as *const NMHDR) };
    if header.code == NM_CUSTOMDRAW {
        return Some(custom_draw(lparam, rows, images, dark));
    }
    if header.code == TVN_GETINFOTIPW {
        infotip(lparam, rows);
        return Some(0);
    }
    None
}

fn custom_draw(lparam: LPARAM, rows: &[PaintRow], images: &Images, dark: bool) -> LRESULT {
    let draw = unsafe { &*(lparam as *const NMTVCUSTOMDRAW) };
    match draw.nmcd.dwDrawStage {
        CDDS_PREPAINT => CDRF_NOTIFYITEMDRAW as LRESULT,
        CDDS_ITEMPREPAINT => {
            let id = draw.nmcd.lItemlParam as ViewId;
            if let Some(row) = rows.iter().find(|row| row.id == id) {
                paint_row(draw, row, images, dark);
                CDRF_SKIPDEFAULT as LRESULT
            } else {
                0
            }
        }
        _ => 0,
    }
}

fn paint_row(draw: &NMTVCUSTOMDRAW, row: &PaintRow, images: &Images, dark: bool) {
    let hdc = draw.nmcd.hdc;
    let mut rect = draw.nmcd.rc;
    let selected = draw.nmcd.uItemState & CDIS_SELECTED != 0;
    let hot = draw.nmcd.uItemState & CDIS_HOT != 0;
    let (back, title, muted, select, hover) = palette(dark);
    let fill = if selected {
        select
    } else if hot {
        hover
    } else {
        back
    };
    unsafe {
        let brush = CreateSolidBrush(fill);
        FillRect(hdc, &rect, brush);
        DeleteObject(brush);
        SetBkMode(hdc, TRANSPARENT as i32);
    }
    let mut x = rect.left + 6 + draw.iLevel * 12;
    if row.group {
        draw_chevron(draw.nmcd.hdr.hwndFrom, hdc, x, rect.top, rect.bottom, row.open, title, images);
        x += 18;
        draw_text(
            hdc,
            images.group,
            &row.title,
            x,
            rect.top,
            rect.right - 8,
            rect.bottom,
            title,
        );
    } else {
        if row.machine {
            draw_icon(
                hdc,
                images,
                row.icon,
                x,
                rect.top + (rect.bottom - rect.top - ICON) / 2,
                title,
            );
            x += 22;
        } else if row.tag_color != 0 {
            dot(hdc, x + 4, rect.top + (rect.bottom - rect.top) / 2, row.tag_color);
            x += 18;
        }
        let text_right = rect.right - if row.tag_color != 0 || row.running { 22 } else { 8 };
        if row.subtitle.is_empty() {
            draw_text(
                hdc,
                images.title,
                &row.title,
                x,
                rect.top,
                text_right,
                rect.bottom,
                title,
            );
        } else {
            let mid = rect.top + (rect.bottom - rect.top) / 2;
            draw_text(hdc, images.title, &row.title, x, rect.top + 2, text_right, mid + 2, title);
            draw_text(
                hdc,
                images.subtitle,
                &row.subtitle,
                x,
                mid - 1,
                text_right,
                rect.bottom - 2,
                muted,
            );
        }
        let mut mark = rect.right - 16;
        if row.running {
            dot(hdc, mark, rect.top + (rect.bottom - rect.top) / 2, 0x0034_C759);
            mark -= 12;
        }
        if row.machine && row.tag_color != 0 {
            dot(hdc, mark, rect.top + (rect.bottom - rect.top) / 2, row.tag_color);
        }
    }
    if draw.nmcd.uItemState & CDIS_FOCUS != 0 {
        rect.left += 2;
        rect.top += 2;
        rect.right -= 2;
        rect.bottom -= 2;
        unsafe {
            windows_sys::Win32::Graphics::Gdi::DrawFocusRect(hdc, &rect);
        }
    }
}

fn draw_chevron(
    tree: HWND,
    hdc: HDC,
    x: i32,
    top: i32,
    bottom: i32,
    open: bool,
    color: COLORREF,
    images: &Images,
) {
    let theme = unsafe { OpenThemeData(tree, windows_sys::w!("TREEVIEW")) };
    if theme != 0 {
        let glyph = RECT {
            left: x,
            top: top + (bottom - top - 16) / 2,
            right: x + 16,
            bottom: top + (bottom - top - 16) / 2 + 16,
        };
        let state = if open { GLPS_OPENED } else { GLPS_CLOSED };
        unsafe {
            DrawThemeBackground(theme, hdc, TVP_GLYPH, state, &glyph, null_mut());
            CloseThemeData(theme);
        }
        return;
    }
    draw_text(
        hdc,
        images.glyph,
        if open { "\u{E70D}" } else { "\u{E76C}" },
        x,
        top,
        x + 16,
        bottom,
        color,
    );
}

fn draw_icon(hdc: HDC, images: &Images, index: i32, x: i32, y: i32, color: COLORREF) {
    let glyph = match index {
        1 => "\u{E71B}",
        2 => "\u{E7F4}",
        3 => "\u{E8EC}",
        _ => "\u{E80F}",
    };
    draw_text(hdc, images.glyph, glyph, x, y, x + ICON, y + ICON, color);
    let _ = images.list;
}

fn dot(hdc: HDC, x: i32, y: i32, color: COLORREF) {
    unsafe {
        let brush = CreateSolidBrush(color);
        let previous = SelectObject(hdc, brush);
        windows_sys::Win32::Graphics::Gdi::Ellipse(hdc, x - 4, y - 4, x + 4, y + 4);
        SelectObject(hdc, previous);
        DeleteObject(brush);
    }
}

fn draw_text(
    hdc: HDC,
    font: HFONT,
    text: &str,
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    color: COLORREF,
) {
    if font.is_null() || right <= left {
        return;
    }
    let mut wide = wide(text);
    let mut rect = RECT {
        left,
        top,
        right,
        bottom,
    };
    unsafe {
        let previous = SelectObject(hdc, font);
        SetTextColor(hdc, color);
        DrawTextW(
            hdc,
            wide.as_mut_ptr(),
            (wide.len() - 1) as i32,
            &mut rect,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
        SelectObject(hdc, previous);
    }
}

fn infotip(lparam: LPARAM, rows: &[PaintRow]) {
    let tip = unsafe { &mut *(lparam as *mut NMTVGETINFOTIPW) };
    let id = tip.lParam as ViewId;
    let Some(row) = rows.iter().find(|row| row.id == id) else {
        return;
    };
    let text = if row.subtitle.is_empty() {
        row.title.clone()
    } else {
        format!("{}, {}", row.title, row.subtitle)
    };
    let wide = wide(&text);
    let max = tip.cchTextMax.max(0) as usize;
    if tip.pszText.is_null() || max == 0 {
        return;
    }
    let count = wide.len().min(max);
    unsafe {
        std::ptr::copy_nonoverlapping(wide.as_ptr(), tip.pszText, count);
        *tip.pszText.add(count - 1) = 0;
    }
}

fn palette(dark: bool) -> (COLORREF, COLORREF, COLORREF, COLORREF, COLORREF) {
    if crate::appearance::contrast().is_some() {
        unsafe {
            use windows_sys::Win32::Graphics::Gdi::{
                GetSysColor, COLOR_HIGHLIGHT, COLOR_WINDOW, COLOR_WINDOWTEXT,
            };
            let window = GetSysColor(COLOR_WINDOW);
            let text = GetSysColor(COLOR_WINDOWTEXT);
            let highlight = GetSysColor(COLOR_HIGHLIGHT);
            (window, text, text, highlight, highlight)
        }
    } else if dark {
        (0x0020_2020, 0x00F0_F0F0, 0x00B0_B0B0, 0x003A_3A3A, 0x002C_2C2C)
    } else {
        (0x00FF_FFFF, 0x001A_1A1A, 0x0066_6666, 0x00E8_E8E8, 0x00F3_F3F3)
    }
}

fn glyph_bitmap(font: HFONT, glyph: char) -> Option<HBITMAP> {
    unsafe {
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return None;
        }
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, ICON, ICON);
        ReleaseDC(null_mut(), screen);
        if dc.is_null() || bitmap.is_null() {
            return None;
        }
        let previous_bitmap = SelectObject(dc, bitmap);
        let previous_font = SelectObject(dc, font);
        let brush = CreateSolidBrush(0x00FF_FFFF);
        let rect = RECT {
            left: 0,
            top: 0,
            right: ICON,
            bottom: ICON,
        };
        FillRect(dc, &rect, brush);
        DeleteObject(brush);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0x0020_2020);
        let mut text = [glyph as u16, 0];
        let mut area = rect;
        DrawTextW(
            dc,
            text.as_mut_ptr(),
            1,
            &mut area,
            DT_SINGLELINE | DT_VCENTER,
        );
        SelectObject(dc, previous_font);
        SelectObject(dc, previous_bitmap);
        DeleteDC(dc);
        Some(bitmap)
    }
}

fn font(px: i32, weight: i32, face: &str) -> HFONT {
    unsafe {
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
            wide(face).as_ptr(),
        )
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

#[allow(dead_code)]
fn _hwnd(_: HWND) {}
