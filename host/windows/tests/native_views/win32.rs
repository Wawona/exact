//! Native Windows only: real Win32 frames from the shared views crate and a real
//! stock BUTTON child HWND. Compiling this for a Windows target is not runtime
//! proof; run it on a native Windows desktop session (see
//! `native_views_lab.ps1`).
use super::*;
use exact_windows::views::win32::Frames;
use windows::core::{w, BSTR, HSTRING};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    System::{LibraryLoader::GetModuleHandleW, Variant::VARIANT},
    UI::{
        Accessibility::{AccessibleObjectFromWindow, IAccessible, ROLE_SYSTEM_PUSHBUTTON},
        Input::KeyboardAndMouse::{GetFocus, SetFocus},
        WindowsAndMessaging::*,
    },
};
use windows_core::Interface;

const NOTIFY: u32 = WM_APP + 12;

/// The real provider: one stock BUTTON in the host's frame.
struct Button {
    hwnd: HWND,
    events: Events,
    label: String,
}

impl View for Button {
    fn hwnd(&self) -> Hwnd {
        self.hwnd.0 as Hwnd
    }
    fn apply(&mut self, props: &Props) -> Result<(), String> {
        let fields = Fields::new(props, &["label", "note"])?;
        self.label = fields.string("label")?;
        let text = match fields.optional_string("note")? {
            Some(note) => format!("{} ({note})", self.label),
            None => self.label.clone(),
        };
        unsafe { SetWindowTextW(self.hwnd, &HSTRING::from(text.replace('&', "&&"))) }
            .map_err(|e| e.to_string())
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
            self.events
                .emit("change", Payload::Text(self.label.clone()));
        }
    }
    fn scale(&mut self, dpi: u32) {
        log(format!("scale {dpi}"));
    }
}

impl Drop for Button {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

fn button(parent: Parent, events: Events) -> Result<Box<dyn View>, String> {
    let mode = MODE.with(|m| *m.borrow());
    match mode {
        "panic" => panic!("provider panicked"),
        "unavailable" => return Err("the native presenter is unavailable".into()),
        _ => (),
    }
    let frame = HWND(parent.hwnd() as _);
    let owner = if mode == "outside" {
        unsafe { GetParent(frame) }.map_err(|e| e.to_string())?
    } else {
        frame
    };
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
            Some(owner),
            None,
            Some(GetModuleHandleW(None).map_err(|e| e.to_string())?.into()),
            None,
        )
    }
    .map_err(|e| e.to_string())?;
    Ok(Box::new(Button {
        hwnd,
        events,
        label: String::new(),
    }))
}

static NATIVE: &[(&str, Factory)] = &[(TAG, button)];

unsafe extern "system" fn owner_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, msg, w, l)
}

/// A real top-level window standing in for the host window.
fn owner() -> HWND {
    unsafe {
        let instance = GetModuleHandleW(None).unwrap();
        let class = WNDCLASSW {
            hInstance: instance.into(),
            lpfnWndProc: Some(owner_proc),
            lpszClassName: w!("ExactViewsTestOwner"),
            ..Default::default()
        };
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("ExactViewsTestOwner"),
            w!("Exact native views"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            640,
            480,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .unwrap();
        hwnd
    }
}

fn native_registry() -> exact_windows::views::Registry {
    exact_windows::views::Registry::bind(&plan(), Some(&package(NATIVE))).unwrap()
}

/// Route every captured notification the way the host window does: the
/// doorbell's parameters are ignored, and each notification its frames
/// captured is delivered by the token it carries. Returns the doorbells rung.
fn pump(owner: HWND, mounts: &mut Mounts<Frames>) -> usize {
    let mut rung = 0;
    let mut msg = MSG::default();
    unsafe {
        while PeekMessageW(&mut msg, Some(owner), NOTIFY, NOTIFY, PM_REMOVE).as_bool() {
            rung += 1;
            for n in exact_windows::views::win32::take(owner.0 as isize) {
                mounts.deliver(n);
            }
        }
    }
    rung
}

fn text(hwnd: HWND) -> String {
    let mut buffer = [0u16; 128];
    let n = unsafe { GetWindowTextW(hwnd, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..n])
}

fn class(hwnd: HWND) -> String {
    let mut buffer = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..n])
}

