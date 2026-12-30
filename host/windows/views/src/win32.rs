//! Host-owned Win32 frames for provider views, shared by the Windows hosts.
//!
//! Each mounted view gets one frame: a `WS_CHILD` of the host's top-level
//! window. The provider's `windows/lib.rs` creates its single child inside that
//! frame, so the child's parent is the frame and the frame's parent is the host
//! window; destroying the frame destroys the provider's subtree with it.
//!
//! A stock control notifies its parent with `WM_COMMAND` while it runs, so the
//! frame captures the notification there and then: the frame, the mount token
//! the frame was bound with ([`crate::Windowing::bind`]), the child (verified
//! a direct child of this frame, on this thread, in this process) and the code.
//! It queues that [`Notification`] for the window that owns the frame and posts
//! the host's message to it only as a doorbell; the host drains the queue with
//! [`take`] and routes each by token ([`crate::Mounts::deliver`]). Nothing is
//! resolved from a raw handle at delivery time, so a late notification cannot
//! be attributed to a newer mount that reuses the frame's handle, and a forged
//! or foreign message carries nothing. Keyboard focus that enters a frame goes
//! to its child; focus inside a frame that is destroyed returns to the host
//! window first.
use crate::{Hwnd, Notification, Windowing};
use std::cell::RefCell;
use windows::Win32::{
    Foundation::{GetLastError, ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, WPARAM},
    System::{
        LibraryLoader::GetModuleHandleW,
        Threading::{GetCurrentProcessId, GetCurrentThreadId},
    },
    UI::{
        Input::KeyboardAndMouse::{GetFocus, SetFocus},
        WindowsAndMessaging::*,
    },
};
use windows_core::{w, PCWSTR};

const CLASS: PCWSTR = w!("ExactNativeViewFrame");
/// The frame's extra window bytes: the host's doorbell message, then the token.
const NOTIFY: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX(0);
const TOKEN: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX(std::mem::size_of::<isize>() as i32);
/// Notifications a window has not drained yet; more are dropped, not queued.
const QUEUE: usize = 256;

thread_local! {
    static CAPTURED: RefCell<Vec<Notification>> = const { RefCell::new(Vec::new()) };
}

/// Register the frame class once per process. Registering again is harmless.
pub fn register() -> Result<(), String> {
    unsafe {
        let class = WNDCLASSW {
            hInstance: GetModuleHandleW(None).map_err(|e| e.to_string())?.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).map_err(|e| e.to_string())?,
            lpfnWndProc: Some(frame),
            lpszClassName: CLASS,
            cbWndExtra: 2 * std::mem::size_of::<isize>() as i32,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(format!("RegisterClassW: {:?}", GetLastError()));
        }
    }
    Ok(())
}

/// Whether `hwnd` is a window of this thread in this process.
unsafe fn ours(hwnd: HWND) -> bool {
    let mut process = 0u32;
    !hwnd.is_invalid()
        && IsWindow(Some(hwnd)).as_bool()
        && GetWindowThreadProcessId(hwnd, Some(&mut process)) == GetCurrentThreadId()
        && process == GetCurrentProcessId()
}

/// Whether `hwnd` is one of this module's provider frames on this thread: its
/// class and its window procedure are the frame's, not just a same-named class.
unsafe fn is_frame(hwnd: HWND) -> bool {
    let mut class = [0u16; 32];
    let name: Vec<u16> = "ExactNativeViewFrame".encode_utf16().collect();
    let n = GetClassNameW(hwnd, &mut class) as usize;
    ours(hwnd)
        && class[..n] == name[..]
        && GetClassLongPtrW(hwnd, GCLP_WNDPROC) == frame as *const () as usize
}

