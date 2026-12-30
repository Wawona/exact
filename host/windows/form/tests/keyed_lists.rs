#![cfg(feature = "apps")]
//! Keyed list rows: a role="list" whose keyed for repeats one role="listitem"
//! holding one plain button. Identity is the row's key, never its position.
use exact_windows_editor::Document;
use exact_windows_form::{AppPlan, ButtonId, Form, Page};

const ROWS: &str = r#"type Row = { id: string, title: string }
component KeyedRows:
  state query = ""
  state selected = "none"
  state reversed = false
  state renamed = false
  state extra = false
  state empty = false
  state presses = 0
  derive alpha = Row(id="alpha", title=(renamed ? "Alpha renamed" : "Alpha"))
  derive beta = Row(id="beta", title="Beta")
  derive gamma = Row(id="gamma", title="Gamma")
  derive ordered = extra ? (reversed ? [beta, gamma, alpha] : [alpha, gamma, beta]) : (reversed ? [beta, alpha] : [alpha, beta])
  action search(value: string):
    query = value
  action choose(value: string):
    selected = value
    presses = presses + 1
  action reverse():
    reversed = !reversed
  action rename():
    renamed = !renamed
  action add():
    extra = !extra
  action clear():
    empty = !empty
  view:
    row width="100%" height="100%":
      column width=260 flex-shrink=0 padding=12 gap=8:
        input value=query input=search placeholder="Search" aria-label="Search" height=32
        column role="list" aria-label="Rows" width="100%" gap=4:
          for item in ordered.filter(x => !empty && x.title.toLowerCase().includes(query)) key=item.id:
            row role="listitem" id=item.id height=32:
              button press=choose(item.id) height=32 width=200:
                text item.title
      column flex=1 padding=20 gap=12:
        text selected height=32
        text `${presses}` height=32
        button "Reverse" press=reverse height=32 width=120
        button "Rename" press=rename height=32 width=120
        button "Add" press=add height=32 width=120
        button "Clear" press=clear height=32 width=120
"#;

fn open(source: &str) -> Form {
    let bytes = contract::compile(source)
        .expect("lower actual Contract")
        .encode();
    let AppPlan::Form(plan) = AppPlan::decode(&bytes, "/").expect("admit keyed rows") else {
        panic!("not a form");
    };
    plan.open((640, 480)).expect("open form")
}

fn admits(source: &str) -> bool {
    let plan = contract::compile(source).expect("lower fixture");
    AppPlan::decode(&plan.encode(), "/").is_ok()
}

const CONTROLS: [&str; 4] = ["Reverse", "Rename", "Add", "Clear"];

/// The list's rows in tab (reading) order, by caption.
fn rows(page: &Page) -> Vec<(ButtonId, String)> {
    let mut rows: Vec<_> = page
        .buttons
        .iter()
        .filter(|b| !CONTROLS.contains(&b.caption.as_str()))
        .collect();
    rows.sort_by_key(|b| b.index);
    rows.into_iter()
        .map(|b| (b.id, b.caption.clone()))
        .collect()
}

fn control(page: &Page, caption: &str) -> ButtonId {
    page.buttons
        .iter()
        .find(|b| b.caption == caption)
        .unwrap()
        .id
}

fn row(page: &Page, caption: &str) -> ButtonId {
    rows(page)
        .into_iter()
        .find(|(_, c)| c == caption)
        .unwrap()
        .0
}

fn labels(page: &Page) -> Vec<&str> {
    page.labels.iter().map(|l| l.text.as_str()).collect()
}

/// Present the staged page and press one of its buttons.
fn press(form: &mut Form, id: ButtonId) -> Page {
    let page = form.stage().unwrap();
    let revision = page.revision;
    form.present(page.painted).unwrap();
    form.press(id, revision).unwrap();
    form.stage().unwrap()
}

