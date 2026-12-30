//! Keyed rows reach the general Windows display through a packaged provider.
//!
//! The rows come from a resource answered by `Sources`/`Calls`, the product
//! entry used by `run_with_calls`. Shared regions keep each row's identity by
//! key; pointer messages from an earlier frame are cancelled.
use exact_plan::Value;
use exact_scene::{state, Authored, Role};
use exact_windows::{Answer, Calls, Display, Frame, Input::*, Sources};
use std::sync::mpsc::{channel, Receiver, Sender};

const SOURCE: &str = r#"type Item = { id: string, name: string, note: string }
component App:
  state generation = 0
  state chosen = ""
  state started = ""
  resource items = rows(generation) as shape Item[] else empty()
  action reload:
    generation = generation + 1
  action choose(id: string):
    chosen = id
  action start(id: string):
    started = id
  view:
    column:
      text `Chosen ${chosen}` testId="chosen"
      text `Started ${started}` testId="started"
      button press=reload testId="reload":
        text "Reload"
      for item in items key=item.id:
        button appearance="none" press=choose(item.id) aria-selected=(chosen == item.id) aria-label=item.name testId=`pick-${item.id}` padding="4px 8px":
          row align-items="center" gap=8:
            column width=12 height=12 border-radius=999 background-color=(chosen == item.id ? "AccentColor" : "transparent")
            text item.name
      for item in items key=item.id:
        button press=start(item.id) aria-label=`Start ${item.name}` testId=`start-${item.id}` padding="6px 8px":
          text item.name
          text item.note
"#;

struct Rows(Sender<(String, Answer)>);
impl Calls for Rows {
    fn call(&mut self, name: &str, args: &[Value], answer: Answer) {
        assert_eq!(name, "rows");
        self.0.send((format!("{args:?}"), answer)).unwrap();
    }
}
impl Sources for Rows {
    const NAMES: &'static [&'static str] = &["rows"];
}

fn rows(items: &[(&str, &str)]) -> Value {
    Value::list(
        items
            .iter()
            .map(|(id, name)| {
                Value::record(vec![
                    Value::str(id),
                    Value::str(name),
                    Value::str(&format!("{name} note")),
                ])
            })
            .collect(),
    )
}

fn show(frame: Frame, _: (u32, u32)) -> Result<Frame, String> {
    Ok(frame)
}

struct Window {
    display: Display<Rows>,
    answers: Receiver<(String, Answer)>,
}

impl Window {
    fn open(source: &str) -> Result<Self, String> {
        let (tx, answers) = channel();
        let plan = contract::compile(source).map_err(|e| format!("{e:?}"))?;
        let display = Display::with_calls(plan, Rows(tx), (480, 640), 96, || {})?;
        Ok(Self { display, answers })
    }

    fn answer(&mut self, items: &[(&str, &str)]) -> Result<(), String> {
        let (_, answer) = self.answers.try_recv().expect("no pending rows call");
        answer.give(Ok(rows(items)));
        self.display.dispatch(Tick, show).map(|_| ())
    }

    fn node(&self, test_id: &str) -> Option<u32> {
        self.display.host.find(test_id)
    }

    fn center(&self, node: u32) -> (i32, i32) {
        let control = self
            .display
            .host
            .presented()
            .unwrap()
            .controls
            .iter()
            .find(|c| c.node == node)
            .expect("control not presented");
        (
            control.rect.x + control.rect.w as i32 / 2,
            control.rect.y + control.rect.h as i32 / 2,
        )
    }

    fn click(&mut self, node: u32) {
        let (x, y) = self.center(node);
        let targets = self.display.targets();
        let (down, up) = (targets.capture(Down(x, y)), targets.capture(Up(x, y)));
        self.display.deliver(down, show).unwrap();
        self.display.deliver(up, show).unwrap();
    }

    /// Presented controls in paint order with their scene role, name and selection.
    fn controls(&self) -> Vec<(Option<Role>, String, bool)> {
        let scene = self.display.host.snapshot();
        self.display
            .host
            .presented()
            .unwrap()
            .controls
            .iter()
            .map(|c| {
                let selected = scene
                    .row::<Authored>(c.node)
                    .is_some_and(|(a, _)| a.state & state::SELECTED != 0);
                (
                    scene.role(c.node),
                    scene.name(c.node).unwrap_or_default(),
                    selected,
                )
            })
            .collect()
    }

    fn names(&self) -> Vec<String> {
        self.controls()
            .into_iter()
            .map(|(_, name, _)| name)
            .collect()
    }
}

