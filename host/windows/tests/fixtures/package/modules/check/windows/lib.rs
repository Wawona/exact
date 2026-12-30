//! An independently authored stock provider for the general host's package
//! fixture: one stock auto CHECKBOX child in the host's frame. It shows its typed
//! `label` and `checked`, raises the typed `toggle` event with the new state
//! when the user clicks it, and destroys its child when the host drops it. It
//! names only crates the presenter links (`exact_windows_views`, `windows`,
//! `windows_core`) and touches no file, network or other window.
use super::api::check_box::{Events, Implementation, Props};
use exact_windows_views::{Hwnd, Parent};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, SendMessageW, SetWindowPos, SetWindowTextW, BM_GETCHECK,
        BM_SETCHECK, BN_CLICKED, BS_AUTOCHECKBOX, SWP_NOACTIVATE, SWP_NOZORDER, WINDOW_EX_STYLE,
        WINDOW_STYLE, WS_CHILD, WS_TABSTOP, WS_VISIBLE,
    },
};
use windows_core::{w, HSTRING};

pub struct CheckBox {
    hwnd: HWND,
    events: Events,
}

impl Implementation for CheckBox {
    fn new(parent: Parent, events: Events) -> Result<Self, String> {
        let instance = unsafe { GetModuleHandleW(None) }.map_err(|e| e.to_string())?;
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("BUTTON"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                0,
                0,
                0,
                0,
                Some(HWND(parent.hwnd() as _)),
                None,
                Some(instance.into()),
                None,
            )
        }
        .map_err(|e| e.to_string())?;
        Ok(Self { hwnd, events })
    }

    fn hwnd(&self) -> Hwnd {
        self.hwnd.0 as Hwnd
    }

    fn update(&mut self, props: Props) {
        // Escape ampersands so Windows shows the label literally.
        let label = HSTRING::from(props.label.replace('&', "&&"));
        let _ = unsafe { SetWindowTextW(self.hwnd, &label) };
        let state = WPARAM(usize::from(props.checked));
        unsafe { SendMessageW(self.hwnd, BM_SETCHECK, Some(state), Some(LPARAM(0))) };
    }

    fn resize(&mut self, width: i32, height: i32) {
        let _ = unsafe {
            SetWindowPos(
                self.hwnd,
                None,
                0,
                0,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
    }

    fn notify(&mut self, code: u32, control: Hwnd) {
        if code == BN_CLICKED && control == self.hwnd.0 as Hwnd {
            let checked = unsafe { SendMessageW(self.hwnd, BM_GETCHECK, None, None) };
            self.events.toggle(checked.0 == 1);
        }
    }
}

impl Drop for CheckBox {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}
