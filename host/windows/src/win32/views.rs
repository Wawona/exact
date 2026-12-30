//! The window thread's half of native provider views.
//!
//! The window owns one shared [`crate::views::Mounts`] over host-owned Win32
//! frames. It reconciles them with each placement the engine publishes, routes
//! each provider notification its frames captured (with the mount token bound
//! at the time) to that mount, and sends the typed events raised to the engine.
//! `NATIVE_COMMAND` is only a doorbell: its parameters are ignored, so a forged
//! or foreign message delivers nothing, and no handle is resolved at delivery.
//! A retired or replaced mount, a reused frame handle, a child outside its
//! frame or another window's frame yields nothing.
use super::{Port, HWND, LPARAM, LRESULT, WPARAM};
use crate::native_views::{NATIVE_COMMAND, VIEWS};
use crate::views::{win32::Frames, Mounts};
use crate::Program;
use std::sync::mpsc::TrySendError;
use windows_sys::Win32::UI::{
    Input::KeyboardAndMouse::{GetFocus, GetKeyState, SetFocus, VK_SHIFT, VK_TAB},
    WindowsAndMessaging::*,
};

pub(super) fn mounts(hwnd: HWND, program: &Program) -> Result<Option<Mounts<Frames>>, String> {
    let Some(registry) = program.views.clone() else {
        return Ok(None);
    };
    Ok(Some(Mounts::new(
        Frames::new(NATIVE_COMMAND)?,
        hwnd as isize,
        registry,
    )))
}

/// Send the events live mounts raised to the engine, oldest first.
fn deliver(port: &Port, mounts: &mut Mounts<Frames>) {
    for event in mounts.take() {
        let message = port.targets.view_event(event);
        if let Err(TrySendError::Full(_)) = port.tx.try_send(message) {
            unsafe { PostQuitMessage(2) };
            return;
        }
    }
}

/// Handle the window messages that belong to provider views.
pub(super) unsafe fn message(
    port: &Port,
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    _lparam: LPARAM,
) -> Option<LRESULT> {
    if hwnd != port.hwnd {
        return None;
    }
    match message {
        VIEWS => {
            let placed = port.targets.views.lock().unwrap().next.take();
            let mut views = port.views.borrow_mut();
            if let (Some(placed), Some(mounts)) = (placed, views.as_mut()) {
                if let Err(e) = mounts.reconcile(&placed.views) {
                    eprintln!("Windows native views failed: {e}");
                    PostQuitMessage(1);
                    return Some(0);
                }
                keyboard_follows(hwnd, mounts, placed.focus, placed.blur);
                deliver(port, mounts);
            }
            Some(0)
        }
        NATIVE_COMMAND => {
            let captured = crate::views::win32::take(hwnd as isize);
            if let Some(mounts) = port.views.borrow_mut().as_mut() {
                for notification in captured {
                    mounts.deliver(notification);
                }
                deliver(port, mounts);
            }
            Some(0)
        }
        WM_DPICHANGED => {
            if let Some(mounts) = port.views.borrow_mut().as_mut() {
                mounts.rescale((wparam & 0xffff) as u32);
            }
            None
        }
        // Pressing the host's own surface takes keyboard focus back from a provider child.
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            let focus = GetFocus();
            if !focus.is_null()
                && focus != hwnd
                && crate::views::win32::in_frame_of(hwnd as isize, focus as isize)
            {
                SetFocus(hwnd);
            }
            None
        }
        _ => None,
    }
}

/// Move the keyboard into the view the engine's Tab stopped at, or out of the
/// one it left, but only while the keyboard is in this window: focus is never
/// taken from another window or application.
unsafe fn keyboard_follows(
    hwnd: HWND,
    mounts: &Mounts<Frames>,
    focus: Option<crate::views::ViewId>,
    blur: Option<crate::views::ViewId>,
) {
    let current = GetFocus();
    let here = !current.is_null() && (current == hwnd || IsChild(hwnd, current) != 0);
    if !here {
        return;
    }
    let inside = |id: crate::views::ViewId| {
        mounts
            .frame(id)
            .is_some_and(|frame| current as isize == frame || IsChild(frame as HWND, current) != 0)
    };
    if let Some(id) = focus {
        if let Some(child) = mounts.child(id) {
            if !inside(id) {
                SetFocus(child as HWND);
            }
            return;
        }
    }
    if blur.is_some_and(inside) {
        SetFocus(hwnd);
    }
}

/// Tab or Shift+Tab in a provider child: the keyboard leaves the child for the
/// host window, and the engine moves on from that view's place in the page
/// (another view, a field or a control; never a trap). Only a key for this
/// window's own frames is taken, never another window's keyboard.
pub(super) unsafe fn keyboard(port: &Port, msg: &mut super::MSG) {
    if msg.message != WM_KEYDOWN || msg.wParam != VK_TAB as usize || msg.hwnd == port.hwnd {
        return;
    }
    let Some(frame) = crate::views::win32::frame_of(msg.hwnd as isize) else {
        return;
    };
    if !crate::views::win32::in_frame_of(port.hwnd as isize, msg.hwnd as isize) {
        return;
    }
    let id = port.views.borrow().as_ref().and_then(|mounts| {
        let id = mounts.ids().find(|&id| mounts.frame(id) == Some(frame))?;
        mounts.child(id).map(|_| id)
    });
    let Some(id) = id else {
        return;
    };
    let back = GetKeyState(VK_SHIFT as i32) < 0;
    SetFocus(port.hwnd);
    let message = port.targets.capture(crate::Input::ViewTab(id, back));
    if let Err(TrySendError::Full(_)) = port.tx.try_send(message) {
        PostQuitMessage(2);
    }
    // The child does not see this Tab: the engine owns the order.
    msg.message = WM_NULL;
}