#[test]
fn seeded_resource_rows_keep_key_identity_selection_and_order() {
    let mut w = Window::open(SOURCE).unwrap();
    w.display.dispatch(Expose, show).unwrap();
    assert_eq!(w.names(), ["Reload"]);
    w.answer(&[("a", "Alpha"), ("b", "Beta"), ("c", "Gamma")])
        .unwrap();
    assert_eq!(
        w.names(),
        [
            "Reload",
            "Alpha",
            "Beta",
            "Gamma",
            "Start Alpha",
            "Start Beta",
            "Start Gamma"
        ]
    );
    assert!(w
        .controls()
        .iter()
        .all(|(role, _, selected)| *role == Some(Role::Button) && !selected));
    let (a, b, c) = (
        w.node("pick-a").unwrap(),
        w.node("pick-b").unwrap(),
        w.node("pick-c").unwrap(),
    );
    let start_b = w.node("start-b").unwrap();

    w.click(b);
    assert_eq!(w.display.host.text("chosen").as_deref(), Some("Chosen b"));
    let selected: Vec<_> = w
        .controls()
        .into_iter()
        .filter(|(_, _, s)| *s)
        .map(|(_, n, _)| n)
        .collect();
    assert_eq!(selected, ["Beta"]);

    // A press captured on the old frame must not reach whatever row lands there next.
    let (ax, ay) = w.center(a);
    let targets = w.display.targets();
    let (stale_down, stale_up) = (targets.capture(Down(ax, ay)), targets.capture(Up(ax, ay)));

    // Reorder, remove a and insert d through the same resource.
    w.click(w.node("reload").unwrap());
    let (args, answer) = w.answers.try_recv().expect("reload did not ask again");
    assert_eq!(args, "[Number(1.0)]");
    answer.give(Ok(rows(&[("c", "Gamma"), ("b", "Beta"), ("d", "Delta")])));
    w.display.dispatch(Tick, show).unwrap();
    w.display.deliver(stale_down, show).unwrap();
    w.display.deliver(stale_up, show).unwrap();
    assert_eq!(w.display.host.text("chosen").as_deref(), Some("Chosen b"));

    assert_eq!(w.node("pick-a"), None);
    assert_eq!(
        w.node("pick-b"),
        Some(b),
        "row b kept its node across the reorder"
    );
    assert_eq!(
        w.node("pick-c"),
        Some(c),
        "row c kept its node across the reorder"
    );
    assert_eq!(w.node("start-b"), Some(start_b));
    assert_eq!(
        w.names(),
        [
            "Reload",
            "Gamma",
            "Beta",
            "Delta",
            "Start Gamma",
            "Start Beta",
            "Start Delta"
        ]
    );
    let selected: Vec<_> = w
        .controls()
        .into_iter()
        .filter(|(_, _, s)| *s)
        .map(|(_, n, _)| n)
        .collect();
    assert_eq!(
        selected,
        ["Beta"],
        "selection follows the key, not the position"
    );

    // The moved row's action carries its own key.
    w.click(w.node("start-d").unwrap());
    assert_eq!(w.display.host.text("started").as_deref(), Some("Started d"));
    w.click(c);
    assert_eq!(w.display.host.text("chosen").as_deref(), Some("Chosen c"));

    // Empty data removes every row control.
    w.click(w.node("reload").unwrap());
    w.answer(&[]).unwrap();
    assert_eq!(w.names(), ["Reload"]);
    assert_eq!(w.node("pick-c"), None);
}

#[test]
fn seeded_repeated_and_empty_keys_keep_the_shared_engine_semantics() {
    // Contract admits repeated and empty keys on every host. This display binds a
    // press to the row instance under the pointer, never to a key lookup, so it
    // adds no refusal of its own. Selection by key then marks both repeated rows.
    let mut w = Window::open(SOURCE).unwrap();
    w.display.dispatch(Expose, show).unwrap();
    w.answer(&[("a", "Alpha"), ("a", "Again")]).unwrap();
    assert_eq!(
        w.names(),
        ["Reload", "Alpha", "Again", "Start Alpha", "Start Again"]
    );
    let again = w.display.host.presented().unwrap().controls[2].node;
    w.click(again);
    assert_eq!(w.display.host.text("chosen").as_deref(), Some("Chosen a"));
    let selected: Vec<_> = w
        .controls()
        .into_iter()
        .filter(|(_, _, s)| *s)
        .map(|(_, n, _)| n)
        .collect();
    assert_eq!(selected, ["Alpha", "Again"]);

    let mut w = Window::open(SOURCE).unwrap();
    w.display.dispatch(Expose, show).unwrap();
    w.answer(&[("", "Blank")]).unwrap();
    assert_eq!(w.names(), ["Reload", "Blank", "Start Blank"]);
    w.click(w.node("start-").unwrap());
    assert_eq!(w.display.host.text("started").as_deref(), Some("Started "));
}

#[test]
fn seeded_rich_row_blockers_are_refused_before_a_window() {
    let symbol = SOURCE.replace(
        "            text item.name\n      for",
        "            text item.name\n            image \"symbol:forward-chevron\" width=14 height=14\n      for",
    );
    assert_ne!(symbol, SOURCE);
    // A portable symbol in a row is drawn by the shared painter (symbol_images.rs).
    assert!(Window::open(&symbol).is_ok(), "refused a symbol image");
    let unknown = symbol.replace("symbol:forward-chevron", "symbol:sf/chevron.right.2");
    let error = Window::open(&unknown)
        .err()
        .expect("admitted a symbol with no portable outline");
    assert!(error.contains("cannot display symbol:sf/"), "{error}");
    let field = SOURCE.replace(
        "          text item.note\n",
        "          text item.note\n          input type=\"text\" value=item.note aria-label=\"Note\"\n",
    );
    assert_ne!(field, SOURCE);
    let error = Window::open(&field).err().expect("admitted a row field");
    assert!(error.contains("text services"), "{error}");
}
