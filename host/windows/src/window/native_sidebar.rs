//! Native Win32 tree for the Windows Machines sidebar.
//!
//! The contract keeps the machine rows, tag rows, and group headers. This
//! module shows them in a `SysTreeView32`. Row identity stays in the item
//! `lParam`. A selection change updates item text and state in place.

use super::native_sidebar_draw::{self, Images};
use exact_kernel::{NodeType, PropId, ViewId};
use exact_painted::Presenter;
use exact_runner::DataSource;
use std::{
    cell::{Cell, RefCell},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT},
    Graphics::Gdi::RedrawWindow,
    UI::{
        Controls::{
            HTREEITEM, NMHDR, NMTREEVIEWW, TVC_BYKEYBOARD, TVC_BYMOUSE, TVE_COLLAPSE, TVE_EXPAND,
            TVGN_CARET, TVGN_CHILD, TVGN_FIRSTVISIBLE, TVGN_NEXT, TVGN_PARENT, TVIF_CHILDREN,
            TVIF_HANDLE, TVIF_IMAGE, TVIF_PARAM, TVIF_SELECTEDIMAGE, TVIF_STATE, TVIF_TEXT,
            TVINSERTSTRUCTW, TVIS_EXPANDED, TVITEMW, TVI_LAST, TVI_ROOT, TVM_DELETEITEM,
            TVM_EXPAND, TVM_GETITEMW, TVM_GETNEXTITEM, TVM_INSERTITEMW, TVM_SELECTITEM,
            TVM_SETBKCOLOR, TVM_SETEXTENDEDSTYLE, TVM_SETIMAGELIST, TVM_SETITEMHEIGHT,
            TVM_SETITEMW, TVM_SETTEXTCOLOR, TVN_ITEMEXPANDEDW, TVN_SELCHANGEDW, TVSIL_NORMAL,
            TVS_EX_DOUBLEBUFFER, TVS_FULLROWSELECT, TVS_INFOTIP, TVS_NOHSCROLL,
            TVS_SHOWSELALWAYS,
        },
        Input::KeyboardAndMouse::{VK_LEFT, VK_RIGHT},
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, GetClientRect, MoveWindow, SendMessageW, ShowWindow,
            SW_HIDE, SW_SHOW, WM_KEYDOWN, WS_CHILD, WS_CLIPSIBLINGS, WS_TABSTOP, WS_VISIBLE,
        },
    },
};

const TREE_ID: isize = 0xE803;
const TVM_GETTOOLTIPS: u32 = 0x1100 + 25;
const TTM_SETMAXTIPWIDTH: u32 = 0x0418;
const TIP_MAX_WIDTH: isize = 360;

thread_local! {
    static QUEUE: RefCell<Vec<ViewId>> = const { RefCell::new(Vec::new()) };
    static SYNCING: Cell<bool> = const { Cell::new(false) };
    static STATE: RefCell<Sidebar> = const { RefCell::new(Sidebar::empty()) };
    static PAINT: RefCell<PaintState> = const { RefCell::new(PaintState::empty()) };
}

struct PaintState {
    tree: HWND,
    rows: Vec<PaintRow>,
    images: Images,
    dark: bool,
}

impl PaintState {
    const fn empty() -> Self {
        Self {
            tree: null_mut(),
            rows: Vec::new(),
            images: Images::empty(),
            dark: false,
        }
    }
}

/// One painted tree row. The draw module reads this by view id.
#[derive(Clone)]
pub(super) struct PaintRow {
    pub id: ViewId,
    pub title: String,
    pub subtitle: String,
    pub group: bool,
    pub machine: bool,
    pub open: bool,
    pub running: bool,
    pub icon: i32,
    pub tag_color: u32,
}

struct Sidebar {
    parent: HWND,
    tree: HWND,
    images: Images,
    signature: String,
    dark: bool,
    groups: Vec<ViewId>,
    rows: Vec<PaintRow>,
    caret: ViewId,
    machine: ViewId,
    held: ViewId,
    held_title: String,
}

