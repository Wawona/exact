//! Actual shared Contract lowering + native GTK list signal/ownership tests.
//! A hosted input/AT-SPI fixture is still required for physical pointer/keyboard
//! and stock theme geometry; direct signal tests do not claim those passes.
use super::*;
use exact_scene::{state, Role};
use gtk4::{AccessibleRole as Ar, ListBox, ListBoxRow};
use native::navigation::{Part, Plan};

const FIXTURE: &str = include_str!("navigation-list.contract");

fn boot() -> Host {
    Host::boot(contract::compile(FIXTURE).unwrap(), "/", (), (), (540, 640)).unwrap()
}

fn node(host: &Host, controls: &[Control], id: &str) -> Target {
    let node = host.find(id).unwrap();
    controls
        .iter()
        .find(|c| c.target.node == node)
        .unwrap()
        .target
}

#[test]
fn seeded_navigation_list_admits_only_typed_contiguous_scalar_options() {
    let mut host = boot();
    let controls = projected_caption_controls(&mut host);
    let plan = Plan::read(&controls).unwrap();
    let owner = node(&host, &controls, "nav-list");
    let alpha = node(&host, &controls, "alpha");
    let beta = node(&host, &controls, "beta");
    let disabled = node(&host, &controls, "disabled");
    assert!(plan.exclusive(false, false).is_ok());
    assert!(
        plan.exclusive(true, false).is_err(),
        "explicit reorder owner is not silently bypassed"
    );
    assert!(
        plan.exclusive(false, true).is_err(),
        "workspace ownership must be exclusive"
    );
    assert_eq!(plan.part(owner), Some(Part::List));
    assert_eq!(plan.part(alpha), Some(Part::Row));
    assert_eq!(plan.part(beta), Some(Part::Row));
    assert_eq!(plan.part(disabled), Some(Part::Row));
    let presented = plan.bindings(&controls);
    assert!(presented.contains(&(owner, alpha)) && presented.contains(&(owner, beta)));
    assert!(!presented.contains(&(owner, disabled)));
    // Same live row identities under a replacement owner generation cannot
    // reuse their old presented authority. Only the new pair qualifies once
    // that new projection has actually been acknowledged.
    let mut replaced = projected_caption_controls(&mut host);
    let new_owner = Target {
        generation: owner.generation + 1,
        ..owner
    };
    replaced
        .iter_mut()
        .find(|c| c.target == owner)
        .unwrap()
        .target = new_owner;
    for row in replaced.iter_mut().filter(|c| c.parent == Some(owner)) {
        row.parent = Some(new_owner);
    }
    let staged = Plan::read(&replaced).unwrap().bindings(&replaced);
    assert!(presented.contains(&(owner, beta)) && !presented.contains(&(new_owner, beta)));
    assert!(!staged.contains(&(owner, beta)) && staged.contains(&(new_owner, beta)));
    let selected = controls
        .iter()
        .filter(|c| plan.part(c.target) == Some(Part::Row) && c.state & state::SELECTED != 0)
        .collect::<Vec<_>>();
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].target, alpha);
    assert!(
        !controls
            .iter()
            .find(|c| c.target == disabled)
            .unwrap()
            .enabled
    );
    assert_eq!(plan.part(node(&host, &controls, "remove")), None);

    // Preserve the independent generic listbox path unless explicitly inside
    // typed navigation semantics. No testId or product name controls admission.
    let mut ordinary = projected_caption_controls(&mut host);
    let parent = ordinary
        .iter()
        .find(|c| c.target == owner)
        .unwrap()
        .parent
        .unwrap();
    ordinary
        .iter_mut()
        .find(|c| c.target == parent)
        .unwrap()
        .role = Role::Group;
    let ordinary = Plan::read(&ordinary).unwrap();
    assert!(
        ordinary.exclusive(true, true).is_ok(),
        "ordinary non-navigation projections retain existing ownership"
    );
    assert_eq!(ordinary.part(owner), None);
    assert_eq!(ordinary.part(alpha), None);

    let mut covered = projected_caption_controls(&mut host);
    covered
        .iter_mut()
        .find(|c| c.target == alpha)
        .unwrap()
        .enabled = false;
    covered
        .iter_mut()
        .find(|c| c.target == owner)
        .unwrap()
        .enabled = false;
    let covered_plan = Plan::read(&covered).expect("covered selection is retained, not actionable");
    assert!(covered_plan.bindings(&covered).is_empty());

    for case in 0..9 {
        let mut negative = projected_caption_controls(&mut host);
        let c = negative.iter_mut().find(|c| c.target == beta).unwrap();
        match case {
            0 => c.group = true,                   // compound/nested row
            1 => c.role = Role::Button,            // command is not a selectable option
            2 => c.meta.has_press = false,         // no genuine engine action
            3 => c.state |= state::SELECTED,       // contradictory model selection
            4 => c.rect.y += 1,                    // authored row gap cannot be erased
            5 => c.meta.has_gesture = true,        // unsupported rich gesture
            6 => c.target.generation += 1,         // allowed generation change checked separately
            7 => c.meta.pointer_ignored = true,    // cannot reinterpret pointer semantics
            8 => c.meta.negative_tab_index = true, // native row cannot override authored focus
            _ => unreachable!(),
        }
        if case == 6 {
            assert!(
                Plan::read(&negative).is_ok(),
                "new generation is a separate target"
            );
        } else {
            assert!(Plan::read(&negative).is_err(), "negative case {case}");
        }
    }
}

