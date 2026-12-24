//! Native TreeView and grouped ListView sidebars for the lab comparison.

use crate::fixture::{self, Machine};
use crate::theme::{self, Fonts};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{
        CreateCompatibleBitmap, CreateCompatibleDC, CreateSolidBrush, DeleteDC, DeleteObject,
        DrawTextW, FillRect, GetDC, ReleaseDC, SelectObject, SetBkMode, SetTextColor,
        DT_END_ELLIPSIS, DT_SINGLELINE, DT_VCENTER, HBITMAP, HDC, TRANSPARENT,
    },
    UI::{
        Controls::{
            ImageList_Add, ImageList_Create, ImageList_Destroy, InitCommonControlsEx,
            ICC_LISTVIEW_CLASSES, ICC_TREEVIEW_CLASSES, ILC_COLOR32, INITCOMMONCONTROLSEX,
            LVCF_WIDTH, LVCOLUMNW, LVGROUP, LVIF_GROUPID, LVIF_IMAGE, LVIF_PARAM, LVIF_TEXT,
            LVITEMW, LVM_DELETEALLITEMS, LVM_ENABLEGROUPVIEW, LVM_INSERTCOLUMNW, LVM_INSERTGROUP,
            LVM_INSERTITEMW, LVM_REMOVEALLGROUPS, LVM_SETBKCOLOR, LVM_SETEXTENDEDLISTVIEWSTYLE,
            LVM_SETIMAGELIST, LVM_SETITEMSTATE, LVM_SETTEXTBKCOLOR, LVM_SETTEXTCOLOR,
            LVSIL_SMALL, LVS_EX_DOUBLEBUFFER, LVS_EX_FULLROWSELECT, LVS_NOCOLUMNHEADER,
            LVS_REPORT, LVS_SHOWSELALWAYS, LVS_SINGLESEL, NMHDR, NMLISTVIEW, NMTREEVIEWW,
            TVC_BYKEYBOARD, TVC_BYMOUSE, TVIF_CHILDREN, TVIF_IMAGE, TVIF_PARAM, TVIF_SELECTEDIMAGE,
            TVIF_STATE, TVIF_TEXT, TVINSERTSTRUCTW, TVIS_EXPANDED, TVITEMW, TVI_LAST, TVI_ROOT,
            TVM_DELETEITEM, TVM_EXPAND, TVM_GETNEXTITEM, TVM_INSERTITEMW, TVM_SELECTITEM,
            TVM_SETBKCOLOR, TVM_SETEXTENDEDSTYLE, TVM_SETIMAGELIST, TVM_SETITEMHEIGHT,
            TVM_SETTEXTCOLOR, TVN_SELCHANGEDW, TVSIL_NORMAL, TVS_EX_DOUBLEBUFFER, TVS_FULLROWSELECT,
            TVS_HASBUTTONS, TVS_INFOTIP, TVS_LINESATROOT, TVS_NOHSCROLL, TVS_SHOWSELALWAYS,
            LVN_ITEMCHANGED, TVE_COLLAPSE, TVE_EXPAND, TVGN_CARET, LVM_GETNEXTITEM,
            LVNI_SELECTED, LVM_GETITEMW, LVGS_COLLAPSIBLE, LVGF_GROUPID, LVGF_HEADER, LVGF_STATE,
            LVGA_HEADER_LEFT, LVIS_FOCUSED, LVIS_SELECTED, CDDS_ITEMPREPAINT, CDDS_PREPAINT,
            CDIS_FOCUS, CDIS_SELECTED, CDRF_NOTIFYITEMDRAW, CDRF_SKIPDEFAULT, NM_CUSTOMDRAW,
            NMTVCUSTOMDRAW,
        },
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetClientRect, MoveWindow, SendMessageW, ShowWindow,
            SW_HIDE, SW_SHOW, WS_CHILD, WS_CLIPSIBLINGS, WS_TABSTOP,
        },
    },
};

pub const TREE_ID: isize = 200;
pub const LIST_ID: isize = 201;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Tree,
    List,
}

pub struct Sidebar {
    pub kind: Kind,
    pub tree: HWND,
    pub list: HWND,
    pub images: isize,
    pub rows: Vec<Row>,
}

