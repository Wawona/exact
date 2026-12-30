//! Navigation routes own the window title only while they are active.
use exact_windows::{Display, Frame, Input::*, Program};

const SOURCE: &str = r#"routes nav:
  home "/":
    settings "/settings"
    plain "/plain"
component App:
  state suffix = "one"
  state conflict = false
  action open:
    nav = push(nav, path("settings"))
  action leave:
    nav = back(nav)
  action change:
    suffix = "two"
  action collide:
    conflict = true
  view:
    column width="100%" height="100%":
      head title="Default"
      button "Open" press=open testId="open"
      main navigationBack="back" width="100%" height="100%":
        for e in stack(nav) key=e.id:
          column navigationKey=`${e.id}` position="absolute" inset=0:
            if e.name == "home":
              head title="Home"
            elif e.name == "settings":
              head title=`Settings ${suffix}`
              if conflict:
                head title="Conflicting"
              button "Change" press=change testId="change"
              button "Collide" press=collide testId="collide"
              button "Back" press=leave testId="back"
            else:
              button "Back" press=leave testId="back"
"#;

fn show(f: Frame, _: (u32, u32)) -> Result<Frame, String> {
    Ok(f)
}

fn boot(source: &str) -> Result<Display, String> {
    let plan = contract::compile(source).map_err(|e| format!("{e:?}"))?;
    Display::boot(plan, (480, 360), 96)
}

fn press(d: &mut Display, id: &str) -> Result<bool, String> {
    let node = d.host.find(id).unwrap_or_else(|| panic!("missing {id}"));
    d.host.press(node)?;
    d.dispatch(Tick, show)
}

#[test]
fn active_route_changes_dynamic_title_and_retained_routes_do_not() {
    let mut d = boot(SOURCE).unwrap();
    d.dispatch(Expose, show).unwrap();
    assert_eq!(d.host.active_title(), Ok(Some("Home")));

    press(&mut d, "open").unwrap();
    assert_eq!(d.host.title(), Some("Settings one"));
    // The previous route remains mounted, but its head is inactive.
    assert!(d
        .host
        .companion()
        .nodes
        .values()
        .any(|m| m.head_title.as_deref() == Some("Home")));

    press(&mut d, "change").unwrap();
    assert_eq!(d.host.title(), Some("Settings two"));

    press(&mut d, "back").unwrap();
    assert_eq!(d.host.title(), Some("Home"));
}

#[test]
fn route_without_head_uses_root_default_or_no_title() {
    let line = SOURCE
        .lines()
        .find(|l| l.contains("head title=`Settings"))
        .unwrap();
    let source = SOURCE.replace(&format!("{line}\n"), "");
    assert_ne!(source, SOURCE);
    let mut d = boot(&source).unwrap();
    d.dispatch(Expose, show).unwrap();
    press(&mut d, "open").unwrap();
    assert_eq!(d.host.active_title(), Ok(Some("Default")));

    let source = source.replace("      head title=\"Default\"\n", "");
    let mut d = boot(&source).unwrap();
    d.dispatch(Expose, show).unwrap();
    assert_eq!(d.host.active_title(), Ok(Some("Home")));
    press(&mut d, "open").unwrap();
    assert_eq!(d.host.active_title(), Ok(None));
    press(&mut d, "back").unwrap();
    assert_eq!(d.host.active_title(), Ok(Some("Home")));
}

#[test]
fn simultaneous_live_conflicting_heads_refuse_presentation() {
    let mut d = boot(SOURCE).unwrap();
    d.dispatch(Expose, show).unwrap();
    press(&mut d, "open").unwrap();
    let before = d.host.presented().unwrap().frame.clone();
    let node = d.host.find("collide").unwrap();
    d.host.press(node).unwrap();
    let error = d.host.active_title().unwrap_err();
    assert!(error.contains("conflicting live head titles"), "{error}");
    let mut presented = false;
    let error = d
        .dispatch(Tick, |f, _| {
            presented = true;
            Ok(f)
        })
        .unwrap_err();
    assert!(error.contains("conflicting live head titles"), "{error}");
    assert!(!presented);
    assert_eq!(d.host.presented().unwrap().frame, before);
}

#[test]
fn duplicate_heads_in_one_route_and_unowned_heads_are_refused() {
    let duplicate = r#"routes nav:
  home "/"
component App:
  view:
    main navigationBack="back":
      for e in stack(nav) key=e.id:
        column navigationKey=`${e.id}`:
          head title="First"
          head title="Second"
"#;
    let error = boot(duplicate)
        .err()
        .expect("duplicate route heads admitted");
    assert!(
        error.contains("simultaneous conflicting head titles"),
        "{error}"
    );

    let unowned = r#"component App:
  state shown = true
  view:
    column:
      if shown:
        head title="Unowned"
"#;
    assert!(Program::admit(contract::compile(unowned).unwrap(), "/").is_err());

    let extra = SOURCE.replace(
        "head title=\"Home\"",
        "head title=\"Home\" description=\"Unsupported\"",
    );
    assert!(boot(&extra).is_err());
}

#[test]
fn conditional_parallel_owners_conflict_only_when_both_are_live() {
    let source = |a: bool, b: bool| {
        r#"routes nav:
  home "/":
    settings "/settings"
component App:
  state both = false
  action open:
    nav = push(nav, path("settings"))
  view:
    column width="100%" height="100%":
      button "Open" press=open testId="open"
      main navigationBack="back" width="100%" height="100%":
        for e in stack(nav) key=e.id:
          column navigationKey=`${e.id}` position="absolute" inset=0:
            if e.name == "home":
              head title="Home"
            if FIRST:
              head title="First"
            if SECOND:
              head title="Second"
"#
        .replace("FIRST", if a { "e.name == \"home\"" } else { "false" })
        .replace("SECOND", if b { "e.name == \"home\"" } else { "false" })
    };
    let mut inactive = boot(&source(false, false)).unwrap();
    inactive.dispatch(Expose, show).unwrap();
    assert_eq!(inactive.host.title(), Some("Home"));

    let mut conflict = boot(&source(false, true)).unwrap();
    assert!(conflict
        .dispatch(Expose, show)
        .unwrap_err()
        .contains("conflicting live head titles"));
}