#[test]
fn seeded_navigation_list_keeps_native_row_ink_off_cpu_painter() {
    let mut host = boot();
    host.frame().unwrap();
    let mut fills = Vec::new();
    let (base, controls, _) = project::<false>(
        &mut fills,
        &host.surface(),
        None,
        &Visits::default(),
        false,
        &HashMap::new(),
        Pictures::default(),
        #[cfg(feature = "world-trial")]
        &mut Receipt::default(),
    )
    .unwrap();
    let plan = Plan::read(&controls).unwrap();
    let rows = controls
        .iter()
        .filter(|c| plan.part(c.target) == Some(Part::Row))
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 5);
    for row in rows {
        assert!(!controls.iter().any(|c| c.parent == Some(row.target)));
    }
    // Actual CPU painter output from this exact Contract is only its uniform
    // canvas. Native row labels and selection must be painted once by GTK.
    assert!(fills.is_empty());
    let canvas = base.frame.pixels.first().copied().unwrap();
    assert!(base.frame.pixels.iter().all(|pixel| *pixel == canvas));
}

fn refresh(host: &mut Host, widgets: &mut Widgets, input: &Sender<Action>) -> Vec<Control> {
    let controls = projected_caption_controls(host);
    let plan = Plan::read(&controls).unwrap();
    for native in widgets.values() {
        native.suspend_navigation();
    }
    let mut retired = std::mem::take(widgets);
    let mut sources = raster::Sources::default();
    for c in &controls {
        let Some(part) = plan.part(c.target) else {
            continue;
        };
        let mut native = retired
            .remove(&c.target)
            .filter(|n| n.navigation_reusable(c, part))
            .unwrap_or_else(|| {
                Native::create_navigation(
                    c,
                    input.clone(),
                    Rc::new(Cell::new(0)),
                    &Default::default(),
                    part,
                    #[cfg(feature = "providers")]
                    &views::Registry::default(),
                )
                .unwrap()
            });
        native.apply(c, 0, &mut sources);
        widgets.insert(c.target, native);
    }
    plan.sync(widgets).unwrap();
    for native in widgets.values() {
        native.resume_navigation();
    }
    controls
}

