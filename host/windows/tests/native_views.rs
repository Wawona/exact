#![cfg(all(feature = "native-views", feature = "fields"))]
//! Typed provider views in the general Windows host, which also owns routes and
//! mounted fields. One shared registry and mount lifecycle
//! (`exact_windows::views`, the same types `exact-windows-form` uses).
//!
//! Linux runs admission, binding, the engine's staging and the mount lifecycle
//! against a recording window tree. `native_views/win32.rs` mounts a real stock
//! BUTTON child HWND in host-owned frames; it compiles for every Windows target
//! but only a native Windows run is runtime proof, and this file claims none.
use display::Rect;
use exact_module_schema::{codegen, local, Target};
use exact_windows::views::{
    Bindings, Events, Factory, Fields, Hwnd, Mounts, NativeView, Notification, Package, Parent,
    Payload, Props, State, View, ViewId, Windowing,
};
use exact_windows::{field::MountedFields, Display, Program, ViewFields};
#[cfg(exact_native)]
use exact_windows::{Frame, Input::*, Sources};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[cfg(windows)]
#[path = "native_views/win32.rs"]
mod win32;

const TAG: &str = "local-s5-stock-stock-button";
const ROOT: Hwnd = 1;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/stock")
}

fn plan() -> exact_plan::Plan {
    contract::compile_path(&fixture().join("app.contract")).unwrap()
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// The release and generated schema digest a presenter build of the fixture binds.
fn built() -> (&'static str, &'static str, &'static str) {
    let app = fixture();
    let release = local::inspect(&app, &plan(), Target::Windows).unwrap();
    let schema = local::load(&app, "local/stock", Target::Windows).unwrap();
    let api = codegen::generate_windows(&schema).unwrap();
    let digest = api
        .lines()
        .find_map(|l| l.strip_prefix("pub const SCHEMA: &str = \""))
        .and_then(|l| l.strip_suffix("\";"))
        .unwrap()
        .to_owned();
    let implementation = release.implementations["local/stock"].clone();
    (
        leak(serde_json::to_string(&release).unwrap()),
        leak(digest),
        leak(implementation),
    )
}

fn package(views: &'static [(&'static str, Factory)]) -> Package {
    let (release, schema, implementation) = built();
    Package {
        release,
        bindings: Box::leak(Box::new([Bindings {
            package: "local/stock",
            schema,
            implementation,
            // A stand-in compiles no provider source.
            source_sha256: "",
            views,
        }])),
    }
}

fn capable(views: &'static [(&'static str, Factory)]) -> ViewFields {
    ViewFields {
        settings: None,
        package: Some(package(views)),
    }
}

// A recording window tree in place of Win32: frames and children by parent.
#[derive(Default)]
struct Tree {
    next: Hwnd,
    parents: BTreeMap<Hwnd, Hwnd>,
    placed: Vec<(Hwnd, Rect)>,
    /// The mount token each live frame was bound with.
    tokens: BTreeMap<Hwnd, u64>,
    /// Handles the window system hands out again, oldest first.
    reuse: Vec<Hwnd>,
}

impl Tree {
    fn create(&mut self, parent: Hwnd) -> Hwnd {
        let hwnd = if self.reuse.is_empty() {
            self.next += 1;
            100 + self.next
        } else {
            self.reuse.remove(0)
        };
        assert!(
            !self.parents.contains_key(&hwnd),
            "a live handle is not reused"
        );
        self.parents.insert(hwnd, parent);
        hwnd
    }

    fn destroy(&mut self, hwnd: Hwnd) {
        let children: Vec<_> = self
            .parents
            .iter()
            .filter(|(_, p)| **p == hwnd)
            .map(|(c, _)| *c)
            .collect();
        for child in children {
            self.destroy(child);
        }
        self.parents.remove(&hwnd);
        self.tokens.remove(&hwnd);
    }

    fn child(&self, frame: Hwnd) -> Option<Hwnd> {
        self.parents
            .iter()
            .find(|(_, p)| **p == frame)
            .map(|(c, _)| *c)
    }
}