#[derive(Clone)]
pub struct Row {
    pub key: isize,
    pub title: String,
    pub subtitle: String,
    pub group: bool,
    pub icon: i32,
    pub tag_color: u32,
    pub machine_id: Option<&'static str>,
}

impl Sidebar {
    pub fn create(parent: HWND, kind: Kind, fonts: &Fonts) -> Self {
        unsafe {
            InitCommonControlsEx(&INITCOMMONCONTROLSEX {
                dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
                dwICC: ICC_TREEVIEW_CLASSES | ICC_LISTVIEW_CLASSES,
            });
        }
        let tree = unsafe {
            CreateWindowExW(
                0,
                windows_sys::w!("SysTreeView32"),
                windows_sys::w!("Machines"),
                WS_CHILD
                    | WS_TABSTOP
                    | WS_CLIPSIBLINGS
                    | TVS_HASBUTTONS
                    | TVS_LINESATROOT
                    | TVS_SHOWSELALWAYS
                    | TVS_FULLROWSELECT
                    | TVS_NOHSCROLL
                    | TVS_INFOTIP,
                0,
                0,
                0,
                0,
                parent,
                TREE_ID as _,
                null_mut(),
                null(),
            )
        };
        let list = unsafe {
            CreateWindowExW(
                0,
                windows_sys::w!("SysListView32"),
                windows_sys::w!("Machines"),
                WS_CHILD
                    | WS_TABSTOP
                    | WS_CLIPSIBLINGS
                    | LVS_REPORT
                    | LVS_SINGLESEL
                    | LVS_SHOWSELALWAYS
                    | LVS_NOCOLUMNHEADER,
                0,
                0,
                0,
                0,
                parent,
                LIST_ID as _,
                null_mut(),
                null(),
            )
        };
        let images = image_list(fonts);
        unsafe {
            SendMessageW(tree, TVM_SETIMAGELIST, TVSIL_NORMAL as usize, images);
            SendMessageW(
                tree,
                TVM_SETEXTENDEDSTYLE,
                TVS_EX_DOUBLEBUFFER as usize,
                TVS_EX_DOUBLEBUFFER as isize,
            );
            SendMessageW(
                list,
                LVM_SETEXTENDEDLISTVIEWSTYLE,
                0,
                (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as isize,
            );
            SendMessageW(list, LVM_SETIMAGELIST, LVSIL_SMALL as usize, images);
            SendMessageW(list, LVM_ENABLEGROUPVIEW, 1, 0);
            let mut column = LVCOLUMNW {
                mask: LVCF_WIDTH,
                cx: 240,
                ..std::mem::zeroed()
            };
            SendMessageW(list, LVM_INSERTCOLUMNW, 0, &mut column as *mut _ as isize);
        }
        let mut sidebar = Self {
            kind,
            tree,
            list,
            images,
            rows: Vec::new(),
        };
        sidebar.show_kind();
        sidebar
    }

    pub fn set_kind(&mut self, kind: Kind) {
        self.kind = kind;
        self.show_kind();
    }

    fn show_kind(&self) {
        unsafe {
            ShowWindow(self.tree, if self.kind == Kind::Tree { SW_SHOW } else { SW_HIDE });
            ShowWindow(self.list, if self.kind == Kind::List { SW_SHOW } else { SW_HIDE });
        }
    }

    pub fn hwnd(&self) -> HWND {
        if self.kind == Kind::Tree {
            self.tree
        } else {
            self.list
        }
    }

    pub fn place(&self, x: i32, y: i32, w: i32, h: i32, fonts: &Fonts, dark: bool) {
        unsafe {
            MoveWindow(self.tree, x, y, w, h, 1);
            MoveWindow(self.list, x, y, w, h, 1);
            let row = (fonts.ui_px * 2 + 12).max(36);
            SendMessageW(self.tree, TVM_SETITEMHEIGHT, row as usize, 0);
            let (back, text) = theme::sidebar_colors(dark);
            SendMessageW(self.tree, TVM_SETBKCOLOR, 0, back as isize);
            SendMessageW(self.tree, TVM_SETTEXTCOLOR, 0, text as isize);
            SendMessageW(self.list, LVM_SETBKCOLOR, 0, back as isize);
            SendMessageW(self.list, LVM_SETTEXTBKCOLOR, 0, back as isize);
            SendMessageW(self.list, LVM_SETTEXTCOLOR, 0, text as isize);
            let mut column = LVCOLUMNW {
                mask: LVCF_WIDTH,
                cx: (w - 8).max(80),
                ..std::mem::zeroed()
            };
            SendMessageW(self.list, 0x1000 + 26, 0, &mut column as *mut _ as isize); // LVM_SETCOLUMNW
        }
        self.show_kind();
    }

    pub fn fill(&mut self, machines: &[Machine], query: &str, tag: &str, selected: &str) {
        self.rows = rows_for(machines, query, tag);
        fill_tree(self.tree, &self.rows, selected);
        fill_list(self.list, &self.rows, selected);
    }

    pub fn selected_machine(&self) -> Option<&'static str> {
        if self.kind == Kind::Tree {
            tree_selected(self.tree, &self.rows)
        } else {
            list_selected(self.list, &self.rows)
        }
    }