#[gtk4::test]
#[ignore = "requires a GTK display"]
fn typed_navigation_list_uses_real_gtk_rows_and_committed_selection() {
    let window = Window::builder().build();
    let contract = contract::compile(FIXTURE).unwrap();
    let font = text::Font::from_widget(&window, false);
    let measure = font
        .prepare(&contract)
        .expect("navigation fixture contains text");
    #[cfg(feature = "clipboard")]
    let links = api::providers::links(&contract);
    #[cfg(not(feature = "clipboard"))]
    let links = api::desktop_links();
    let mut host: Host =
        Host::boot_measured(contract, "/", (), (), (540, 640), links, Box::new(measure)).unwrap();
    let (tx, rx) = mpsc::channel();
    let mut widgets = Widgets::new();
    let initial = refresh(&mut host, &mut widgets, &tx);
    let owner = node(&host, &initial, "nav-list");
    let alpha = node(&host, &initial, "alpha");
    let beta = node(&host, &initial, "beta");
    let gamma = node(&host, &initial, "gamma");
    let reject = node(&host, &initial, "reject");
    let disabled = node(&host, &initial, "disabled");
    let remove = node(&host, &initial, "remove");
    let list = widgets[&owner]
        .widget
        .clone()
        .downcast::<ListBox>()
        .unwrap();
    let first = widgets[&alpha]
        .widget
        .clone()
        .downcast::<ListBoxRow>()
        .unwrap();
    let second = widgets[&beta]
        .widget
        .clone()
        .downcast::<ListBoxRow>()
        .unwrap();
    let third = widgets[&gamma]
        .widget
        .clone()
        .downcast::<ListBoxRow>()
        .unwrap();
    let declined = widgets[&reject]
        .widget
        .clone()
        .downcast::<ListBoxRow>()
        .unwrap();
    let unavailable = widgets[&disabled]
        .widget
        .clone()
        .downcast::<ListBoxRow>()
        .unwrap();
    window.set_child(Some(&list));
    window.present();
    for _ in 0..32 {
        if list.is_mapped() && second.is_mapped() && list.width() > 0 && second.height() > 0 {
            break;
        }
        glib::MainContext::default().iteration(false);
    }
    assert!(list.is_mapped() && second.is_mapped() && list.width() > 0 && second.height() > 0);
    refresh(&mut host, &mut widgets, &tx); // include mounted stock theme measurement
    assert!(list.has_css_class("navigation-sidebar"));
    assert_eq!(list.accessible_role(), Ar::ListBox);
    assert_eq!(first.accessible_role(), Ar::Option);
    assert_eq!(list.row_at_index(0).as_ref(), Some(&first));
    assert_eq!(list.row_at_index(1).as_ref(), Some(&second));
    assert_eq!(list.row_at_index(2).as_ref(), Some(&third));
    assert_eq!(list.row_at_index(3).as_ref(), Some(&declined));
    assert_eq!(list.row_at_index(4).as_ref(), Some(&unavailable));
    assert!(list.row_at_index(5).is_none());
    for row in [&first, &second, &third, &declined, &unavailable] {
        let rect = row.compute_bounds(&list).expect("native row bounds");
        assert!(rect.x() >= 0. && rect.y() >= 0. && rect.width() > 0. && rect.height() > 0.);
        assert!(rect.x() + rect.width() <= list.width() as f32);
        assert!(rect.y() + rect.height() <= list.height() as f32);
    }
    assert_eq!(
        first.child().and_downcast::<Label>().unwrap().text(),
        "Alpha"
    );
    assert_eq!(list.selected_row().as_ref(), Some(&first));
    assert!(first.is_selected() && !second.is_selected());
    assert!(!unavailable.is_sensitive() && !unavailable.is_selectable());
    assert!(
        rx.try_recv().is_err(),
        "programmatic initial selection must not activate"
    );

    // GTK signals exercise the same target dispatch as input. A repeated
    // activation of the same proposed selection must not double-dispatch.
    list.select_row(Some(&second));
    list.emit_by_name::<()>("row-activated", &[&second]);
    assert!(
        matches!(rx.try_recv(), Ok(Action::NavigationSelect { owner: actual, row }) if actual == owner && row == beta)
    );
    assert!(rx.try_recv().is_err());
    assert_eq!(
        list.selected_row().as_ref(),
        Some(&second),
        "native proposal remains pending"
    );
    host.press(beta.node).unwrap();
    refresh(&mut host, &mut widgets, &tx);
    assert_eq!(widgets[&owner].widget, list.clone().upcast::<Widget>());
    assert_eq!(widgets[&beta].widget, second.clone().upcast::<Widget>());
    assert_eq!(list.selected_row().as_ref(), Some(&second));
    assert!(second.is_selected() && !first.is_selected());
    assert!(
        rx.try_recv().is_err(),
        "engine selection commit must not activate"
    );
    // Rapid native selection signals are not dropped merely because the first
    // action is outstanding. Returning to the committed row is a new intent.
    list.select_row(Some(&third));
    list.select_row(Some(&second));
    assert!(
        matches!(rx.try_recv(), Ok(Action::NavigationSelect { owner: actual, row }) if actual == owner && row == gamma)
    );
    assert!(
        matches!(rx.try_recv(), Ok(Action::NavigationSelect { owner: actual, row }) if actual == owner && row == beta)
    );
    assert!(rx.try_recv().is_err());
    host.press(gamma.node).unwrap();
    host.press(beta.node).unwrap();
    refresh(&mut host, &mut widgets, &tx);
    assert_eq!(list.selected_row().as_ref(), Some(&second));
    list.select_row(Some(&declined));
    assert!(
        matches!(rx.try_recv(), Ok(Action::NavigationSelect { owner: actual, row }) if actual == owner && row == reject)
    );
    host.press(reject.node).unwrap();
    refresh(&mut host, &mut widgets, &tx);
    assert_eq!(
        list.selected_row().as_ref(),
        Some(&second),
        "model refusal reconciles"
    );
    assert!(rx.try_recv().is_err());

    list.emit_by_name::<()>("row-activated", &[&unavailable]);
    assert!(rx.try_recv().is_err());
    assert_eq!(list.selected_row().as_ref(), Some(&second));
    // A transient native proposal that becomes insensitive before it is
    // acknowledged must not be selected again by a later invalid signal.
    list.select_row(Some(&third));
    assert!(
        matches!(rx.try_recv(), Ok(Action::NavigationSelect { owner: actual, row }) if actual == owner && row == gamma)
    );
    third.set_sensitive(false);
    list.emit_by_name::<()>("row-activated", &[&unavailable]);
    assert_eq!(list.selected_row().as_ref(), Some(&second));
    assert!(rx.try_recv().is_err());
    refresh(&mut host, &mut widgets, &tx);
    // A covered/inactive page must not send a press.
    list.set_sensitive(false);
    list.emit_by_name::<()>("row-activated", &[&first]);
    assert!(rx.try_recv().is_err());
    list.set_sensitive(true);

    for width in [900, 1280, 900, 540] {
        host.resize((width, 640)).unwrap();
        refresh(&mut host, &mut widgets, &tx);
        assert_eq!(list.selected_row().as_ref(), Some(&second));
        assert_eq!(widgets[&beta].widget, second.clone().upcast::<Widget>());
        assert!(rx.try_recv().is_err());
    }
    host.press(remove.node).unwrap();
    let final_controls = refresh(&mut host, &mut widgets, &tx);
    assert_eq!(list.selected_row().as_ref(), Some(&first));
    assert_eq!(second.parent(), None);
    assert!(!widgets.contains_key(&beta));
    list.emit_by_name::<()>("row-activated", &[&second]);
    assert!(rx.try_recv().is_err(), "retired native row cannot activate");
    assert_eq!(list.row_at_index(1).as_ref(), Some(&third));
    assert_eq!(list.row_at_index(2).as_ref(), Some(&declined));
    assert_eq!(list.row_at_index(3).as_ref(), Some(&unavailable));
    assert!(list.row_at_index(4).is_none());
    // A native layout failure must not resume this owner or dispatch a
    // partial graph. The full WindowState transaction also disables its
    // fatal window before teardown.
    for native in widgets.values() {
        native.suspend_navigation();
    }
    list.set_size_request(1, 1);
    assert!(Plan::read(&final_controls).unwrap().sync(&widgets).is_err());
    list.emit_by_name::<()>("row-activated", &[&third]);
    assert!(rx.try_recv().is_err());
    window.close();
}

