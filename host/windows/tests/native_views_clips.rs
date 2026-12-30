#![cfg(all(feature = "native-views", feature = "fields", exact_native))]
//! A provider child is an opaque window over the frame, so the general Windows
//! host presents a view only where the frame would have shown it whole: inside
//! the actual render clip of every clipping ancestor (not only the nearest
//! scroll port), opaque, and not covered by anything painted after it. These
//! are regressions for GBOT-021 D3 hardening item 1; the clipping, opacity and
//! cover cases fail on the GBOT-020 host (c9f06508), which checked only the
//! window and the first ancestor scroll port.
use display::Rect;
use exact_module_schema::{codegen, local, Target};
use exact_windows::views::{
    Bindings, Events, Factory, Hwnd, Mounts, NativeView, Package, Parent, Props, State, View,
    Windowing,
};
use exact_windows::{Display, Frame, Input::*, Program, Sources, ViewFields};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

const TAG: &str = "local-s5-stock-stock-button";
const ROOT: Hwnd = 1;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/stock")
}

fn plan() -> exact_plan::Plan {
    contract::compile_path(&fixture().join("clips.contract")).unwrap()
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn capable() -> ViewFields {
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
    ViewFields {
        settings: None,
        package: Some(Package {
            release: leak(serde_json::to_string(&release).unwrap()),
            bindings: Box::leak(Box::new([Bindings {
                package: "local/stock",
                schema: leak(digest),
                implementation: leak(implementation),
                // A stand-in compiles no provider source.
                source_sha256: "",
                views: VIEWS,
            }])),
        }),
    }
}

thread_local! {
    static NEXT: RefCell<Hwnd> = const { RefCell::new(100) };
    static ALIVE: RefCell<Vec<(Hwnd, Hwnd)>> = RefCell::default();
}

struct Desk;

impl Windowing for Desk {
    fn frame(&self, owner: Hwnd) -> Result<Hwnd, String> {
        Ok(create(owner))
    }
    fn owns(&self, frame: Hwnd, child: Hwnd) -> bool {
        ALIVE.with(|a| a.borrow().contains(&(child, frame)))
    }
    fn place(&self, _: Hwnd, _: Rect) -> Result<(), String> {
        Ok(())
    }
    fn destroy(&self, frame: Hwnd) {
        ALIVE.with(|a| a.borrow_mut().retain(|&(c, p)| c != frame && p != frame));
    }
}

fn create(parent: Hwnd) -> Hwnd {
    let hwnd = NEXT.with(|n| {
        *n.borrow_mut() += 1;
        *n.borrow()
    });
    ALIVE.with(|a| a.borrow_mut().push((hwnd, parent)));
    hwnd
}

struct Stock(Hwnd);

impl View for Stock {
    fn hwnd(&self) -> Hwnd {
        self.0
    }
    fn apply(&mut self, _: &Props) -> Result<(), String> {
        Ok(())
    }
    fn resize(&mut self, _: i32, _: i32) {}
    fn notify(&mut self, _: u32, _: Hwnd) {}
}

fn open(parent: Parent, _: Events) -> Result<Box<dyn View>, String> {
    Ok(Box::new(Stock(create(parent.hwnd()))))
}

static VIEWS: &[(&str, Factory)] = &[(TAG, open)];

fn show(f: Frame, _: (u32, u32)) -> Result<Frame, String> {
    Ok(f)
}

fn window() -> Display<ViewFields> {
    let program = Program::for_window(plan(), &capable()).unwrap();
    let mut d = Display::for_window(&program, capable(), (640, 900), 96, || {}).unwrap();
    d.dispatch(Expose, show).unwrap();
    d
}

fn test_node(d: &Display<impl Sources>, name: &str) -> u32 {
    d.host
        .companion()
        .nodes
        .iter()
        .find_map(|(&id, m)| (m.test_id.as_deref() == Some(name)).then_some(id))
        .unwrap_or_else(|| panic!("missing {name}"))
}

fn press(d: &mut Display<impl Sources>, name: &str) {
    let node = test_node(d, name);
    d.host.press(node).unwrap();
    assert!(d.dispatch(Tick, show).unwrap());
}

/// The views presented now, by test id.
fn shown(d: &Display<impl Sources>) -> Vec<String> {
    let names = &d.host.companion().nodes;
    d.native_views()
        .iter()
        .map(|v| names[&v.id.node].test_id.clone().unwrap_or_default())
        .collect()
}

fn reconcile(mounts: &mut Mounts<Desk>, d: &Display<impl Sources>) -> Vec<NativeView> {
    let views = d.native_views();
    mounts.reconcile(&views).unwrap();
    views
}

/// From the home page, push `route` live and expect exactly `expected`
/// presented; the home mount retires, and leaving restores the home view.
fn case(route: &str, expected: &[&str]) {
    let mut d = window();
    let registry =
        exact_windows::views::Registry::bind(&plan(), capable().package.as_ref()).unwrap();
    let mut mounts = Mounts::new(Desk, ROOT, registry);
    assert_eq!(shown(&d), ["home-stock"]);
    let home = reconcile(&mut mounts, &d)[0].id;
    assert_eq!(mounts.state(home), Some(&State::Live));
    press(&mut d, &format!("to-{route}"));
    assert_eq!(shown(&d), expected, "{route}");
    reconcile(&mut mounts, &d);
    assert!(
        mounts.frame(home).is_none(),
        "{route}: the covered home view retired"
    );
    assert_eq!(mounts.len(), expected.len(), "{route}");
    for id in mounts.ids().collect::<Vec<_>>() {
        assert_eq!(mounts.state(id), Some(&State::Live));
    }
    press(&mut d, &format!("back-{route}"));
    assert_eq!(shown(&d), ["home-stock"], "back from {route}");
    reconcile(&mut mounts, &d);
    assert_eq!(mounts.len(), 1);
}

#[test]
fn a_plain_overflow_box_without_a_scroller_clips_the_view() {
    case("clip", &[]);
}

#[test]
fn an_inner_overflow_box_inside_the_outer_scroll_port_clips_the_view() {
    case("inner", &[]);
}

#[test]
fn a_view_inside_the_inner_scroller_but_outside_the_outer_port_is_hidden() {
    case("nested", &[]);
}

#[test]
fn a_view_whole_inside_nested_scrollers_is_presented() {
    case("nestedok", &["ok-stock"]);
}

#[test]
fn a_view_under_a_later_painted_overlay_is_covered() {
    case("covered", &[]);
}

#[test]
fn a_rounded_clip_that_cuts_the_view_corners_hides_it() {
    case("rounded", &[]);
}

#[test]
fn live_route_replacement_between_hidden_and_presented_nested_views() {
    let mut d = window();
    let registry =
        exact_windows::views::Registry::bind(&plan(), capable().package.as_ref()).unwrap();
    let mut mounts = Mounts::new(Desk, ROOT, registry);
    press(&mut d, "to-inner");
    assert!(shown(&d).is_empty());
    reconcile(&mut mounts, &d);
    assert!(mounts.is_empty());
    press(&mut d, "swap-nestedok");
    assert_eq!(shown(&d), ["ok-stock"]);
    let ok = reconcile(&mut mounts, &d)[0].id;
    assert_eq!(mounts.state(ok), Some(&State::Live));
    press(&mut d, "swap-inner");
    assert!(shown(&d).is_empty());
    reconcile(&mut mounts, &d);
    assert!(mounts.frame(ok).is_none(), "replaced while live: retired");
    assert!(mounts.is_empty());
    press(&mut d, "swap-nestedok");
    let again = reconcile(&mut mounts, &d)[0].id;
    assert_ne!(again, ok, "a remount is a new generation");
}

#[test]
fn an_invisible_view_is_hidden_until_it_is_opaque_again() {
    let mut d = window();
    press(&mut d, "to-faded");
    assert_eq!(shown(&d), ["faded-stock"]);
    let first = d.native_views()[0].clone();
    press(&mut d, "fade");
    assert!(shown(&d).is_empty(), "opacity 0 is hidden");
    press(&mut d, "fade");
    assert_eq!(shown(&d), ["faded-stock"]);
    assert_eq!(d.native_views()[0].id, first.id);
}
