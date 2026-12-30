//! Native `head` titles in the general Windows host (GBOT-022).
//!
//! The core lowers `node.Head` and `prop.headTitle` into the native scene's
//! document-title rows only where the scene admits them
//! (`--cfg exact_native --cfg exact_scene_admission`). There the host presents
//! its window title from those rows with its own route rules; under
//! `--cfg exact_native` alone the plan is still refused before any window
//! opens, naming exactly the constructs, and outside the native scene the
//! carried column is used as before.
use exact_core_plan::vocab::{NodeType, PropId};
use exact_plan::BindingKind;
use exact_windows::{Display, Frame, Input::*};

/// Nested route tabs, a dynamic route title, back, a conditional head, a root
/// default and a covered route.
const SOURCE: &str = include_str!("fixtures/titles/app.contract");

fn show(f: Frame, _: (u32, u32)) -> Result<Frame, String> {
    Ok(f)
}

fn compile(source: &str) -> exact_plan::Plan {
    contract::compile(source).unwrap_or_else(|e| panic!("compile: {e:?}"))
}

fn boot(source: &str) -> Result<Display, String> {
    let mut d = Display::boot(compile(source), (480, 360), 96)?;
    d.dispatch(Expose, show)?;
    Ok(d)
}

/// The same source without a single `head` line.
fn headless(source: &str) -> String {
    let out: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("head "))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_ne!(out, source);
    out
}

fn press(d: &mut Display, id: &str) {
    let node = d.host.find(id).unwrap_or_else(|| panic!("missing {id}"));
    d.host
        .press(node)
        .unwrap_or_else(|e| panic!("press {id}: {e}"));
    d.dispatch(Tick, show)
        .unwrap_or_else(|e| panic!("frame after {id}: {e}"));
}

fn frame(d: &Display) -> Frame {
    d.host.presented().expect("a presented frame").frame.clone()
}

fn heads(plan: &exact_plan::Plan) -> (usize, usize) {
    let nodes = plan
        .nodes
        .iter()
        .filter(|n| n.node_type == NodeType::Head as u8)
        .count();
    let titles = plan
        .bindings
        .iter()
        .filter(|b| b.kind == BindingKind::Prop && b.id == PropId::HeadTitle as u16)
        .count();
    (nodes, titles)
}

/// The route walk and the window title the host must present after each step.
const WALK: &[(&str, Option<&str>)] = &[
    ("open", Some("Item 1 (1)")),
    ("bump", Some("Item 1 (2)")),
    ("back-item", Some("Home")),
    ("tab-settings", Some("Settings")),
    ("toggle", Some("Titles")),
    ("toggle", Some("Settings")),
    ("note", Some("Note")),
    ("back-note", Some("Settings")),
    ("tab-home", Some("Home")),
];

#[test]
fn the_fixture_keeps_every_head_and_title() {
    assert_eq!(heads(&compile(SOURCE)), (5, 5));
    assert_eq!(heads(&compile(&headless(SOURCE))), (0, 0));
}

/// Under the native scene without scene admission the links do not lower
/// `head`: refused before any window, naming exactly the constructs.
#[cfg(all(exact_native, not(exact_scene_admission)))]
#[test]
fn without_scene_admission_head_is_refused_exactly() {
    let refused = boot(SOURCE)
        .err()
        .expect("head admitted without its scene row");
    assert_eq!(
        refused,
        r#"implement missing format-7 constructs: {"node.Head": 5, "prop.headTitle": 5}"#
    );
    // Head is the only construct refused here.
    boot(&headless(SOURCE)).unwrap();
}

#[cfg(all(exact_native, exact_scene_admission))]
mod native {
    use super::*;

    /// The host's own selection of links for this plan admits it whole.
    #[test]
    fn the_compiled_plan_is_admitted_with_its_heads_lowered() {
        let plan = compile(SOURCE);
        let links = exact_core_plan::Links {
            image_turns: true,
            ..exact_core_link::dynamic(exact_core_plan::StyleColumn::Neutral)
        };
        let admission = links.admit_selected::<true>(&plan).unwrap();
        assert!(admission.missing.is_empty(), "{:?}", admission.missing);
        assert_eq!(admission.used.get("node.Head"), Some(&5));
        assert_eq!(admission.used.get("prop.headTitle"), Some(&5));
    }

    fn rows(d: &Display) -> Vec<(u32, String)> {
        let s = d.host.snapshot();
        s.rows::<exact_scene::DocumentTitle>()
            .values()
            .map(|(row, title)| (row.node, title.clone()))
            .collect()
    }