fn status(frame: &Frame) -> &str {
    frame
        .controls
        .iter()
        .find(|c| c.title.starts_with("Selection "))
        .expect("actual committed selection witness")
        .title
        .as_str()
}

#[test]
fn desktop_worker_acknowledges_navigation_proposals_through_authoritative_press() {
    let host = boot();
    let owner = target(&host, "nav-list");
    let beta = target(&host, "beta");
    let gamma = target(&host, "gamma");
    let reject = target(&host, "reject");
    let disabled = target(&host, "disabled");
    let remove = target(&host, "remove");
    // These are real worker-delivered GTK target envelopes, not direct
    // Host::press calls. Each refused request still has a committed frame.
    let frames = replies(
        host,
        [
            Action::Presented(1),
            Action::NavigationSelect {
                owner: Target {
                    generation: owner.generation + 1,
                    ..owner
                },
                row: beta,
            },
            Action::Presented(2),
            Action::NavigationSelect {
                owner,
                row: Target { visit: 0, ..beta },
            },
            Action::Presented(3),
            Action::NavigationSelect {
                owner: remove,
                row: beta,
            },
            Action::Presented(4),
            Action::NavigationSelect {
                owner,
                row: disabled,
            },
            Action::Presented(5),
            Action::NavigationSelect { owner, row: beta },
            Action::NavigationSelect { owner, row: gamma },
            Action::Presented(6),
            Action::Presented(7),
            Action::NavigationSelect { owner, row: reject },
            Action::Presented(8),
            Action::Press(remove),
            Action::Presented(9),
            Action::NavigationSelect { owner, row: beta },
            Action::Presented(10),
            Action::End,
        ],
    );
    let receipts = frames
        .iter()
        .map(|f| (status(f), f.activation))
        .collect::<Vec<_>>();
    assert_eq!(
        receipts,
        [
            ("Selection alpha; actions 0; rejected 0", false),
            ("Selection alpha; actions 0; rejected 0", false),
            ("Selection alpha; actions 0; rejected 0", false),
            ("Selection alpha; actions 0; rejected 0", false),
            ("Selection alpha; actions 0; rejected 0", false),
            ("Selection beta; actions 1; rejected 0", true),
            ("Selection gamma; actions 2; rejected 0", true),
            ("Selection gamma; actions 2; rejected 1", true),
            ("Selection alpha; actions 2; rejected 1", true),
            ("Selection alpha; actions 2; rejected 1", false),
        ]
    );
    assert!(!frames
        .last()
        .unwrap()
        .controls
        .iter()
        .any(|c| c.target == beta));
}

