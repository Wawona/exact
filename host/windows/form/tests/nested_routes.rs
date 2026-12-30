#![cfg(feature = "apps")]
use exact_windows_form::AppPlan;

fn compiled() -> Vec<u8> {
    contract::compile(include_str!("../nested-routes.contract"))
        .expect("compile nested tabs and stack")
        .encode()
}

/// Without a native scene the router's selected stack is not in the scene, so the form
/// refuses tabbed routes up front instead of failing at the first tab switch.
#[cfg(not(exact_native))]
#[test]
fn tabbed_routes_need_the_native_scene() {
    let refused = AppPlan::decode(&compiled(), "/")
        .err()
        .expect("refuse tabbed routes");
    assert!(refused.contains("exact_native"), "{refused}");
}

#[cfg(exact_native)]
mod native {
    use super::*;
    use exact_windows_form::{ButtonId, Form, Page};

    fn open() -> Form {
        let AppPlan::Form(plan) =
            AppPlan::decode(&compiled(), "/").expect("admit nested route carrier")
        else {
            panic!("nested routes need a form");
        };
        plan.open((800, 600)).expect("open nested routes")
    }

    fn button(page: &Page, caption: &str) -> ButtonId {
        page.buttons
            .iter()
            .find(|b| b.caption == caption)
            .unwrap_or_else(|| panic!("missing button {caption}"))
            .id
    }

    fn has_button(page: &Page, caption: &str) -> bool {
        page.buttons.iter().any(|b| b.caption == caption)
    }

    fn label(page: &Page, text: &str) -> bool {
        page.labels.iter().any(|l| l.text == text)
    }

    fn captions(page: &Page) -> Vec<&str> {
        page.buttons.iter().map(|b| b.caption.as_str()).collect()
    }

    /// Press a staged button on a presented frame and stage the result.
    fn press(form: &mut Form, page: Page, caption: &str) -> Page {
        let id = button(&page, caption);
        let revision = page.revision;
        form.present(page.painted).unwrap();
        form.press(id, revision).unwrap();
        form.stage()
            .unwrap_or_else(|e| panic!("stage after {caption}: {e}"))
    }

    fn assert_home(page: &Page, selected: &str) {
        assert!(label(page, "Home"), "{:?}", captions(page));
        assert!(!label(page, "Settings") && !label(page, "Note"));
        assert!(!has_button(page, "Note") && !has_button(page, "Back"));
        assert_eq!(
            captions(page),
            ["Home", "Settings", "Alpha", "Beta", "Open 1"]
        );
        assert_eq!(page.navigation.len(), 1);
        let rows = &page.navigation[0].rows;
        assert!(rows.iter().any(|r| r.caption == selected && r.selected));
        assert_eq!(rows.iter().filter(|r| r.selected).count(), 1);
        assert!(label(page, selected));
    }

    fn assert_settings(page: &Page) {
        assert!(label(page, "Settings"));
        assert!(!label(page, "Home") && !label(page, "Note"));
        assert_eq!(captions(page), ["Home", "Settings", "Note"]);
        assert!(page.navigation.is_empty());
    }

    fn assert_note(page: &Page) {
        assert!(label(page, "Note"));
        assert!(!label(page, "Home") && !label(page, "Settings"));
        assert_eq!(captions(page), ["Home", "Settings", "Back"]);
        assert!(page.navigation.is_empty());
    }

