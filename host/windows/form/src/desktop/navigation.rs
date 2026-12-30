//! Stock Win32 single-selection listbox for admitted semantic option buttons.
use super::*;
use exact_windows_form::{ButtonId, NavigationIcon, NavigationList, NavigationRow};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Shell::{
    SHGetStockIconInfo, SHGSI_ICON, SHGSI_SMALLICON, SHSTOCKICONINFO, SIID_DESKTOPPC, SIID_SERVER,
};
use windows_core::PWSTR;

pub(super) struct NativeList {
    pub hwnd: HWND,
    pub id: ButtonId,
    pub area: Cell<RECT>,
    rows: RefCell<Vec<NavigationRow>>,
    displayed: Cell<u64>,
    installing: Cell<bool>,
    pending: Cell<Option<ButtonId>>,
    font: Cell<HFONT>,
    images: Cell<HIMAGELIST>,
    image_dpi: Cell<u32>,
    typography: Cell<Option<(u32, u32)>>,
}

impl NativeList {
    pub unsafe fn new(parent: HWND, face: &NavigationList) -> Result<Self> {
        InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_LISTVIEW_CLASSES,
        })
        .ok()?;
        let label: Vec<u16> = face.label.encode_utf16().chain([0]).collect();
        let hwnd = CreateWindowExW(
            Default::default(),
            WC_LISTVIEWW,
            windows_core::PCWSTR(label.as_ptr()),
            WS_CHILD
                | WS_BORDER
                | WS_TABSTOP
                | WINDOW_STYLE(
                    LVS_REPORT
                        | LVS_NOCOLUMNHEADER
                        | LVS_SINGLESEL
                        | LVS_SHOWSELALWAYS
                        | LVS_SHAREIMAGELISTS,
                ),
            0,
            0,
            0,
            0,
            Some(parent),
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )?;
        let list = Self {
            hwnd,
            id: face.id,
            area: Default::default(),
            rows: Default::default(),
            displayed: Default::default(),
            installing: Default::default(),
            pending: Default::default(),
            font: Default::default(),
            typography: Default::default(),
            images: Default::default(),
            image_dpi: Default::default(),
        };
        let _ = SetWindowTheme(hwnd, w!("Explorer"), None);
        list.send(
            LVM_SETEXTENDEDLISTVIEWSTYLE,
            0,
            (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_LABELTIP) as isize,
        );
        let col = LVCOLUMNW {
            mask: LVCF_TEXT,
            pszText: PWSTR(w!("").0.cast_mut()),
            ..Default::default()
        };
        if list.send(LVM_INSERTCOLUMNW, 0, &col as *const _ as isize) == -1 {
            DestroyWindow(hwnd)?;
            return Err(E_FAIL.into());
        }
        Ok(list)
    }

    unsafe fn send(&self, message: u32, w: usize, l: isize) -> isize {
        SendMessageW(self.hwnd, message, Some(WPARAM(w)), Some(LPARAM(l))).0
    }

    unsafe fn font(&self, view: Viewport) -> Result<()> {
        let key = (view.dpi, view.text_scale.to_bits());
        if self.typography.get() == Some(key) {
            return Ok(());
        }
        let mut metrics = NONCLIENTMETRICSW {
            cbSize: size_of::<NONCLIENTMETRICSW>() as u32,
            ..Default::default()
        };
        SystemParametersInfoForDpi(
            SPI_GETNONCLIENTMETRICS.0,
            metrics.cbSize,
            Some((&raw mut metrics).cast()),
            0,
            view.dpi,
        )?;
        let mut face = metrics.lfMessageFont;
        if view.text_scale > 1. {
            face.lfHeight = -(face
                .lfHeight
                .abs()
                .max((12. * view.scale() * view.text_scale).round() as i32));
        }
        let font = CreateFontIndirectW(&face);
        if font.is_invalid() {
            return Err(E_FAIL.into());
        }
        self.send(WM_SETFONT, font.0 as usize, 1);
        let old = self.font.replace(font);
        if !old.is_invalid() {
            let _ = DeleteObject(old.into());
        }
        self.typography.set(Some(key));
        Ok(())
    }

    unsafe fn images(&self, dpi: u32) -> Result<()> {
        if self.image_dpi.get() == dpi {
            return Ok(());
        }
        let size = GetSystemMetricsForDpi(SM_CXSMICON, dpi).max(16);
        let images = ImageList_Create(size, size, ILC_COLOR32 | ILC_MASK, 2, 0);
        if images == HIMAGELIST::default() {
            return Err(E_FAIL.into());
        }
        let init = (|| {
            for id in [SIID_DESKTOPPC, SIID_SERVER] {
                let mut info = SHSTOCKICONINFO {
                    cbSize: size_of::<SHSTOCKICONINFO>() as u32,
                    ..Default::default()
                };
                SHGetStockIconInfo(id, SHGSI_ICON | SHGSI_SMALLICON, &mut info)?;
                let index = ImageList_ReplaceIcon(images, -1, info.hIcon);
                let _ = DestroyIcon(info.hIcon);
                if index < 0 {
                    return Err(E_FAIL.into());
                }
            }
            Ok(())
        })();
        if let Err(error) = init {
            let _ = ImageList_Destroy(Some(images));
            return Err(error);
        }
        self.send(LVM_SETIMAGELIST, LVSIL_SMALL as usize, images.0 as isize);
        let old = self.images.replace(images);
        if old != HIMAGELIST::default() {
            let _ = ImageList_Destroy(Some(old));
        }
        self.image_dpi.set(dpi);
        Ok(())
    }

    pub unsafe fn install(
        &self,
        view: Viewport,
        face: &NavigationList,
        displayed: u64,
    ) -> Result<()> {
        self.installing.set(true);
        let result = (|| {
            self.font(view)?;
            let area = view.physical(face.area);
            if self.area.replace(area) != area {
                place(self.hwnd, area)?;
            }
            let mut client = RECT::default();
            GetClientRect(self.hwnd, &mut client)?;
            self.send(
                LVM_SETCOLUMNWIDTH,
                0,
                (client.right - GetSystemMetricsForDpi(SM_CXVSCROLL, view.dpi)).max(0) as isize,
            );
            let structure_changed = self
                .rows
                .borrow()
                .iter()
                .map(|r| (r.id, r.caption.as_str(), r.icon))
                .ne(face.rows.iter().map(|r| (r.id, r.caption.as_str(), r.icon)));
            if face.rows.iter().any(|row| row.icon.is_some()) {
                self.images(view.dpi)?;
            }
            if structure_changed {
                self.send(LVM_DELETEALLITEMS, 0, 0);
                for (index, row) in face.rows.iter().enumerate() {
                    let mut caption: Vec<u16> = row.caption.encode_utf16().chain([0]).collect();
                    let icon = match row.icon {
                        Some(NavigationIcon::Computer) => 0,
                        Some(NavigationIcon::NetworkComputer) => 1,
                        None => -2, // I_IMAGENONE
                    };
                    let item = LVITEMW {
                        mask: LVIF_TEXT | LVIF_IMAGE,
                        iItem: index as i32,
                        iImage: icon,
                        pszText: PWSTR(caption.as_mut_ptr()),
                        ..Default::default()
                    };
                    if self.send(LVM_INSERTITEMW, 0, &item as *const _ as isize) == -1 {
                        return Err(E_FAIL.into());
                    }
                }
            }
            // Contract-selected identity always wins, including when search hides it.
            // A geometry-only repaint must not clobber a selection already posted to the engine.
            if structure_changed || self.displayed.get() != displayed {
                let selected = face.rows.iter().position(|r| r.selected);
                let actual = self.send(LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize);
                if actual != selected.map_or(-1, |i| i as isize) {
                    let state_mask = LIST_VIEW_ITEM_STATE_FLAGS(LVIS_SELECTED.0 | LVIS_FOCUSED.0);
                    let clear = LVITEMW {
                        stateMask: state_mask,
                        ..Default::default()
                    };
                    self.send(LVM_SETITEMSTATE, usize::MAX, &clear as *const _ as isize);
                    if let Some(index) = selected {
                        let selected = LVITEMW {
                            state: state_mask,
                            stateMask: state_mask,
                            ..Default::default()
                        };
                        self.send(LVM_SETITEMSTATE, index, &selected as *const _ as isize);
                        self.send(LVM_ENSUREVISIBLE, index, 0);
                    }
                }
                *self.rows.borrow_mut() = face.rows.clone();
                self.displayed.set(displayed);
                self.pending.set(None);
            }
            Ok(())
        })();
        self.installing.set(false);
        result
    }

    unsafe fn selection(&self, window: &Window) -> Result<()> {
        if self.installing.get() {
            return Ok(());
        }
        let index = self.send(LVM_GETNEXTITEM, usize::MAX, LVNI_SELECTED as isize);
        let rows = self.rows.borrow();
        let Some(row) = usize::try_from(index).ok().and_then(|i| rows.get(i)) else {
            return Ok(());
        };
        let previous = self
            .pending
            .get()
            .or_else(|| rows.iter().find(|r| r.selected).map(|r| r.id));
        if previous != Some(row.id) {
            window.post(Event::Press {
                button: row.id,
                displayed: self.displayed.get(),
            })?;
            self.pending.set(Some(row.id));
        }
        Ok(())
    }
}

