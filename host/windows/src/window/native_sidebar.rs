//! Native Win32 tree for the Windows Machines sidebar.
//!
//! The contract keeps the machine rows, tag rows, and group headers. This
//! module shows them in a `SysTreeView32`, with the tree's own scrollbar,
//! selection, and expand buttons. A selection or a group toggle reaches the
//! presenter by the row's view id.

use exact_kernel::{NodeType, PropId, ViewId};
use exact_painted::Presenter;
use exact_runner::DataSource;
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, RECT},
    Graphics::Gdi::{
        CreateFontW, DeleteObject, CLEARTYPE_QUALITY, DEFAULT_CHARSET, FW_NORMAL, HFONT,
    },
    UI::{
        Controls::{
            HTREEITEM, NMHDR, NMTREEVIEWW, TVC_BYKEYBOARD, TVC_BYMOUSE, TVE_COLLAPSE, TVE_EXPAND,
            TVGN_CARET, TVGN_CHILD, TVGN_NEXT, TVGN_PARENT, TVIF_CHILDREN, TVIF_HANDLE, TVIF_PARAM,
            TVIF_TEXT, TVINSERTSTRUCTW, TVITEMW, TVI_LAST, TVI_ROOT, TVM_DELETEITEM, TVM_EXPAND,
            TVM_GETITEMW, TVM_GETNEXTITEM, TVM_INSERTITEMW, TVM_SELECTITEM, TVM_SETBKCOLOR,
            TVM_SETITEMHEIGHT, TVM_SETTEXTCOLOR, TVN_ITEMEXPANDINGW, TVN_SELCHANGEDW,
            TVS_FULLROWSELECT, TVS_HASBUTTONS, TVS_NOHSCROLL, TVS_SHOWSELALWAYS,
        },
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetClientRect, MoveWindow, SendMessageW, ShowWindow,
            SW_HIDE, SW_SHOW, WM_SETFONT, WS_CHILD, WS_CLIPSIBLINGS, WS_TABSTOP, WS_VISIBLE,
        },
    },
};

const TREE_ID: isize = 0xE803;

thread_local! {
    static QUEUE: RefCell<Vec<ViewId>> = const { RefCell::new(Vec::new()) };
    static SYNCING: Cell<bool> = const { Cell::new(false) };
    static STATE: RefCell<Sidebar> = const { RefCell::new(Sidebar::empty()) };
}

struct Sidebar {
    parent: HWND,
    tree: HWND,
    font: HFONT,
    font_px: i32,
    signature: String,
    dark: bool,
    groups: Vec<ViewId>,
    caret: ViewId,
}

impl Sidebar {
    const fn empty() -> Self {
        Self {
            parent: null_mut(),
            tree: null_mut(),
            font: null_mut(),
            font_px: 0,
            signature: String::new(),
            dark: false,
            groups: Vec::new(),
            caret: 0,
        }
    }
}

struct Row {
    id: ViewId,
    label: String,
    group: bool,
    machine: bool,
    open: bool,
    selected: bool,
}

/// Remember the app window that owns the tree.
pub(super) fn install(parent: isize) {
    STATE.with(|state| state.borrow_mut().parent = parent as HWND);
}

/// Place the tree on the sidebar scrollport and refresh its rows.
pub(super) fn sync<D: DataSource>(presenter: &mut Presenter<D>, scale: f64, dark: bool) {
    let Some((scroll, rect)) = scrollport(presenter) else {
        STATE.with(|state| hide(state.borrow().tree));
        return;
    };
    let rows = collect(presenter, scroll);
    let groups = rows
        .iter()
        .filter(|row| row.group)
        .map(|row| row.id)
        .collect::<Vec<_>>();
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.parent.is_null() {
            return;
        }
        ensure_font(&mut state, scale);
        SYNCING.set(true);
        if state.tree.is_null() {
            state.tree = unsafe { create_tree(state.parent, state.font) };
        }
        if state.tree.is_null() {
            SYNCING.set(false);
            return;
        }
        if !place(state.parent, state.tree, rect, scale) {
            hide(state.tree);
            SYNCING.set(false);
            return;
        }
        state.groups = groups;
        paint_theme(&mut state, dark, scale);
        let signature = signature(&rows);
        if signature != state.signature {
            rebuild(state.tree, &rows);
            state.signature = signature;
        } else {
            expand_contract(state.tree, &rows);
        }
        select_caret(state.tree, &rows, state.caret);
        unsafe { ShowWindow(state.tree, SW_SHOW) };
        SYNCING.set(false);
    });
}

