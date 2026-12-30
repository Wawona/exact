#![cfg(feature = "fields")]
//! Mounted field identity, drafts and input through the general display.
use exact_windows::field::{
    Backing, Durability, Expect, FileBacking, PersistentFields, Rejection, Stamp, StoreError,
    StoredEntry as Entry, Written,
};
use exact_windows::field::{FieldAction as A, FieldId, Keyboard, MountedFields};
use exact_windows::{Display, Frame, Held, Input::*, Message, Program, Sources};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const SOURCE: &str = r#"routes nav:
  home "/":
    edit "/edit"
    other "/other"
component App:
  state query = ""
  state count = "12"
  state extra = "extra"
  state shown = true
  state conditional = true
  state focusLog = ""
  state submitted = 0
  action open:
    nav = push(nav, path("edit"))
  action swap:
    nav = replace(nav, path("other"))
  action leave:
    nav = back(nav)
  action setQuery(v: string):
    query = v
  action setCount(v: string):
    count = v
  action setExtra(v: string):
    extra = v
  action reset:
    query = "reset"
  action toggle:
    shown = !shown
  action branch:
    conditional = !conditional
  action focused:
    focusLog = "focus"
  action blurred:
    focusLog = "blur"
  action send:
    submitted = submitted + 1
  view:
    column width="100%" height="100%":
      head title="Default"
      button "Open" press=open testId="open"
      main navigationBack="back" width="100%" height="100%":
        for e in stack(nav) key=e.id:
          column navigationKey=`${e.id}` position="absolute" inset=0:
            if e.name == "home":
              head title="Home"
              input type="search" value=query input=setQuery aria-label="Search" testId="search" height=36
            elif e.name == "edit":
              head title="Edit"
              text `${submitted}` testId="edit-submitted"
              input type="text" value=extra input=setExtra focus=focused blur=blurred submit=send aria-label="Extra" testId="extra" maxlength=12 height=36
              input type="text" inputmode="numeric" value=count input=setCount aria-label="Count" testId="count" height=36
              column display=(shown ? "flex" : "none"):
                input type="text" value=query input=setQuery aria-label="Hidden query" testId="hidden-query" height=36
              if conditional:
                input type="text" value=count input=setCount aria-label="Conditional" testId="conditional" height=36
              button "Toggle" press=toggle testId="toggle"
              button "Branch" press=branch testId="branch"
              button "Reset" press=reset testId="reset"
              button "Swap" press=swap testId="swap"
              button "Back" press=leave testId="back"
            else:
              head title="Other"
              text `${submitted}` testId="submitted"
              input type="text" value=extra input=setExtra aria-label="Other extra" testId="other" height=36
              button "Deeper" press=open testId="deeper"
              button "Back" press=leave testId="other-back"
"#;

fn show(f: Frame, _: (u32, u32)) -> Result<Frame, String> {
    Ok(f)
}

fn boot(source: &str) -> Result<Display<MountedFields>, String> {
    let plan = contract::compile(source).map_err(|e| format!("compile: {e:?}"))?;
    let mut d = Display::with_calls(plan, MountedFields, (640, 640), 96, || {})?;
    d.dispatch(Expose, show)?;
    Ok(d)
}

/// The exact refusal of `SOURCE` (four `head` declarations) by the native
/// scene without scene admission. Those links do not lower `head` (`node.Head`,
/// `prop.headTitle`), so the general host must refuse the plan before any window
/// opens, naming exactly those constructs, rather than drop the route titles and
/// run. With `--cfg exact_scene_admission` the core lowers them into the scene's
/// document-title rows and the host presents those (tests/native_head_titles.rs).
const NATIVE_HEAD_REFUSAL: &str =
    r#"implement missing format-7 constructs: {"node.Head": 4, "prop.headTitle": 4}"#;

/// Boot a plan with route head titles. Under `--cfg exact_native` without
/// `--cfg exact_scene_admission` the boot must be refused with exactly
/// [`NATIVE_HEAD_REFUSAL`] and the test ends there; elsewhere the titles are
/// presented and the test goes on.
fn boot_titled(source: &str) -> Option<Display<MountedFields>> {
    let booted = boot(source);
    if cfg!(all(exact_native, not(exact_scene_admission))) {
        assert_eq!(booted.err().as_deref(), Some(NATIVE_HEAD_REFUSAL));
        return None;
    }
    Some(booted.unwrap())
}

#[test]
fn head_titles_are_presented_or_refused_exactly_and_never_dropped() {
    let plan = contract::compile(SOURCE).unwrap();
    let heads = plan
        .nodes
        .iter()
        .filter(|n| n.node_type == exact_core_plan::vocab::NodeType::Head as u8)
        .count();
    assert_eq!(heads, 4, "the plan keeps its head declarations");
    // The same plan without its head lines boots in every scene, so `head` is
    // the only construct the native scene without scene admission refuses
    // here, and the fields work.
    let untitled: String = SOURCE
        .lines()
        .filter(|l| !l.trim_start().starts_with("head "))
        .map(|l| format!("{l}\n"))
        .collect();
    let mut plain = boot(&untitled).unwrap();
    assert!(plain.host.title().is_none());
    let search = id(&plain, "search");
    send(&mut plain, search, A::Focus);
    assert_eq!(plain.host.focus(), Some(search.node()));
    match boot(SOURCE) {
        Err(e) => {
            assert!(cfg!(all(exact_native, not(exact_scene_admission))), "{e}");
            assert_eq!(e, NATIVE_HEAD_REFUSAL);
        }
        Ok(d) => {
            assert!(
                !cfg!(all(exact_native, not(exact_scene_admission))),
                "the native scene accepted head titles it cannot present"
            );
            assert_eq!(d.host.title(), Some("Home"));
            // Where the scene admits `head`, the title is its native row.
            #[cfg(all(exact_native, exact_scene_admission))]
            {
                let rows = d.host.snapshot().rows::<exact_scene::DocumentTitle>();
                let titles: Vec<&str> = rows.values().map(|(_, t)| t.as_str()).collect();
                assert_eq!(titles, ["Default", "Home"]);
            }
        }
    }
}

fn act(d: &mut Display<impl Sources>, button: &str) {
    let node = d
        .host
        .find(button)
        .unwrap_or_else(|| panic!("missing button {button}"));
    d.host.press(node).unwrap();
}

fn press(d: &mut Display<impl Sources>, button: &str) {
    act(d, button);
    assert!(d.dispatch(Tick, show).unwrap());
}

fn find(d: &Display<impl Sources>, name: &str) -> Option<FieldId> {
    let node = d
        .host
        .companion()
        .nodes
        .iter()
        .find_map(|(&id, m)| (m.test_id.as_deref() == Some(name)).then_some(id))?;
    d.mounted_fields()
        .into_iter()
        .find(|f| f.id.node() == node)
        .map(|f| f.id)
}

fn id(d: &Display<impl Sources>, name: &str) -> FieldId {
    find(d, name).unwrap_or_else(|| panic!("missing field {name}: {:?}", d.mounted_fields()))
}

fn capture(d: &Display<impl Sources>, id: FieldId, a: A) -> Message {
    d.targets().mounted_field(id, a)
}

fn deliver(d: &mut Display<impl Sources>, m: Message) {
    assert!(d.deliver(m, show).unwrap());
}

fn send(d: &mut Display<impl Sources>, id: FieldId, a: A) {
    let m = capture(d, id, a);
    deliver(d, m);
}

fn edit(
    d: &Display<impl Sources>,
    id: FieldId,
    range: std::ops::Range<usize>,
    text: &str,
    composing: bool,
) -> Message {
    let f = d
        .mounted_fields()
        .into_iter()
        .find(|f| f.id == id)
        .expect("field");
    capture(
        d,
        id,
        A::Edit {
            revision: f.revision + 1,
            replaced: range,
            inserted: text.into(),
            composing,
        },
    )
}

fn append(d: &Display<impl Sources>, id: FieldId, text: &str) -> Message {
    let f = d.mounted_fields().into_iter().find(|f| f.id == id).unwrap();
    let end = f.draft.encode_utf16().count();
    edit(d, id, end..end, text, false)
}