thread_local! {
    static TREE: RefCell<Tree> = RefCell::default();
    static LOG: RefCell<Vec<String>> = RefCell::default();
    static MODE: RefCell<&'static str> = const { RefCell::new("child") };
    static EVENTS: RefCell<Vec<Events>> = RefCell::default();
}

fn log(line: impl Into<String>) {
    LOG.with(|l| l.borrow_mut().push(line.into()));
}

fn take_log() -> Vec<String> {
    LOG.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

fn mode(m: &'static str) {
    MODE.with(|c| *c.borrow_mut() = m);
}

struct Desk;

impl Windowing for Desk {
    fn frame(&self, owner: Hwnd) -> Result<Hwnd, String> {
        Ok(TREE.with(|t| t.borrow_mut().create(owner)))
    }
    fn bind(&self, frame: Hwnd, token: u64) -> Result<(), String> {
        TREE.with(|t| t.borrow_mut().tokens.insert(frame, token));
        Ok(())
    }
    fn owns(&self, frame: Hwnd, child: Hwnd) -> bool {
        TREE.with(|t| t.borrow().parents.get(&child) == Some(&frame))
    }
    fn place(&self, frame: Hwnd, area: Rect) -> Result<(), String> {
        TREE.with(|t| t.borrow_mut().placed.push((frame, area)));
        Ok(())
    }
    fn destroy(&self, frame: Hwnd) {
        TREE.with(|t| t.borrow_mut().destroy(frame));
    }
}

/// The recording provider: one child inside its frame, as the stock BUTTON makes.
struct Stock {
    hwnd: Hwnd,
    events: Events,
    label: String,
}

impl View for Stock {
    fn hwnd(&self) -> Hwnd {
        self.hwnd
    }
    fn apply(&mut self, props: &Props) -> Result<(), String> {
        let fields = Fields::new(props, &["label", "note"])?;
        self.label = fields.string("label")?;
        if MODE.with(|m| *m.borrow()) == "panic-update" {
            panic!("provider panicked while updating");
        }
        log(format!(
            "update {} {:?}",
            self.label,
            fields.optional_string("note")?
        ));
        Ok(())
    }
    fn resize(&mut self, width: i32, height: i32) {
        log(format!("resize {width}x{height}"));
    }
    fn notify(&mut self, code: u32, control: Hwnd) {
        if MODE.with(|m| *m.borrow()) == "panic-input" {
            panic!("provider panicked while handling input");
        }
        if code == 0 && control == self.hwnd {
            self.events
                .emit("change", Payload::Text(self.label.clone()));
        }
    }
    fn scale(&mut self, dpi: u32) {
        log(format!("scale {dpi}"));
    }
}

impl Drop for Stock {
    fn drop(&mut self) {
        log("drop");
        TREE.with(|t| t.borrow_mut().destroy(self.hwnd));
    }
}

fn open(parent: Parent, events: Events) -> Result<Box<dyn View>, String> {
    let mode = MODE.with(|m| *m.borrow());
    match mode {
        "panic" => panic!("provider panicked"),
        "unavailable" => return Err("the native presenter is unavailable".into()),
        _ => (),
    }
    let owner = if mode == "outside" {
        ROOT
    } else {
        parent.hwnd()
    };
    let hwnd = TREE.with(|t| t.borrow_mut().create(owner));
    log("new");
    EVENTS.with(|e| e.borrow_mut().push(events.clone()));
    Ok(Box::new(Stock {
        hwnd,
        events,
        label: String::new(),
    }))
}

static VIEWS: &[(&str, Factory)] = &[(TAG, open)];

#[cfg(exact_native)]
fn show(f: Frame, _: (u32, u32)) -> Result<Frame, String> {
    Ok(f)
}

fn refusal<T>(result: Result<T, String>) -> String {
    match result {
        Ok(_) => panic!("expected a refusal"),
        Err(e) => e,
    }
}

#[test]
fn previews_and_windows_without_the_capability_refuse_native_views() {
    // A preview never admits native views, even with a bound provider.
    let e = refusal(Display::with_calls(
        plan(),
        capable(VIEWS),
        (640, 480),
        96,
        || {},
    ));
    assert!(
        e.contains("Windows preview cannot display NativeView"),
        "{e}"
    );
    // A window whose build has no provider capability.
    let e = refusal(Program::for_window(plan(), &MountedFields));
    assert!(
        e.contains("Windows preview cannot display NativeView"),
        "{e}"
    );
    let e = refusal(Program::for_window(
        plan(),
        &ViewFields {
            settings: None,
            package: None,
        },
    ));
    assert!(
        e.contains("Windows preview cannot display NativeView"),
        "{e}"
    );
    // The host with only fields still refuses exactly as before.
    let e = refusal(Program::decode_mounted_fields(&plan().encode(), "/"));
    assert!(
        e.contains("Windows preview cannot display NativeView"),
        "{e}"
    );
    match Program::for_window(plan(), &capable(VIEWS)) {
        Ok(program) => {
            assert!(cfg!(exact_native));
            assert!(program.uses_views());
        }
        Err(e) => {
            assert!(!cfg!(exact_native), "{e}");
            assert!(e.contains("need the native scene"), "{e}");
        }
    }
}

#[cfg(exact_native)]
#[test]
fn binding_refuses_missing_stale_mismatched_and_foreign_providers() {
    let refused = |calls: ViewFields, why: &str| {
        let e = refusal(Program::for_window(plan(), &calls));
        assert!(e.contains(why), "expected {why:?}: {e}");
    };
    let good = package(VIEWS);
    let with = |package: Package| ViewFields {
        settings: None,
        package: Some(package),
    };
    // Missing: the provider exports no view, or another one.
    refused(
        with(package(&[])),
        "no Windows provider is bound for local-s5-stock-stock-button from local/stock",
    );
    static OTHER: &[(&str, Factory)] = &[("local-s5-stock-other", open)];
    refused(with(package(OTHER)), "no Windows provider is bound");
    static TWICE: &[(&str, Factory)] = &[(TAG, open), (TAG, open)];
    refused(with(package(TWICE)), "ambiguous Windows view");
    let edited = |edit: fn(&mut Bindings)| {
        let mut binding = good.bindings[0];
        edit(&mut binding);
        Package {
            release: good.release,
            bindings: Box::leak(Box::new([binding])),
        }
    };
    // Mismatched identity and digests.
    refused(
        with(edited(|b| b.implementation = "0")),
        "Windows provider for local/stock is stale",
    );
    refused(
        with(edited(|b| b.schema = "0")),
        "Windows provider schema changed for local/stock",
    );
    // A foreign provider package, or none, against this release.
    refused(
        with(edited(|b| b.package = "local/other")),
        "Windows providers and the presenter release disagree",
    );
    refused(
        with(Package {
            release: good.release,
            bindings: &[],
        }),
        "Windows providers and the presenter release disagree",
    );
    refused(
        with(Package {
            release: leak(
                good.release
                    .replace("\"target\":\"windows\"", "\"target\":\"linux\""),
            ),
            bindings: good.bindings,
        }),
        "not a typed Windows view release",
    );
    assert!(Program::for_window(plan(), &with(good)).is_ok());
}

#[cfg(exact_native)]
fn window(dpi: u32) -> Display<ViewFields> {
    let program = Program::for_window(plan(), &capable(VIEWS)).unwrap();
    let pixels = (640 * dpi / 96, 480 * dpi / 96);
    let mut d = Display::for_window(&program, capable(VIEWS), pixels, dpi, || {}).unwrap();
    d.dispatch(Expose, show).unwrap();
    d
}

#[cfg(exact_native)]
fn test_node(d: &Display<impl Sources>, name: &str) -> u32 {
    d.host
        .companion()
        .nodes
        .iter()
        .find_map(|(&id, m)| (m.test_id.as_deref() == Some(name)).then_some(id))
        .unwrap_or_else(|| panic!("missing {name}"))
}

#[cfg(exact_native)]
fn press(d: &mut Display<impl Sources>, name: &str) {
    let node = test_node(d, name);
    d.host.press(node).unwrap();
    assert!(d.dispatch(Tick, show).unwrap());
}

#[cfg(exact_native)]
fn model(d: &Display<impl Sources>, name: &str) -> String {
    d.host.root_string(name).unwrap().to_owned()
}

#[cfg(exact_native)]
#[test]
fn staging_follows_routes_generations_fields_and_scale() {
    let mut d = window(96);
    // The general host still mounts the route's fields next to the view.
    assert_eq!(d.mounted_fields().len(), 2);
    let views = d.native_views();
    assert_eq!(views.len(), 1, "{views:?}");
    let home = views[0].clone();
    assert_eq!(home.id.node, test_node(&d, "stock"));
    assert!(
        home.payload.starts_with(&format!("{TAG}\0")),
        "{}",
        home.payload
    );
    assert!(
        home.payload.contains(r#""label":"Press""#),
        "{}",
        home.payload
    );
    assert!(home.area.w > 20 && home.area.h == 40, "{:?}", home.area);

    // Physical placement follows the window's DPI; identity does not change.
    let hi = window(192);
    let doubled = hi.native_views();
    assert_eq!(doubled.len(), 1);
    assert_eq!(doubled[0].area.h, 80, "{:?}", doubled[0].area);
    assert_eq!(doubled[0].area.y, home.area.y * 2);

    // A view the window cannot show whole is not presented (its mount retires).
    let program = Program::for_window(plan(), &capable(VIEWS)).unwrap();
    let mut short = Display::for_window(&program, capable(VIEWS), (640, 80), 96, || {}).unwrap();
    short.dispatch(Expose, show).unwrap();
    assert!(short.native_views().is_empty());
    assert!(short.dispatch(Resize((640, 480), 96), show).unwrap());
    assert_eq!(short.native_views().len(), 1);

    // A pushed route replaces the covered route's view with its own.
    press(&mut d, "open");
    let views = d.native_views();
    assert_eq!(views.len(), 1, "{views:?}");
    let detail = views[0].clone();
    assert_eq!(detail.id.node, test_node(&d, "detail-stock"));
    assert_ne!(detail.id, home.id);
    // Hiding and showing the same declaration is a new generation.
    press(&mut d, "toggle");
    assert!(d.native_views().is_empty());
    press(&mut d, "toggle");
    let again = d.native_views();
    assert_eq!(again.len(), 1);
    assert_ne!(again[0].id, detail.id);
    // Route replacement.
    press(&mut d, "swap");
    let other = d.native_views();
    assert_eq!(other.len(), 1);
    assert_eq!(other[0].id.node, test_node(&d, "other-stock"));
    assert!(
        other[0].payload.contains(r#""note":"other""#),
        "{}",
        other[0].payload
    );
    // Back to the home route.
    press(&mut d, "other-back");
    let back = d.native_views();
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].id.node, home.id.node);
}

#[cfg(exact_native)]
#[test]
fn mounts_follow_the_general_display_and_drop_stale_foreign_and_mistyped_input() {
    mode("child");
    take_log();
    let mut d = window(96);
    let program = Program::for_window(plan(), &capable(VIEWS)).unwrap();
    let registry = exact_windows::views::Registry::bind(&plan(), Some(&package(VIEWS))).unwrap();
    assert!(program.uses_views());
    let mut mounts = Mounts::new(Desk, ROOT, registry);
    let staged = d.native_views();
    mounts.reconcile(&staged).unwrap();
    let id = staged[0].id;
    assert_eq!(mounts.state(id), Some(&State::Live));
    assert_eq!(take_log(), ["new", "resize 608x40", "update Press None"]);
    let frame = mounts.frame(id).unwrap();
    let child = mounts.child(id).unwrap();
    // Real ownership: the child's parent is the host frame, whose parent is the window.
    TREE.with(|t| {
        assert_eq!(t.borrow().parents[&child], frame);
        assert_eq!(t.borrow().parents[&frame], ROOT);
    });

    // A click raises the typed event; the engine applies it to the route's state.
    mounts.notify(frame, 0, child);
    let messages = mounts.take();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].id, id);
    assert!(d
        .deliver(d.targets().view_event(messages[0].clone()), show)
        .unwrap());
    assert_eq!(model(&d, "pressed"), "Press");

    // A foreign HWND, or a frame the host does not own, raises nothing.
    let foreign = TREE.with(|t| t.borrow_mut().create(ROOT));
    mounts.notify(frame, 0, foreign);
    mounts.notify(foreign, 0, child);
    assert!(mounts.take().is_empty());

    // A stale generation or session is dropped, and so is a mistyped payload.
    let stale = |id: ViewId| exact_windows::views::Message {
        id,
        value: r#"{"exact:event":"change","args":["stale"]}"#.into(),
    };
    for wrong in [
        ViewId {
            generation: id.generation + 1,
            ..id
        },
        ViewId {
            session: id.session + 1,
            ..id
        },
        ViewId {
            node: id.node + 1,
            ..id
        },
    ] {
        assert!(d
            .deliver(d.targets().view_event(stale(wrong)), show)
            .unwrap());
    }
    assert!(d
        .deliver(
            d.targets().view_event(exact_windows::views::Message {
                id,
                value: r#"{"exact:event":"change","args":[3]}"#.into(),
            }),
            show
        )
        .is_ok());
    assert_eq!(model(&d, "pressed"), "Press");

    // Leaving the route retires the mount: its child is destroyed and its
    // late events, and the old view's messages, go nowhere.
    let retired = EVENTS.with(|e| e.borrow().last().cloned().unwrap());
    press(&mut d, "open");
    mounts.reconcile(&d.native_views()).unwrap();
    assert!(mounts.frame(id).is_none());
    TREE.with(|t| assert!(!t.borrow().parents.contains_key(&child)));
    retired.emit("change", Payload::Text("late".into()));
    assert!(mounts.take().is_empty());
    assert!(d.deliver(d.targets().view_event(stale(id)), show).unwrap());
    assert_eq!(model(&d, "pressed"), "Press");
    let detail = d.native_views()[0].id;
    assert_eq!(mounts.state(detail), Some(&State::Live));
    assert!(take_log().contains(&"drop".to_owned()));

    // The new route's view works and resizes with the window.
    assert!(d.dispatch(Resize((800, 600), 96), show).unwrap());
    mounts.reconcile(&d.native_views()).unwrap();
    assert!(take_log().iter().any(|l| l == "resize 768x40"), "resized");
    mounts.rescale(144);
    assert_eq!(take_log(), ["scale 144"]);
    let frame = mounts.frame(detail).unwrap();
    mounts.notify(frame, 0, mounts.child(detail).unwrap());
    for m in mounts.take() {
        assert!(d.deliver(d.targets().view_event(m), show).unwrap());
    }
    assert_eq!(model(&d, "pressed"), "Press");
    assert_eq!(model(&d, "label"), "Press");

    // Window teardown retires every mount and destroys its frame.
    let live = EVENTS.with(|e| e.borrow().last().cloned().unwrap());
    drop(mounts);
    TREE.with(|t| assert!(!t.borrow().parents.keys().any(|h| *h == frame)));
    live.emit("change", Payload::Text("after teardown".into()));
    assert!(take_log().contains(&"drop".to_owned()));
}