/// Press the contract row named by a queued tree selection or group toggle.
pub(super) fn apply<D: DataSource>(presenter: &mut Presenter<D>) -> bool {
    let ids = QUEUE.with(|queue| queue.borrow_mut().drain(..).collect::<Vec<_>>());
    if ids.is_empty() {
        return false;
    }
    let mut changed = false;
    for id in ids {
        if presenter.host().kernel().node(id).is_some() {
            let _ = presenter.tap(id);
            changed = true;
        }
    }
    changed
}

/// Hear tree notifications from the app window.
pub(super) fn notify(lparam: LPARAM) -> bool {
    if SYNCING.get() || lparam == 0 {
        return false;
    }
    let header = unsafe { &*(lparam as *const NMHDR) };
    let tree = STATE.with(|state| {
        state
            .try_borrow()
            .map(|state| state.tree)
            .unwrap_or(null_mut())
    });
    if tree.is_null() || header.hwndFrom != tree {
        return false;
    }
    if header.code == TVN_SELCHANGEDW {
        let notice = unsafe { &*(lparam as *const NMTREEVIEWW) };
        if notice.action != TVC_BYMOUSE && notice.action != TVC_BYKEYBOARD {
            return true;
        }
        if let Some(id) = item_view(tree, notice.itemNew.hItem) {
            if !is_group(id) {
                STATE.with(|state| {
                    if let Ok(mut state) = state.try_borrow_mut() {
                        state.caret = id;
                    }
                });
                QUEUE.with(|queue| queue.borrow_mut().push(id));
                wake();
            }
        }
        return true;
    }
    if header.code == TVN_ITEMEXPANDINGW {
        let notice = unsafe { &*(lparam as *const NMTREEVIEWW) };
        if notice.action != TVC_BYMOUSE && notice.action != TVC_BYKEYBOARD {
            return true;
        }
        if let Some(id) = item_view(tree, notice.itemNew.hItem) {
            QUEUE.with(|queue| queue.borrow_mut().push(id));
            wake();
        }
        return true;
    }
    false
}

fn scrollport<D: DataSource>(
    presenter: &mut Presenter<D>,
) -> Option<(ViewId, (f32, f32, f32, f32))> {
    let keys = presenter
        .host()
        .kernel()
        .find_by_test_id("wawona-windows-sidebar-scroll");
    let key = *keys.first()?;
    let id = presenter.host().kernel().node_by_key(key)?.id;
    let rect = presenter.rect_of(id)?;
    (rect.2 > 8. && rect.3 > 8.).then_some((id, rect))
}

fn collect<D: DataSource>(presenter: &Presenter<D>, scroll: ViewId) -> Vec<Row> {
    let mut rows = Vec::new();
    let Ok(nodes) = presenter.host().kernel().rows(Some(scroll)) else {
        return rows;
    };
    for node_row in nodes {
        let Some(node) = presenter.host().kernel().node(node_row.id) else {
            continue;
        };
        let Some(test_id) = node.props.str(PropId::TestId) else {
            continue;
        };
        if test_id == "machines-empty-search" {
            rows.push(Row {
                id: node.id,
                label: "No match.".into(),
                group: false,
                machine: false,
                open: false,
                selected: false,
            });
            continue;
        }
        let group = test_id.starts_with("section-");
        let machine = test_id.starts_with("wwn.machines.row.");
        let tag = test_id == "tag-all" || test_id.starts_with("tag-");
        if !group && !machine && !tag {
            continue;
        }
        let label = row_label(presenter, node.id, test_id);
        rows.push(Row {
            id: node.id,
            label,
            group,
            machine,
            open: node.props.bool(PropId::AccessibilityExpanded) == Some(true),
            selected: node.props.bool(PropId::AccessibilitySelected) == Some(true),
        });
    }
    rows
}

fn row_label<D: DataSource>(presenter: &Presenter<D>, id: ViewId, test_id: &str) -> String {
    let Some(node) = presenter.host().kernel().node(id) else {
        return test_id.to_string();
    };
    if let Some(label) = node.props.str(PropId::AccessibilityLabel) {
        return label.to_string();
    }
    test_id.to_string()
}