fn model(d: &Display<impl Sources>, name: &str) -> String {
    d.host.root_string(name).unwrap().to_owned()
}

#[test]
fn mounted_fields_keep_independent_drafts_and_model_bindings() {
    let Some(mut d) = boot_titled(SOURCE) else {
        return;
    };
    assert_eq!(d.host.focus(), None);
    let search = id(&d, "search");
    assert!(search.route.is_some());
    assert_eq!(
        d.host.field_declaration(search.node()),
        Some(search.declaration)
    );
    assert_eq!(d.mounted_fields()[0].keyboard, Keyboard::Search);
    send(&mut d, search, A::Focus);
    let m = append(&d, search, "hi");
    deliver(&mut d, m);
    assert_eq!(model(&d, "query"), "hi");

    press(&mut d, "open");
    assert_eq!(d.host.title(), Some("Edit"));
    assert!(find(&d, "search").is_none());
    let extra = id(&d, "extra");
    let count = id(&d, "count");
    assert_ne!(search.route, extra.route);
    assert_ne!(extra.declaration, count.declaration);
    assert_eq!(
        d.mounted_fields()
            .iter()
            .find(|f| f.id == count)
            .unwrap()
            .keyboard,
        Keyboard::Digits
    );

    // An unfocused editor cannot change its model.
    let m = append(&d, extra, "x");
    deliver(&mut d, m);
    assert_eq!(model(&d, "extra"), "extra");

    send(&mut d, extra, A::Focus);
    assert_eq!(model(&d, "focusLog"), "focus");
    let m = append(&d, extra, "!");
    deliver(&mut d, m);
    send(&mut d, count, A::Focus);
    assert_eq!(model(&d, "focusLog"), "blur");
    // A delayed blur from the previous editor does not blur the new one.
    send(&mut d, extra, A::Blur);
    assert_eq!(d.host.focus(), Some(count.node()));
    let m = edit(&d, count, 0..2, "34", false);
    deliver(&mut d, m);
    assert_eq!(model(&d, "extra"), "extra!");
    assert_eq!(model(&d, "count"), "34");
    // The other visible editor of the same slot was rebuilt from the model.
    assert!(d
        .mounted_fields()
        .iter()
        .any(|f| f.id == id(&d, "conditional") && f.draft == "34"));
    assert_eq!(d.host.focus(), Some(count.node()));
    send(&mut d, count, A::Blur);
    assert_eq!(d.host.focus(), None);
}

#[test]
fn route_exit_replacement_and_repeated_back_drop_stale_delivery() {
    let Some(mut d) = boot_titled(SOURCE) else {
        return;
    };
    let home = id(&d, "search");
    send(&mut d, home, A::Focus);
    let home_edit = append(&d, home, "stale");

    // Even before another frame is presented, delivery checks the live route.
    act(&mut d, "open");
    deliver(&mut d, home_edit);
    assert_eq!(model(&d, "query"), "");

    for round in 0..3 {
        if round > 0 {
            press(&mut d, "open");
        }
        let extra = id(&d, "extra");
        send(&mut d, extra, A::Focus);
        let late = append(&d, extra, "z");
        let late_focus = capture(&d, extra, A::Focus);
        let late_submit = capture(&d, extra, A::Submit { revision: 0 });

        press(&mut d, "swap");
        assert_eq!(d.host.title(), Some("Other"));
        let other = id(&d, "other");
        assert_ne!(other.route, extra.route);
        deliver(&mut d, late);
        deliver(&mut d, late_focus);
        deliver(&mut d, late_submit);
        assert_eq!(model(&d, "extra"), "extra");
        assert_eq!(d.host.focus(), None);
        assert_eq!(d.host.text("submitted").as_deref(), Some("0"));

        // Push another editor, then go back through every route.
        press(&mut d, "deeper");
        let nested = id(&d, "extra");
        assert_ne!(nested, extra);
        assert_ne!(nested.mount, extra.mount);
        send(&mut d, nested, A::Focus);
        let nested_edit = append(&d, nested, "n");
        press(&mut d, "back");
        deliver(&mut d, nested_edit);
        assert_eq!(d.host.title(), Some("Other"));
        assert_eq!(model(&d, "extra"), "extra");

        press(&mut d, "other-back");
        assert_eq!(d.host.title(), Some("Home"));
        let restored = id(&d, "search");
        assert_ne!(restored.mount, home.mount);
        assert_eq!(restored.declaration, home.declaration);
        assert_eq!(d.host.focus(), None);
    }
}

#[test]
fn dynamic_hide_and_conditional_remount_retire_field_identity() {
    let Some(mut d) = boot_titled(SOURCE) else {
        return;
    };
    press(&mut d, "open");
    let hidden = id(&d, "hidden-query");
    let conditional = id(&d, "conditional");
    send(&mut d, hidden, A::Focus);
    let late = append(&d, hidden, "lost");

    // Check the current scene before the hiding frame is presented.
    act(&mut d, "toggle");
    deliver(&mut d, late);
    assert_eq!(model(&d, "query"), "");
    assert!(find(&d, "hidden-query").is_none());
    assert_eq!(d.host.focus(), None);
    let focus = capture(&d, hidden, A::Focus);
    deliver(&mut d, focus);
    assert_eq!(d.host.focus(), None);

    press(&mut d, "toggle");
    let shown = id(&d, "hidden-query");
    assert_ne!(shown.mount, hidden.mount);
    // Hiding kept the same scene node; the mounted editor identity still changed.
    assert_eq!(shown.node(), hidden.node());
    assert_eq!(d.host.focus(), None);
    let focus = capture(&d, hidden, A::Focus);
    deliver(&mut d, focus);
    assert_eq!(d.host.focus(), None);

    send(&mut d, conditional, A::Focus);
    let old = edit(&d, conditional, 0..2, "99", false);
    press(&mut d, "branch");
    assert!(find(&d, "conditional").is_none());
    press(&mut d, "branch");
    let new = id(&d, "conditional");
    assert_ne!(new.mount, conditional.mount);
    send(&mut d, new, A::Focus);
    deliver(&mut d, old);
    assert_eq!(model(&d, "count"), "12");
    let m = edit(&d, new, 0..2, "56", false);
    deliver(&mut d, m);
    assert_eq!(model(&d, "count"), "56");
}

#[test]
fn external_model_change_replaces_draft_and_rejects_old_edits() {
    let Some(mut d) = boot_titled(SOURCE) else {
        return;
    };
    press(&mut d, "open");
    let q = id(&d, "hidden-query");
    send(&mut d, q, A::Focus);
    let old = append(&d, q, "old");
    press(&mut d, "reset");
    deliver(&mut d, old);
    assert_eq!(model(&d, "query"), "reset");
    let new = id(&d, "hidden-query");
    assert_ne!(new, q);
    assert_eq!(
        d.mounted_fields()
            .into_iter()
            .find(|f| f.id == new)
            .unwrap()
            .draft,
        "reset"
    );
}

#[test]
fn selection_composition_cancellation_and_submit_are_per_field() {
    let Some(mut d) = boot_titled(SOURCE) else {
        return;
    };
    press(&mut d, "open");
    let extra = id(&d, "extra");
    send(&mut d, extra, A::Focus);
    send(&mut d, extra, A::Select(1..3));
    let state = |d: &Display<MountedFields>, id: FieldId| {
        d.mounted_fields().into_iter().find(|f| f.id == id).unwrap()
    };
    assert_eq!(state(&d, extra).selection, 1..3);
    let m = edit(&d, extra, 1..3, "日本", true);
    deliver(&mut d, m);
    assert_eq!(model(&d, "extra"), "e日本ra");
    assert!(state(&d, extra).composing);
    // Submit waits until composition ends.
    send(&mut d, extra, A::Submit { revision: 1 });
    assert_eq!(d.host.text("edit-submitted").as_deref(), Some("0"));

    send(&mut d, extra, A::CancelComposition);
    assert_eq!(model(&d, "extra"), "extra");
    let restored = id(&d, "extra");
    assert_ne!(restored, extra);
    assert_eq!(state(&d, restored).selection, 1..3);
    assert!(!state(&d, restored).composing);

    let m = edit(&d, restored, 0..1, "🦊", true);
    deliver(&mut d, m);
    assert_eq!(model(&d, "extra"), "🦊xtra");
    assert_eq!(state(&d, restored).selection, 2..2);
    let split = capture(&d, restored, A::Select(1..1));
    assert!(d.deliver(split, show).is_err());
    send(&mut d, restored, A::EndComposition);
    send(&mut d, restored, A::Submit { revision: 1 });
    assert_eq!(d.host.text("edit-submitted").as_deref(), Some("1"));

    // Limits and line breaks are refused without changing the model.
    let bad = append(
        &d, restored, "
",
    );
    assert!(d.deliver(bad, show).is_err());
    let long = append(&d, restored, "1234567890123");
    assert!(d.deliver(long, show).is_err());
    assert_eq!(model(&d, "extra"), "🦊xtra");
}