unsafe extern "system" fn frame(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        // A control's notification (lParam is the control). Capture it now,
        // while the control is sending it, with the frame's current token.
        WM_COMMAND if l.0 != 0 => {
            let notify = GetWindowLongPtrW(hwnd, NOTIFY) as u32;
            let token = GetWindowLongPtrW(hwnd, TOKEN) as u64;
            let control = HWND(l.0 as _);
            let owner = GetParent(hwnd);
            let direct = GetParent(control).is_ok_and(|p| p == hwnd)
                && GetWindowLongPtrW(control, GWL_STYLE) & WS_CHILD.0 as isize != 0;
            if let (true, true, true, Ok(owner)) =
                (notify >= WM_APP && token != 0, direct, ours(control), owner)
            {
                let n = Notification {
                    owner: owner.0 as Hwnd,
                    frame: hwnd.0 as Hwnd,
                    token,
                    control: control.0 as Hwnd,
                    code: (w.0 >> 16) as u16 as u32,
                };
                let queued = CAPTURED.with(|c| {
                    let mut c = c.borrow_mut();
                    (c.len() < QUEUE).then(|| c.push(n)).is_some()
                });
                if queued {
                    let _ = PostMessageW(Some(owner), notify, WPARAM(0), LPARAM(0));
                }
            }
            LRESULT(0)
        }
        WM_SETFOCUS => {
            if let Ok(child) = GetWindow(hwnd, GW_CHILD) {
                let _ = SetFocus(Some(child));
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

/// Drain the notifications captured for frames of `owner`, oldest first.
/// Notifications for other windows on this thread stay queued for them.
pub fn take(owner: Hwnd) -> Vec<Notification> {
    CAPTURED.with(|c| {
        let mut c = c.borrow_mut();
        let (mine, rest) = std::mem::take(&mut *c)
            .into_iter()
            .partition(|n| n.owner == owner);
        *c = rest;
        mine
    })
}

fn handle(hwnd: Hwnd) -> HWND {
    HWND(hwnd as _)
}

/// Whether `hwnd` is a provider frame of this thread, or inside one.
pub fn in_frame(hwnd: Hwnd) -> bool {
    frame_of(hwnd).is_some()
}

/// The provider frame of this thread that is `hwnd` or contains it. The walk
/// stops at the first window that is not this thread's, so another process's
/// or thread's window (even of the same class name) is never a frame.
pub fn frame_of(hwnd: Hwnd) -> Option<Hwnd> {
    let mut at = handle(hwnd);
    unsafe {
        while ours(at) {
            if is_frame(at) {
                return Some(at.0 as Hwnd);
            }
            at = GetParent(at).ok()?;
        }
    }
    None
}

/// Whether `hwnd` is inside a provider frame whose parent is `owner`.
pub fn in_frame_of(owner: Hwnd, hwnd: Hwnd) -> bool {
    frame_of(hwnd)
        .is_some_and(|f| unsafe { GetParent(handle(f)).is_ok_and(|p| p.0 as Hwnd == owner) })
}

/// The Win32 window operations for [`crate::Mounts`]. `notify` is the message
/// the host window receives as a doorbell when a provider child's notification
/// was captured for it; drain them with [`take`].
#[derive(Clone, Copy, Debug)]
pub struct Frames {
    notify: u32,
}

impl Frames {
    pub fn new(notify: u32) -> Result<Self, String> {
        if notify < WM_APP {
            return Err("forward provider notifications as an application message".into());
        }
        register()?;
        Ok(Self { notify })
    }
}

impl Windowing for Frames {
    fn frame(&self, owner: Hwnd) -> Result<Hwnd, String> {
        unsafe {
            if !ours(handle(owner)) {
                return Err("a provider frame's owner must be a window of this thread".into());
            }
            let frame = CreateWindowExW(
                WS_EX_CONTROLPARENT,
                CLASS,
                w!(""),
                WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                0,
                0,
                0,
                0,
                Some(handle(owner)),
                None,
                Some(GetModuleHandleW(None).map_err(|e| e.to_string())?.into()),
                None,
            )
            .map_err(|e| e.to_string())?;
            SetWindowLongPtrW(frame, NOTIFY, self.notify as isize);
            Ok(frame.0 as Hwnd)
        }
    }

    fn bind(&self, frame: Hwnd, token: u64) -> Result<(), String> {
        unsafe {
            if token == 0 || !is_frame(handle(frame)) {
                return Err("bind a mount token only to this thread's own provider frame".into());
            }
            SetWindowLongPtrW(handle(frame), TOKEN, token as isize);
        }
        Ok(())
    }

    fn owns(&self, frame: Hwnd, child: Hwnd) -> bool {
        child != 0
            && frame != 0
            && unsafe {
                ours(handle(child))
                    && is_frame(handle(frame))
                    && GetParent(handle(child)).is_ok_and(|parent| parent.0 as Hwnd == frame)
            }
    }

    fn place(&self, frame: Hwnd, area: display::Rect) -> Result<(), String> {
        unsafe {
            SetWindowPos(
                handle(frame),
                None,
                area.x,
                area.y,
                area.w,
                area.h,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
            .map_err(|e| e.to_string())
        }
    }

    fn destroy(&self, frame: Hwnd) {
        unsafe {
            let at = handle(frame);
            let focus = GetFocus();
            if !focus.is_invalid() && (focus == at || IsChild(at, focus).as_bool()) {
                if let Ok(owner) = GetParent(at) {
                    let _ = SetFocus(Some(owner));
                }
            }
            // A late WM_COMMAND from the dying subtree must not be captured, and
            // what was captured for this frame is dropped with it.
            SetWindowLongPtrW(at, TOKEN, 0);
            SetWindowLongPtrW(at, NOTIFY, 0);
            CAPTURED.with(|c| c.borrow_mut().retain(|n| n.frame != frame));
            let _ = DestroyWindow(at);
        }
    }
}