fn size(hwnd: HWND) -> (i32, i32) {
    let mut r = Default::default();
    unsafe { GetWindowRect(hwnd, &mut r) }.unwrap();
    (r.right - r.left, r.bottom - r.top)
}

#[test]
fn a_stock_button_mounts_as_a_real_child_of_a_host_frame_with_native_focus_and_ax() {
    mode("child");
    let owner = owner();
    let mut mounts = Mounts::new(
        Frames::new(NOTIFY).unwrap(),
        owner.0 as isize,
        native_registry(),
    );
    let view = staged(7, 1, r#"{"label":"Press"}"#);
    mounts.reconcile(std::slice::from_ref(&view)).unwrap();
    assert_eq!(mounts.state(view.id), Some(&State::Live));
    let frame = HWND(mounts.frame(view.id).unwrap() as _);
    let child = HWND(mounts.child(view.id).unwrap() as _);
    unsafe {
        assert_eq!(GetParent(child).unwrap(), frame);
        assert_eq!(GetParent(frame).unwrap(), owner);
        assert!(IsWindowVisible(frame).as_bool());
    }
    assert_eq!(class(child).to_ascii_lowercase(), "button");
    assert_eq!(text(child), "Press");
    assert_eq!(size(frame), (200, 40));
    assert_eq!(size(child), (200, 40));

    // The stock control's own accessibility: a push button named by its label.
    unsafe {
        let mut object: *mut core::ffi::c_void = std::ptr::null_mut();
        AccessibleObjectFromWindow(child, OBJID_CLIENT.0 as u32, &IAccessible::IID, &mut object)
            .unwrap();
        let accessible = IAccessible::from_raw(object);
        let me = VARIANT::from(CHILDID_SELF as i32);
        let role = accessible.get_accRole(&me).unwrap();
        assert_eq!(i32::try_from(&role).unwrap(), ROLE_SYSTEM_PUSHBUTTON as i32);
        let name: BSTR = accessible.get_accName(&me).unwrap();
        assert_eq!(name.to_string(), "Press");
    }

    // A real click: BUTTON -> WM_COMMAND to the frame -> forwarded to the window.
    unsafe { SendMessageW(child, BM_CLICK, None, None) };
    assert_eq!(pump(owner, &mut mounts), 1);
    let messages = mounts.take();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].id, view.id);
    let value: serde_json::Value = serde_json::from_str(&messages[0].value).unwrap();
    assert_eq!(
        value,
        serde_json::json!({"exact:event": "change", "args": ["Press"]})
    );

    // Updating props changes the real control; native focus leaves a retired frame.
    let renamed = staged(7, 1, r#"{"label":"Renamed","note":"n"}"#);
    mounts.reconcile(std::slice::from_ref(&renamed)).unwrap();
    assert_eq!(text(child), "Renamed (n)");
    unsafe {
        let _ = SetFocus(Some(child));
        assert_eq!(GetFocus(), child);
    }
    mounts.reconcile(&[]).unwrap();
    unsafe {
        assert!(!IsWindow(Some(child)).as_bool());
        assert!(!IsWindow(Some(frame)).as_bool());
        assert_eq!(GetFocus(), owner);
    }
    assert_eq!(pump(owner, &mut mounts), 0);
    assert!(mounts.take().is_empty());
    unsafe { DestroyWindow(owner) }.unwrap();
}