#[test]
fn keyed_rows_and_separate_windows_do_not_share_field_identity() {
    let source = r#"component App:
  state value = ""
  state rows: string[] = ["a", "b"]
  action edit(v: string):
    value = v
  action remove:
    rows = ["b"]
  view:
    column:
      for r in rows key=r:
        column:
          if r == "a":
            input value=value input=edit aria-label="A" testId="a" height=32
          else:
            input value=value input=edit aria-label="B" testId="b" height=32
      button "Remove" press=remove testId="remove"
"#;
    let mut d = boot(source).unwrap();
    let mut second = boot(source).unwrap();
    let a = id(&d, "a");
    let b = id(&d, "b");
    let foreign = append(&d, a, "foreign");
    deliver(&mut second, foreign);
    assert_eq!(model(&second, "value"), "");

    send(&mut d, a, A::Focus);
    let stale = append(&d, a, "removed");
    press(&mut d, "remove");
    deliver(&mut d, stale);
    assert!(find(&d, "a").is_none());
    assert_eq!(id(&d, "b"), b);
    assert_eq!(model(&d, "value"), "");
}

fn simple(attributes: &str) -> String {
    format!(
        r#"component App:
  state value = ""
  state other = ""
  action edit(v: string):
    value = v
  action wrong(v: string):
    other = v
  view:
    column:
      input {attributes}
"#
    )
}

#[test]
fn unsupported_fields_remain_refused_and_default_host_is_unchanged() {
    let good = simple(r#"type="text" value=value input=edit aria-label="Value" maxlength=8"#);
    assert!(boot(&good).is_ok());
    assert_eq!(
        Program::admit(contract::compile(&good).unwrap(), "/")
            .err()
            .unwrap(),
        "Windows text services are unavailable"
    );

    for attributes in [
        r#"type="password" value=value input=edit aria-label="Value""#,
        r#"type="email" value=value input=edit aria-label="Value""#,
        r#"type="text" value=value input=wrong aria-label="Value""#,
        r#"type="text" value=value input=edit change=edit aria-label="Value""#,
        r#"type="text" value=value input=edit aria-label="Value" min="1" max="x""#,
        r#"type="text" value=value input=edit aria-label="Value" min="5" max="1""#,
        r#"type="text" value=value input=edit aria-label="Value" min="-1" max="1""#,
        r#"type="text" value=value input=edit aria-label="Value" min="01" max="9""#,
        r#"type="search" value=value input=edit aria-label="Value" min="1" max="9""#,
        r#"type="text" value=value input=edit aria-label="Value" min="1" max="65535" maxlength=4"#,
        r#"type="text" value=value input=edit aria-label="Value" aria-keyshortcuts="f""#,
        r#"type="text" value=value input=edit aria-label="Value" aria-keyshortcuts="Shift+f""#,
        r#"type="text" value=value input=edit aria-label="Value" aria-keyshortcuts="Alt+f""#,
        r#"type="text" value=value input=edit aria-label="Value" aria-keyshortcuts="Control+Alt+f""#,
        r#"type="text" value=value input=edit aria-label="Value" aria-keyshortcuts="Control+f Control+g""#,
        r#"type="text" value=value input=edit aria-label="Value" aria-keyshortcuts="Control+Enter""#,
        r#"type="text" value=value input=edit aria-label="Value" title="Other text""#,
        r#"type="text" value=value input=edit aria-label="Value" maxlength=0"#,
        r#"type="text" value=value input=edit aria-label="Value" maxlength=5000"#,
        r#"type="text" value=value input=edit aria-label="Value" autofocus"#,
        r#"type="text" value=value input=edit aria-label="Value" min="1""#,
        r#"type="text" value=value input=edit aria-label="Value" max="1""#,
        r#"type="search" inputmode="numeric" value=value input=edit aria-label="Value""#,
    ] {
        let source = simple(attributes);
        let plan = contract::compile(&source)
            .unwrap_or_else(|e| panic!("fixture did not compile: {attributes}: {e:?}"));
        let field = plan
            .nodes
            .iter()
            .find(|n| n.node_type == exact_core_plan::vocab::NodeType::TextInput as u8)
            .unwrap();
        assert!(
            exact_windows::field::admit::mounted(&plan, &field).is_err(),
            "{attributes}"
        );
        assert!(boot(&source).is_err(), "{attributes}");
    }

    struct Conflict;
    impl exact_windows::Calls for Conflict {
        fn call(&mut self, s: &str, a: &[exact_plan::Value], answer: exact_windows::Answer) {
            ().call(s, a, answer);
        }
    }
    impl exact_windows::Sources for Conflict {
        const NAMES: &'static [&'static str] = &[];
        const INPUTS: usize = 1;
        const FIELDS: exact_windows::field::Configuration =
            exact_windows::field::Configuration::Mounted;
    }
    let error = Display::with_calls(
        contract::compile(&good).unwrap(),
        Conflict,
        (320, 200),
        96,
        || {},
    )
    .err()
    .unwrap();
    assert!(
        error.contains("choose either permanent or mounted"),
        "{error}"
    );
}

/// Stamped test storage that can refuse writes.
#[derive(Default)]
struct Memory {
    values: Mutex<HashMap<String, Entry>>,
    fail: AtomicBool,
    writes: AtomicUsize,
}

impl Backing for Memory {
    fn read(&self, key: &str) -> Result<Option<Entry>, StoreError> {
        Ok(self.values.lock().unwrap().get(key).cloned())
    }

    fn write(&self, key: &str, value: Option<&str>, expect: Expect) -> Result<Written, StoreError> {
        if self.fail.load(Ordering::SeqCst) {
            return Err(StoreError::Io("disk full".into()));
        }
        let mut values = self.values.lock().unwrap();
        let current = values.get(key).map(|e| e.stamp.clone());
        if let Expect::Current(expected) = expect {
            if expected != current {
                return Ok(Written::Stale { current });
            }
        }
        let n = self.writes.fetch_add(1, Ordering::SeqCst);
        let stamp = value.map(|text| {
            let stamp = Stamp(format!("{n:x}"));
            values.insert(
                key.into(),
                Entry {
                    text: text.into(),
                    stamp: stamp.clone(),
                },
            );
            stamp
        });
        if value.is_none() {
            values.remove(key);
        }
        Ok(Written::Committed {
            stamp,
            durability: Durability::Durable,
        })
    }
}

impl Memory {
    fn get(&self, key: &str) -> Option<String> {
        self.values.lock().unwrap().get(key).map(|e| e.text.clone())
    }
    fn writes(&self) -> usize {
        self.writes.load(Ordering::SeqCst)
    }
}

fn boot_stored(source: &str, memory: &Arc<Memory>) -> Result<Display<PersistentFields>, String> {
    boot_with(source, memory.clone())
}

fn boot_with(source: &str, backing: Arc<dyn Backing>) -> Result<Display<PersistentFields>, String> {
    let plan = contract::compile(source).map_err(|e| format!("compile: {e:?}"))?;
    let mut d = Display::with_calls(plan, PersistentFields(backing), (640, 640), 96, || {})?;
    d.dispatch(Expose, show)?;
    Ok(d)
}