#[test]
fn keyed_rows_keep_identity_through_update_reorder_insert_and_remove() {
    let mut form = open(ROWS);
    let page = form.stage().unwrap();
    let start = rows(&page);
    assert_eq!(
        start.iter().map(|r| r.1.as_str()).collect::<Vec<_>>(),
        ["Alpha", "Beta"]
    );
    let (alpha, beta) = (start[0].0, start[1].0);
    assert_ne!(alpha, beta);
    // Tab order: the search field, then the rows in data order, then the controls.
    let index = |page: &Page, id| page.buttons.iter().find(|b| b.id == id).unwrap().index;
    assert_eq!((index(&page, alpha), index(&page, beta)), (1, 2));

    // Update: a renamed row keeps its key's press target.
    let renamed = press(&mut form, control(&page, "Rename"));
    assert_eq!(rows(&renamed)[0], (alpha, "Alpha renamed".into()));
    assert_eq!(rows(&renamed)[1], (beta, "Beta".into()));

    // Reorder: identity follows the key, and so does the keyboard order.
    let reordered = press(&mut form, control(&renamed, "Reverse"));
    assert_eq!(
        rows(&reordered),
        [(beta, "Beta".into()), (alpha, "Alpha renamed".into())]
    );
    assert_eq!((index(&reordered, beta), index(&reordered, alpha)), (1, 2));

    // Insertion: a new key gets a new target and the others keep theirs.
    let inserted = press(&mut form, control(&reordered, "Add"));
    let now = rows(&inserted);
    assert_eq!(
        now.iter().map(|r| r.1.as_str()).collect::<Vec<_>>(),
        ["Beta", "Gamma", "Alpha renamed"]
    );
    let gamma = now[1].0;
    assert!(gamma != alpha && gamma != beta);
    assert_eq!((now[0].0, now[2].0), (beta, alpha));
    let inserted_revision = inserted.revision;
    // A row mounted at this revision cannot be pressed from an earlier frame.
    form.present(inserted.painted).unwrap();
    assert!(form.press(gamma, reordered.revision).is_err());
    let inserted = form.stage().unwrap();

    // Removal retires the removed key; an event for it is stale.
    let removed = press(&mut form, control(&inserted, "Add"));
    assert_eq!(
        rows(&removed),
        [(beta, "Beta".into()), (alpha, "Alpha renamed".into())]
    );
    assert!(!form.accepts_button(gamma, inserted_revision));
    assert!(form.press(gamma, inserted_revision).is_err());

    // Reinsertion is a new mount, never the retired one.
    let again = press(&mut form, control(&removed, "Add"));
    let fresh = row(&again, "Gamma");
    assert_ne!(fresh, gamma);
    let again_revision = again.revision;
    form.present(again.painted).unwrap();
    // Even from the current frame, the retired mount never reaches the new row.
    assert!(form.press(gamma, inserted_revision).is_err());
    assert!(form.press(gamma, again_revision).is_err());
    form.press(fresh, again_revision).unwrap();
    assert!(labels(&form.stage().unwrap()).contains(&"gamma"));
}

#[test]
fn keyed_rows_select_by_key_and_route_repeated_presses() {
    let mut form = open(ROWS);
    let page = form.stage().unwrap();
    let (alpha, beta) = (row(&page, "Alpha"), row(&page, "Beta"));
    let chose = press(&mut form, beta);
    assert!(labels(&chose).contains(&"beta"));
    assert!(labels(&chose).contains(&"1"));
    // Repeated routing: the same mount routes to the same key every time.
    let twice = press(&mut form, beta);
    let thrice = press(&mut form, beta);
    assert!(labels(&twice).contains(&"2"));
    assert!(labels(&thrice).contains(&"3"));
    assert!(labels(&thrice).contains(&"beta"));
    // After a reorder the row in the first position is Beta, and Alpha's target
    // still selects alpha, not whatever now sits where Alpha was.
    let reordered = press(&mut form, control(&thrice, "Reverse"));
    assert_eq!(rows(&reordered)[0].0, beta);
    let chose = press(&mut form, alpha);
    assert!(labels(&chose).contains(&"alpha"));
    assert!(labels(&chose).contains(&"4"));
    // Filtering out the selected key leaves the selection in state, not in a row.
    let mut input = Document::new(chose.fields[0].field, chose.revision, "").unwrap();
    let revision = chose.revision;
    form.present(chose.painted).unwrap();
    form.edit(input.replace(0..0, "beta").unwrap().unwrap())
        .unwrap();
    let filtered = form.stage().unwrap();
    assert_eq!(rows(&filtered), [(beta, "Beta".into())]);
    assert!(labels(&filtered).contains(&"alpha"));
    assert!(form.press(alpha, revision).is_err());
}

#[test]
fn keyed_rows_empty_data_and_stale_events() {
    let mut form = open(ROWS);
    let page = form.stage().unwrap();
    let alpha = row(&page, "Alpha");
    let first = page.revision;
    // An event for a frame that was never shown is refused.
    assert!(form.press(alpha, first).is_err());
    let cleared = press(&mut form, control(&page, "Clear"));
    assert!(rows(&cleared).is_empty());
    assert_eq!(cleared.buttons.len(), CONTROLS.len());
    let cleared_revision = cleared.revision;
    assert!(form.press(alpha, first).is_err());
    let restored = press(&mut form, control(&cleared, "Clear"));
    assert_eq!(rows(&restored).len(), 2);
    let new_alpha = row(&restored, "Alpha");
    assert_ne!(new_alpha, alpha);
    assert!(form.press(alpha, first).is_err());
    assert!(form.press(alpha, cleared_revision).is_err());
    // A displayed revision newer than the shown frame is refused.
    let restored_revision = restored.revision;
    form.present(restored.painted).unwrap();
    assert!(form.press(new_alpha, restored_revision + 1).is_err());
    form.press(new_alpha, restored_revision).unwrap();
    assert!(labels(&form.stage().unwrap()).contains(&"alpha"));
}

