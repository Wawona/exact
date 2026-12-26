//! Admit the exact same fixture the Windows capture harness launches.
#![cfg(feature = "apps")]
use exact_windows_editor::Document;
use exact_windows_form::AppPlan;

#[test]
fn native_reference_contract_and_state() {
    let source = include_str!("../../../../labs/native-ui-ref/windows/controls.contract");
    let bytes = contract::compile(source).expect("compile reference Contract").encode();
    let AppPlan::Form(plan) = AppPlan::decode(&bytes, "/").expect("admit Windows form") else {
        panic!("expected native form carrier");
    };
    let mut form = plan.open((1024, 640)).expect("open form model");
    let page = form.stage().unwrap();
    assert_eq!(page.fields.len(), 1);
    assert_eq!(page.fields[0].label, "Search machines");
    let remote = page.buttons.iter().find(|b| b.caption == "Remote workspace").unwrap().id;
    let mut edit = Document::new(page.fields[0].field, page.revision, "").unwrap();
    let revision = page.revision;
    form.present(page.painted).unwrap();
    form.press(remote, revision).unwrap();
    let selected = form.stage().unwrap();
    assert!(selected.labels.iter().any(|l| l.text == "SSH"));
    form.present(selected.painted).unwrap();
    form.edit(edit.replace(0..0, "remote").unwrap().unwrap()).unwrap();
    let filtered = form.stage().unwrap();
    assert!(!filtered.buttons.iter().any(|b| b.caption == "Local workspace"));
    assert!(filtered.buttons.iter().any(|b| b.caption == "Remote workspace"));
    if let Some(path) = std::env::var_os("EXACT_WINDOWS_REFERENCE_PLAN") {
        std::fs::write(path, bytes).expect("write actual admitted plan");
    }
}