fn state(d: &Display<impl Sources>, name: &str) -> exact_windows::field::FieldState {
    let field = id(d, name);
    d.mounted_fields()
        .into_iter()
        .find(|f| f.id == field)
        .unwrap()
}

fn replace_all(d: &Display<impl Sources>, field: FieldId, text: &str) -> Message {
    let f = d
        .mounted_fields()
        .into_iter()
        .find(|f| f.id == field)
        .unwrap();
    let end = f.draft.encode_utf16().count();
    edit(d, field, 0..end, text, false)
}

const STORED: &str = r#"component App:
  state host = "" persist
  state draft = ""
  state shown = true
  state blurs = 0
  action setHost(v: string):
    host = v
  action setDraft(v: string):
    draft = v
  action toggle:
    shown = !shown
  action blurred:
    blurs = blurs + 1
  view:
    column:
      column display=(shown ? "flex" : "none"):
        input type="text" value=host change=setHost blur=blurred placeholder="192.168.0.1" aria-label="Host" testId="host" height=36
      input type="text" value=draft input=setDraft aria-label="Draft" testId="draft" height=36
      button "Toggle" press=toggle testId="toggle"
"#;

#[test]
fn persistent_fields_commit_through_the_settings_store_and_roll_back() {
    let memory = Arc::new(Memory::default());
    let mut d = boot_stored(STORED, &memory).unwrap();
    let host = state(&d, "host");
    assert!(host.persistent);
    assert_eq!(host.commit, exact_windows::field::admit::Commit::Change);
    assert_eq!(d.host.focus(), None);

    // Edits stay in the draft: nothing is persisted or applied before commit.
    send(&mut d, host.id, A::Focus);
    let m = append(&d, host.id, "example.org");
    deliver(&mut d, m);
    assert_eq!(state(&d, "host").draft, "example.org");
    assert!(state(&d, "host").pending);
    assert_eq!(model(&d, "host"), "");
    assert_eq!(memory.writes(), 0);

    // Blur commits once through the store, then the engine applies it.
    send(&mut d, host.id, A::Blur);
    assert_eq!(model(&d, "host"), "example.org");
    assert_eq!(memory.get("host").as_deref(), Some("s:example.org"));
    assert_eq!(memory.writes(), 1);
    assert!(!state(&d, "host").pending);
    assert_eq!(d.host.focus(), None);
    assert!(d.field_settings_failures().is_empty());

    // A new window reads the persisted value before its first frame.
    let mut e = boot_stored(STORED, &memory).unwrap();
    assert_eq!(model(&e, "host"), "example.org");
    assert_eq!(state(&e, "host").draft, "example.org");

    // A failed durable write rolls back: model, store and draft are unchanged.
    let host = id(&e, "host");
    send(&mut e, host, A::Focus);
    let m = replace_all(&e, host, "bad.example");
    deliver(&mut e, m);
    memory.fail.store(true, Ordering::SeqCst);
    let stale = append(&e, host, "!");
    send(&mut e, host, A::Blur);
    memory.fail.store(false, Ordering::SeqCst);
    assert_eq!(model(&e, "host"), "example.org");
    assert_eq!(memory.get("host").as_deref(), Some("s:example.org"));
    assert_eq!(memory.writes(), 1);
    let after = state(&e, "host");
    assert_eq!(after.draft, "example.org");
    assert!(!after.pending);
    assert!(matches!(after.rejection, Some(Rejection::Persistence(_))));
    assert_ne!(
        after.id, host,
        "the native editor is rebuilt from the model"
    );
    assert_eq!(e.field_settings_failures().len(), 1);
    // The refused editor's queued edit is stale and dropped.
    deliver(&mut e, stale);
    assert_eq!(state(&e, "host").draft, "example.org");

    // Escape discards an uncommitted draft without touching the store.
    let host = id(&e, "host");
    send(&mut e, host, A::Focus);
    let m = append(&e, host, ":22");
    deliver(&mut e, m);
    send(&mut e, host, A::Revert);
    let reverted = state(&e, "host");
    assert_eq!(reverted.draft, "example.org");
    assert!(!reverted.pending);
    assert_eq!(e.host.focus(), Some(reverted.id.node()));
    send(&mut e, reverted.id, A::Blur);
    assert_eq!(memory.writes(), 1);
    assert_eq!(model(&e, "host"), "example.org");

    // Hiding a field with a pending draft retires it without persisting.
    let host = id(&e, "host");
    send(&mut e, host, A::Focus);
    let m = append(&e, host, "/lost");
    deliver(&mut e, m);
    let late = capture(&e, host, A::Blur);
    press(&mut e, "toggle");
    assert!(find(&e, "host").is_none());
    deliver(&mut e, late);
    assert_eq!(model(&e, "host"), "example.org");
    assert_eq!(memory.get("host").as_deref(), Some("s:example.org"));
    assert_eq!(memory.writes(), 1);
    press(&mut e, "toggle");
    assert_eq!(state(&e, "host").draft, "example.org");

    // Nonpersistent input fields never touch the store.
    let draft = id(&e, "draft");
    send(&mut e, draft, A::Focus);
    let m = append(&e, draft, "x");
    deliver(&mut e, m);
    assert_eq!(model(&e, "draft"), "x");
    assert_eq!(memory.get("draft"), None);
    assert_eq!(memory.writes(), 1);

    // Enter commits a change field before submitting; a second commit replaces it.
    let host = id(&e, "host");
    send(&mut e, host, A::Focus);
    let m = replace_all(&e, host, "10.0.0.2");
    deliver(&mut e, m);
    send(&mut e, host, A::Tab { back: false });
    assert_eq!(model(&e, "host"), "10.0.0.2");
    assert_eq!(memory.get("host").as_deref(), Some("s:10.0.0.2"));
    assert_eq!(memory.writes(), 2);
}

#[test]
fn stale_native_sessions_and_windows_cannot_deliver() {
    let memory = Arc::new(Memory::default());
    let mut first = boot_stored(STORED, &memory).unwrap();
    let mut second = boot_stored(STORED, &memory).unwrap();
    let a = id(&first, "host");
    let b = id(&second, "host");
    send(&mut first, a, A::Focus);
    // A message captured by one window is never accepted by another.
    let foreign = append(&first, a, "foreign");
    deliver(&mut second, foreign);
    assert_eq!(state(&second, "host").draft, "");
    assert_eq!(second.host.focus(), None);
    let foreign_blur = capture(&first, a, A::Blur);
    deliver(&mut second, foreign_blur);
    assert_eq!(first.host.focus(), Some(a.node()));
    // An edit captured before its editor was rebuilt names a retired native editor.
    send(&mut second, b, A::Focus);
    let m = append(&second, b, "x");
    deliver(&mut second, m);
    let old = append(&second, b, "y");
    send(&mut second, b, A::Revert);
    deliver(&mut second, old);
    assert_eq!(state(&second, "host").draft, "");
    assert_eq!(memory.writes(), 0);
}

const PORTS: &str = r#"component App:
  state port = "" persist
  state draftPort = ""
  state hint = ""
  action setPort(v: string):
    port = v
  action setDraftPort(v: string):
    draftPort = v
  action setHint(v: string):
    hint = v
  view:
    column:
      input type="text" value=port change=setPort placeholder="22" min="1" max="65535" aria-label="Port" testId="port" height=36
      input type="text" value=draftPort input=setDraftPort min="1" max="65535" aria-label="Draft port" testId="draft-port" height=36
      input type="text" inputmode="numeric" value=hint input=setHint aria-label="Hint only" testId="hint" height=36
"#;

