#![cfg(feature = "apps")]
use exact_windows_editor::Document;
use exact_windows_form::AppPlan;

const SOURCE: &str = r#"component KeyedNavigation:
  state query = ""
  state selected = "Alpha"
  state reversed = false
  action search(value: string):
    query = value
  action choose(value: string):
    selected = value
  action reverse():
    reversed = !reversed
  view:
    row width="100%" height="100%":
      column width=240 flex-shrink=0 padding=12 gap=8:
        input value=query input=search placeholder="Search" aria-label="Search" height=32
        column role="listbox" aria-label="Names" height=150 width="100%":
          for item in (reversed ? ["Beta", "Alpha"] : ["Alpha", "Beta"]).filter(x => x.toLowerCase().includes(query)) key=item:
            button appearance="none" role="option" aria-selected=(selected == item) press=choose(item) height=32 width="100%":
              text item
      column flex=1 padding=20 gap=12:
        text selected height=32
        button "Reverse" press=reverse height=32 width=120
"#;
fn open(source: &str) -> exact_windows_form::Form {
    let bytes = contract::compile(source)
        .expect("lower actual Contract")
        .encode();
    let AppPlan::Form(plan) = AppPlan::decode(&bytes, "/").expect("admit keyed form") else {
        panic!("not a form");
    };
    plan.open((640, 480)).expect("open form")
}

#[test]
fn keyed_options_reorder_dispatch_and_reject_stale_events() {
    let mut form = open(SOURCE);
    let page = form.stage().unwrap();
    let alpha = page.navigation[0].rows[0].id;
    let beta = page.navigation[0].rows[1].id;
    let reverse = page
        .buttons
        .iter()
        .find(|b| b.caption == "Reverse")
        .unwrap()
        .id;
    assert_eq!(page.navigation[0].rows[0].caption, "Alpha");
    assert!(page.navigation[0].rows[0].selected);
    let mut input = Document::new(page.fields[0].field, page.revision, "").unwrap();
    let revision = page.revision;
    form.present(page.painted).unwrap();
    form.press(beta, revision).unwrap();
    let selected = form.stage().unwrap();
    assert!(selected.navigation[0].rows[1].selected);
    assert!(selected.labels.iter().any(|l| l.text == "Beta"));
    let revision = selected.revision;
    form.present(selected.painted).unwrap();
    form.press(reverse, revision).unwrap();
    let reordered = form.stage().unwrap();
    assert_eq!(reordered.navigation[0].rows[0].id, beta);
    assert_eq!(reordered.navigation[0].rows[1].id, alpha);
    assert!(reordered.navigation[0].rows[0].selected);
    let old_revision = reordered.revision;
    form.present(reordered.painted).unwrap();
    form.edit(input.replace(0..0, "alpha").unwrap().unwrap())
        .unwrap();
    let filtered = form.stage().unwrap();
    assert_eq!(filtered.navigation[0].rows.len(), 1);
    assert_eq!(filtered.navigation[0].rows[0].id, alpha);
    assert!(!filtered.navigation[0].rows[0].selected);
    form.present(filtered.painted).unwrap();
    assert!(form.press(beta, old_revision).is_err());
    form.edit(input.replace(0..5, "").unwrap().unwrap())
        .unwrap();
    let restored = form.stage().unwrap();
    assert_eq!(restored.navigation[0].rows.len(), 2);
    let restored_beta = &restored.navigation[0].rows[0];
    assert_eq!(restored_beta.caption, "Beta");
    assert!(restored_beta.selected);
    assert_ne!(restored_beta.id, beta);
    let fresh_beta = restored_beta.id;
    let restored_rev = restored.revision;
    form.present(restored.painted).unwrap();
    assert!(form.press(beta, old_revision).is_err());
    form.press(fresh_beta, restored_rev).unwrap();
}

