//! Typed Windows native views from the rooted `windows/lib.rs` provider seam.
//!
//! Linux runs the binding, packaging refusals, the form's staging and the mount
//! lifecycle against a recording window tree. The Win32 frame and the stock
//! BUTTON fixture in `tests/fixtures/probe/modules/probe/windows/lib.rs` compile
//! only for Windows; launching them is native Windows proof this file does not
//! claim.
use display::Rect;
use exact_module_schema::{codegen, local, Target};
use exact_windows_form::views::{
    Bindings, Events, Factory, Hwnd, Mounts, NativeView, Package, Parent, Payload, Props, Registry,
    State, View, Windowing,
};
use exact_windows_form::{FormPlan, ViewId};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const TAG: &str = "local-s5-probe-probe-view";
const ROOT: Hwnd = 1;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/probe")
}

/// A private copy of the fixture app that a test may edit.
fn copy() -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let to = std::env::temp_dir().join(format!(
        "exact-windows-views-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&to);
    fn walk(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                walk(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), target).unwrap();
            }
        }
    }
    walk(&fixture(), &to);
    to
}

fn plan(app: &Path) -> exact_plan::Plan {
    contract::compile_path(&app.join("app.contract")).unwrap()
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// The release and generated schema digest a presenter build of `app` binds.
fn built(app: &Path) -> (&'static str, &'static str, &'static str) {
    let release = local::inspect(app, &plan(app), Target::Windows).unwrap();
    let schema = local::load(app, "local/probe", Target::Windows).unwrap();
    let api = codegen::generate_windows(&schema).unwrap();
    let digest = api
        .lines()
        .find_map(|l| l.strip_prefix("pub const SCHEMA: &str = \""))
        .and_then(|l| l.strip_suffix("\";"))
        .unwrap()
        .to_owned();
    let implementation = release.implementations["local/probe"].clone();
    (
        leak(serde_json::to_string(&release).unwrap()),
        leak(digest),
        leak(implementation),
    )
}

fn package(app: &Path, views: &'static [(&'static str, Factory)]) -> Package {
    let (release, schema, implementation) = built(app);
    Package {
        release,
        bindings: Box::leak(Box::new([Bindings {
            package: "local/probe",
            schema,
            implementation,
            // A stand-in compiles no provider source.
            source_sha256: "",
            views,
        }])),
    }
}

// A recording window tree in place of Win32: frames and children by parent.
#[derive(Default)]
struct Tree {
    next: Hwnd,
    parents: BTreeMap<Hwnd, Hwnd>,
    destroyed: Vec<Hwnd>,
    placed: Vec<(Hwnd, Rect)>,
}