    pub fn destroy(&mut self) {
        unsafe {
            if !self.tree.is_null() {
                DestroyWindow(self.tree);
            }
            if !self.list.is_null() {
                DestroyWindow(self.list);
            }
            if self.images != 0 {
                ImageList_Destroy(self.images);
            }
        }
        self.tree = null_mut();
        self.list = null_mut();
        self.images = 0;
    }
}

pub fn draw(sidebar: &Sidebar, fonts: &Fonts, dark: bool, lparam: LPARAM) -> Option<LRESULT> {
    if lparam == 0 || sidebar.kind != Kind::Tree {
        return None;
    }
    let header = unsafe { &*(lparam as *const NMHDR) };
    if header.hwndFrom != sidebar.tree || header.code != NM_CUSTOMDRAW {
        return None;
    }
    let draw = unsafe { &*(lparam as *const NMTVCUSTOMDRAW) };
    if draw.nmcd.dwDrawStage == CDDS_PREPAINT {
        return Some(CDRF_NOTIFYITEMDRAW as LRESULT);
    }
    if draw.nmcd.dwDrawStage != CDDS_ITEMPREPAINT {
        return None;
    }
    let key = draw.nmcd.lItemlParam;
    let Some(row) = sidebar.rows.iter().find(|row| row.key == key) else {
        return Some(CDRF_SKIPDEFAULT as LRESULT);
    };
    paint_tree_row(draw.nmcd.hdc, draw.nmcd.rc, row, fonts, dark, draw.nmcd.uItemState);
    Some(CDRF_SKIPDEFAULT as LRESULT)
}

pub fn notify(sidebar: &Sidebar, lparam: LPARAM) -> Option<&'static str> {
    if lparam == 0 {
        return None;
    }
    let header = unsafe { &*(lparam as *const NMHDR) };
    if header.hwndFrom == sidebar.tree && header.code == TVN_SELCHANGEDW {
        let change = unsafe { &*(lparam as *const NMTREEVIEWW) };
        if change.action == TVC_BYMOUSE || change.action == TVC_BYKEYBOARD {
            return row_machine(&sidebar.rows, change.itemNew.lParam);
        }
    }
    if header.hwndFrom == sidebar.list && header.code == LVN_ITEMCHANGED {
        let change = unsafe { &*(lparam as *const NMLISTVIEW) };
        if change.uNewState & LVIS_SELECTED != 0 {
            return row_machine(&sidebar.rows, change.lParam);
        }
    }
    None
}

