use super::*;

#[test]
fn select_detects_unauthored_and_authored_tablists() {
    let compiled = contract::compile(
        r#"component App:
  state key = ""
  action remember(value: string):
    key = value
  view:
    column:
      row role="tablist":
        button role="tab" keyup=remember:
          text key
      row role="tablist":
        button role="tab":
          text "Two"
"#,
    )
    .unwrap();
    let plan = Plan::new(&compiled);
    let selection = select(&plan);
    assert!(selection.script.is_some());
    assert_eq!(selection.authored, BTreeSet::from([1]));
}

#[test]
fn recovery_is_selected_by_the_group_that_can_lose_its_stop() {
    let cases = [
        (
            "tablist",
            r#"button "One" role="tab" disabled=gone"#,
            Some(Script::Roving),
        ),
        (
            "tablist",
            "if !gone:\n        button \"One\" role=\"tab\"",
            Some(Script::Roving),
        ),
        (
            "toolbar",
            r#"button "One" tabindex=(gone ? -1 : 0)"#,
            Some(Script::RovingToolbar),
        ),
        ("toolbar", r#"button "One""#, Some(Script::RovingToolbar)),
        (
            "radiogroup",
            r#"button "One" role="radio""#,
            Some(Script::Roving),
        ),
        (
            "menu",
            "button \"Open\"\n      button \"Save\"",
            Some(Script::Roving),
        ),
        ("group", r#"button "One" disabled=gone tabindex=0"#, None),
    ];
    for (role, children, expected) in cases {
        let compiled = contract::compile(&format!(
            r#"component App:
  state gone = false
  action hide:
    gone = true
  view:
    row role="{role}":
      {children}
      button "Hide" press=hide
"#
        ))
        .unwrap();
        assert_eq!(
            select(&Plan::new(&compiled)).script,
            expected,
            "{role} {children}"
        );
    }
}

#[test]
fn a_selected_arm_takes_precedence_without_changing_the_cached_guard() {
    let compiled = contract::compile(
        r#"component App:
  view:
    column:
      if false:
        row role="tablist":
          button "One" role="tab"
          button "Two" role="tab"
"#,
    )
    .unwrap();
    let plan = Plan::new(&compiled);
    assert_eq!(select_arms(&plan, BTreeMap::new()).script, None);
    let selected = BTreeMap::from([(0, 0)]);
    assert_eq!(select_arms(&plan, selected).script, Some(Script::Tabs));
    assert_eq!(select_arms(&plan, BTreeMap::new()).script, None);
}

#[test]
fn toolbar_key_ownership_and_payload_are_independent_of_other_roles() {
    let source = |body: &str| {
        let body = body.lines().map(|line| format!("      {line}\n")).collect::<String>();
        contract::compile(&format!(
            "component App:\n  state n = 0\n  action keys(k: string):\n    n = n + 1\n  view:\n    column:\n{body}"
        )).unwrap()
    };
    let single = source("row role=\"toolbar\":\n  button \"One\"");
    assert_eq!(select(&Plan::new(&single)).script, None);
    let auto = source("row role=\"toolbar\":\n  button \"One\"\n  button \"Two\"\n  button \"Three\"");
    let selection = select(&Plan::new(&auto));
    assert_eq!(selection.script, Some(Script::RovingToolbar));
    assert!(selection.authored.is_empty());
    let repeated = source("row role=\"toolbar\":\n  for label in [\"One\", \"Two\", \"Three\"] key=label:\n    button label");
    assert_eq!(select(&Plan::new(&repeated)).script, Some(Script::RovingToolbar));
    let owned = source("row role=\"toolbar\" keydown=keys:\n  button \"One\" tabindex=0\n  button \"Two\" tabindex=-1");
    let selection = select(&Plan::new(&owned));
    assert_eq!(selection.script, Some(Script::RovingToolbar));
    assert_eq!(selection.authored.len(), 1);
    let owned_plain = source("row role=\"toolbar\":\n  column keydown=keys:\n    button \"One\"\n    button \"Two\"");
    assert_eq!(select(&Plan::new(&owned_plain)).script, None);
    assert!(!install(Script::Roving, false).contains("toolbarSupported"));
    assert!(install(Script::RovingToolbar, false).contains("toolbarSupported"));
}