#[cfg(exact_native)]
fn tab(d: &mut Display<impl Sources>, back: bool) {
    let held = exact_windows::Held {
        shift: back,
        ..Default::default()
    };
    assert!(d.dispatch(Stroke("Tab", held, false), show).unwrap());
}

#[cfg(exact_native)]
fn focused(d: &Display<impl Sources>) -> Option<String> {
    let node = d.host.focus()?;
    d.host.companion().nodes[&node].test_id.clone()
}

#[cfg(exact_native)]
#[test]
fn tab_and_shift_tab_enter_and_leave_a_presented_view_in_page_order() {
    let mut d = window(96);
    let view = d.native_views()[0].id;
    assert_eq!(d.native_focus(), None);
    // Forward: label field, then the provider view, then the next field.
    tab(&mut d, false);
    assert_eq!(focused(&d).as_deref(), Some("label"));
    tab(&mut d, false);
    assert_eq!(d.native_focus(), Some(view), "Tab enters the provider view");
    assert_eq!(focused(&d).as_deref(), Some("stock"));
    // The keyboard is in the provider's child now; its Tab leaves the view.
    assert!(d.dispatch(ViewTab(view, false), show).unwrap());
    assert_eq!(focused(&d).as_deref(), Some("pressed-field"));
    assert_eq!(d.native_focus(), None);
    // Backward: Shift+Tab re-enters the view, and Shift+Tab in it goes back.
    tab(&mut d, true);
    assert_eq!(d.native_focus(), Some(view), "Shift+Tab enters the view");
    assert!(d.dispatch(ViewTab(view, true), show).unwrap());
    assert_eq!(focused(&d).as_deref(), Some("label"));
    // Tab from inside a mounted field (the field's own traversal) enters the
    // view too, and Shift+Tab from the field after it.
    let fields = d.mounted_fields();
    let label = fields
        .iter()
        .find(|f| f.id.node() == test_node(&d, "label"))
        .unwrap()
        .id;
    let after = fields
        .iter()
        .find(|f| f.id.node() == test_node(&d, "pressed-field"))
        .unwrap()
        .id;
    let tab_field = |d: &mut Display<ViewFields>, id, back| {
        let m = d
            .targets()
            .mounted_field(id, exact_windows::field::FieldAction::Tab { back });
        assert!(d.deliver(m, show).unwrap());
    };
    tab_field(&mut d, label, false);
    assert_eq!(d.native_focus(), Some(view), "field Tab enters the view");
    assert!(d.dispatch(ViewTab(view, false), show).unwrap());
    tab_field(&mut d, after, true);
    assert_eq!(
        d.native_focus(),
        Some(view),
        "field Shift+Tab enters the view"
    );
    assert!(d.dispatch(ViewTab(view, true), show).unwrap());
    assert_eq!(focused(&d).as_deref(), Some("label"));
    // A Tab pressed with the engine's focus on the view (as a host key) goes on too.
    tab(&mut d, false);
    assert_eq!(d.native_focus(), Some(view));
    tab(&mut d, false);
    assert_eq!(focused(&d).as_deref(), Some("pressed-field"));
    // Around the end in both directions, never trapped.
    tab(&mut d, false);
    assert_eq!(focused(&d).as_deref(), Some("open"));
    tab(&mut d, false);
    assert_eq!(focused(&d).as_deref(), Some("label"), "wraps past no view");
    tab(&mut d, true);
    assert_eq!(focused(&d).as_deref(), Some("open"), "Shift+Tab wraps back");
    // Entered by a click (the engine's focus is elsewhere): its Tab goes on
    // from the view's place, not from the engine's old focus.
    assert!(d.dispatch(ViewTab(view, false), show).unwrap());
    assert_eq!(focused(&d).as_deref(), Some("pressed-field"));
    // A stale, foreign-session or retired view's Tab is dropped.
    for stale in [
        ViewId {
            generation: view.generation + 1,
            ..view
        },
        ViewId {
            session: view.session + 1,
            ..view
        },
    ] {
        assert!(d.dispatch(ViewTab(stale, true), show).unwrap());
        assert_eq!(focused(&d).as_deref(), Some("pressed-field"));
    }
    press(&mut d, "open");
    assert!(d.dispatch(ViewTab(view, false), show).unwrap());
    assert_ne!(d.native_focus(), Some(view));
    // On the detail route the view is first: Tab from nothing enters it.
    let detail = d.native_views()[0].id;
    d.host.set_focus(None);
    tab(&mut d, false);
    assert_eq!(d.native_focus(), Some(detail));
    tab(&mut d, false);
    assert_eq!(focused(&d).as_deref(), Some("toggle"));
    // A view that is not presented is no stop.
    press(&mut d, "toggle");
    assert!(d.native_views().is_empty());
    d.host.set_focus(None);
    tab(&mut d, false);
    assert_eq!(focused(&d).as_deref(), Some("toggle"));
    assert_eq!(d.native_focus(), None);
}

