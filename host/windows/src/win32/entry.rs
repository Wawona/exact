//! Keep the live draft on the window thread. Apply a replacement only
//! with its presented field and the draft revision its action saw.
use super::{Display, Message, Port};
use crate::field::{Control, Face, FieldHost, LIMIT};
use exact_windows_editor::{
    tsf::{Contrast, Line},
    Edit, Field,
};
use windows::{
    core::{w, Error, Result},
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::GetDpiForWindow, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

const INSTALL: u32 = WM_APP + 5;

struct Placement {
    faces: [Option<Face>; LIMIT],
    mounted: Option<Vec<Face>>,
    version: u64,
    focused: Option<u32>,
    height: i32,
    #[cfg(feature = "range-text")]
    replacement: Option<(Field, u64, Box<display::TextReplacement>)>,
}

#[derive(Default)]
pub(crate) struct Pending {
    last: Option<(u64, Option<u32>, [Option<(u32, u32)>; LIMIT])>,
    next: Option<Placement>,
    mounted_last: Option<((u64, Option<u32>), Vec<crate::field::FieldId>)>,
}

pub(super) fn publish<C: crate::Sources>(
    handle: usize,
    display: &mut Display<C>,
) -> std::result::Result<(), String> {
    if C::FIELDS == crate::field::Configuration::Mounted {
        return publish_mounted(handle, display);
    }
    let size = display.view.shown;
    let grid = display::frame::Grid::new(display.host.size(), size);
    let mut faces: [Option<Face>; LIMIT] = Default::default();
    let mut version = 0;
    for (i, slot) in faces.iter_mut().take(C::INPUTS).enumerate() {
        let (mut face, shown) = display
            .input_face_at(i)
            .ok_or("the native input must remain in the display")?;
        face.area = grid.rect(face.area);
        *slot = Some(face);
        version = shown;
    }
    let focused = display.host.focus();
    #[cfg(feature = "range-text")]
    let replacement = display.take_field_replacement();
    #[cfg(feature = "range-text")]
    let unchanged = replacement.is_none();
    #[cfg(not(feature = "range-text"))]
    let unchanged = true;
    let notify = {
        let mut pending = display.view.targets.field.lock().unwrap();
        let colors = faces
            .each_ref()
            .map(|face| face.as_ref().and_then(|f| f.colors));
        let key = (version, focused, colors);
        if unchanged && pending.last == Some(key) {
            return Ok(());
        }
        pending.last = Some(key);
        pending
            .next
            .replace(Placement {
                faces,
                mounted: None,
                version,
                focused,
                height: size.1 as i32,
                #[cfg(feature = "range-text")]
                replacement,
            })
            .is_none()
    };
    if notify {
        unsafe { PostMessageW(Some(HWND(handle as _)), INSTALL, WPARAM(0), LPARAM(0)) }
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

unsafe extern "system" fn child(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    LRESULT(super::procedure(hwnd.0, msg, w.0, l.0))
}

impl Face {
    pub fn contrast(&self) -> Option<Contrast> {
        let rgb = |rgba: u32| {
            let [r, g, b, _] = rgba.to_be_bytes();
            COLORREF(u32::from_le_bytes([r, g, b, 0]))
        };
        self.colors.map(|(paper, text)| Contrast {
            paper: rgb(paper),
            text: rgb(text),
        })
    }
}

fn publish_mounted<C: crate::Sources>(
    handle: usize,
    display: &mut Display<C>,
) -> std::result::Result<(), String> {
    let size = display.view.shown;
    let grid = display::frame::Grid::new(display.host.size(), size);
    // A publication always follows a presented frame.
    let version = display
        .view
        .targets
        .version
        .load(std::sync::atomic::Ordering::Acquire);
    let mut faces = display.view.mounted.faces();
    for face in &mut faces {
        face.area = grid.rect(face.area);
    }
    let focused = display.host.focus();
    let identities: Vec<_> = faces.iter().filter_map(|f| f.mounted).collect();
    let notify = {
        let mut pending = display.view.targets.field.lock().unwrap();
        let key = (version, focused);
        if pending.mounted_last.as_ref() == Some(&(key, identities.clone())) {
            return Ok(());
        }
        pending.mounted_last = Some((key, identities));
        pending
            .next
            .replace(Placement {
                faces: Default::default(),
                mounted: Some(faces),
                version,
                focused,
                height: size.1 as i32,
                #[cfg(feature = "range-text")]
                replacement: None,
            })
            .is_none()
    };
    if notify {
        unsafe { PostMessageW(Some(HWND(handle as _)), INSTALL, WPARAM(0), LPARAM(0)) }
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

impl Port {
    fn dynamic(&self, hwnd: usize) -> Option<std::rc::Rc<Control>> {
        self.mounted_children
            .borrow()
            .iter()
            .find(|c| c.hwnd.0 as usize == hwnd)
            .cloned()
    }

    unsafe fn install_mounted(&self, faces: Vec<Face>, frame: &Placement) -> Result<()> {
        let parent = HWND(self.hwnd);
        let before = GetFocus();
        let owned = before == parent || self.dynamic(before.0 as usize).is_some();

        let retired: Vec<_> = {
            let mut children = self.mounted_children.borrow_mut();
            let mut retired = Vec::new();
            let mut i = 0;
            while i < children.len() {
                if faces.iter().any(|f| f.mounted == children[i].mounted) {
                    i += 1;
                } else {
                    retired.push(children.remove(i));
                }
            }
            retired
        };
        for control in retired {
            // Detach first: destroying a control must not deliver its discarded
            // draft or its focus notifications to the replacement.
            SetWindowLongPtrW(control.hwnd, GWLP_USERDATA, 0);
            if GetFocus() == control.hwnd {
                let _ = SetFocus(Some(parent));
            }
            let _ = DestroyWindow(control.hwnd);
        }

        let mut target = parent;
        for face in &faces {
            let existing = self
                .mounted_children
                .borrow()
                .iter()
                .find(|c| c.mounted == face.mounted)
                .cloned();
            let control = match existing {
                Some(c) => c,
                None => {
                    if !self.mounted_class.get() {
                        let class = WNDCLASSW {
                            style: CS_DBLCLKS,
                            hInstance: GetModuleHandleW(None)?.into(),
                            hCursor: LoadCursorW(None, IDC_IBEAM)?,
                            lpszClassName: w!("ExactField"),
                            lpfnWndProc: Some(child),
                            ..Default::default()
                        };
                        if RegisterClassW(&class) == 0 {
                            return Err(Error::from_thread());
                        }
                        self.mounted_class.set(true);
                    }
                    let c = std::rc::Rc::new(Control::new(
                        parent,
                        face,
                        frame.version,
                        Line::interactive,
                    )?);
                    c.set_limit(face.max_length);
                    self.mounted_children.borrow_mut().push(c.clone());
                    SetLastError(WIN32_ERROR(0));
                    SetWindowLongPtrW(c.hwnd, GWLP_USERDATA, self as *const Self as isize);
                    if GetLastError().is_err() {
                        return Err(Error::from_thread());
                    }
                    c
                }
            };
            control.place(face, frame.version, frame.height)?;
            if frame.focused == Some(control.id.node) {
                target = control.hwnd;
            }
        }
        let current = GetFocus();
        // Do not take focus from another application or a different window.
        if (owned || current == parent)
            && (current == parent || self.dynamic(current.0 as usize).is_some())
            && current != target
        {
            let _ = SetFocus(Some(target));
        }
        Ok(())
    }

    fn post_field(&self, message: Message) -> Result<()> {
        self.tx
            .try_send(message)
            .map_err(|_| Error::new(E_FAIL, "field input queue is full or closed"))
    }

    pub(super) fn controls(&self) -> impl Iterator<Item = &Control> {
        self.children.iter().filter_map(|slot| slot.get())
    }

    fn sender(&self, hwnd: HWND) -> Result<Field> {
        self.controls()
            .find(|c| c.hwnd == hwnd)
            .map(|c| c.id)
            .ok_or_else(|| E_UNEXPECTED.into())
    }

    unsafe fn attach(&self, index: usize, face: &Face, version: u64) -> Result<()> {
        if index == 0 {
            let class = WNDCLASSW {
                style: CS_DBLCLKS,
                hInstance: GetModuleHandleW(None)?.into(),
                hCursor: LoadCursorW(None, IDC_IBEAM)?,
                lpszClassName: w!("ExactField"),
                lpfnWndProc: Some(child),
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return Err(Error::from_thread());
            }
        }
        let field = Control::new(HWND(self.hwnd), face, version, Line::interactive)?;
        let hwnd = field.hwnd;
        field.set_limit(face.max_length);
        self.children[index]
            .set(field)
            .map_err(|_| Error::from(E_UNEXPECTED))?;
        SetLastError(WIN32_ERROR(0));
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, self as *const Self as isize);
        if GetLastError().is_err() {
            return Err(Error::from_thread());
        }
        Ok(())
    }

    pub(super) unsafe fn field_message(
        &self,
        hwnd: super::HWND,
        msg: u32,
        w: usize,
        l: isize,
    ) -> Option<Result<isize>> {
        if hwnd == self.hwnd && msg == INSTALL {
            return Some(self.install().map(|_| 0));
        }
        if let Some(field) = self.dynamic(hwnd as usize) {
            return Some(field.handle(self, msg, WPARAM(w), LPARAM(l)).map(|v| v.0));
        }
        if let Some(field) = self.controls().find(|c| c.hwnd.0 == hwnd) {
            return Some(field.handle(self, msg, WPARAM(w), LPARAM(l)).map(|v| v.0));
        }
        if hwnd == self.hwnd && matches!(msg, WM_LBUTTONDOWN | WM_CONTEXTMENU) {
            if let Some(field) = self.dynamic(GetFocus().0 as usize) {
                if let Err(e) = field.finish_input(self) {
                    return Some(Err(e));
                }
                let _ = SetFocus(Some(HWND(self.hwnd)));
                let id = field.mounted.unwrap();
                if let Err(e) = self.post_field(
                    self.targets
                        .mounted_field(id, crate::field::FieldAction::Blur),
                ) {
                    return Some(Err(e));
                }
                return None;
            }
            let field = self.sender(GetFocus()).ok()?;
            let _ = SetFocus(Some(HWND(self.hwnd)));
            if let Err(e) = self.post_field(self.targets.field_focus(field, false)) {
                return Some(Err(e));
            }
        }
        None
    }

    pub(super) unsafe fn field_key(&self, msg: &super::MSG) -> Result<bool> {
        if let Some(field) = self.dynamic(msg.hwnd as usize) {
            // Escape outside composition discards a draft that has not reached
            // the model. During composition the text service owns Escape.
            if msg.message == WM_KEYDOWN
                && msg.wParam == usize::from(VK_ESCAPE.0)
                && msg.lParam & (1 << 30) == 0
                && !field.store().is_composing()
            {
                field.finish_input(self)?;
                self.mounted_action(
                    field.mounted.unwrap(),
                    crate::field::FieldAction::Revert,
                    field.revision.get(),
                )?;
            }
            return field.key(
                self,
                &MSG {
                    hwnd: field.hwnd,
                    message: msg.message,
                    wParam: WPARAM(msg.wParam),
                    lParam: LPARAM(msg.lParam),
                    ..Default::default()
                },
            );
        }
        let Some(field) = self.controls().find(|c| c.hwnd.0 == msg.hwnd) else {
            return Ok(false);
        };
        #[cfg(any(feature = "picker-result", feature = "paired-fields"))]
        let eligible = self.children.get(1).is_some_and(|c| c.get().is_some())
            && matches!(VIRTUAL_KEY(msg.wParam as u16), VK_F | VK_F3 | VK_ESCAPE);
        #[cfg(feature = "picker-result")]
        let eligible = eligible
            || self
                .targets
                .picker
                .is_some_and(|(letter, _)| msg.wParam == letter.to_ascii_uppercase() as usize);
        #[cfg(any(feature = "picker-result", feature = "paired-fields"))]
        let shortcut = if msg.message == WM_KEYDOWN && eligible && !field.store().is_composing() {
            let held = super::modifiers();
            super::keys::name(msg.message, msg.wParam as u16, held).and_then(|name| {
                self.targets
                    .field_shortcut(field.id, name, held, msg.lParam & (1 << 30) != 0)
            })
        } else {
            None
        };
        // A text service may end composition without consuming the key.
        let find = if self.find_keys
            && msg.message == WM_KEYDOWN
            && msg.wParam == usize::from(VK_F3.0)
            && msg.lParam & (1 << 30) == 0
            && msg.lParam as u16 == 1
            && field.store().submit_target().is_some()
        {
            let held = super::modifiers();
            (!held.control && !held.alt && !held.meta).then_some((held.shift, field.revision.get()))
        } else {
            None
        };
        if field.key(
            self,
            &MSG {
                hwnd: field.hwnd,
                message: msg.message,
                wParam: WPARAM(msg.wParam),
                lParam: LPARAM(msg.lParam),
                ..Default::default()
            },
        )? {
            return Ok(true);
        }
        if let Some((back, shown)) = find {
            if field.prepare_command(self)? {
                if let Some((id, revision)) = field.store().submit_target() {
                    self.post_field(self.targets.find_again(id, shown, revision, back))?;
                }
            }
            return Ok(true);
        }
        #[cfg(any(feature = "picker-result", feature = "paired-fields"))]
        if let Some(message) = shortcut {
            if field.prepare_command(self)? {
                self.post_field(message)?;
            }
            return Ok(true);
        }
        Ok(false)
    }
}

impl FieldHost for Port {
    fn mounted_edit(&self, id: crate::field::FieldId, edit: Edit) -> Result<()> {
        let displayed = edit.displayed;
        let mut message = self.targets.mounted_field(
            id,
            crate::field::FieldAction::Edit {
                revision: edit.revision,
                replaced: edit.replaced,
                inserted: edit.inserted,
                composing: edit.composing,
            },
        );
        if let Some(crate::field::Event::Mounted(d)) = message.field.as_mut() {
            d.set_displayed(displayed);
        }
        self.post_field(message)
    }

    fn mounted_action(
        &self,
        id: crate::field::FieldId,
        action: crate::field::FieldAction,
        displayed: u64,
    ) -> Result<()> {
        let mut message = self.targets.mounted_field(id, action);
        if let Some(crate::field::Event::Mounted(d)) = message.field.as_mut() {
            d.set_displayed(displayed);
        }
        self.post_field(message)
    }

    fn closing(&self) -> bool {
        unsafe { GetWindowLongPtrW(HWND(self.hwnd), GWLP_USERDATA) == 0 }
    }

    fn edit(&self, edit: Edit) -> Result<()> {
        #[cfg(feature = "before-unload")]
        if let Some(guard) = &self.guard {
            let index = self
                .controls()
                .position(|c| c.id == edit.field)
                .ok_or(E_UNEXPECTED)?;
            guard.revisions[index].set(edit.revision);
        }
        self.post_field(self.targets.edit(edit))
    }

    fn submit(&self, field: Field, displayed: u64, revision: u64) -> Result<()> {
        let dynamic = self
            .mounted_children
            .borrow()
            .iter()
            .find(|c| c.id == field)
            .and_then(|c| c.mounted);
        if let Some(id) = dynamic {
            return self.mounted_action(
                id,
                crate::field::FieldAction::Submit { revision },
                displayed,
            );
        }
        self.post_field(self.targets.submit(field, displayed, revision))
    }

    unsafe fn focused(&self, hwnd: HWND) -> Result<()> {
        if let Some(field) = self.dynamic(hwnd.0 as usize) {
            return self.mounted_action(
                field.mounted.unwrap(),
                crate::field::FieldAction::Focus,
                field.revision.get(),
            );
        }
        self.post_field(self.targets.field_focus(self.sender(hwnd)?, true))
    }

    unsafe fn traverse(&self, hwnd: HWND, back: bool) -> Result<()> {
        if let Some(field) = self.dynamic(hwnd.0 as usize) {
            field.finish_input(self)?;
            return self.mounted_action(
                field.mounted.unwrap(),
                crate::field::FieldAction::Tab { back },
                field.revision.get(),
            );
        }
        self.post_field(self.targets.field_tab(self.sender(hwnd)?, back))
    }

    unsafe fn reveal_area(&self, _: RECT, _: Option<bool>) -> Result<()> {
        // Admission excludes every scrolling ancestor.
        Ok(())
    }

    unsafe fn install(&self) -> Result<()> {
        let pending = self.targets.field.lock().unwrap().next.take();
        let Some(mut frame) = pending else {
            return Ok(());
        };
        if let Some(faces) = frame.mounted.take() {
            return self.install_mounted(faces, &frame);
        }
        let parent = HWND(self.hwnd);
        let mut target = parent;
        for (index, face) in frame.faces.iter().enumerate() {
            let Some(face) = face else { continue };
            if self.children[index].get().is_none() {
                self.attach(index, face, frame.version)?;
            }
            let control = self.children[index].get().unwrap();
            control.place(face, frame.version, frame.height)?;
            if frame.focused == Some(control.id.node) {
                target = control.hwnd;
            }
        }
        let current = GetFocus();
        if current != parent && !self.controls().any(|c| c.hwnd == current) {
            return Ok(());
        }
        #[cfg(feature = "range-text")]
        if let Some((field, revision, edit)) = frame.replacement {
            let control = self
                .controls()
                .find(|c| c.id == field)
                .ok_or(E_UNEXPECTED)?;
            if (current != parent && current != control.hwnd)
                || !control.replace_range(self, revision, &edit)?
            {
                return Ok(());
            }
            target = control.hwnd;
        }
        if current != target {
            let _ = SetFocus(Some(target));
        }
        Ok(())
    }
}

impl Control {
    unsafe fn place(&self, face: &Face, version: u64, height: i32) -> Result<()> {
        if self.id != face.field {
            return Err(E_UNEXPECTED.into());
        }
        self.revision.set(version);
        let colors = face.contrast();
        let recolor = self.line.contrast() != colors;
        self.line.set_contrast(colors);
        let area = face.area;
        let hwnd = self.hwnd;
        let r = RECT {
            left: area.x,
            top: area.y,
            right: area.x + area.w,
            bottom: area.y + area.h,
        };
        self.fit_text(1., GetDpiForWindow(hwnd), r)?;
        let clipped = self.line.set_vertical_clip(r, height);
        if self.area.replace(r) != r {
            SetWindowPos(
                hwnd,
                None,
                area.x,
                area.y,
                area.w,
                area.h,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )?;
        }
        if clipped || recolor {
            self.invalidate(WM_SIZE)?;
        }
        Ok(())
    }
}