impl Tree {
    fn create(&mut self, parent: Hwnd) -> Hwnd {
        self.next += 1;
        let hwnd = 100 + self.next;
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
        if self.parents.remove(&hwnd).is_some() {
            self.destroyed.push(hwnd);
        }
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

#[derive(Clone)]
struct Desk;

impl Windowing for Desk {
    fn frame(&self, owner: Hwnd) -> Result<Hwnd, String> {
        Ok(TREE.with(|t| t.borrow_mut().create(owner)))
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

/// The test's provider: one child inside its frame, as the Win32 fixture makes.
struct Probe {
    hwnd: Hwnd,
    events: Events,
    label: String,
}

impl View for Probe {
    fn hwnd(&self) -> Hwnd {
        self.hwnd
    }
    fn apply(&mut self, props: &Props) -> Result<(), String> {
        let fields = exact_windows_form::views::Fields::new(props, &["label", "note"])?;
        self.label = fields.string("label")?;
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
        if code == 0 && control == self.hwnd {
            self.events
                .emit("change", Payload::Text(self.label.clone()));
        }
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        log("drop");
        TREE.with(|t| t.borrow_mut().destroy(self.hwnd));
    }
}

fn open(parent: Parent, events: Events) -> Result<Box<dyn View>, String> {
    let mode = MODE.with(|m| *m.borrow());
    match mode {
        "panic" => panic!("provider panicked"),
        "error" => return Err("the provider could not start".into()),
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
    Ok(Box::new(Probe {
        hwnd,
        events,
        label: String::new(),
    }))
}

static VIEWS: &[(&str, Factory)] = &[(TAG, open)];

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

#[test]
fn packaging_binds_each_view_to_its_current_provider_and_refuses_otherwise() {
    let app = copy();
    let plan = plan(&app);
    assert_eq!(plan.views.len(), 1);
    let good = package(&app, VIEWS);
    let registry = Registry::bind(&plan, Some(&good)).unwrap();
    assert_eq!(registry.tags().collect::<Vec<_>>(), [TAG]);

    let refused = |package: Option<&Package>, why: &str| {
        let error = Registry::bind(&plan, package).err().unwrap_or_default();
        assert!(error.contains(why), "expected {why:?}: {error}");
    };
    // Unbound: the generic presenter compiled no provider.
    refused(
        None,
        "no Windows provider is bound for local-s5-probe-probe-view",
    );
    // A provider that does not export the view the plan uses.
    refused(
        Some(&package(&app, &[])),
        "no Windows provider is bound for local-s5-probe-probe-view from local/probe",
    );
    static OTHER: &[(&str, Factory)] = &[("local-s5-probe-other-view", open)];
    refused(Some(&package(&app, OTHER)), "no Windows provider is bound");
    static TWICE: &[(&str, Factory)] = &[(TAG, open), (TAG, open)];
    refused(Some(&package(&app, TWICE)), "ambiguous Windows view");
    // Stale implementation and schema digests.
    let stale = |edit: fn(&mut Bindings)| {
        let mut binding = Bindings { ..good.bindings[0] };
        edit(&mut binding);
        Package {
            release: good.release,
            bindings: Box::leak(Box::new([binding])),
        }
    };
    refused(
        Some(&stale(|b| b.implementation = "0")),
        "Windows provider for local/probe is stale",
    );
    refused(
        Some(&stale(|b| b.schema = "0")),
        "Windows provider schema changed for local/probe",
    );
    // A provider package the release does not list, or a release missing one.
    refused(
        Some(&stale(|b| b.package = "local/other")),
        "Windows providers and the presenter release disagree",
    );
    refused(
        Some(&Package {
            release: good.release,
            bindings: Box::leak(Box::new([
                Bindings { ..good.bindings[0] },
                Bindings { ..good.bindings[0] },
            ])),
        }),
        "Windows providers and the presenter release disagree",
    );
    // A release for another target, or not a release at all.
    let linux = good
        .release
        .replace("\"target\":\"windows\"", "\"target\":\"linux\"");
    assert_ne!(linux, good.release);
    refused(
        Some(&Package {
            release: leak(linux),
            bindings: good.bindings,
        }),
        "not a typed Windows view release",
    );
    refused(
        Some(&Package {
            release: "{",
            bindings: good.bindings,
        }),
        "invalid Windows presenter release",
    );

    // Editing the provider after the presenter was built makes it stale.
    let lib = app.join("modules/probe/windows/lib.rs");
    let source = std::fs::read_to_string(&lib).unwrap();
    std::fs::write(&lib, format!("{source}\n// edited\n")).unwrap();
    let edited = local::inspect(&app, &plan, Target::Windows).unwrap();
    assert_ne!(
        edited.implementations["local/probe"],
        good.bindings[0].implementation
    );
    std::fs::write(&lib, source).unwrap();
    let _ = std::fs::remove_dir_all(app);
}

#[test]
fn the_presenter_source_compiles_in_the_rooted_provider_and_fails_closed() {
    let app = copy();
    let plan = plan(&app);
    let source = local::windows_presenter(&app, &plan).unwrap();
    let provider = std::fs::read_to_string(app.join("modules/probe/windows/lib.rs")).unwrap();
    assert!(source.contains("mod provider0 {"), "{source}");
    assert!(source.contains(&provider));
    assert!(source
        .contains("pub struct Props {\n        pub label: String,\npub note: Option<String>,"));
    assert!(source.contains("pub fn change(&self, value: String) { self.0.emit(\"change\", views::Payload::Text(value)) }"));
    assert!(source.contains(&format!("({TAG:?}, probe_view::open)")));
    let (_, schema, implementation) = built(&app);
    assert!(source.contains(&format!("implementation: {implementation:?}")));
    assert!(source.contains(&format!("pub const SCHEMA: &str = {schema:?};")));

    let refused = |why: &str| {
        let error = local::windows_presenter(&app, &plan)
            .err()
            .unwrap_or_default();
        assert!(error.contains(why), "expected {why:?}: {error}");
    };
    let module = app.join("modules/probe/module.contract");
    let declared = std::fs::read_to_string(&module).unwrap();
    for (edit, why) in [
        (
            declared.replace("prop label: string", "prop label: bytes"),
            "property label must be a boolean, int, float or string on Windows",
        ),
        (
            format!("{declared}    command focus() once\n"),
            "cannot use commands in view probe-view on Windows",
        ),
        (
            declared.replace("module:\n", "module:\n  requires clipboard.write\n"),
            "cannot use grants on Windows",
        ),
        (
            declared.replace("event change(value: string)", "event change(value: bytes)"),
            "event change must carry no payload or one boolean, int, float or string on Windows",
        ),
    ] {
        std::fs::write(&module, edit).unwrap();
        refused(why);
    }
    std::fs::write(&module, &declared).unwrap();
    std::fs::remove_file(app.join("modules/probe/windows/lib.rs")).unwrap();
    refused("needs a windows provider at modules/probe/windows/lib.rs");
    let _ = std::fs::remove_dir_all(app);
}

#[test]
fn mounts_own_each_child_and_retire_its_events() {
    let registry = Registry::bind(&plan(&fixture()), Some(&package(&fixture(), VIEWS))).unwrap();
    let mut mounts = Mounts::new(Desk, ROOT, registry);
    let first = staged(3, 1, r#"{"@exact:id":"a","label":"One"}"#);
    mounts.reconcile(std::slice::from_ref(&first)).unwrap();
    assert_eq!(take_log(), ["new", "resize 200x40", "update One None"]);
    assert_eq!(mounts.state(first.id), Some(&State::Live));
    let frame = mounts.frame(first.id).unwrap();
    let child = TREE
        .with(|t| {
            t.borrow()
                .parents
                .iter()
                .find(|(_, p)| **p == frame)
                .map(|(c, _)| *c)
        })
        .unwrap();
    assert_eq!(TREE.with(|t| t.borrow().parents[&frame]), ROOT);

    // The same payload is not reapplied; a change is, typed.
    mounts.reconcile(std::slice::from_ref(&first)).unwrap();
    assert!(take_log().is_empty());
    let note = staged(3, 1, r#"{"label":"One","note":"n"}"#);
    mounts.reconcile(std::slice::from_ref(&note)).unwrap();
    assert_eq!(take_log(), ["update One Some(\"n\")"]);

    // A WM_COMMAND from the owned child raises one typed event.
    mounts.notify(frame, 0, child);
    let messages = mounts.take();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].id, first.id);
    let value: serde_json::Value = serde_json::from_str(&messages[0].value).unwrap();
    assert_eq!(
        value,
        serde_json::json!({"exact:event": "change", "args": ["One"]})
    );
    // A notification naming a window outside the frame is ignored.
    mounts.notify(frame, 0, ROOT);
    assert!(mounts.take().is_empty());

    // A new generation of the node is a new mount; the old frame and child are destroyed.
    let second = staged(3, 2, r#"{"label":"Two"}"#);
    mounts.reconcile(std::slice::from_ref(&second)).unwrap();
    assert_eq!(
        take_log(),
        ["drop", "new", "resize 200x40", "update Two None"]
    );
    TREE.with(|t| {
        let t = t.borrow();
        assert!(t.destroyed.contains(&frame) && t.destroyed.contains(&child));
    });
    // Events from the retired mount are dropped.
    EVENTS.with(|e| e.borrow()[0].emit("change", Payload::Text("late".into())));
    assert!(mounts.take().is_empty());

    // Unmounting everything destroys the subtree; dropping the mounts leaves nothing.
    mounts.reconcile(&[]).unwrap();
    assert_eq!(take_log(), ["drop"]);
    assert!(mounts.is_empty());
    mounts
        .reconcile(std::slice::from_ref(&staged(4, 1, r#"{"label":"Three"}"#)))
        .unwrap();
    take_log();
    drop(mounts);
    assert_eq!(take_log(), ["drop"]);
    TREE.with(|t| assert!(t.borrow().parents.is_empty(), "{:?}", t.borrow().parents));
    EVENTS.with(|e| e.borrow_mut().clear());
}

#[test]
fn mounts_fail_closed_on_mistyped_props_unowned_children_and_provider_faults() {
    let registry = Registry::bind(&plan(&fixture()), Some(&package(&fixture(), VIEWS))).unwrap();
    let mut mounts = Mounts::new(Desk, ROOT, registry);
    let failed = |mounts: &Mounts<Desk>, view: &NativeView, why: &str| match mounts.state(view.id) {
        Some(State::Failed(reason)) => assert!(reason.contains(why), "{why:?}: {reason}"),
        other => panic!("expected {why:?}, got {other:?}"),
    };
    for (node, payload, why) in [
        (
            1,
            r#"{"label":"x","width":"3"}"#,
            "undeclared Windows view property width",
        ),
        (2, r#"{"note":"x"}"#, "missing Windows view property label"),
    ] {
        let view = staged(node, 1, payload);
        mounts.reconcile(std::slice::from_ref(&view)).unwrap();
        failed(&mounts, &view, why);
        // A failed mount raises nothing and is not retried by a new payload.
        assert!(mounts.take().is_empty());
        mounts
            .reconcile(&[staged(node, 1, r#"{"label":"ok"}"#)])
            .unwrap();
        failed(&mounts, &view, why);
    }
    take_log();
    for (mode, why) in [
        (
            "outside",
            "local-s5-probe-probe-view mounted a window outside its frame",
        ),
        ("panic", "the provider panicked while mounting"),
        ("error", "the provider could not start"),
    ] {
        MODE.with(|m| *m.borrow_mut() = mode);
        let view = staged(9, 1, r#"{"label":"x"}"#);
        mounts.reconcile(std::slice::from_ref(&view)).unwrap();
        failed(&mounts, &view, why);
        mounts.reconcile(&[]).unwrap();
    }
    MODE.with(|m| *m.borrow_mut() = "child");
    // An unregistered tag or a malformed payload refuses the page.
    let mut other = staged(5, 1, "{}");
    other.payload = "local-s5-probe-other\0{}".into();
    assert!(mounts
        .reconcile(&[other])
        .unwrap_err()
        .contains("unregistered Windows view"));
    let mut broken = staged(6, 1, "{}");
    broken.payload = TAG.into();
    assert!(mounts
        .reconcile(&[broken])
        .unwrap_err()
        .contains("invalid Windows view payload"));
    assert!(mounts
        .reconcile(&[staged(7, 1, r#"{"label":3}"#)])
        .unwrap_err()
        .contains("invalid Windows view properties"));
    let view = staged(8, 1, r#"{"label":"x"}"#);
    assert!(mounts
        .reconcile(&[view.clone(), view])
        .unwrap_err()
        .contains("staged twice"));
    drop(mounts);
    take_log();
    TREE.with(|t| assert!(t.borrow().parents.is_empty(), "{:?}", t.borrow().parents));
}

#[test]
fn a_form_refuses_native_views_it_cannot_bind() {
    let plan = plan(&fixture());
    let bytes = plan.encode();
    match FormPlan::decode(&bytes) {
        Err(e) => {
            assert!(!cfg!(exact_native), "{e}");
            assert!(
                e.contains("Windows native views need the native scene"),
                "{e}"
            );
        }
        Ok(mut form) => {
            assert!(cfg!(exact_native));
            assert!(form.uses_views());
            let error = FormPlan::decode(&bytes)
                .unwrap()
                .open((420, 446))
                .err()
                .unwrap();
            assert!(
                error.contains("bind the plan's Windows native views"),
                "{error}"
            );
            let error = form.bind_views(None).err().unwrap();
            assert!(error.contains("no Windows provider is bound"), "{error}");
        }
    }
}

#[cfg(exact_native)]
#[test]
fn a_bound_form_stages_typed_props_and_delivers_typed_events() {
    let plan = plan(&fixture());
    let mut form = FormPlan::decode(&plan.encode()).unwrap();
    let registry = form.bind_views(Some(&package(&fixture(), VIEWS))).unwrap();
    let mut form = form.open((420, 446)).unwrap();
    let page = form.stage().unwrap();
    assert_eq!(page.views.len(), 1);
    assert_eq!(page.fields.len(), 1);
    let view = page.views[0].clone();
    assert!(
        view.payload.starts_with(&format!("{TAG}\0")),
        "{}",
        view.payload
    );
    assert!(
        view.payload.contains(r#""label":"Probe""#),
        "{}",
        view.payload
    );
    assert!(view.area.w > 20 && view.area.h == 40, "{:?}", view.area);
    assert!(page.labels.iter().any(|l| l.text == "none"));
    form.present(page.painted).unwrap();

    let mut mounts = Mounts::new(Desk, ROOT, registry);
    mounts.reconcile(std::slice::from_ref(&view)).unwrap();
    assert!(take_log().contains(&"update Probe None".to_owned()));
    let frame = mounts.frame(view.id).unwrap();
    let child = TREE
        .with(|t| {
            t.borrow()
                .parents
                .iter()
                .find(|(_, p)| **p == frame)
                .map(|(c, _)| *c)
        })
        .unwrap();
    mounts.notify(frame, 0, child);
    let messages = mounts.take();
    assert_eq!(messages.len(), 1);

    // A retired generation is dropped by the engine; the current one applies.
    let stale = ViewId {
        generation: view.id.generation + 1,
        ..view.id
    };
    form.message(stale, messages[0].value.clone()).unwrap();
    let page = form.stage().unwrap();
    assert!(page.labels.iter().any(|l| l.text == "none"));
    form.present(page.painted).unwrap();
    form.message(messages[0].id, messages[0].value.clone())
        .unwrap();
    let page = form.stage().unwrap();
    assert!(
        page.labels.iter().any(|l| l.text == "Probe"),
        "{:?}",
        page.labels.iter().map(|l| &l.text).collect::<Vec<_>>()
    );
    assert!(!page.labels.iter().any(|l| l.text == "none"));
    // A mistyped event is refused by the engine and changes nothing.
    form.present(page.painted).unwrap();
    form.message(view.id, r#"{"exact:event":"change","args":[3]}"#.into())
        .unwrap();
    let page = form.stage().unwrap();
    assert!(page.labels.iter().any(|l| l.text == "Probe"));
    drop(mounts);
    take_log();
}