#[test]
fn refuses_duplicate_or_unsafe_keys_at_projection() {
    for source in [
        SOURCE
            .replace(r#"["Alpha", "Beta"]"#, r#"["Alpha", "Alpha"]"#)
            .replace(r#"selected = "Alpha""#, r#"selected = "None""#),
        SOURCE.replace(r#"["Alpha", "Beta"]"#, r#"["", "Beta"]"#),
    ] {
        let form = open(&source);
        assert!(form.stage().is_err());
    }
}

#[test]
fn refuses_arbitrary_regions_dynamic_arguments_and_field_writes() {
    for source in [
        SOURCE.replace(r#"role="listbox""#, r#"role="group""#),
        SOURCE.replace("key=item:", r#"key=(item + "!"):"#),
        SOURCE.replace("text item", r#"text (item + "!")"#),
        SOURCE.replace("press=choose(item)", r#"press=choose("Beta")"#),
        SOURCE.replace("selected = value", "query = value"),
        SOURCE.replace(
            "text item",
            r#"input value=query input=search aria-label="Repeated""#,
        ),
    ] {
        let plan = contract::compile(&source).expect("lower negative fixture");
        assert!(AppPlan::decode(&plan.encode(), "/").is_err(), "{source}");
    }
}

const RECORDS: &str = r#"type Choice = { id: string, title: string }
component RecordNavigation:
  state query = ""
  state selected = "alpha"
  state reversed = false
  state renamed = false
  derive alpha = Choice(id="alpha", title=(renamed ? "Distinct" : "Same"))
  derive beta = Choice(id="beta", title="Same")
  action search(value: string):
    query = value
  action choose(value: string):
    selected = value
  action reverse():
    reversed = !reversed
  action rename():
    renamed = !renamed
  view:
    row width="100%" height="100%":
      column width=240 flex-shrink=0 padding=12 gap=8:
        input value=query input=search placeholder="Search" aria-label="Search" height=32
        column role="listbox" aria-label="Records" height=150 width="100%":
          for item in (reversed ? [beta, alpha] : [alpha, beta]).filter(x => x.title.toLowerCase().includes(query)) key=item.id:
            button id=item.id appearance="none" role="option" aria-selected=(selected == item.id) press=choose(item.id) height=32 width="100%":
              text item.title
      column flex=1 padding=20 gap=12:
        text selected height=32
        button "Reverse" press=reverse height=32 width=120
        button "Rename" press=rename height=32 width=120
"#;

#[test]
fn record_keys_survive_duplicate_labels_rename_reorder_and_filter() {
    let mut form = open(RECORDS);
    let page = form.stage().unwrap();
    let alpha = page.navigation[0].rows[0].id;
    let beta = page.navigation[0].rows[1].id;
    assert_ne!(alpha, beta);
    assert_eq!(page.navigation[0].rows[0].caption, "Same");
    assert_eq!(page.navigation[0].rows[1].caption, "Same");
    let reverse = page
        .buttons
        .iter()
        .find(|b| b.caption == "Reverse")
        .unwrap()
        .id;
    let rename = page
        .buttons
        .iter()
        .find(|b| b.caption == "Rename")
        .unwrap()
        .id;
    let mut input = Document::new(page.fields[0].field, page.revision, "").unwrap();
    let revision = page.revision;
    form.present(page.painted).unwrap();
    form.press(beta, revision).unwrap();
    let selected = form.stage().unwrap();
    assert!(selected.navigation[0].rows[1].selected);
    assert!(selected.labels.iter().any(|l| l.text == "beta"));
    let revision = selected.revision;
    form.present(selected.painted).unwrap();
    form.press(rename, revision).unwrap();
    let renamed = form.stage().unwrap();
    assert_eq!(renamed.navigation[0].rows[0].id, alpha);
    assert_eq!(renamed.navigation[0].rows[0].caption, "Distinct");
    assert_eq!(renamed.navigation[0].rows[1].id, beta);
    assert!(renamed.navigation[0].rows[1].selected);
    let revision = renamed.revision;
    form.present(renamed.painted).unwrap();
    form.press(reverse, revision).unwrap();
    let reordered = form.stage().unwrap();
    assert_eq!(reordered.navigation[0].rows[0].id, beta);
    assert_eq!(reordered.navigation[0].rows[1].id, alpha);
    let old_revision = reordered.revision;
    form.present(reordered.painted).unwrap();
    form.edit(input.replace(0..0, "distinct").unwrap().unwrap())
        .unwrap();
    let filtered = form.stage().unwrap();
    assert_eq!(filtered.navigation[0].rows.len(), 1);
    assert_eq!(filtered.navigation[0].rows[0].id, alpha);
    form.present(filtered.painted).unwrap();
    assert!(form.press(beta, old_revision).is_err());
    form.edit(input.replace(0..8, "").unwrap().unwrap())
        .unwrap();
    let restored = form.stage().unwrap();
    assert_eq!(restored.navigation[0].rows.len(), 2);
    assert_eq!(restored.navigation[0].rows[1].id, alpha);
    let new_beta = restored.navigation[0].rows[0].id;
    assert_ne!(new_beta, beta);
    assert!(restored.navigation[0].rows[0].selected);
    let revision = restored.revision;
    form.present(restored.painted).unwrap();
    assert!(form.press(beta, old_revision).is_err());
    form.press(alpha, revision).unwrap();
    let page = form.stage().unwrap();
    assert!(page.navigation[0].rows[1].selected);
    assert!(page.labels.iter().any(|l| l.text == "alpha"));
}

#[test]
fn record_keys_fail_closed_on_ambiguous_or_malformed_bindings() {
    for source in [
        RECORDS.replace("id=item.id ", ""),
        RECORDS.replace("id=item.id ", "id=item.title "),
        RECORDS.replace("key=item.id:", "key=item.title:"),
        RECORDS.replace("press=choose(item.id)", "press=choose(item.title)"),
        RECORDS.replace("text item.title", r#"text (item.title + "!")"#),
        RECORDS.replace("selected = value", "query = value"),
    ] {
        let plan = contract::compile(&source).expect("lower record negative fixture");
        assert!(AppPlan::decode(&plan.encode(), "/").is_err(), "{source}");
    }
    for source in [
        RECORDS
            .replace(r#"id="beta""#, r#"id="alpha""#)
            .replace(r#"selected = "alpha""#, r#"selected = "none""#),
        RECORDS.replace(r#"id="beta""#, r#"id="""#),
    ] {
        let form = open(&source);
        assert!(form.stage().is_err(), "invalid key must not be projected");
    }
}

#[test]
fn newly_ambiguous_record_keys_refuse_held_frame_dispatch() {
    let source = RECORDS.replace(
        r#"id="beta", title="Same""#,
        r#"id=(renamed ? "alpha" : "beta"), title="Same""#,
    );
    let mut form = open(&source);
    let page = form.stage().unwrap();
    let old_alpha = page.navigation[0].rows[0].id;
    let rename = page
        .buttons
        .iter()
        .find(|b| b.caption == "Rename")
        .unwrap()
        .id;
    let old_revision = page.revision;
    form.present(page.painted).unwrap();
    form.press(rename, old_revision).unwrap();
    assert!(form.stage().is_err());
    assert!(form.press(old_alpha, old_revision).is_err());
}
