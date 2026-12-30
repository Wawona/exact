//! The form window's provider frames are the shared Win32 frames.
//!
//! Each mounted view gets one frame child of the form window (see
//! `exact_windows_views::win32`). A stock control's `WM_COMMAND` is captured by
//! its frame with the frame's mount token; [`NATIVE_COMMAND`] only rings the form
//! window, which routes each captured notification by token and posts the
//! typed events it raised.
use super::*;

pub(super) const NATIVE_COMMAND: u32 = WM_APP + 4;

pub(super) type Win32 = exact_windows_form::views::win32::Frames;

pub(super) unsafe fn register() -> Result<()> {
    exact_windows_form::views::win32::register().map_err(|e| Error::new(E_FAIL, e))
}

pub(super) fn frames() -> std::result::Result<Win32, String> {
    Win32::new(NATIVE_COMMAND)
}
