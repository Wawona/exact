//! Minimal generic provider for the general Windows host's native-view tests:
//! one stock BUTTON child inside the host's frame. It shows its typed `label`
//! (with `note` when present), raises the typed `change` event with that label
//! when clicked, and destroys its child when the host drops it. It touches no
//! file, network or other window.
use super::api::stock_button::{Events, Implementation, Props};
use exact_windows_form::views::{Hwnd, Parent};
use windows::Win32::{
    Foundation::HWND,
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, SetWindowPos, SetWindowTextW, BN_CLICKED, BS_PUSHBUTTON,
        SWP_NOACTIVATE, SWP_NOZORDER, WINDOW_EX_STYLE, WINDOW_STYLE, WS_CHILD, WS_TABSTOP,
        WS_VISIBLE,
    },
};
use windows_core::{w, HSTRING};

pub struct StockButton {
    hwnd: HWND,
    events: Events,
    label: String,
}

impl Implementation for StockButton {
    fn new(parent: Parent, events: Events) -> Result<Self, String> {
        let instance = unsafe { GetModuleHandleW(None) }.map_err(|e| e.to_string())?;
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("BUTTON"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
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
        Ok(Self {
            hwnd,
            events,
            label: String::new(),
        })
    }

    fn hwnd(&self) -> Hwnd {
        self.hwnd.0 as Hwnd
    }

    fn update(&mut self, props: Props) {
        let text = match &props.note {
            Some(note) => format!("{} ({note})", props.label),
            None => props.label.clone(),
        };
        self.label = props.label;
        // Escape ampersands so Windows shows the label literally.
        let _ = unsafe { SetWindowTextW(self.hwnd, &HSTRING::from(text.replace('&', "&&"))) };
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
            self.events.change(self.label.clone());
        }
    }
}

impl Drop for StockButton {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}
