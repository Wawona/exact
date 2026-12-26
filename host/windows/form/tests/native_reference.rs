//! Admit the exact same fixture the Windows capture harness launches.
#![cfg(feature = "apps")]
use exact_windows_editor::Document;
use exact_windows_form::{AppPlan, NavigationIcon};

#[test]
fn native_reference_contract_and_state() {
    let source = include_str!("../../../../labs/native-ui-ref/windows/controls.contract");
    let bytes = contract::compile(source)
        .expect("compile reference Contract")
        .encode();
    let AppPlan::Form(plan) = AppPlan::decode(&bytes, "/").expect("admit Windows form") else {
        panic!("expected native form carrier");
    };
    let mut form = plan.open((1024, 640)).expect("open form model");
    let page = form.stage().unwrap();
    assert_eq!(page.fields.len(), 1);
    assert_eq!(page.fields[0].label, "Search machines");
    assert_eq!(page.navigation.len(), 1);
    assert_eq!(page.navigation[0].label, "Machine navigation");
    assert_eq!(page.navigation[0].rows.len(), 2);
    assert!(page.navigation[0].rows[0].selected);
    assert_eq!(
        page.navigation[0].rows[0].icon,
        Some(NavigationIcon::Computer)
    );
    assert_eq!(
        page.navigation[0].rows[1].icon,
        Some(NavigationIcon::NetworkComputer)
    );
    let list_id = page.navigation[0].id;
    let remote = page
        .buttons
        .iter()
        .find(|b| b.caption == "Remote workspace")
        .unwrap()
        .id;
    let mut edit = Document::new(page.fields[0].field, page.revision, "").unwrap();
    let revision = page.revision;
    form.present(page.painted).unwrap();
    form.press(remote, revision).unwrap();
    let selected = form.stage().unwrap();
    assert!(selected.labels.iter().any(|l| l.text == "SSH"));
    assert_eq!(selected.navigation[0].rows[1].id, remote);
    assert!(selected.navigation[0].rows[1].selected);
    form.present(selected.painted).unwrap();
    form.edit(edit.replace(0..0, "remote").unwrap().unwrap())
        .unwrap();
    let filtered = form.stage().unwrap();
    assert!(!filtered
        .buttons
        .iter()
        .any(|b| b.caption == "Local workspace"));
    assert!(filtered
        .buttons
        .iter()
        .any(|b| b.caption == "Remote workspace"));
    assert_eq!(filtered.navigation[0].id, list_id);
    assert_eq!(filtered.navigation[0].rows.len(), 1);
    assert_eq!(filtered.navigation[0].rows[0].id, remote);
    assert!(filtered.navigation[0].rows[0].selected);
    form.present(filtered.painted).unwrap();
    form.edit(edit.replace(0..6, "local").unwrap().unwrap())
        .unwrap();
    let hidden = form.stage().unwrap();
    assert_eq!(hidden.navigation[0].id, list_id);
    assert_eq!(hidden.navigation[0].rows[0].caption, "Local workspace");
    assert!(!hidden.navigation[0].rows[0].selected);
    form.present(hidden.painted).unwrap();
    form.edit(edit.replace(0..5, "").unwrap().unwrap()).unwrap();
    let restored = form.stage().unwrap();
    assert_eq!(restored.navigation[0].id, list_id);
    assert_eq!(restored.navigation[0].rows.len(), 2);
    assert!(restored.navigation[0].rows[1].selected);
    if let Some(path) = std::env::var_os("EXACT_WINDOWS_REFERENCE_PLAN") {
        std::fs::write(path, bytes).expect("write actual admitted plan");
    }
}

#[test]
fn rejects_option_without_listbox_or_selection() {
    let src = include_str!("../../../../labs/native-ui-ref/windows/controls.contract");
    for bad in [
        src.replace("role=\"listbox\"", "role=\"group\""),
        src.replace(" aria-selected=(selected == \"Local workspace\")", ""),
        src.replace("symbol:computer", "symbol:tag"),
        src.replace("aria-hidden=true", "aria-hidden=false"),
        src.replace("role=\"option\"", "role=\"button\""),
    ] {
        let plan = contract::compile(&bad).expect("compile negative form fixture");
        assert!(AppPlan::decode(&plan.encode(), "/").is_err());
    }
}

#[test]
fn rejects_multiple_selected_options_at_projection() {
    let src = include_str!("../../../../labs/native-ui-ref/windows/controls.contract")
        .replace(
            "aria-selected=(selected == \"Local workspace\")",
            "aria-selected=true",
        )
        .replace(
            "aria-selected=(selected == \"Remote workspace\")",
            "aria-selected=true",
        );
    let bytes = contract::compile(&src)
        .expect("compile multiple-selection fixture")
        .encode();
    let AppPlan::Form(plan) = AppPlan::decode(&bytes, "/").expect("admit static form") else {
        panic!("expected form");
    };
    let form = plan.open((1024, 640)).expect("open model");
    assert!(
        form.stage().is_err(),
        "native list must refuse more than one selected option"
    );
}