fn paint_tree_row(hdc: HDC, rect: RECT, row: &Row, fonts: &Fonts, dark: bool, state: u32) {
    let (back, text) = theme::sidebar_colors(dark);
    let selected = state & CDIS_SELECTED != 0;
    let (fill, ink) = if selected {
        theme::select_colors()
    } else {
        (back, text)
    };
    unsafe {
        let brush = CreateSolidBrush(fill);
        FillRect(hdc, &rect, brush);
        DeleteObject(brush);
        SetBkMode(hdc, TRANSPARENT as i32);
    }
    let mut x = rect.left + 6;
    if row.group {
        unsafe {
            SelectObject(hdc, fonts.glyph);
            SetTextColor(hdc, ink);
        }
        let mut mark = theme::wide("\u{E70D}");
        let mut glyph = RECT {
            left: x,
            top: rect.top,
            right: x + 16,
            bottom: rect.bottom,
        };
        unsafe {
            DrawTextW(hdc, mark.as_mut_ptr(), 1, &mut glyph, DT_SINGLELINE | DT_VCENTER);
        }
        x += 18;
        unsafe {
            SelectObject(hdc, fonts.group);
            SetTextColor(hdc, ink);
        }
        let mut title = theme::wide(&row.title);
        let mut text_rc = RECT {
            left: x,
            top: rect.top,
            right: rect.right - 8,
            bottom: rect.bottom,
        };
        unsafe {
            DrawTextW(
                hdc,
                title.as_mut_ptr(),
                -1,
                &mut text_rc,
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
            );
        }
        return;
    }
    let glyph = match row.icon {
        0 => "\u{E80F}",
        1 => "\u{E71B}",
        2 => "\u{E7F4}",
        _ => "\u{E8EC}",
    };
    unsafe {
        SelectObject(hdc, fonts.glyph);
        SetTextColor(hdc, ink);
    }
    let mut mark = theme::wide(glyph);
    let mut glyph_rc = RECT {
        left: x + 16,
        top: rect.top,
        right: x + 36,
        bottom: rect.bottom,
    };
    unsafe {
        DrawTextW(hdc, mark.as_mut_ptr(), 1, &mut glyph_rc, DT_SINGLELINE | DT_VCENTER);
    }
    x += 40;
    let mid = rect.top + (rect.bottom - rect.top) / 2;
    unsafe {
        SelectObject(hdc, fonts.ui);
        SetTextColor(hdc, ink);
    }
    let mut title = theme::wide(&row.title);
    let mut title_rc = RECT {
        left: x,
        top: if row.subtitle.is_empty() { rect.top } else { rect.top + 2 },
        right: rect.right - 18,
        bottom: if row.subtitle.is_empty() { rect.bottom } else { mid + 2 },
    };
    unsafe {
        DrawTextW(
            hdc,
            title.as_mut_ptr(),
            -1,
            &mut title_rc,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
    }
    if !row.subtitle.is_empty() {
        unsafe {
            SelectObject(hdc, fonts.subtitle);
            SetTextColor(hdc, if selected { ink } else { theme::muted(dark) });
        }
        let mut sub = theme::wide(&row.subtitle);
        let mut sub_rc = RECT {
            left: x,
            top: mid - 1,
            right: rect.right - 18,
            bottom: rect.bottom - 2,
        };
        unsafe {
            DrawTextW(
                hdc,
                sub.as_mut_ptr(),
                -1,
                &mut sub_rc,
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
            );
        }
    }
    if row.tag_color != 0 {
        let cy = rect.top + (rect.bottom - rect.top) / 2;
        let dot = RECT {
            left: rect.right - 16,
            top: cy - 4,
            right: rect.right - 8,
            bottom: cy + 4,
        };
        unsafe {
            let brush = CreateSolidBrush(row.tag_color);
            FillRect(hdc, &dot, brush);
            DeleteObject(brush);
        }
    }
    if state & CDIS_FOCUS != 0 {
        unsafe {
            windows_sys::Win32::Graphics::Gdi::DrawFocusRect(hdc, &rect);
        }
    }
}

fn rows_for(machines: &[Machine], query: &str, tag: &str) -> Vec<Row> {
    let q = query.trim().to_ascii_lowercase();
    let mut rows = Vec::new();
    let matches = |machine: &Machine| {
        let tag_ok = tag.is_empty() || machine.tag == tag;
        let text_ok = q.is_empty()
            || machine.name.to_ascii_lowercase().contains(&q)
            || machine.subtitle.to_ascii_lowercase().contains(&q);
        tag_ok && text_ok
    };
    rows.push(group_row(1, "Pinned"));
    for machine in machines.iter().filter(|m| m.pinned && matches(m)) {
        rows.push(machine_row(machine));
    }
    rows.push(group_row(2, "Machines"));
    for machine in machines.iter().filter(|m| matches(m)) {
        rows.push(machine_row(machine));
    }
    rows.push(group_row(3, "Tags"));
    rows.push(Row {
        key: 30,
        title: "All Tags".into(),
        subtitle: String::new(),
        group: false,
        icon: 3,
        tag_color: 0,
        machine_id: None,
    });
    for (index, tag_row) in fixture::TAGS.iter().enumerate() {
        rows.push(Row {
            key: 31 + index as isize,
            title: tag_row.name.into(),
            subtitle: String::new(),
            group: false,
            icon: 3,
            tag_color: tag_row.color,
            machine_id: None,
        });
    }
    rows
}

fn group_row(key: isize, title: &str) -> Row {
    Row {
        key,
        title: title.into(),
        subtitle: String::new(),
        group: true,
        icon: -1,
        tag_color: 0,
        machine_id: None,
    }
}

fn machine_row(machine: &Machine) -> Row {
    Row {
        key: match machine.id {
            "fixture-native" => 10,
            "fixture-ssh" => 11,
            _ => 12,
        },
        title: machine.name.into(),
        subtitle: machine.subtitle.into(),
        group: false,
        icon: machine.icon,
        tag_color: fixture::tag_color(machine.tag),
        machine_id: Some(machine.id),
    }
}

fn fill_tree(tree: HWND, rows: &[Row], selected: &str) {
    unsafe {
        SendMessageW(tree, TVM_DELETEITEM, 0, TVI_ROOT);
    }
    let mut parent = TVI_ROOT;
    let mut select = 0isize;
    for row in rows {
        if row.group {
            parent = insert_tree(tree, TVI_ROOT, row, true);
            unsafe {
                SendMessageW(tree, TVM_EXPAND, TVE_EXPAND as usize, parent);
            }
            continue;
        }
        let item = insert_tree(tree, parent, row, false);
        if row.machine_id == Some(selected) {
            select = item;
        }
    }
    if select != 0 {
        unsafe {
            SendMessageW(tree, TVM_SELECTITEM, TVGN_CARET as usize, select);
        }
    }
}

fn insert_tree(tree: HWND, parent: isize, row: &Row, group: bool) -> isize {
    let mut text = theme::wide(&row.title);
    let mut item = TVITEMW {
        mask: TVIF_TEXT | TVIF_PARAM | TVIF_IMAGE | TVIF_SELECTEDIMAGE | TVIF_CHILDREN | TVIF_STATE,
        pszText: text.as_mut_ptr(),
        lParam: row.key,
        iImage: if group { -1 } else { row.icon },
        iSelectedImage: if group { -1 } else { row.icon },
        cChildren: if group { 1 } else { 0 },
        state: if group { TVIS_EXPANDED } else { 0 },
        stateMask: TVIS_EXPANDED,
        ..unsafe { std::mem::zeroed() }
    };
    let insert = TVINSERTSTRUCTW {
        hParent: parent as _,
        hInsertAfter: TVI_LAST as _,
        Anonymous: windows_sys::Win32::UI::Controls::TVINSERTSTRUCTW_0 { item },
    };
    unsafe { SendMessageW(tree, TVM_INSERTITEMW, 0, &insert as *const _ as isize) }
}

fn fill_list(list: HWND, rows: &[Row], selected: &str) {
    unsafe {
        SendMessageW(list, LVM_DELETEALLITEMS, 0, 0);
        SendMessageW(list, LVM_REMOVEALLGROUPS, 0, 0);
    }
    let mut group_id = 0i32;
    let mut index = 0i32;
    for row in rows {
        if row.group {
            group_id += 1;
            let mut header = theme::wide(&row.title);
            let group = LVGROUP {
                cbSize: std::mem::size_of::<LVGROUP>() as u32,
                mask: LVGF_HEADER | LVGF_GROUPID | LVGF_STATE,
                pszHeader: header.as_mut_ptr(),
                iGroupId: group_id,
                state: LVGS_COLLAPSIBLE,
                stateMask: LVGS_COLLAPSIBLE,
                uAlign: LVGA_HEADER_LEFT,
                ..unsafe { std::mem::zeroed() }
            };
            unsafe {
                SendMessageW(list, LVM_INSERTGROUP, group_id as usize, &group as *const _ as isize);
            }
            continue;
        }
        let label = if row.subtitle.is_empty() {
            row.title.clone()
        } else {
            format!("{}  {}", row.title, row.subtitle)
        };
        let mut text = theme::wide(&label);
        let mut item = LVITEMW {
            mask: LVIF_TEXT | LVIF_PARAM | LVIF_IMAGE | LVIF_GROUPID,
            iItem: index,
            pszText: text.as_mut_ptr(),
            iImage: row.icon,
            lParam: row.key,
            iGroupId: group_id,
            ..unsafe { std::mem::zeroed() }
        };
        unsafe {
            SendMessageW(list, LVM_INSERTITEMW, 0, &mut item as *mut _ as isize);
        }
        if row.machine_id == Some(selected) {
            unsafe {
                SendMessageW(
                    list,
                    LVM_SETITEMSTATE,
                    index as usize,
                    &LVITEMW {
                        state: LVIS_SELECTED | LVIS_FOCUSED,
                        stateMask: LVIS_SELECTED | LVIS_FOCUSED,
                        ..std::mem::zeroed()
                    } as *const _ as isize,
                );
            }
        }
        index += 1;
    }
}

fn tree_selected(tree: HWND, rows: &[Row]) -> Option<&'static str> {
    let item = unsafe { SendMessageW(tree, TVM_GETNEXTITEM, TVGN_CARET as usize, 0) };
    if item == 0 {
        return None;
    }
    let mut info = TVITEMW {
        mask: TVIF_PARAM,
        hItem: item as _,
        ..unsafe { std::mem::zeroed() }
    };
    unsafe {
        SendMessageW(tree, 0x1100 + 62, 0, &mut info as *mut _ as isize); // TVM_GETITEMW
    }
    row_machine(rows, info.lParam)
}