#[test]
fn keyed_rows_name_each_button_by_its_item() {
    let form = open(ROWS);
    let page = form.stage().unwrap();
    // The accessible name is the item's caption; a row never shows a second label.
    for (_, caption) in rows(&page) {
        assert!(!labels(&page).contains(&caption.as_str()));
    }
    assert_eq!(page.labels.len(), 2);
    assert!(page.buttons.iter().all(|b| !b.caption.is_empty()));
    let mut order: Vec<_> = page.buttons.iter().map(|b| b.index).collect();
    order.sort();
    assert_eq!(order, (1..=page.buttons.len()).collect::<Vec<_>>());
}

const SCALAR: &str = r#"component ScalarRows:
  state query = ""
  state selected = "none"
  state reversed = false
  action search(value: string):
    query = value
  action choose(value: string):
    selected = value
  action reverse():
    reversed = !reversed
  view:
    row width="100%" height="100%":
      column width=260 flex-shrink=0 padding=12 gap=8:
        input value=query input=search aria-label="Search" height=32
        column role="list" aria-label="Names" width="100%" gap=4:
          for name in (reversed ? ["Beta", "Alpha"] : ["Alpha", "Beta"]).filter(x => x.toLowerCase().includes(query)) key=name:
            row role="listitem" id=name height=32:
              button press=choose(name) height=32 width=200:
                text name
      column flex=1 padding=20 gap=12:
        text selected height=32
        button "Reverse" press=reverse height=32 width=120
"#;

#[test]
fn scalar_keyed_rows_reorder_by_key() {
    let mut form = open(SCALAR);
    let page = form.stage().unwrap();
    let find = |page: &Page, c: &str| page.buttons.iter().find(|b| b.caption == c).unwrap().id;
    let (alpha, beta) = (find(&page, "Alpha"), find(&page, "Beta"));
    let reordered = press(&mut form, find(&page, "Reverse"));
    assert_eq!(find(&reordered, "Alpha"), alpha);
    assert_eq!(find(&reordered, "Beta"), beta);
    let chose = press(&mut form, alpha);
    assert!(labels(&chose).contains(&"Alpha"));
}

#[test]
fn keyed_rows_refuse_ambiguous_or_unsafe_keys_at_projection_and_dispatch() {
    for source in [
        ROWS.replace(r#"id="beta""#, r#"id="alpha""#),
        ROWS.replace(r#"id="beta""#, r#"id="""#),
        ROWS.replace(r#"title="Beta""#, r#"title="""#),
    ] {
        let form = open(&source);
        assert!(form.stage().is_err(), "{source}");
    }
    // A key that becomes ambiguous refuses the press of a held frame.
    let source = ROWS.replace(r#"id="gamma""#, r#"id=(extra ? "alpha" : "gamma")"#);
    let mut form = open(&source);
    let page = form.stage().unwrap();
    let alpha = row(&page, "Alpha");
    let add = control(&page, "Add");
    let revision = page.revision;
    form.present(page.painted).unwrap();
    form.press(add, revision).unwrap();
    assert!(form.stage().is_err());
    assert!(form.press(alpha, revision).is_err());
}

#[test]
fn keyed_rows_admit_only_the_keyed_listitem_button_shape() {
    assert!(admits(ROWS));
    assert!(admits(SCALAR));
    let two_lists = ROWS.replace(
        "        text selected height=32\n",
        "        text selected height=32\n        column role=\"list\" aria-label=\"Rows\":\n          text \"Other\"\n",
    );
    for source in [
        ROWS.replace(r#"role="list""#, r#"role="group""#),
        ROWS.replace(r#"role="listitem" "#, ""),
        ROWS.replace(r#"aria-label="Rows" "#, ""),
        ROWS.replace("id=item.id ", ""),
        ROWS.replace("id=item.id ", "id=item.title "),
        ROWS.replace("key=item.id:", r#"key=(item.id + "!"):"#),
        ROWS.replace("press=choose(item.id)", "press=choose(selected)"),
        ROWS.replace("press=choose(item.id)", r#"press=choose(item.id + "!")"#),
        ROWS.replace("text item.title", r#"text (item.title + "!")"#),
        ROWS.replace("text item.title", r#"text "Same""#),
        ROWS.replace(
            "              button press=choose(item.id) height=32 width=200:\n                text item.title\n",
            "              button press=choose(item.id) height=32 width=200:\n                text item.title\n              button press=choose(item.title) height=32 width=40:\n                text item.title\n",
        ),
        ROWS.replace(
            "              button press=choose(item.id) height=32 width=200:\n                text item.title\n",
            "              input value=query input=search aria-label=\"Repeated\" height=32\n",
        ),
        ROWS.replace(
            "              button press=choose(item.id) height=32 width=200:\n                text item.title\n",
            "              column:\n                for part in [item.title] key=part:\n                  button press=choose(part) height=32 width=200:\n                    text part\n",
        ),
        ROWS.replace(
            "          for item in",
            "          text \"Header\"\n          for item in",
        ),
        two_lists,
    ] {
        assert!(!admits(&source), "{source}");
    }
}