fn subtitle<D: DataSource>(presenter: &Presenter<D>, id: ViewId) -> Option<String> {
    let mut texts = Vec::new();
    gather_text(presenter, id, &mut texts);
    texts.into_iter().nth(1)
}

fn gather_text<D: DataSource>(presenter: &Presenter<D>, id: ViewId, out: &mut Vec<String>) {
    let Some(node) = presenter.host().kernel().node(id) else {
        return;
    };
    if node.node_type == NodeType::Text {
        if let Some(text) = node.props.str(PropId::Text) {
            if !text.is_empty() {
                out.push(text.to_string());
            }
        }
    }
    for child in node.children() {
        gather_text(presenter, child, out);
    }
}

fn signature(rows: &[Row]) -> String {
    let mut out = String::new();
    for row in rows {
        out.push_str(&row.id.to_string());
        out.push('|');
        out.push_str(&row.label);
        out.push('|');
        out.push(if row.open { '1' } else { '0' });
        out.push(if row.selected { '1' } else { '0' });
        out.push('\n');
    }
    out
}

fn rebuild(tree: HWND, rows: &[Row]) {
    unsafe {
        SendMessageW(tree, TVM_DELETEITEM, 0, TVI_ROOT as LPARAM);
    }
    let mut parent = TVI_ROOT;
    let mut groups = Vec::new();
    for row in rows {
        let into = if row.group { TVI_ROOT } else { parent };
        let item = insert(tree, into, row);
        if row.group {
            parent = item;
            groups.push((item, row.open));
        }
    }
    for (item, open) in groups {
        let action = if open { TVE_EXPAND } else { TVE_COLLAPSE };
        unsafe { SendMessageW(tree, TVM_EXPAND, action as usize, item as LPARAM) };
    }
}

fn expand_contract(tree: HWND, rows: &[Row]) {
    for row in rows.iter().filter(|row| row.group) {
        let Some(item) = find_item(tree, row.id) else {
            continue;
        };
        let action = if row.open { TVE_EXPAND } else { TVE_COLLAPSE };
        unsafe { SendMessageW(tree, TVM_EXPAND, action as usize, item as LPARAM) };
    }
}

fn select_caret(tree: HWND, rows: &[Row], caret: ViewId) {
    let chosen = rows
        .iter()
        .find(|row| row.id == caret && !row.group)
        .or_else(|| rows.iter().find(|row| row.selected && row.machine))
        .or_else(|| rows.iter().find(|row| row.selected && !row.group));
    let Some(selected) = chosen else {
        return;
    };
    if let Some(item) = find_item(tree, selected.id) {
        unsafe { SendMessageW(tree, TVM_SELECTITEM, TVGN_CARET as usize, item as LPARAM) };
    }
}

fn insert(tree: HWND, parent: HTREEITEM, row: &Row) -> HTREEITEM {
    let mut text = wide(&row.label);
    let item = TVITEMW {
        mask: TVIF_TEXT | TVIF_PARAM | TVIF_CHILDREN,
        pszText: text.as_mut_ptr(),
        cChildren: if row.group { 1 } else { 0 },
        lParam: row.id as LPARAM,
        ..TVITEMW::default()
    };
    let insert = TVINSERTSTRUCTW {
        hParent: parent,
        hInsertAfter: TVI_LAST,
        Anonymous: windows_sys::Win32::UI::Controls::TVINSERTSTRUCTW_0 { item },
    };
    unsafe { SendMessageW(tree, TVM_INSERTITEMW, 0, &insert as *const _ as LPARAM) as HTREEITEM }
}