#[test]
fn integer_ranges_reject_non_numeric_and_out_of_range_input() {
    let memory = Arc::new(Memory::default());
    let mut d = boot_stored(PORTS, &memory).unwrap();
    assert_eq!(
        state(&d, "draft-port").commit,
        exact_windows::field::admit::Commit::Input
    );

    // Input commits each valid digit.
    let field = id(&d, "draft-port");
    send(&mut d, field, A::Focus);
    for digit in ["2", "2"] {
        let m = append(&d, field, digit);
        deliver(&mut d, m);
    }
    assert_eq!(model(&d, "draftPort"), "22");
    // A letter is refused before it reaches the draft or the model.
    let m = append(&d, field, "a");
    deliver(&mut d, m);
    let refused = state(&d, "draft-port");
    assert_eq!(refused.draft, "22");
    assert_eq!(refused.rejection, Some(Rejection::NotNumeric));
    assert_ne!(
        refused.id, field,
        "the native editor is rebuilt without the letter"
    );
    assert_eq!(model(&d, "draftPort"), "22");
    // Digits outside the range stay a pending draft; the model keeps the last valid value.
    let field = refused.id;
    let m = replace_all(&d, field, "70000");
    deliver(&mut d, m);
    let pending = state(&d, "draft-port");
    assert_eq!(pending.draft, "70000");
    assert!(pending.pending);
    assert_eq!(pending.rejection, Some(Rejection::OutOfRange));
    assert_eq!(model(&d, "draftPort"), "22");
    // Leaving with an invalid draft restores the model.
    send(&mut d, field, A::Blur);
    let restored = state(&d, "draft-port");
    assert_eq!(restored.draft, "22");
    assert!(!restored.pending);
    assert_eq!(model(&d, "draftPort"), "22");
    for invalid in ["0", "080", "-1", "1.5", "１"] {
        let field = id(&d, "draft-port");
        send(&mut d, field, A::Focus);
        let m = replace_all(&d, field, invalid);
        deliver(&mut d, m);
        let field = id(&d, "draft-port");
        send(&mut d, field, A::Blur);
        assert_eq!(model(&d, "draftPort"), "22", "{invalid}");
    }

    // A persisted range field validates before writing the store.
    let port = id(&d, "port");
    send(&mut d, port, A::Focus);
    let m = append(&d, port, "65536");
    deliver(&mut d, m);
    send(&mut d, port, A::Blur);
    assert_eq!(model(&d, "port"), "");
    assert_eq!(state(&d, "port").rejection, Some(Rejection::OutOfRange));
    assert_eq!(memory.writes(), 0);
    let port = id(&d, "port");
    send(&mut d, port, A::Focus);
    let m = append(&d, port, "65535");
    deliver(&mut d, m);
    send(&mut d, port, A::Blur);
    assert_eq!(model(&d, "port"), "65535");
    assert_eq!(memory.get("port").as_deref(), Some("s:65535"));
    // Clearing is valid: an empty field has no value to range-check.
    let port = id(&d, "port");
    send(&mut d, port, A::Focus);
    let m = replace_all(&d, port, "");
    deliver(&mut d, m);
    send(&mut d, port, A::Blur);
    assert_eq!(model(&d, "port"), "");
    assert_eq!(memory.get("port").as_deref(), Some("s:"));

    // A numeric keyboard hint alone is not validation.
    let hint = id(&d, "hint");
    assert_eq!(state(&d, "hint").keyboard, Keyboard::Digits);
    send(&mut d, hint, A::Focus);
    let m = append(&d, hint, "abc");
    deliver(&mut d, m);
    assert_eq!(model(&d, "hint"), "abc");
}

const SHORTCUTS: &str = r#"component App:
  state query = ""
  state name = ""
  state shown = true
  action search(v: string):
    query = v
  action rename(v: string):
    name = v
  action toggle:
    shown = !shown
  view:
    column:
      column display=(shown ? "flex" : "none"):
        input type="search" value=query input=search placeholder="Search" aria-label="Search machines" aria-keyshortcuts="Meta+f Control+f" title="Search machines" testId="machines-search" height=36
      input type="text" value=name input=rename aria-label="Name" testId="name" height=36
      button "Toggle" press=toggle testId="toggle"
"#;

fn chord(control: bool, alt: bool, shift: bool) -> Held {
    Held {
        control,
        alt,
        shift,
        ..Default::default()
    }
}

#[test]
fn search_shortcut_focuses_its_field_without_taking_keys_from_others() {
    let mut d = boot(SHORTCUTS).unwrap();
    let search = id(&d, "machines-search");
    let name = id(&d, "name");
    assert_eq!(d.host.focus(), None);
    // Plain letters, AltGr and undeclared modifier sets are not the shortcut.
    for held in [
        chord(false, false, false),
        chord(true, true, false),
        chord(true, false, true),
        chord(false, true, false),
    ] {
        d.dispatch(Stroke("f", held, false), show).unwrap();
        assert_eq!(d.host.focus(), None);
    }
    // Control+F focuses the search field and types nothing.
    d.dispatch(Stroke("f", chord(true, false, false), false), show)
        .unwrap();
    assert_eq!(d.host.focus(), Some(search.node()));
    assert_eq!(state(&d, "machines-search").draft, "");
    assert_eq!(model(&d, "query"), "");
    send(&mut d, search, A::Blur);

    // A focused field keeps its keys: the shortcut does not take focus or text.
    send(&mut d, name, A::Focus);
    let m = append(&d, name, "ab");
    deliver(&mut d, m);
    d.dispatch(Stroke("f", chord(true, false, false), false), show)
        .unwrap();
    assert_eq!(d.host.focus(), Some(name.node()));
    assert_eq!(state(&d, "name").draft, "ab");
    assert_eq!(model(&d, "name"), "ab");
    assert_eq!(model(&d, "query"), "");
    send(&mut d, name, A::Blur);

    // A hidden search field does not own its shortcut.
    press(&mut d, "toggle");
    assert!(find(&d, "machines-search").is_none());
    d.dispatch(Stroke("f", chord(true, false, false), false), show)
        .unwrap();
    assert_eq!(d.host.focus(), None);
    press(&mut d, "toggle");
    d.dispatch(Stroke("f", chord(true, false, false), false), show)
        .unwrap();
    assert_eq!(d.host.focus(), Some(id(&d, "machines-search").node()));

    // Two visible owners of one chord are ambiguous: neither takes it.
    let twice = SHORTCUTS.replace(
        r#"input type="text" value=name input=rename aria-label="Name""#,
        r#"input type="text" value=name input=rename aria-label="Name" aria-keyshortcuts="Control+f""#,
    );
    let mut t = boot(&twice).unwrap();
    t.dispatch(Stroke("f", chord(true, false, false), false), show)
        .unwrap();
    assert_eq!(t.host.focus(), None);
}

#[test]
fn persisted_fields_require_a_store_and_default_decode_still_refuses() {
    let error = boot(STORED).err().unwrap();
    assert!(
        error.contains("persisted state `host` requires a field settings store"),
        "{error}"
    );
    let plan = contract::compile(STORED).unwrap();
    assert_eq!(
        Program::admit(plan, "/").err().unwrap(),
        "Windows text services are unavailable"
    );
    // The same declarations are admitted with a store.
    let memory = Arc::new(Memory::default());
    assert!(boot_stored(STORED, &memory).is_ok());
    assert!(boot_stored(PORTS, &memory).is_ok());
}

#[test]
fn native_sources_route_revert_shortcuts_and_settings_through_the_general_host() {
    let entry = include_str!("../src/win32/entry.rs");
    let lib = include_str!("../src/lib.rs");
    let dynamic = include_str!("../src/field/dynamic.rs");
    // Escape in a mounted native editor posts Revert outside composition.
    assert!(entry.contains("crate::field::FieldAction::Revert"));
    assert!(entry.contains("!field.store().is_composing()"));
    // The native path still does not emit CancelComposition (host API only).
    assert!(!entry.contains("FieldAction::CancelComposition"));
    // Shortcuts and settings use the general host, not a separate painter.
    assert!(lib.contains("v.mounted.shortcut(host, key, held, repeat)?"));
    assert!(lib.contains("Host::boot_window_settings("));
    assert!(dynamic.contains("settings.prepare("));
    assert!(!lib.contains("wawona-present"));
}