impl Drop for NativeList {
    fn drop(&mut self) {
        let font = self.font.get();
        if !font.is_invalid() {
            unsafe {
                let _ = DeleteObject(font.into());
            }
        }
        let images = self.images.get();
        if images != HIMAGELIST::default() {
            unsafe {
                // The control borrows our image list, never transfers ownership.
                self.send(LVM_SETIMAGELIST, LVSIL_SMALL as usize, 0);
                let _ = ImageList_Destroy(Some(images));
            }
        }
    }
}

impl Window {
    pub(super) unsafe fn navigation_message(&self, msg: u32, l: LPARAM) -> Result<bool> {
        if msg != WM_NOTIFY || l.0 == 0 {
            return Ok(false);
        }
        let header = &*(l.0 as *const NMHDR);
        let Some(list) = self
            .children()
            .navigation
            .iter()
            .find(|a| a.hwnd == header.hwndFrom)
            .cloned()
        else {
            return Ok(false);
        };
        if header.code == LVN_ITEMCHANGED {
            list.selection(self)?;
        } else if header.code == NM_SETFOCUS {
            self.last.set(list.hwnd);
            self.reveal()?;
        }
        Ok(true)
    }

    pub(super) unsafe fn navigation_key(&self, msg: &MSG) -> Result<bool> {
        if msg.message != WM_KEYDOWN
            || !self
                .children()
                .navigation
                .iter()
                .any(|a| a.hwnd == msg.hwnd)
        {
            return Ok(false);
        }
        if VIRTUAL_KEY(msg.wParam.0 as u16) == VK_TAB {
            self.tab(Some(msg.hwnd), GetKeyState(VK_SHIFT.0.into()) < 0)?;
            return Ok(true);
        }
        Ok(false)
    }
}