#[test]
fn foreign_missing_and_faulting_children_fail_closed() {
    let owner = owner();
    let props = r#"{"label":"Press"}"#;
    for (m, why) in [
        ("outside", "mounted a window outside its frame"),
        ("unavailable", "the native presenter is unavailable"),
        ("panic", "the provider panicked while mounting"),
    ] {
        mode(m);
        let mut mounts = Mounts::new(
            Frames::new(NOTIFY).unwrap(),
            owner.0 as isize,
            native_registry(),
        );
        let view = staged(7, 1, props);
        mounts.reconcile(std::slice::from_ref(&view)).unwrap();
        assert!(
            matches!(mounts.state(view.id), Some(State::Failed(e)) if e.contains(why)),
            "{m}: {:?}",
            mounts.state(view.id)
        );
        let frame = HWND(mounts.frame(view.id).unwrap() as _);
        // No child survives in the frame, and none was left in the window.
        unsafe {
            assert!(GetWindow(frame, GW_CHILD).is_err(), "{m}");
            let first = GetWindow(owner, GW_CHILD).unwrap();
            assert_eq!(first, frame, "{m}: only the host frame remains");
            assert!(GetWindow(first, GW_HWNDNEXT).is_err(), "{m}");
        }
        drop(mounts);
        unsafe { assert!(!IsWindow(Some(frame)).as_bool()) };
    }

    // A foreign HWND, even a real BUTTON in the same window, raises nothing.
    mode("child");
    let mut mounts = Mounts::new(
        Frames::new(NOTIFY).unwrap(),
        owner.0 as isize,
        native_registry(),
    );
    let view = staged(7, 1, props);
    mounts.reconcile(std::slice::from_ref(&view)).unwrap();
    let frame = mounts.frame(view.id).unwrap();
    let foreign = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            w!("Foreign"),
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            10,
            10,
            Some(owner),
            None,
            None,
            None,
        )
    }
    .unwrap();
    mounts.notify(frame, BN_CLICKED, foreign.0 as isize);
    mounts.notify(
        foreign.0 as isize,
        BN_CLICKED,
        mounts.child(view.id).unwrap(),
    );
    assert!(mounts.take().is_empty());
    // A notification from a child destroyed before delivery is dropped.
    let child = HWND(mounts.child(view.id).unwrap() as _);
    unsafe { SendMessageW(child, BM_CLICK, None, None) };
    mounts.reconcile(&[]).unwrap();
    pump(owner, &mut mounts);
    assert!(mounts.take().is_empty());
    unsafe {
        DestroyWindow(foreign).unwrap();
        DestroyWindow(owner).unwrap();
    }
}