fn list_selected(list: HWND, rows: &[Row]) -> Option<&'static str> {
    let index = unsafe { SendMessageW(list, LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize) };
    if index < 0 {
        return None;
    }
    let mut item = LVITEMW {
        mask: LVIF_PARAM,
        iItem: index as i32,
        ..unsafe { std::mem::zeroed() }
    };
    unsafe {
        SendMessageW(list, LVM_GETITEMW, 0, &mut item as *mut _ as isize);
    }
    row_machine(rows, item.lParam)
}

fn row_machine(rows: &[Row], key: LPARAM) -> Option<&'static str> {
    rows.iter()
        .find(|row| row.key == key)
        .and_then(|row| row.machine_id)
}

fn image_list(fonts: &Fonts) -> isize {
    let size = fonts.glyph_px;
    let list = unsafe { ImageList_Create(size, size, ILC_COLOR32, 4, 1) };
    if list == 0 {
        return 0;
    }
    for glyph in ['\u{E80F}', '\u{E71B}', '\u{E7F4}', '\u{E8EC}'] {
        if let Some(bitmap) = glyph_bitmap(fonts, glyph) {
            unsafe {
                ImageList_Add(list, bitmap, null_mut());
                DeleteObject(bitmap);
            }
        }
    }
    list
}

fn glyph_bitmap(fonts: &Fonts, glyph: char) -> Option<HBITMAP> {
    let size = fonts.glyph_px;
    unsafe {
        let screen = GetDC(null_mut());
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, size, size);
        let old = SelectObject(dc, bitmap);
        let rect = RECT {
            left: 0,
            top: 0,
            right: size,
            bottom: size,
        };
        let brush = windows_sys::Win32::Graphics::Gdi::CreateSolidBrush(0x00F3_F3F3);
        FillRect(dc, &rect, brush);
        DeleteObject(brush);
        SelectObject(dc, fonts.glyph);
        SetBkMode(dc, TRANSPARENT as i32);
        windows_sys::Win32::Graphics::Gdi::SetTextColor(dc, 0x001A_1A1A);
        let mut text = [glyph as u16, 0];
        DrawTextW(
            dc,
            text.as_mut_ptr(),
            1,
            &rect as *const _ as *mut _,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS,
        );
        SelectObject(dc, old);
        DeleteDC(dc);
        ReleaseDC(null_mut(), screen);
        Some(bitmap)
    }
}