fn find_item(tree: HWND, id: ViewId) -> Option<HTREEITEM> {
    let mut item =
        unsafe { SendMessageW(tree, TVM_GETNEXTITEM, 0, TVI_ROOT as LPARAM) as HTREEITEM };
    while item != 0 {
        if item_view(tree, item) == Some(id) {
            return Some(item);
        }
        let child = unsafe {
            SendMessageW(tree, TVM_GETNEXTITEM, TVGN_CHILD as usize, item as LPARAM) as HTREEITEM
        };
        if child != 0 {
            item = child;
            continue;
        }
        let mut next =
            unsafe { SendMessageW(tree, TVM_GETNEXTITEM, 1, item as LPARAM) as HTREEITEM };
        let mut current = item;
        while next == 0 && current != 0 {
            current = unsafe {
                SendMessageW(
                    tree,
                    TVM_GETNEXTITEM,
                    TVGN_PARENT as usize,
                    current as LPARAM,
                ) as HTREEITEM
            };
            if current != 0 {
                next = unsafe {
                    SendMessageW(tree, TVM_GETNEXTITEM, TVGN_NEXT as usize, current as LPARAM)
                        as HTREEITEM
                };
            }
        }
        item = next;
    }
    None
}

fn item_view(tree: HWND, item: HTREEITEM) -> Option<ViewId> {
    if item == 0 {
        return None;
    }
    let mut info = TVITEMW {
        mask: TVIF_PARAM | TVIF_HANDLE,
        hItem: item,
        ..TVITEMW::default()
    };
    let ok = unsafe { SendMessageW(tree, TVM_GETITEMW, 0, &mut info as *mut _ as LPARAM) };
    (ok != 0 && info.lParam != 0).then_some(info.lParam as ViewId)
}

fn is_group(id: ViewId) -> bool {
    STATE.with(|state| {
        state
            .try_borrow()
            .map(|state| state.groups.contains(&id))
            .unwrap_or(false)
    })
}

fn paint_theme(state: &mut Sidebar, dark: bool, scale: f64) {
    if state.tree.is_null() {
        return;
    }
    let (back, text) = colors(dark);
    unsafe {
        SendMessageW(state.tree, TVM_SETBKCOLOR, 0, back as LPARAM);
        SendMessageW(state.tree, TVM_SETTEXTCOLOR, 0, text as LPARAM);
        SendMessageW(state.tree, WM_SETFONT, state.font as usize, 1);
        SendMessageW(
            state.tree,
            TVM_SETITEMHEIGHT,
            (22.0 * scale).round().max(18.) as usize,
            0,
        );
    }
    state.dark = dark;
}

fn colors(dark: bool) -> (u32, u32) {
    if crate::appearance::contrast().is_some() {
        unsafe {
            (
                windows_sys::Win32::Graphics::Gdi::GetSysColor(
                    windows_sys::Win32::Graphics::Gdi::COLOR_WINDOW,
                ),
                windows_sys::Win32::Graphics::Gdi::GetSysColor(
                    windows_sys::Win32::Graphics::Gdi::COLOR_WINDOWTEXT,
                ),
            )
        }
    } else if dark {
        (0x0020_2020, 0x00F0_F0F0)
    } else {
        (0x00FF_FFFF, 0x0000_0000)
    }
}

fn ensure_font(state: &mut Sidebar, scale: f64) {
    let px = (14.0 * scale).round() as i32;
    if !state.font.is_null() && state.font_px == px {
        return;
    }
    if !state.font.is_null() {
        unsafe { DeleteObject(state.font) };
    }
    state.font = unsafe {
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
            wide("Segoe UI").as_ptr(),
        )
    };
    state.font_px = px;
}

fn place(parent: HWND, hwnd: HWND, rect: (f32, f32, f32, f32), scale: f64) -> bool {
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

unsafe fn create_tree(parent: HWND, font: HFONT) -> HWND {
    let hwnd = CreateWindowExW(
        0,
        windows_sys::w!("SysTreeView32"),
        windows_sys::w!("Machines"),
        WS_CHILD
            | WS_VISIBLE
            | WS_TABSTOP
            | WS_CLIPSIBLINGS
            | TVS_HASBUTTONS
            | TVS_SHOWSELALWAYS
            | TVS_FULLROWSELECT
            | TVS_NOHSCROLL,
        0,
        0,
        0,
        0,
        parent,
        TREE_ID as _,
        null_mut(),
        null(),
    );
    if !hwnd.is_null() {
        SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
    }
    hwnd
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

fn wake() {
    super::native_controls::wake_sidebar();
}

/// Drop the tree with the app window.
pub(super) fn destroy() {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        if !state.tree.is_null() {
            unsafe { DestroyWindow(state.tree) };
        }
        if !state.font.is_null() {
            unsafe { DeleteObject(state.font) };
        }
        *state = Sidebar::empty();
    });
}