fn staged(node: u32, generation: u32, payload: &str) -> NativeView {
    NativeView {
        id: ViewId {
            session: 1,
            generation,
            node,
        },
        area: Rect {
            x: 10,
            y: 20,
            w: 200,
            h: 40,
        },
        payload: format!("{TAG}\0{payload}"),
    }
}

fn registry() -> exact_windows::views::Registry {
    exact_windows::views::Registry::bind(&plan(), Some(&package(VIEWS))).unwrap()
}

/// What a provider frame records while its child is still sending
/// `WM_COMMAND`: the frame's owner, the frame, its current token, the child.
fn capture(frame: Hwnd, control: Hwnd, code: u32) -> Notification {
    TREE.with(|t| {
        let t = t.borrow();
        Notification {
            owner: t.parents.get(&frame).copied().unwrap_or(0),
            frame,
            token: t.tokens.get(&frame).copied().unwrap_or(0),
            control,
            code,
        }
    })
}

#[test]
fn late_reused_forged_and_foreign_notifications_reach_no_newer_mount() {
    mode("child");
    take_log();
    let mut mounts = Mounts::new(Desk, ROOT, registry());
    let first = staged(7, 1, r#"{"label":"First"}"#);
    mounts.reconcile(std::slice::from_ref(&first)).unwrap();
    let frame = mounts.frame(first.id).unwrap();
    let child = mounts.child(first.id).unwrap();
    let token = mounts.token(first.id).unwrap();
    assert_ne!(token, 0);
    mounts.deliver(capture(frame, child, 0));
    let live = mounts.take();
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].id, first.id);

    // A click captured on the first mount but delivered after a route
    // replacement, when the window system has reused both handles for the
    // replacement's frame and child.
    let late = capture(frame, child, 0);
    TREE.with(|t| t.borrow_mut().reuse = vec![frame, child]);
    let second = staged(7, 2, r#"{"label":"Second"}"#);
    mounts.reconcile(std::slice::from_ref(&second)).unwrap();
    assert_eq!(mounts.frame(second.id), Some(frame), "frame handle reused");
    assert_eq!(mounts.child(second.id), Some(child), "child handle reused");
    let token2 = mounts.token(second.id).unwrap();
    assert!(token2 > token);
    // Resolving the frame from the raw handle at delivery time, as the GBOT-020
    // hosts did with GetParent, misroutes the late click to the new mount.
    mounts.notify(late.frame, late.code, late.control);
    let misrouted = mounts.take();
    assert_eq!(misrouted.len(), 1);
    assert_eq!(misrouted[0].id, second.id);
    // The token captured with the click does not match the new mount.
    mounts.deliver(late);
    assert!(
        mounts.take().is_empty(),
        "late click reached the reused mount"
    );

    // Forged, foreign and other windows' notifications reach nothing.
    let now = capture(frame, child, 0);
    assert_eq!(now.token, token2);
    let foreign = TREE.with(|t| t.borrow_mut().create(ROOT));
    let elsewhere = TREE.with(|t| t.borrow_mut().create(ROOT + 1));
    for forged in [
        Notification { token: 0, ..now },
        Notification {
            token: now.token + 1,
            ..now
        },
        Notification {
            owner: ROOT + 1,
            ..now
        },
        Notification {
            control: foreign,
            ..now
        },
        Notification {
            frame: foreign,
            ..now
        },
        capture(foreign, child, 0),
        capture(frame, foreign, 0),
        capture(elsewhere, child, 0),
    ] {
        mounts.deliver(forged);
        assert!(mounts.take().is_empty(), "{forged:?}");
    }
    mounts.deliver(now);
    let ok = mounts.take();
    assert_eq!(ok.len(), 1);
    assert_eq!(ok[0].id, second.id);

    // After retirement the same capture is late too, and the frame is gone.
    mounts.reconcile(&[]).unwrap();
    mounts.deliver(now);
    assert!(mounts.take().is_empty());
    assert_eq!(
        capture(frame, child, 0).token,
        0,
        "a destroyed frame has no token"
    );

    // Tokens are never reused, even by another window's mounts.
    let mut other = Mounts::new(Desk, ROOT, registry());
    other.reconcile(std::slice::from_ref(&first)).unwrap();
    assert!(other.token(first.id).unwrap() > token2);
}