#[test]
fn desktop_worker_refuses_covered_navigation_and_resumes_committed_page() {
    let mut host = boot();
    let owner = target(&host, "nav-list");
    let beta = target(&host, "beta");
    let cover = target(&host, "cover");
    // Boot has an applied revision awaiting presentation. A direct press may
    // settle the engine, but Host::take cannot expose the next revision until
    // the current frame has actually been presented and acknowledged.
    host.frame().unwrap();
    assert_eq!(host.url(), "/");
    assert!(host.surface().nav.sheet.is_none());
    host.press(cover.node).unwrap();
    assert_eq!(host.url(), "/covered");
    assert!(host.surface().nav.sheet.is_some());
    let close = Target {
        visit: 2,
        ..target(&host, "close-cover")
    };
    let frames = replies(
        host,
        [
            Action::Presented(1),
            Action::NavigationSelect { owner, row: beta },
            Action::Presented(2),
            Action::Press(close),
            Action::Presented(3),
            Action::NavigationSelect { owner, row: beta },
            Action::Presented(4),
            Action::End,
        ],
    );
    assert_eq!(frames.len(), 4);
    assert!(frames[0].dialog.is_some() && frames[1].dialog.is_some());
    assert!(!frames[1].activation);
    assert!(frames[2].dialog.is_none() && frames[3].dialog.is_none());
    assert_eq!(status(&frames[3]), "Selection beta; actions 1; rejected 0");
    assert!(frames[3].activation);
}
