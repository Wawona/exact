//! UI Automation against a real window: list selection, expand and collapse,
//! invoke, and a splitter's value. The client runs on another thread so the
//! window can answer `WM_GETOBJECT` while the query is in flight.

use super::*;
use std::sync::mpsc;
use std::time::Duration;
use winit::application::ApplicationHandler;
use winit::event_loop::EventLoop;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

const FIXTURE: &str = r#"component App
  state chosen = "Lab"
  state open = true
  state width = 200
  state saved = false
  action pickLab
    chosen = "Lab"
  action pickBuild
    chosen = "Build"
  action toggle
    open = not open
  action save
    saved = true
  action splitKey(k: string, e: KeyboardEvent)
    if k == "ArrowRight"
      width = width + 8
      preventDefault()
    else if k == "ArrowLeft"
      width = width - 8
      preventDefault()
  view
    column width=320 height=240
      button "Save" press=save
      button aria-label="Machines" aria-expanded=open press=toggle
        text "Machines"
      if open
        button role="listitem" aria-label="Lab" aria-selected=(chosen == "Lab") press=pickLab width="100%"
          text "Lab"
        button role="listitem" aria-label="Build" aria-selected=(chosen == "Build") press=pickBuild width="100%"
          text "Build"
      box role="separator" aria-label="Resize sidebar" aria-orientation="vertical" aria-valuemin=180 aria-valuemax=320 aria-valuenow=width tabindex=0 key=splitKey width=6 height=80
"#;

#[test]
#[ignore = "requires the interactive Windows desktop"]
#[allow(deprecated)]
fn uia_selects_invokes_collapses_and_reads_the_splitter() {
    let events = EventLoop::<crate::accessibility::Event>::with_user_event()
        .with_any_thread(true)
        .build()
        .unwrap();
    let plan = contract::compile(FIXTURE).unwrap().encode();
    let (mut p, warning) = Presenter::boot_with(
        &plan,
        (),
        (320., 240.),
        1.,
        Default::default(),
        exact_painted::presenter::PainterChoice::Cpu,
    )
    .unwrap();
    assert!(warning.is_none(), "{warning:?}");
    p.frame();
    let mut app = test_app(events.create_proxy(), &plan, p);
    app.name = "UIA host regression".into();
    app.direct = false;
    app.frames = 0;
    let (tx, rx) = mpsc::channel();
    let mut harness = Harness {
        app,
        rx,
        tx: Some(tx),
        report: None,
        deadline: Instant::now() + Duration::from_secs(25),
    };
    events.run_app(&mut harness).unwrap();
    let report = harness
        .report
        .expect("UI Automation drive")
        .expect("UI Automation drive");
    eprintln!("{report}");
    let slot = |name| {
        harness
            .app
            .presenter
            .as_ref()
            .unwrap()
            .host()
            .runner()
            .slot(name)
            .cloned()
    };
    assert_eq!(slot("saved"), Some(exact_runner::Value::Bool(true)));
    assert_eq!(slot("chosen"), Some(exact_runner::Value::str("Build")));
    assert_eq!(slot("open"), Some(exact_runner::Value::Bool(false)));
    assert_eq!(slot("width"), Some(exact_runner::Value::Number(208.)));
}

struct Harness {
    app: App<()>,
    rx: mpsc::Receiver<Result<String, String>>,
    tx: Option<mpsc::Sender<Result<String, String>>>,
    report: Option<Result<String, String>>,
    deadline: Instant,
}

impl ApplicationHandler<crate::accessibility::Event> for Harness {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.app.window.is_some() {
            return;
        }
        let window = Rc::new(
            events
                .create_window(
                    Window::default_attributes()
                        .with_title("UIA host regression")
                        .with_visible(false)
                        .with_inner_size(LogicalSize::new(320., 240.)),
                )
                .unwrap(),
        );
        self.app.accessibility = Some(crate::accessibility::Access::new(
            events,
            &window,
            self.app.proxy.clone(),
        ));
        self.app.window = Some(window.clone());
        window.set_visible(true);
        window.request_redraw();
        let hwnd = match window.window_handle().unwrap().as_raw() {
            RawWindowHandle::Win32(handle) => handle.hwnd.get(),
            _ => panic!("not a Windows window"),
        };
        let tx = self.tx.take().unwrap();
        std::thread::spawn(move || {
            let _ = tx.send(drive(hwnd));
        });
    }

    fn user_event(&mut self, events: &ActiveEventLoop, event: crate::accessibility::Event) {
        self.app.user_event(events, event);
    }

    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.app.window_event::<false>(events, id, event);
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        self.app.about_to_wait::<false>(events);
        if let Ok(report) = self.rx.try_recv() {
            self.report = Some(report);
            events.exit();
            return;
        }
        if Instant::now() >= self.deadline {
            self.report = Some(Err("UI Automation did not finish".into()));
            events.exit();
        }
    }
}