impl Sidebar {
    const fn empty() -> Self {
        Self {
            parent: null_mut(),
            tree: null_mut(),
            images: Images::empty(),
            signature: String::new(),
            dark: false,
            groups: Vec::new(),
            rows: Vec::new(),
            caret: 0,
            machine: 0,
            held: 0,
            held_title: String::new(),
        }
    }
}

struct Row {
    id: ViewId,
    title: String,
    subtitle: String,
    group: bool,
    machine: bool,
    open: bool,
    selected: bool,
    running: bool,
    icon: i32,
    tag_color: u32,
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
    let machine = rows
        .iter()
        .find(|row| row.machine && row.selected)
        .map(|row| row.id)
        .unwrap_or(0);
    let tree = STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.parent.is_null() {
            return null_mut();
        }
        native_sidebar_draw::ensure(&mut state.images, scale);
        SYNCING.set(true);
        if state.tree.is_null() {
            state.tree = unsafe { create_tree(state.parent) };
            if !state.tree.is_null() {
                unsafe {
                    SetWindowSubclass(state.tree, Some(tree_keys), 1, 0);
                    SendMessageW(
                        state.tree,
                        TVM_SETEXTENDEDSTYLE,
                        TVS_EX_DOUBLEBUFFER as usize,
                        TVS_EX_DOUBLEBUFFER as LPARAM,
                    );
                    widen_tip(state.tree);
                }
            }
            if !state.tree.is_null() && state.images.list != 0 {
                unsafe {
                    SendMessageW(
                        state.tree,
                        TVM_SETIMAGELIST,
                        TVSIL_NORMAL as usize,
                        state.images.list as LPARAM,
                    )
                };
            }
        }
        if state.tree.is_null() {
            SYNCING.set(false);
            return null_mut();
        }
        if !place(state.parent, state.tree, rect, scale) {
            hide(state.tree);
            SYNCING.set(false);
            return null_mut();
        }
        state.groups = groups;
        state.rows = rows.iter().map(paint_row).collect();
        state.dark = dark;
        let (back, text) = native_sidebar_draw::colors(dark);
        unsafe {
            SendMessageW(state.tree, TVM_SETBKCOLOR, 0, back as LPARAM);
            SendMessageW(state.tree, TVM_SETTEXTCOLOR, 0, text as LPARAM);
            SendMessageW(
                state.tree,
                TVM_SETITEMHEIGHT,
                (40.0 * scale).round().max(32.) as usize,
                0,
            )
        };
        let signature = signature(&rows);
        let rebuilt = signature != state.signature;
        if rebuilt {
            let first = first_visible(state.tree);
            rebuild(state.tree, &rows);
            state.signature = signature;
            restore_visible(state.tree, first);
        }
        apply_open(state.tree, &rows);
        let caret_alive = state.caret != 0 && find_item(state.tree, state.caret).is_some();
        let tag_caret =
            caret_alive && !state.groups.contains(&state.caret) && state.caret != machine;
        if machine != 0 && machine != state.machine && find_item(state.tree, machine).is_some() {
            state.caret = machine;
            select_id(state.tree, machine);
        } else if state.caret != 0 && state.groups.contains(&state.caret) && machine != 0 {
            if let Some(item) = find_item(state.tree, state.caret) {
                if item_expanded(state.tree, item) && find_item(state.tree, machine).is_some() {
                    state.caret = machine;
                    select_id(state.tree, machine);
                }
            }
        } else if tag_caret {
            if rebuilt {
                select_id(state.tree, state.caret);
            }
        } else if state.caret != 0 && state.groups.contains(&state.caret) {
            if rebuilt {
                select_id(state.tree, state.caret);
            }
        } else if machine != 0
            && find_item(state.tree, machine).is_some()
            && machine_shown(state.tree, &rows, machine)
        {
            state.caret = machine;
            select_id(state.tree, machine);
        } else if rebuilt && caret_alive {
            select_id(state.tree, state.caret);
        }
        let held_now = rows
            .iter()
            .find(|row| row.machine && row.title == state.held_title)
            .map(|row| row.id);
        if state.held_title.is_empty() && machine != 0 {
            if let Some(row) = rows.iter().find(|row| row.id == machine) {
                state.held = machine;
                state.held_title = row.title.clone();
            }
        } else if let Some(held) = held_now {
            if machine != held {
                QUEUE.with(|queue| queue.borrow_mut().push(held));
                wake();
            }
            state.held = held;
        }
        state.machine = machine;
        PAINT.with(|paint| {
            *paint.borrow_mut() = PaintState {
                tree: state.tree,
                rows: state.rows.clone(),
                images: state.images,
                dark: state.dark,
            };
        });
        let tree = state.tree;
        unsafe {
            ShowWindow(tree, SW_SHOW);
            widen_tip(tree);
        }
        tree
    });
    // Paint after the sidebar borrow ends. Custom draw reads PAINT, so a
    // RedrawWindow during sync can still draw the rows.
    if !tree.is_null() {
        unsafe {
            // RDW_INVALIDATE | RDW_UPDATENOW | RDW_ALLCHILDREN.
            RedrawWindow(tree, null(), null_mut(), 0x0001 | 0x0100 | 0x0080);
        }
    }
    SYNCING.set(false);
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
pub(super) fn notify(lparam: LPARAM) -> Option<LRESULT> {
    if lparam == 0 {
        return None;
    }
    let header = unsafe { &*(lparam as *const NMHDR) };
    let tree = PAINT.with(|paint| paint.borrow().tree);
    if tree.is_null() || header.hwndFrom != tree {
        return None;
    }
    let drawn = PAINT.with(|paint| {
        let paint = paint.borrow();
        native_sidebar_draw::notify(lparam, &paint.rows, &paint.images, paint.dark)
    });
    if drawn.is_some() {
        return drawn;
    }
    if SYNCING.get() {
        return Some(0);
    }
    if header.code == TVN_SELCHANGEDW {
        let notice = unsafe { &*(lparam as *const NMTREEVIEWW) };
        if notice.action == TVC_BYMOUSE || notice.action == TVC_BYKEYBOARD {
            if let Some(id) = item_view(tree, notice.itemNew.hItem) {
                if !is_group(id) {
                    STATE.with(|state| {
                        if let Ok(mut state) = state.try_borrow_mut() {
                            state.caret = id;
                            let machine_row = state
                                .rows
                                .iter()
                                .find(|row| row.id == id && row.machine)
                                .map(|row| row.title.clone());
                            let held_visible = state.held_title.is_empty()
                                || state
                                    .rows
                                    .iter()
                                    .any(|row| row.machine && row.title == state.held_title);
                            if let Some(title) = machine_row {
                                if held_visible {
                                    state.held = id;
                                    state.held_title = title;
                                }
                            }
                        }
                    });
                    QUEUE.with(|queue| queue.borrow_mut().push(id));
                    wake();
                }
            }
        }
        return Some(0);
    }
    if header.code == windows_sys::Win32::UI::Controls::NM_CLICK {
        let item = unsafe { SendMessageW(tree, TVM_GETNEXTITEM, TVGN_CARET as usize, 0) } as HTREEITEM;
        if let Some(id) = item_view(tree, item) {
            if is_group(id) {
                QUEUE.with(|queue| queue.borrow_mut().push(id));
                wake();
            }
        }
        return Some(0);
    }
    if header.code == TVN_ITEMEXPANDEDW {
        let notice = unsafe { &*(lparam as *const NMTREEVIEWW) };
        if notice.action == TVC_BYMOUSE || notice.action == TVC_BYKEYBOARD {
            if let Some(id) = item_view(tree, notice.itemNew.hItem) {
                QUEUE.with(|queue| queue.borrow_mut().push(id));
                wake();
            }
        }
        return Some(0);
    }
    None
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
    let mut ids = Vec::new();
    gather_ids(presenter, scroll, &mut ids);
    for id in ids {
        let Some(node) = presenter.host().kernel().node(id) else {
            continue;
        };
        let Some(test_id) = node.props.str(PropId::TestId) else {
            continue;
        };
        if test_id == "machines-empty-search" {
            rows.push(Row {
                id: node.id,
                title: "No match.".into(),
                subtitle: String::new(),
                group: false,
                machine: false,
                open: false,
                selected: false,
                running: false,
                icon: 0,
                tag_color: 0,
            });
            continue;
        }
        let group = test_id.starts_with("section-");
        let machine = test_id.starts_with("wwn.machines.row.");
        let tag = test_id == "tag-all" || test_id.starts_with("tag-");
        if !group && !machine && !tag {
            continue;
        }
        let texts = texts_of(presenter, node.id);
        let subtitle = if machine {
            texts.last().cloned().unwrap_or_default()
        } else {
            String::new()
        };
        let title = if machine && texts.len() >= 2 {
            texts[..texts.len() - 1].concat()
        } else if machine {
            texts
                .first()
                .cloned()
                .unwrap_or_else(|| row_label(presenter, node.id, test_id))
        } else {
            row_label(presenter, node.id, test_id)
        };
        let icon = icon_of(presenter, node.id, &subtitle);
        let (tag_name, running) = marks_of(presenter, node.id);
        let tag_color = if tag {
            color_for_tag(&title)
        } else if machine {
            color_for_tag(&tag_name)
        } else {
            0
        };
        rows.push(Row {
            id: node.id,
            title,
            subtitle,
            group,
            machine,
            open: node.props.bool(PropId::AccessibilityExpanded) == Some(true),
            selected: node.props.bool(PropId::AccessibilitySelected) == Some(true),
            running,
            icon,
            tag_color,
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

fn row_label<D: DataSource>(presenter: &Presenter<D>, id: ViewId, test_id: &str) -> String {
    let Some(node) = presenter.host().kernel().node(id) else {
        return test_id.to_string();
    };
    if let Some(label) = node.props.str(PropId::AccessibilityLabel) {
        return label.to_string();
    }
    test_id.to_string()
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

fn icon_of<D: DataSource>(presenter: &Presenter<D>, id: ViewId, subtitle: &str) -> i32 {
    if let Some(symbol) = image_of(presenter, id) {
        return match symbol.as_str() {
            "symbol:link" => 1,
            "symbol:layers" | "symbol:package" => 2,
            "symbol:home" => 0,
            _ => 3,
        };
    }
    if subtitle.starts_with("SSH") {
        1
    } else if subtitle.contains("Virtual") {
        2
    } else {
        0
    }
}

fn image_of<D: DataSource>(presenter: &Presenter<D>, id: ViewId) -> Option<String> {
    let node = presenter.host().kernel().node(id)?;
    if let Some(src) = node.props.str(PropId::ImageSource) {
        return Some(src.to_string());
    }
    for child in node.children() {
        if let Some(src) = image_of(presenter, child) {
            return Some(src);
        }
    }
    None
}

fn marks_of<D: DataSource>(presenter: &Presenter<D>, id: ViewId) -> (String, bool) {
    let mut tag = String::new();
    let mut running = false;
    gather_marks(presenter, id, &mut tag, &mut running);
    (tag, running)
}

fn gather_marks<D: DataSource>(
    presenter: &Presenter<D>,
    id: ViewId,
    tag: &mut String,
    running: &mut bool,
) {
    let Some(node) = presenter.host().kernel().node(id) else {
        return;
    };
    if let Some(label) = node.props.str(PropId::AccessibilityLabel) {
        if label == "Running" {
            *running = true;
        } else if tag.is_empty() && label != "Running" {
            // Machine row labels are the machine name. Tag marks use the tag name.
        }
    }
    if node.props.str(PropId::TestId).is_none() {
        if let Some(label) = node.props.str(PropId::AccessibilityLabel) {
            if label != "Running" {
                *tag = label.to_string();
            }
        }
    }
    for child in node.children() {
        gather_marks(presenter, child, tag, running);
    }
}

fn color_for_tag(name: &str) -> u32 {
    match name {
        "Work" => 0x00FF_7A00,
        "Personal" => 0x0059_C734,
        "Production" => 0x0030_3BFF,
        "" => 0,
        _ => 0x0093_8E8E,
    }
}

fn paint_row(row: &Row) -> PaintRow {
    PaintRow {
        id: row.id,
        title: row.title.clone(),
        subtitle: row.subtitle.clone(),
        group: row.group,
        machine: row.machine,
        open: row.open,
        running: row.running,
        icon: row.icon,
        tag_color: row.tag_color,
    }
}

fn signature(rows: &[Row]) -> String {
    let mut out = String::new();
    for row in rows {
        out.push_str(&row.id.to_string());
        out.push('|');
        out.push_str(&row.title);
        out.push('|');
        out.push_str(&row.subtitle);
        out.push('|');
        out.push_str(&row.icon.to_string());
        out.push('\n');
    }
    out
}

fn rebuild(tree: HWND, rows: &[Row]) {
    unsafe {
        SendMessageW(tree, TVM_DELETEITEM, 0, TVI_ROOT as LPARAM);
    }
    let mut parent = TVI_ROOT;
    for row in rows {
        let into = if row.group { TVI_ROOT } else { parent };
        let item = insert(tree, into, row);
        if row.group {
            parent = item;
        }
    }
}

fn apply_open(tree: HWND, rows: &[Row]) {
    for row in rows.iter().filter(|row| row.group) {
        let Some(item) = find_item(tree, row.id) else {
            continue;
        };
        let action = if row.open { TVE_EXPAND } else { TVE_COLLAPSE };
        unsafe { SendMessageW(tree, TVM_EXPAND, action as usize, item as LPARAM) };
    }
}

fn machine_shown(tree: HWND, rows: &[Row], machine: ViewId) -> bool {
    let mut group = 0;
    for row in rows {
        if row.group {
            group = row.id;
        }
        if row.id == machine {
            let Some(item) = find_item(tree, group) else {
                return true;
            };
            return item_expanded(tree, item);
        }
    }
    true
}

fn item_expanded(tree: HWND, item: HTREEITEM) -> bool {
    let mut info = TVITEMW {
        mask: TVIF_HANDLE | TVIF_STATE,
        stateMask: TVIS_EXPANDED,
        hItem: item,
        ..TVITEMW::default()
    };
    let ok = unsafe { SendMessageW(tree, TVM_GETITEMW, 0, &mut info as *mut _ as LPARAM) };
    ok != 0 && info.state & TVIS_EXPANDED != 0
}

fn select_id(tree: HWND, id: ViewId) {
    if let Some(item) = find_item(tree, id) {
        unsafe { SendMessageW(tree, TVM_SELECTITEM, TVGN_CARET as usize, item as LPARAM) };
    }
}

fn first_visible(tree: HWND) -> Option<ViewId> {
    let item =
        unsafe { SendMessageW(tree, TVM_GETNEXTITEM, TVGN_FIRSTVISIBLE as usize, 0) as HTREEITEM };
    item_view(tree, item)
}

fn restore_visible(tree: HWND, id: Option<ViewId>) {
    let Some(id) = id else {
        return;
    };
    if let Some(item) = find_item(tree, id) {
        unsafe {
            SendMessageW(
                tree,
                TVM_SELECTITEM,
                TVGN_FIRSTVISIBLE as usize,
                item as LPARAM,
            )
        };
    }
}

fn insert(tree: HWND, parent: HTREEITEM, row: &Row) -> HTREEITEM {
    let label = if row.subtitle.is_empty() {
        row.title.clone()
    } else {
        format!("{}, {}", row.title, row.subtitle)
    };
    let mut text = wide(&label);
    let item = TVITEMW {
        mask: TVIF_TEXT | TVIF_PARAM | TVIF_CHILDREN | TVIF_IMAGE | TVIF_SELECTEDIMAGE,
        pszText: text.as_mut_ptr(),
        cChildren: if row.group { 1 } else { 0 },
        iImage: if row.machine { row.icon } else { -1 },
        iSelectedImage: if row.machine { row.icon } else { -1 },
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
        mask: TVIF_PARAM | TVIF_HANDLE | TVIF_STATE,
        stateMask: TVIS_EXPANDED,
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

unsafe extern "system" fn tree_keys(
    hwnd: HWND,
    message: u32,
    wparam: usize,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    if message == windows_sys::Win32::UI::WindowsAndMessaging::WM_ERASEBKGND {
        let dark = STATE.with(|state| state.try_borrow().map(|state| state.dark).unwrap_or(false));
        let (back, _) = native_sidebar_draw::colors(dark);
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        unsafe {
            GetClientRect(hwnd, &mut rect);
            let brush = windows_sys::Win32::Graphics::Gdi::CreateSolidBrush(back);
            windows_sys::Win32::Graphics::Gdi::FillRect(wparam as _, &rect, brush);
            windows_sys::Win32::Graphics::Gdi::DeleteObject(brush);
        }
        return 1;
    }
    if message == WM_KEYDOWN && (wparam == VK_LEFT as usize || wparam == VK_RIGHT as usize) {
        let mut item = SendMessageW(hwnd, TVM_GETNEXTITEM, TVGN_CARET as usize, 0) as HTREEITEM;
        if item == 0 {
            item = SendMessageW(hwnd, TVM_GETNEXTITEM, 0, 0) as HTREEITEM;
        }
        let mut group_item = item;
        let mut id = item_view(hwnd, item);
        if id.is_some_and(|id| !is_group(id)) {
            group_item = SendMessageW(hwnd, TVM_GETNEXTITEM, TVGN_PARENT as usize, item as LPARAM)
                as HTREEITEM;
            id = item_view(hwnd, group_item);
        }
        if let Some(id) = id {
            if is_group(id) {
                let expanded = item_expanded(hwnd, group_item);
                let want = wparam == VK_RIGHT as usize;
                if expanded != want {
                    let action = if want { TVE_EXPAND } else { TVE_COLLAPSE };
                    SendMessageW(hwnd, TVM_EXPAND, action as usize, group_item as LPARAM);
                    SendMessageW(
                        hwnd,
                        TVM_SELECTITEM,
                        TVGN_CARET as usize,
                        group_item as LPARAM,
                    );
                    STATE.with(|state| {
                        if let Ok(mut state) = state.try_borrow_mut() {
                            state.caret = id;
                        }
                    });
                    windows_sys::Win32::Graphics::Gdi::InvalidateRect(hwnd, null(), 1);
                    QUEUE.with(|queue| queue.borrow_mut().push(id));
                    wake();
                    return 0;
                }
            }
        }
    }
    DefSubclassProc(hwnd, message, wparam, lparam)
}

unsafe fn create_tree(parent: HWND) -> HWND {
    CreateWindowExW(
        0,
        windows_sys::w!("SysTreeView32"),
        windows_sys::w!("Machines"),
        WS_CHILD
            | WS_VISIBLE
            | WS_TABSTOP
            | WS_CLIPSIBLINGS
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
        native_sidebar_draw::destroy(&mut state.images);
        *state = Sidebar::empty();
    });
    PAINT.with(|paint| *paint.borrow_mut() = PaintState::empty());
}

fn widen_tip(tree: HWND) {
    if tree.is_null() {
        return;
    }
    unsafe {
        let tip = SendMessageW(tree, TVM_GETTOOLTIPS, 0, 0) as HWND;
        if !tip.is_null() {
            SendMessageW(tip, TTM_SETMAXTIPWIDTH, 0, TIP_MAX_WIDTH);
        }
    }
}

#[allow(dead_code)]
fn unused_item_set() {
    let _ = (TVIF_STATE, TVM_SETITEMW);
}