/// A late click captured on a retired mount, a doorbell forged with another
/// mount's handles, and a window of another thread reach no mount; a real
/// click on the live mount does. Native Windows only.
#[test]
fn late_forged_and_foreign_thread_notifications_reach_no_newer_mount() {
    mode("child");
    let owner = owner();
    let mut mounts = Mounts::new(
        Frames::new(NOTIFY).unwrap(),
        owner.0 as isize,
        native_registry(),
    );
    let first = staged(7, 1, r#"{"label":"First"}"#);
    mounts.reconcile(std::slice::from_ref(&first)).unwrap();
    let old_child = HWND(mounts.child(first.id).unwrap() as _);
    let old_token = mounts.token(first.id).unwrap();
    // The click is captured now, with the first mount's token, but the
    // window has not drained it when the route replaces the view.
    unsafe { SendMessageW(old_child, BM_CLICK, None, None) };
    let second = staged(7, 2, r#"{"label":"Second"}"#);
    mounts.reconcile(std::slice::from_ref(&second)).unwrap();
    assert_ne!(mounts.token(second.id), Some(old_token));
    // Destroying the old frame dropped its capture; the doorbell finds nothing.
    pump(owner, &mut mounts);
    assert!(mounts.take().is_empty(), "late click reached the new mount");

    let frame = mounts.frame(second.id).unwrap();
    let child = mounts.child(second.id).unwrap();
    // A notification carrying the retired token but the live mount's handles
    // (as if both handles had been reused) reaches nothing.
    mounts.deliver(exact_windows::views::Notification {
        owner: owner.0 as isize,
        frame,
        token: old_token,
        control: child,
        code: BN_CLICKED,
    });
    assert!(mounts.take().is_empty());
    // A forged doorbell, with the live child's handle as its parameter, too.
    unsafe {
        PostMessageW(
            Some(owner),
            NOTIFY,
            WPARAM((BN_CLICKED as usize) << 16),
            LPARAM(child),
        )
        .unwrap();
    }
    assert_eq!(pump(owner, &mut mounts), 1);
    assert!(mounts.take().is_empty(), "a forged doorbell delivered");

    // A window of another thread, even of the frame class's name, is never a
    // frame: it is not ours, so it neither owns children nor takes the Tab key.
    let (tx, rx) = std::sync::mpsc::channel();
    let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
    let thread = std::thread::spawn(move || unsafe {
        let top = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            w!("Other thread"),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            100,
            100,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        tx.send(top.0 as isize).unwrap();
        let _ = done_rx.recv();
        let _ = DestroyWindow(top);
    });
    let other = rx.recv().unwrap();
    assert!(!exact_windows::views::win32::in_frame(other));
    assert!(!exact_windows::views::win32::in_frame_of(
        owner.0 as isize,
        other
    ));
    let frames = Frames::new(NOTIFY).unwrap();
    assert!(!frames.owns(frame, other));
    assert!(
        frames.bind(other, 99).is_err(),
        "only our own frames are bound"
    );
    done_tx.send(()).unwrap();
    thread.join().unwrap();
    assert!(exact_windows::views::win32::in_frame_of(
        owner.0 as isize,
        child
    ));

    // The live mount's real click arrives once, for the live mount.
    unsafe { SendMessageW(HWND(child as _), BM_CLICK, None, None) };
    assert_eq!(pump(owner, &mut mounts), 1);
    let messages = mounts.take();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].id, second.id);
    drop(mounts);
    unsafe { DestroyWindow(owner) }.unwrap();
}

#[test]
fn resize_scale_and_window_teardown_follow_the_host() {
    mode("child");
    take_log();
    let owner = owner();
    let mut mounts = Mounts::new(
        Frames::new(NOTIFY).unwrap(),
        owner.0 as isize,
        native_registry(),
    );
    let mut view = staged(7, 1, r#"{"label":"Press"}"#);
    mounts.reconcile(std::slice::from_ref(&view)).unwrap();
    view.area = Rect {
        x: 20,
        y: 40,
        w: 400,
        h: 80,
    };
    mounts.reconcile(std::slice::from_ref(&view)).unwrap();
    let frame = HWND(mounts.frame(view.id).unwrap() as _);
    let child = HWND(mounts.child(view.id).unwrap() as _);
    assert_eq!(size(frame), (400, 80));
    assert_eq!(size(child), (400, 80));
    mounts.rescale(192);
    assert_eq!(take_log(), ["scale 192"]);
    // A route replacement is a new generation: the old child goes, a new one comes.
    let next = staged(7, 2, r#"{"label":"Next"}"#);
    mounts.reconcile(std::slice::from_ref(&next)).unwrap();
    unsafe { assert!(!IsWindow(Some(child)).as_bool()) };
    let replaced = HWND(mounts.child(next.id).unwrap() as _);
    assert_eq!(text(replaced), "Next");
    // Window teardown destroys every frame and child.
    drop(mounts);
    unsafe {
        assert!(!IsWindow(Some(replaced)).as_bool());
        assert!(GetWindow(owner, GW_CHILD).is_err());
        DestroyWindow(owner).unwrap();
    }
}

/// The general host's own window with the stock fixture, for the native lab's
/// out-of-process UIA check. It blocks until the window closes.
#[cfg(exact_native)]
#[test]
#[ignore = "opens an interactive window; run by native_views_lab.ps1"]
fn general_host_window_for_the_uia_lab() {
    mode("child");
    let calls = ViewFields {
        settings: None,
        package: Some(package(NATIVE)),
    };
    // `run_with_calls` admits no native view (it is not a window admission);
    // the window path is `run_window`, which admits with `Program::for_window`.
    exact_windows::run_window(&plan().encode(), calls).unwrap();
}