#[test]
fn windows_sharing_a_settings_directory_adopt_and_commit() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("settings");
    let window = || boot_with(STORED, Arc::new(FileBacking::new(&root))).unwrap();
    let mut d = window();
    let host = id(&d, "host");
    send(&mut d, host, A::Focus);
    let m = append(&d, host, "a.example");
    deliver(&mut d, m);
    send(&mut d, host, A::Blur);
    assert_eq!(model(&d, "host"), "a.example");

    // A second window on the same directory adopts the committed value,
    // and its own commit is what a third window reads.
    let mut e = window();
    assert_eq!(model(&e, "host"), "a.example");
    let host = id(&e, "host");
    send(&mut e, host, A::Focus);
    let m = replace_all(&e, host, "b.example");
    deliver(&mut e, m);
    send(&mut e, host, A::Blur);
    assert_eq!(model(&e, "host"), "b.example");
    assert_eq!(model(&window(), "host"), "b.example");
    for w in [&d, &e] {
        assert!(w.field_settings_failures().is_empty());
        // Linux flushes the directory; Windows only reports published.
        #[cfg(unix)]
        assert!(w.field_settings_notices().is_empty());
        #[cfg(windows)]
        assert!(w
            .field_settings_notices()
            .iter()
            .all(|n| n.contains("not proven durable")));
    }
    let mut names: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, [".settings.lock", "host.value"]);
}

/// An inactive field does not own its shortcut, even before the view retires
/// it. Mount-time retirement normally removes inactive fields, so this test
/// makes the owner inactive in the host and strokes before the next frame:
/// the active search field must still be the one unambiguous owner.
#[test]
fn an_inactive_field_does_not_own_a_shared_shortcut_before_retirement() {
    let source = SHORTCUTS
        .replace(
            "  state shown = true\n",
            "  state shown = true\n  state locked = false\n  action lock:\n    locked = true\n",
        )
        .replace(
            r#"      input type="text" value=name input=rename aria-label="Name" testId="name" height=36"#,
            r#"      column inert=locked:
        input type="text" value=name input=rename aria-label="Name" aria-keyshortcuts="Control+f" testId="name" height=36
      button "Lock" press=lock testId="lock""#,
        );
    let mut d = boot(&source).unwrap();
    let search = id(&d, "machines-search");
    let name = id(&d, "name");
    assert!(d.host.field_active(name.node()));
    // Two active owners: ambiguous, neither takes the chord.
    d.dispatch(Stroke("f", chord(true, false, false), false), show)
        .unwrap();
    assert_eq!(d.host.focus(), None);
    // The host makes the name field inert; the view has not retired it yet.
    act(&mut d, "lock");
    assert!(!d.host.field_active(name.node()));
    assert_eq!(find(&d, "name"), Some(name));
    d.dispatch(Stroke("f", chord(true, false, false), false), show)
        .unwrap();
    assert_eq!(d.host.focus(), Some(search.node()));
    assert_eq!(model(&d, "name"), "");
}

/// The tag field's declared action, as Wawona's pair editor declares it: a
/// pasted `tag|Color` pair sets the tag and the tag color together.
const TAGS: &str = r#"fn tabMachineId(enc: string) -> string = enc.slice(0, 64).split("|").slice(0, 2).at(0) ?? ""
fn tabClientKey(enc: string) -> string = enc.slice(0, 64).split("|").slice(0, 2).at(1) ?? "client"
component App:
  state draftTag = ""
  state tagColor = "Blue"
  action setDraftTag(v: string):
    if v.slice(0, 128).split("|").slice(0, 2).length == 2:
      draftTag = tabMachineId(v)
      tagColor = tabClientKey(v)
    else:
      draftTag = v
  view:
    column:
      input type="text" value=draftTag input=setDraftTag aria-label="Comma-separated tags" testId="tag" height=36
      text tagColor testId="color"
"#;

#[test]
fn a_transforming_tag_action_runs_in_the_engine_and_rebuilds_its_editor() {
    let plan = contract::compile(TAGS).unwrap();
    let node = plan
        .nodes
        .iter()
        .find(|n| n.node_type == exact_core_plan::vocab::NodeType::TextInput as u8)
        .unwrap();
    assert!(
        exact_windows::field::admit::mounted(&plan, &node)
            .unwrap()
            .transform
    );

    let mut d = boot(TAGS).unwrap();
    let tag = id(&d, "tag");
    send(&mut d, tag, A::Focus);
    let m = append(&d, tag, "work");
    deliver(&mut d, m);
    // Without a separator the action stores the text as typed: same editor.
    assert_eq!(model(&d, "draftTag"), "work");
    assert_eq!(id(&d, "tag"), tag);

    // An edit queued against the same revision, delivered after the transform.
    let stale = append(&d, tag, "zzz");
    let m = append(&d, tag, "|Red");
    deliver(&mut d, m);
    assert_eq!(model(&d, "draftTag"), "work");
    assert_eq!(model(&d, "tagColor"), "Red");
    assert_eq!(d.host.text("color").as_deref(), Some("Red"));
    let rebuilt = id(&d, "tag");
    assert_ne!(rebuilt, tag);
    assert_eq!(rebuilt.node(), tag.node());
    assert_eq!(d.host.focus(), Some(tag.node()));
    let s = state(&d, "tag");
    assert_eq!((s.draft.as_str(), s.selection.clone()), ("work", 4..4));
    assert!(!s.pending && !s.composing && s.rejection.is_none());
    // The old identity's queued edit is dropped, not applied.
    d.deliver(stale, show).unwrap();
    assert_eq!(model(&d, "draftTag"), "work");
    assert_eq!(id(&d, "tag"), rebuilt);

    // The rebuilt editor keeps editing through the same action.
    let m = append(&d, rebuilt, "s");
    deliver(&mut d, m);
    assert_eq!(model(&d, "draftTag"), "works");
    assert_eq!(id(&d, "tag"), rebuilt);

    // A transform during composition ends it: the model changed the text.
    let m = edit(&d, rebuilt, 5..5, "|Green", true);
    deliver(&mut d, m);
    assert_eq!(model(&d, "draftTag"), "works");
    assert_eq!(model(&d, "tagColor"), "Green");
    let again = id(&d, "tag");
    assert_ne!(again, rebuilt);
    assert!(!state(&d, "tag").composing);
    send(&mut d, again, A::CancelComposition);
    assert_eq!(model(&d, "draftTag"), "works");
    assert_eq!(id(&d, "tag"), again);

    // Blur settles without another dispatch; an unfocused editor cannot commit.
    send(&mut d, again, A::Blur);
    assert_eq!(d.host.focus(), None);
    let m = append(&d, again, "x|Gray");
    deliver(&mut d, m);
    assert_eq!(model(&d, "draftTag"), "works");
    assert_eq!(model(&d, "tagColor"), "Green");
}

fn transforming(body: &str, attributes: &str) -> String {
    format!(
        r#"component App:
  state value = ""
  state other = ""
  state kept = "" persist
  state peer = ""
  action edit(v: string):
{body}
  action peerEdit(v: string):
    peer = v
  view:
    column:
      input type="text" value=value input=edit aria-label="Value" {attributes}
      input type="text" value=peer input=peerEdit aria-label="Peer"
"#
    )
}

#[test]
fn transforming_actions_are_admitted_only_with_checked_effects() {
    let check = |source: &str| {
        let plan = contract::compile(source)
            .unwrap_or_else(|e| panic!("fixture did not compile: {source}: {e:?}"));
        let field = plan
            .nodes
            .iter()
            .find(|n| n.node_type == exact_core_plan::vocab::NodeType::TextInput as u8)
            .unwrap();
        exact_windows::field::admit::mounted(&plan, &field)
    };
    let plain = check(&transforming("    value = v", "")).unwrap();
    assert!(!plain.transform);
    let trimmed = transforming("    value = v.trim()\n    other = v", "");
    assert!(check(&trimmed).unwrap().transform);
    assert!(boot(&trimmed).is_ok());
    for (body, attributes, why) in [
        ("    value = v\n    kept = v", "", "persisted state `kept`"),
        (
            "    value = v\n    peer = v",
            "",
            "the state of a text input",
        ),
        ("    other = v", "", "never stores the field's own state"),
        ("    value = v.replaceAll(\"x\", \"\\n\")", "", "line break"),
        ("    value = v.trim()", "maxlength=8", "maxlength"),
        // Deterministic, but not on the checked list of total calls.
        (
            "    value = encodeURIComponent(v)",
            "",
            "calls `encodeURIComponent`",
        ),
        // A callback is not admitted.
        (
            "    value = v.split(\",\").map(s => s.trim()).join(\",\")",
            "",
            "the effect Map",
        ),
    ] {
        let source = transforming(body, attributes);
        let error = check(&source)
            .err()
            .unwrap_or_else(|| panic!("admitted: {body}"));
        assert!(error.contains(why), "{body}: {error}");
        assert!(boot(&source).is_err(), "{body}");
    }
}