#[allow(unsafe_code)]
fn drive(hwnd: isize) -> Result<String, String> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::Win32::UI::Accessibility::{
        CUIAutomation, IUIAutomation, IUIAutomationExpandCollapsePattern,
        IUIAutomationInvokePattern, IUIAutomationRangeValuePattern,
        IUIAutomationSelectionItemPattern, UIA_ExpandCollapsePatternId, UIA_InvokePatternId,
        UIA_RangeValuePatternId, UIA_SelectionItemPatternId,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_RIGHT,
    };

    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|e| e.to_string())?;
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| e.to_string())?;
        let root = wait_root(&uia, HWND(hwnd as *mut _))?;
        let save = wait_named(&uia, &root, "Save")?;
        let invoke: IUIAutomationInvokePattern = save
            .GetCurrentPatternAs(UIA_InvokePatternId)
            .map_err(|e| format!("Save Invoke: {e}"))?;
        invoke.Invoke().map_err(|e| e.to_string())?;

        let lab = wait_named(&uia, &root, "Lab")?;
        let build = wait_named(&uia, &root, "Build")?;
        let lab_sel: IUIAutomationSelectionItemPattern = lab
            .GetCurrentPatternAs(UIA_SelectionItemPatternId)
            .map_err(|e| format!("Lab SelectionItem: {e}"))?;
        let build_sel: IUIAutomationSelectionItemPattern = build
            .GetCurrentPatternAs(UIA_SelectionItemPatternId)
            .map_err(|e| format!("Build SelectionItem: {e}"))?;
        if !lab_sel
            .CurrentIsSelected()
            .map_err(|e| e.to_string())?
            .as_bool()
        {
            return Err("Lab was not selected".into());
        }
        if build_sel
            .CurrentIsSelected()
            .map_err(|e| e.to_string())?
            .as_bool()
        {
            return Err("Build started selected".into());
        }
        if build
            .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
            .is_ok()
        {
            return Err("list item exposed Invoke instead of SelectionItem".into());
        }
        build_sel.Select().map_err(|e| e.to_string())?;
        wait_until("Build selected", || {
            let item = named(&uia, &root, "Build")?;
            let pattern: IUIAutomationSelectionItemPattern = item
                .GetCurrentPatternAs(UIA_SelectionItemPatternId)
                .map_err(|e| e.to_string())?;
            Ok(pattern
                .CurrentIsSelected()
                .map_err(|e| e.to_string())?
                .as_bool())
        })?;

        let machines = wait_named(&uia, &root, "Machines")?;
        let expand: IUIAutomationExpandCollapsePattern = machines
            .GetCurrentPatternAs(UIA_ExpandCollapsePatternId)
            .map_err(|e| format!("Machines ExpandCollapse: {e}"))?;
        expand.Collapse().map_err(|e| e.to_string())?;
        wait_until("Machines collapsed", || {
            Ok(named(&uia, &root, "Build").is_err())
        })?;

        let split = wait_named(&uia, &root, "Resize sidebar")?;
        let range: IUIAutomationRangeValuePattern = split
            .GetCurrentPatternAs(UIA_RangeValuePatternId)
            .map_err(|e| format!("Resize sidebar RangeValue: {e}"))?;
        let before = range.CurrentValue().map_err(|e| e.to_string())?;
        if (before - 200.).abs() > 0.1 {
            return Err(format!("splitter started at {before}"));
        }
        split.SetFocus().map_err(|e| e.to_string())?;
        let key = |up: bool| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_RIGHT,
                    wScan: 0,
                    dwFlags: if up {
                        KEYEVENTF_KEYUP
                    } else {
                        Default::default()
                    },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };
        let sent = SendInput(
            &[key(false), key(true)],
            std::mem::size_of::<INPUT>() as i32,
        );
        if sent != 2 {
            return Err(format!("SendInput sent {sent}"));
        }
        wait_until("splitter stepped", || {
            let item = named(&uia, &root, "Resize sidebar")?;
            let pattern: IUIAutomationRangeValuePattern = item
                .GetCurrentPatternAs(UIA_RangeValuePatternId)
                .map_err(|e| e.to_string())?;
            let now = pattern.CurrentValue().map_err(|e| e.to_string())?;
            Ok((now - 208.).abs() < 0.1)
        })?;
        Ok(format!(
            "Save Invoke, Lab selected, Build Select, Machines Collapse, splitter {before} then ArrowRight"
        ))
    }
}

#[allow(unsafe_code)]
unsafe fn wait_root(
    uia: &windows::Win32::UI::Accessibility::IUIAutomation,
    hwnd: windows::Win32::Foundation::HWND,
) -> Result<windows::Win32::UI::Accessibility::IUIAutomationElement, String> {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        if let Ok(root) = uia.ElementFromHandle(hwnd) {
            if named(uia, &root, "Save").is_ok() {
                return Ok(root);
            }
        }
        if Instant::now() >= deadline {
            return Err("Save never appeared in the UI Automation tree".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[allow(unsafe_code)]
unsafe fn wait_named(
    uia: &windows::Win32::UI::Accessibility::IUIAutomation,
    root: &windows::Win32::UI::Accessibility::IUIAutomationElement,
    name: &str,
) -> Result<windows::Win32::UI::Accessibility::IUIAutomationElement, String> {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        if let Ok(item) = named(uia, root, name) {
            return Ok(item);
        }
        if Instant::now() >= deadline {
            return Err(format!("{name} never appeared"));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[allow(unsafe_code)]
unsafe fn named(
    uia: &windows::Win32::UI::Accessibility::IUIAutomation,
    root: &windows::Win32::UI::Accessibility::IUIAutomationElement,
    name: &str,
) -> Result<windows::Win32::UI::Accessibility::IUIAutomationElement, String> {
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{TreeScope_Descendants, UIA_NamePropertyId};
    let condition = uia
        .CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(name))
        .map_err(|e| e.to_string())?;
    root.FindFirst(TreeScope_Descendants, &condition)
        .map_err(|e| format!("{name}: {e}"))
}

fn wait_until(what: &str, mut ready: impl FnMut() -> Result<bool, String>) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        if ready()? {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(format!("{what} did not happen"));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