    #[test]
    fn nested_tabs_stack_selection_and_stale_events() {
        let mut form = open();
        let page = form.stage().expect("stage home");
        assert_home(&page, "Alpha");
        let home_tab = button(&page, "Home");
        let settings_tab = button(&page, "Settings");
        let beta = page.navigation[0]
            .rows
            .iter()
            .find(|r| r.caption == "Beta")
            .unwrap()
            .id;
        let shown = page.revision;
        form.present(page.painted).unwrap();
        form.press(beta, shown).unwrap();
        let selected = form.stage().unwrap();
        assert_home(&selected, "Beta");
        let open1 = button(&selected, "Open 1");

        // A pushed route covers Home; its controls become stale.
        let revision = selected.revision;
        let pushed = press(&mut form, selected, "Open 1");
        assert!(label(&pushed, "Item 1"));
        assert!(!label(&pushed, "Home"));
        assert_eq!(captions(&pushed), ["Home", "Settings", "Back"]);
        form.present(pushed.painted).unwrap();
        assert!(form.press(beta, shown).is_err());
        assert!(form.press(open1, revision).is_err());

        // The host's Back pops the pushed route.
        form.back().unwrap();
        let popped = form.stage().expect("stage after back");
        assert_home(&popped, "Beta");
        assert_eq!(button(&popped, "Open 1"), open1);

        let tab = press(&mut form, popped, "Settings");
        assert_settings(&tab);
        let note_button = button(&tab, "Note");
        let note_page = press(&mut form, tab, "Note");
        assert_note(&note_page);
        let back_button = button(&note_page, "Back");
        let note_revision = note_page.revision;
        let settings_again = press(&mut form, note_page, "Back");
        assert_settings(&settings_again);
        assert_eq!(button(&settings_again, "Note"), note_button);
        form.present(settings_again.painted).unwrap();
        // The popped route's Back is gone.
        assert!(form.press(back_button, note_revision).is_err());
        let settings_again = form.stage().unwrap();

        // Reselecting the retained Home tab projects its stack again, keyed selection kept.
        let settings_revision = settings_again.revision;
        let home_again = press(&mut form, settings_again, "Home");
        assert_home(&home_again, "Beta");
        assert_eq!(button(&home_again, "Home"), home_tab);
        assert_eq!(button(&home_again, "Settings"), settings_tab);
        assert_eq!(button(&home_again, "Open 1"), open1);
        assert!(home_again.navigation[0].rows.iter().any(|r| r.id == beta));
        form.present(home_again.painted).unwrap();
        // Hidden Settings controls refuse a press from an older frame.
        assert!(form.press(note_button, settings_revision).is_err());
        let home_again = form.stage().unwrap();

        // Repeated switches keep identities and leave the other stack hidden.
        let mut page = home_again;
        for _ in 0..3 {
            page = press(&mut form, page, "Settings");
            assert_settings(&page);
            assert_eq!(button(&page, "Note"), note_button);
            page = press(&mut form, page, "Home");
            assert_home(&page, "Beta");
            assert_eq!(button(&page, "Open 1"), open1);
        }

        // Keyed selection still dispatches after the switches.
        let alpha = page.navigation[0]
            .rows
            .iter()
            .find(|r| r.caption == "Alpha")
            .unwrap()
            .id;
        let revision = page.revision;
        form.present(page.painted).unwrap();
        form.press(alpha, revision).unwrap();
        let page = form.stage().unwrap();
        assert_home(&page, "Alpha");

        // A stack left on Note returns on Note, and Home stays retained behind it.
        let page = press(&mut form, page, "Settings");
        let page = press(&mut form, page, "Note");
        assert_note(&page);
        let page = press(&mut form, page, "Home");
        assert_home(&page, "Alpha");
        assert!(!has_button(&page, "Back"));
        let page = press(&mut form, page, "Settings");
        assert_note(&page);

        // Form::back pops the selected stack's top, not the other tab's.
        form.present(page.painted).unwrap();
        form.back().unwrap();
        let page = form.stage().expect("stage after Form::back");
        assert_settings(&page);
        assert_eq!(button(&page, "Note"), note_button);

        // Form::back before the frame is shown pops at once; the popped
        // scene follows once that frame is presented.
        let page = press(&mut form, page, "Note");
        assert_note(&page);
        let back_button = button(&page, "Back");
        let revision = page.revision;
        form.back().unwrap();
        assert!(form.present(page.painted).unwrap());
        let page = form.stage().unwrap();
        assert_settings(&page);
        assert!(form.press(back_button, revision).is_err());

        // At a tab root there is no route to pop: Back leaves the stack alone.
        let page = press(&mut form, page, "Home");
        form.present(page.painted).unwrap();
        form.back().unwrap();
        let page = form.stage().unwrap();
        assert_home(&page, "Alpha");
    }
}

#[cfg(exact_native)]
mod admission_negatives {
    use super::*;

    fn decode(source: &str) -> Result<AppPlan, String> {
        let bytes = contract::compile(source)
            .expect("lower negative fixture")
            .encode();
        AppPlan::decode(&bytes, "/")
    }

    #[test]
    fn refuses_arbitrary_keyed_each_on_a_routed_form() {
        let source = format!(
            "type Row = {{ id: string, title: string }}\n{}",
            include_str!("../nested-routes.contract")
                .replace("component Nested:", "component Nested:\n  derive extra = Row(id=\"x\", title=\"X\")")
                .replace(
                    "text selected",
                    "text selected\n                  column:\n                    for row in [extra] key=row.id:\n                      text row.title",
                )
        );
        let refused = decode(&source).err().expect("refuse arbitrary keyed Each");
        assert!(
            refused.contains("typed tab or stack carriers") || refused.contains("keyed listbox"),
            "{refused}"
        );
    }

    #[test]
    fn refuses_unsupported_link_and_image() {
        let linked = include_str!("../nested-routes.contract").replace(
            "text selected",
            r#"text selected
                  link href="/settings":
                    text "Elsewhere""#,
        );
        assert!(decode(&linked).is_err(), "unsupported link must be refused");

        let imaged = include_str!("../nested-routes.contract").replace(
            "text selected",
            r#"text selected
                  image "symbol:alert" width=16 height=16"#,
        );
        assert!(
            decode(&imaged).is_err(),
            "unsupported image must be refused"
        );
    }

    #[test]
    fn refuses_duplicate_button_captions() {
        let source = include_str!("../nested-routes.contract").replace(
            r#"button "Open 1" press=open("1") height=32"#,
            r#"button "Open 1" press=open("1") height=32
                  button "Open 1" press=open("1") height=32"#,
        );
        let AppPlan::Form(plan) =
            decode(&source).expect("duplicate captions are distinct controls")
        else {
            panic!("duplicate captions need a form");
        };
        let page = plan
            .open((800, 600))
            .expect("open duplicate captions")
            .stage()
            .expect("stage duplicate captions");
        let ids: Vec<_> = page
            .buttons
            .iter()
            .filter(|b| b.caption == "Open 1")
            .map(|b| b.id)
            .collect();
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
    }
}