/// Wawona's pair-summary textarea shape: a component that receives the
/// root draft and its setter, inside a routed page with a single-line peer.
const SUMMARY: &str = r#"routes nav:
  home "/":
    pair "/pair"
component App:
  state draftSummary = ""
  state draftName = ""
  state sent = 0
  action open:
    nav = push(nav, path("pair"))
  action leave:
    nav = back(nav)
  action load:
    draftSummary = "one\u{d}\ntwo\u{d}three\n\n"
  action setDraftSummary(v: string):
    draftSummary = v
  action setDraftName(v: string):
    draftName = v
  action send:
    sent = sent + 1
  view:
    column width="100%" height="100%":
      button "Open" press=open testId="open"
      button "Load" press=load testId="load"
      text `${sent}` testId="sent"
      main navigationBack="back" width="100%" height="100%":
        for e in stack(nav) key=e.id:
          column navigationKey=`${e.id}` position="absolute" inset=0:
            if e.name == "home":
              text "Home"
            else:
              input type="text" value=draftName input=setDraftName submit=send aria-label="Name" testId="input-pair-name" height=36
              SummaryForm(summary=draftSummary, setSummary=setDraftSummary)
              button "Back" press=leave testId="back"
component SummaryForm:
  props:
    summary: string
    setSummary: action
  view:
    column box-sizing="border-box" width="100%" padding="12px 16px" gap=8 testId="pair-summary":
      text "Summary" color="-exact-label"
      textarea min-height=96
        value=summary
        input=setSummary
        placeholder="Optional description"
        aria-label="Summary"
        testId="input-pair-summary"
        width="100%"
        min-width=0
        box-sizing="border-box"
"#;

fn field_node(plan: &exact_plan::Plan, test_id: &str) -> exact_plan::NodesRow {
    use exact_core_plan::vocab::{NodeType, PropId};
    plan.nodes
        .iter()
        .find(|n| {
            n.node_type == NodeType::TextInput as u8
                && n.bindings.iter().map(|b| plan.binding(b)).any(|b| {
                    b.id == PropId::TestId as u16
                        && exact_core_plan::direct(plan.code(b.expr), exact_plan::Opcode::Str)
                            .is_some_and(|s| plan.str(exact_plan::StrId(s)) == test_id)
                })
        })
        .unwrap_or_else(|| panic!("no text input {test_id}"))
}

#[test]
fn a_mounted_textarea_edits_lines_without_submitting_or_settling() {
    let plan = contract::compile(SUMMARY).unwrap();
    let b = exact_windows::field::admit::mounted(&plan, &field_node(&plan, "input-pair-summary"))
        .unwrap();
    assert!(b.multiline && !b.transform && b.shortcut.is_none() && b.range.is_none());
    assert_eq!(b.keyboard, Keyboard::Text);
    let name =
        exact_windows::field::admit::mounted(&plan, &field_node(&plan, "input-pair-name")).unwrap();
    assert!(!name.multiline);

    let mut d = boot(SUMMARY).unwrap();
    press(&mut d, "open");
    let summary = id(&d, "input-pair-summary");
    let name = id(&d, "input-pair-name");
    send(&mut d, summary, A::Focus);
    let m = append(&d, summary, "first");
    deliver(&mut d, m);
    // Enter is an edit that inserts LF: no submit, no settle, no rebuild.
    let m = append(&d, summary, "\n");
    deliver(&mut d, m);
    let m = append(&d, summary, "\n");
    deliver(&mut d, m);
    assert_eq!(model(&d, "draftSummary"), "first\n\n");
    assert_eq!(id(&d, "input-pair-summary"), summary);
    assert_eq!(d.host.focus(), Some(summary.node()));
    assert_eq!(d.host.text("sent").as_deref(), Some("0"));
    let s = state(&d, "input-pair-summary");
    assert_eq!((s.selection.clone(), s.pending), (7..7, false));
    // A Submit delivery to a textarea is ignored; the page is not submitted.
    send(
        &mut d,
        summary,
        A::Submit {
            revision: s.revision,
        },
    );
    assert_eq!(d.host.text("sent").as_deref(), Some("0"));
    assert_eq!(d.host.focus(), Some(summary.node()));

    // UTF-16 positions across lines; a surrogate pair is never split.
    let m = append(&d, summary, "🦊");
    deliver(&mut d, m);
    assert_eq!(model(&d, "draftSummary"), "first\n\n🦊");
    assert_eq!(state(&d, "input-pair-summary").selection, 9..9);
    send(&mut d, summary, A::Select(2..9));
    assert_eq!(state(&d, "input-pair-summary").selection, 2..9);
    let split = capture(&d, summary, A::Select(8..8));
    assert!(d.deliver(split, show).is_err());
    let half = edit(&d, summary, 7..8, "x", false);
    assert!(d.deliver(half, show).is_err());
    assert_eq!(model(&d, "draftSummary"), "first\n\n🦊");

    // A CR from the native side never reaches the draft.
    for bad in ["\r", "\r\n", "a\rb", "\0"] {
        let m = append(&d, summary, bad);
        assert!(d.deliver(m, show).is_err(), "{bad:?}");
    }
    assert_eq!(model(&d, "draftSummary"), "first\n\n🦊");

    // Composition across a line break; cancel restores the text and selection.
    send(&mut d, summary, A::Select(3..7));
    let m = edit(&d, summary, 3..7, "かな\nに", true);
    deliver(&mut d, m);
    assert_eq!(model(&d, "draftSummary"), "fir".to_owned() + "かな\nに🦊");
    assert!(state(&d, "input-pair-summary").composing);
    let queued = append(&d, summary, "late");
    send(&mut d, summary, A::CancelComposition);
    assert_eq!(model(&d, "draftSummary"), "first\n\n🦊");
    let restored = id(&d, "input-pair-summary");
    assert_ne!(restored, summary);
    let s = state(&d, "input-pair-summary");
    assert_eq!((s.selection.clone(), s.composing), (3..7, false));
    // The cancelled identity's queued edit is dropped.
    d.deliver(queued, show).unwrap();
    assert_eq!(model(&d, "draftSummary"), "first\n\n🦊");

    // Commit a multiline composition.
    let m = edit(&d, restored, 9..9, "\n終", true);
    deliver(&mut d, m);
    send(&mut d, restored, A::EndComposition);
    assert!(!state(&d, "input-pair-summary").composing);
    assert_eq!(model(&d, "draftSummary"), "first\n\n🦊\n終");

    // Moving to the single-line peer keeps both drafts independent.
    send(&mut d, name, A::Focus);
    let m = append(&d, name, "n");
    deliver(&mut d, m);
    let bad = append(&d, name, "\n");
    assert!(d.deliver(bad, show).is_err());
    assert_eq!(model(&d, "draftName"), "n");
    assert_eq!(model(&d, "draftSummary"), "first\n\n🦊\n終");

    // Route retirement: an edit queued before leaving never lands.
    send(&mut d, restored, A::Focus);
    let stale = append(&d, restored, "gone");
    press(&mut d, "back");
    d.deliver(stale, show).unwrap();
    assert!(find(&d, "input-pair-summary").is_none());
    assert_eq!(model(&d, "draftSummary"), "first\n\n🦊\n終");
    press(&mut d, "open");
    let again = id(&d, "input-pair-summary");
    assert_ne!(again.route, restored.route);
    assert_eq!(state(&d, "input-pair-summary").draft, "first\n\n🦊\n終");
}