#[test]
fn provider_faults_and_bad_props_fail_closed_without_a_presenter() {
    let failed = |m: &'static str, payload: &str, why: &str| {
        mode(m);
        let mut mounts = Mounts::new(Desk, ROOT, registry());
        let view = staged(7, 1, payload);
        mounts.reconcile(std::slice::from_ref(&view)).unwrap();
        match mounts.state(view.id) {
            Some(State::Failed(e)) => assert!(e.contains(why), "{m}: expected {why:?}: {e}"),
            other => panic!("{m}: expected a failure, got {other:?}"),
        }
        // No child is left behind and nothing it raises reaches the engine.
        assert!(mounts.child(view.id).is_none());
        let frame = mounts.frame(view.id).unwrap();
        TREE.with(|t| assert!(t.borrow().child(frame).is_none(), "{m}"));
        EVENTS.with(|e| {
            if let Some(events) = e.borrow_mut().pop() {
                events.emit("change", Payload::Text("x".into()));
            }
        });
        assert!(mounts.take().is_empty());
        drop(mounts);
        TREE.with(|t| assert!(!t.borrow().parents.contains_key(&frame)));
        take_log();
    };
    let props = r#"{"label":"Press"}"#;
    failed("unavailable", props, "the native presenter is unavailable");
    failed("panic", props, "the provider panicked while mounting");
    failed("outside", props, "mounted a window outside its frame");
    failed("child", "{}", "missing Windows view property label");
    failed(
        "child",
        r#"{"label":"Press","size":"2"}"#,
        "undeclared Windows view property size",
    );
    failed(
        "panic-update",
        props,
        "the provider panicked while updating",
    );

    // A panic while handling input retires the view.
    mode("child");
    let mut mounts = Mounts::new(Desk, ROOT, registry());
    let view = staged(7, 1, props);
    mounts.reconcile(std::slice::from_ref(&view)).unwrap();
    let (frame, child) = (
        mounts.frame(view.id).unwrap(),
        mounts.child(view.id).unwrap(),
    );
    mode("panic-input");
    mounts.notify(frame, 0, child);
    assert!(
        matches!(mounts.state(view.id), Some(State::Failed(e)) if e.contains("handling input"))
    );
    assert!(mounts.take().is_empty());
    mode("child");

    // A changed tag, an unregistered tag or a duplicate is refused outright.
    let mut mounts = Mounts::new(Desk, ROOT, registry());
    mounts.reconcile(&[staged(7, 1, props)]).unwrap();
    let mut changed = staged(7, 1, props);
    changed.payload = format!("local-s5-stock-other\0{props}");
    assert!(refusal(mounts.reconcile(&[changed.clone()])).contains("changed its tag"));
    changed.id.node = 8;
    assert!(refusal(mounts.reconcile(&[changed])).contains("unregistered Windows view"));
    assert!(
        refusal(mounts.reconcile(&[staged(9, 1, props), staged(9, 1, props)]))
            .contains("staged twice")
    );
    let mut broken = staged(10, 1, props);
    broken.payload = "no separator".into();
    assert!(refusal(mounts.reconcile(&[broken])).contains("invalid Windows view payload"));
    drop(mounts);
    take_log();
}