    /// The presented title is one of the native rows, and it is the one the
    /// shared scene reader chooses (deepest active, later document order).
    fn check(d: &Display, want: Option<&str>, step: &str) {
        let title = d
            .host
            .active_title()
            .unwrap_or_else(|e| panic!("{step}: {e}"));
        assert_eq!(title, want, "{step}");
        assert_eq!(d.host.title(), want, "{step}: the caption source");
        let rows = rows(d);
        if let Some(t) = title {
            assert!(
                rows.iter().any(|(_, r)| r == t),
                "{step}: {t} not a native row {rows:?}"
            );
        }
        let s = d.host.snapshot();
        let order = s.all_reading_order();
        assert_eq!(
            s.document_title(|| &order),
            want,
            "{step}: shared scene reader"
        );
        for (node, _) in &rows {
            let item = s.item(*node).expect("a title row of a live node");
            assert_eq!(item.node.kind, exact_scene::Kind::Head as u32, "{step}");
            assert!(item.children.is_empty(), "{step}");
        }
    }

    #[test]
    fn nested_tabs_back_and_dynamic_titles_update_one_window_from_native_rows() {
        let mut d = boot(SOURCE).unwrap();
        // The root default and the home route's head are both live rows.
        let start: Vec<String> = rows(&d).into_iter().map(|(_, t)| t).collect();
        assert_eq!(start, ["Titles", "Home"]);
        check(&d, Some("Home"), "start");
        for (step, want) in WALK {
            press(&mut d, step);
            check(&d, *want, step);
        }
    }

    #[test]
    fn covered_hidden_and_stale_heads_never_present() {
        let mut d = boot(SOURCE).unwrap();
        press(&mut d, "open");
        // Home is covered: its head row stays mounted but is inactive, and its
        // stale button does nothing.
        assert!(rows(&d).iter().any(|(_, t)| t == "Home"));
        let covered = d
            .host
            .find("open")
            .expect("the covered route stays mounted");
        let before = (rows(&d), d.host.url());
        d.host.press(covered).unwrap();
        d.dispatch(Tick, show).unwrap();
        assert_eq!((rows(&d), d.host.url()), before);
        check(&d, Some("Item 1 (1)"), "stale press");
        // A retired route's node: after back the item row is gone, and its old
        // button node cannot bump the count or bring the title back.
        let bump = d.host.find("bump").unwrap();
        press(&mut d, "back-item");
        assert!(!rows(&d).iter().any(|(_, t)| t.starts_with("Item")));
        d.host.press(bump).unwrap();
        d.dispatch(Tick, show).unwrap();
        check(&d, Some("Home"), "retired press");
        press(&mut d, "open");
        check(&d, Some("Item 1 (1)"), "reopened, count unchanged");
        press(&mut d, "back-item");
        // The hidden tab's heads stay rows but never present.
        press(&mut d, "tab-settings");
        assert!(rows(&d).iter().any(|(_, t)| t == "Home"));
        check(&d, Some("Settings"), "home tab hidden");
        // A removed head falls back to the root default, then returns.
        press(&mut d, "toggle");
        assert!(!rows(&d).iter().any(|(_, t)| t == "Settings"));
        check(&d, Some("Titles"), "settings head removed");
        press(&mut d, "toggle");
        check(&d, Some("Settings"), "settings head back");
    }
}

/// A head paints nothing: every frame of the walk equals the frame of the same
/// app with no head, in every scene that admits the plan.
#[test]
fn heads_paint_nothing_so_no_title_is_drawn_twice() {
    let Ok(mut titled) = boot(SOURCE) else {
        assert!(cfg!(all(exact_native, not(exact_scene_admission))));
        return;
    };
    let mut plain = boot(&headless(SOURCE)).unwrap();
    assert_eq!(frame(&titled), frame(&plain), "start");
    for (step, _) in WALK {
        press(&mut titled, step);
        press(&mut plain, step);
        assert_eq!(frame(&titled), frame(&plain), "{step}");
        assert!(titled.host.title().is_some(), "{step}");
        assert_eq!(plain.host.title(), None, "{step}");
    }
}

/// The general host's own window with this fixture, for the native lab's UI
/// Automation title check. It blocks until the window closes.
#[cfg(all(windows, exact_native, exact_scene_admission))]
#[test]
#[ignore = "opens an interactive window; run by native_views_lab.ps1"]
fn titles_window_for_the_uia_lab() {
    exact_windows::run(compile(SOURCE)).unwrap();
}

/// Head admission rules stay the host's own in every scene.
#[test]
fn unowned_and_conflicting_heads_are_still_refused() {
    let unowned = r#"component App:
  state shown = true
  view:
    column:
      if shown:
        head title="Unowned"
"#;
    let refused = boot(unowned).err().expect("an unowned head admitted");
    assert!(
        refused.contains("put one permanent head") || refused.contains("node.Head"),
        "{refused}"
    );
    let conflicting = SOURCE.replace(
        "                  head title=\"Note\"\n",
        "                  head title=\"Note\"\n                  head title=\"Other\"\n",
    );
    assert_ne!(conflicting, SOURCE);
    // Both heads are in an optional route arm, so they are refused against the
    // live scene: the first frame that shows both fails and paints nothing.
    let Ok(mut d) = boot(&conflicting) else {
        assert!(cfg!(all(exact_native, not(exact_scene_admission))));
        return;
    };
    press(&mut d, "tab-settings");
    let node = d.host.find("note").unwrap();
    let before = frame(&d);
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
    assert_eq!(frame(&d), before);
}