#[test]
fn a_textarea_normalizes_line_endings_only_at_its_document_boundary() {
    let mut d = boot(SUMMARY).unwrap();
    press(&mut d, "open");
    let before = id(&d, "input-pair-summary");
    send(&mut d, before, A::Focus);
    let queued = append(&d, before, "old");
    press(&mut d, "load");
    // The external change retires the editor and drops the queued edit.
    d.deliver(queued, show).unwrap();
    assert_eq!(model(&d, "draftSummary"), "one\r\ntwo\rthree\n\n");
    let summary = id(&d, "input-pair-summary");
    assert_ne!(summary, before);
    let s = state(&d, "input-pair-summary");
    // Each CRLF or CR becomes one LF; the empty and trailing lines survive.
    assert_eq!(s.draft, "one\ntwo\nthree\n\n");
    assert_eq!(s.selection, 15..15);
    assert!(!s.pending);
    // An unedited textarea never writes its normalized text back.
    send(&mut d, summary, A::Focus);
    send(&mut d, summary, A::Revert);
    send(&mut d, summary, A::Blur);
    assert_eq!(model(&d, "draftSummary"), "one\r\ntwo\rthree\n\n");
    assert_eq!(id(&d, "input-pair-summary"), summary);
    // Typing commits the editor's LF text, keeping every intentional break.
    send(&mut d, summary, A::Focus);
    let m = append(&d, summary, "x");
    deliver(&mut d, m);
    assert_eq!(model(&d, "draftSummary"), "one\ntwo\nthree\n\nx");
    assert_eq!(id(&d, "input-pair-summary"), summary);
    assert!(!state(&d, "input-pair-summary").pending);
}

fn textarea(attributes: &str, body: &str) -> String {
    format!(
        r#"component App:
  state value = ""
  state other = ""
  action edit(v: string):
{body}
  action send:
    other = "sent"
  view:
    column:
      textarea {attributes}
"#
    )
}

#[test]
fn mounted_textareas_refuse_single_line_affordances() {
    let good = textarea(
        r#"value=value input=edit aria-label="Notes" maxlength=64"#,
        "    value = v",
    );
    let mut d = boot(&good).unwrap();
    let notes = d.mounted_fields()[0].id;
    send(&mut d, notes, A::Focus);
    let m = edit(&d, notes, 0..0, "a\nb", false);
    deliver(&mut d, m);
    assert_eq!(model(&d, "value"), "a\nb");
    // maxlength counts UTF-16 units, LF included.
    let long = append(&d, notes, &"x".repeat(62));
    assert!(d.deliver(long, show).is_err());
    let change = textarea(
        r#"value=value change=edit aria-label="Notes""#,
        "    value = v",
    );
    assert!(boot(&change).is_ok());

    for (attributes, body, why) in [
        (
            r#"type="search" value=value input=edit aria-label="Notes""#,
            "    value = v",
            "keyboard",
        ),
        (
            r#"inputmode="numeric" value=value input=edit aria-label="Notes""#,
            "    value = v",
            "keyboard",
        ),
        (
            r#"value=value input=edit aria-label="Notes" min="1" max="9""#,
            "    value = v",
            "range",
        ),
        (
            r#"value=value input=edit aria-label="Notes" aria-keyshortcuts="Control+f""#,
            "    value = v",
            "aria-keyshortcuts",
        ),
        (
            r#"value=value input=edit aria-label="Notes""#,
            "    value = v.trim()",
            "transforming",
        ),
        (
            r#"value=value input=edit aria-label="Notes""#,
            "    value = v\n    other = v",
            "transforming",
        ),
    ] {
        let source = textarea(attributes, body);
        let plan = contract::compile(&source)
            .unwrap_or_else(|e| panic!("fixture did not compile: {attributes}: {e:?}"));
        let field = plan
            .nodes
            .iter()
            .find(|n| n.node_type == exact_core_plan::vocab::NodeType::TextInput as u8)
            .unwrap();
        let error = exact_windows::field::admit::mounted(&plan, &field)
            .err()
            .unwrap_or_else(|| panic!("admitted: {attributes} {body}"));
        assert!(error.contains(why), "{attributes}: {error}");
        assert!(boot(&source).is_err(), "{attributes}");
    }
    // The default host still refuses mounted textareas as before.
    assert_eq!(
        Program::admit(contract::compile(&good).unwrap(), "/")
            .err()
            .unwrap(),
        "Windows text services are unavailable"
    );
}

/// A transforming action that changes root state another visible field
/// depends on, structurally (a condition) rather than through its value.
const DEPENDENT: &str = r#"component App:
  state draftTag = ""
  state mode = "a"
  state peer = "p"
  state port = "1"
  action setDraftTag(v: string):
    draftTag = v.trim()
    mode = v.trim()
  action setPeer(v: string):
    peer = v
  action setPort(v: string):
    port = v
  view:
    column:
      input type="text" value=draftTag input=setDraftTag aria-label="Tag" testId="tag" height=36
      if mode == "b":
        input type="text" value=peer change=setPeer aria-label="Peer B" testId="peer-b" height=36
      else:
        input type="text" value=peer change=setPeer aria-label="Peer" testId="peer" height=36
      input type="text" value=port change=setPort min="1" max="9" aria-label="Port" testId="port" height=36
"#;

#[test]
fn a_transform_that_changes_another_fields_dependency_leaves_no_stale_draft() {
    let plan = contract::compile(DEPENDENT).unwrap();
    assert!(
        exact_windows::field::admit::mounted(&plan, &field_node(&plan, "tag"))
            .unwrap()
            .transform
    );
    let mut d = boot(DEPENDENT).unwrap();
    let peer = id(&d, "peer");
    let port = id(&d, "port");
    let tag = id(&d, "tag");
    // A change-committed peer holds a draft until focus leaves it.
    send(&mut d, peer, A::Focus);
    let m = append(&d, peer, "eer");
    deliver(&mut d, m);
    assert!(state(&d, "peer").pending);
    // A refused commit (out of range) leaves no draft behind either.
    send(&mut d, port, A::Focus);
    assert_eq!(model(&d, "peer"), "peer");
    let m = append(&d, port, "0");
    deliver(&mut d, m);
    assert!(state(&d, "port").pending);
    let queued_peer = append(&d, peer, "zzz");
    send(&mut d, tag, A::Focus);
    let s = state(&d, "port");
    assert_eq!((s.draft.as_str(), s.pending), ("1", false));
    assert_eq!(model(&d, "port"), "1");

    // The transform changes mode, which the peer's condition reads.
    let m = append(&d, tag, " b ");
    deliver(&mut d, m);
    assert_eq!(model(&d, "draftTag"), "b");
    assert_eq!(model(&d, "mode"), "b");
    assert!(find(&d, "peer").is_none());
    let peer_b = id(&d, "peer-b");
    assert_ne!(peer_b.declaration, peer.declaration);
    // The remounted peer starts from the model; the old identity's edit is dropped.
    d.deliver(queued_peer, show).unwrap();
    assert_eq!(model(&d, "peer"), "peer");
    for f in d.mounted_fields() {
        assert!(!f.pending && !f.composing, "{:?} {:?}", f.id, f.draft);
    }
    // The port's refusal notice stays until its next commit; its draft does not.
    assert_eq!(state(&d, "port").rejection, Some(Rejection::OutOfRange));
    assert!(state(&d, "tag").rejection.is_none() && state(&d, "peer-b").rejection.is_none());
    assert_eq!(state(&d, "peer-b").draft, "peer");
    assert_eq!(d.host.focus(), Some(tag.node()));

    // Limitation: the validator's secondary-input check sees only a direct
    // LoadSlot value. An input whose value is computed from mode is not
    // recognized as mode's text input, so the transform alone is admitted;
    // the mounted host still refuses the computed input itself.
    let computed = DEPENDENT.replace(
        r#"value=port change=setPort min="1" max="9""#,
        r#"value=mode.trim() change=setPort"#,
    );
    let plan = contract::compile(&computed).unwrap();
    assert!(
        exact_windows::field::admit::mounted(&plan, &field_node(&plan, "tag"))
            .unwrap()
            .transform
    );
    let error = boot(&computed).err().unwrap();
    assert!(error.contains("bind the field value directly"), "{error}");
}
