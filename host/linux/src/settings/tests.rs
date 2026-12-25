use super::*;
use std::os::unix::fs::{symlink, PermissionsExt};

fn plan(app: &str) -> Plan {
    let mut plan = contract::compile(
        r#"component App:
  state catalog = "" persist
  state transient = "" 
  action change:
    catalog = "saved-catalog"
    transient = "not-persisted"
  view:
    column:
      button "Save" press=change testId="save"
      text catalog testId="catalog"
      text transient testId="transient"
"#,
    )
    .unwrap();
    plan.app_id = app.into();
    plan
}

fn id(plan: &Plan, name: &str) -> SlotsId {
    SlotsId(
        plan.slots
            .iter()
            .position(|s| plan.str(s.name) == name)
            .unwrap() as u32,
    )
}

fn directory(base: &Path, app: &str, dev: bool) -> PathBuf {
    base.join("exact-root-settings-v1")
        .join(if dev { "dev" } else { "apps" })
        .join(format!("{:x}", Sha256::digest(app.as_bytes())))
}

#[test]
fn root_settings_reopen_and_scope_without_serializing_transient_state() {
    let root = tempfile::tempdir().unwrap();
    let plan = plan("org.exact.settings.fixture");
    let catalog = id(&plan, "catalog");
    let transient = id(&plan, "transient");
    let store = Preferences::open_at(root.path(), &plan.app_id, false).unwrap();
    assert_eq!(store.load(&plan, catalog), None);
    store.save(&plan, catalog, &Value::str("value"));
    store.save(&plan, transient, &Value::str("avoid"));
    let directory = directory(root.path(), &plan.app_id, false);
    let value = directory.join(store.key(&plan, catalog).unwrap());
    assert_eq!(
        fs::metadata(&directory).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        fs::metadata(&value).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
    let reopened = Preferences::open_at(root.path(), &plan.app_id, false).unwrap();
    assert_eq!(reopened.load(&plan, catalog), Some(Value::str("value")));
    assert_eq!(reopened.load(&plan, transient), None);
    let development = Preferences::open_at(root.path(), &plan.app_id, true).unwrap();
    assert_eq!(development.load(&plan, catalog), None);
    let unrelated = Preferences::open_at(root.path(), "org.exact.other", false).unwrap();
    assert_eq!(unrelated.load(&plan, catalog), None);
}

#[test]
fn root_settings_reject_corrupt_wrong_type_oversize_and_shared_files() {
    let root = tempfile::tempdir().unwrap();
    let plan = plan("org.exact.settings.fixture");
    let store = Preferences::open_at(root.path(), &plan.app_id, false).unwrap();
    let catalog = id(&plan, "catalog");
    let directory = directory(root.path(), &plan.app_id, false);
    let key = directory.join(store.key(&plan, catalog).unwrap());
    store.save(&plan, catalog, &Value::str("real"));
    store.save(&plan, catalog, &Value::Number(1.));
    store.save(&plan, catalog, &Value::str(&"x".repeat(PERSIST_LIMIT)));
    assert_eq!(store.load(&plan, catalog), Some(Value::str("real")));
    for text in [
        b"{\"broken\"".as_slice(),
        b"true".as_slice(),
        b"\"finished\"junk".as_slice(),
    ] {
        fs::write(&key, text).unwrap();
        assert_eq!(store.load(&plan, catalog), None);
    }
    store.save(&plan, catalog, &Value::str("private"));
    fs::set_permissions(&key, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(store.load(&plan, catalog), None);
    fs::write(&key, vec![b'x'; PERSIST_LIMIT + 1]).unwrap();
    fs::set_permissions(&key, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(store.load(&plan, catalog), None);
    store.save(&plan, catalog, &Value::str("repaired"));
    assert_eq!(store.load(&plan, catalog), Some(Value::str("repaired")));
}

#[test]
fn root_settings_refuse_symlinked_namespaces_and_do_not_follow_file_links() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let namespace = root.path().join("exact-root-settings-v1");
    symlink(outside.path(), &namespace).unwrap();
    assert!(Preferences::open_at(root.path(), "org.exact.fixture", false).is_err());
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    fs::remove_file(&namespace).unwrap();
    fs::create_dir(&namespace).unwrap();
    fs::set_permissions(&namespace, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(Preferences::open_at(root.path(), "org.exact.fixture", false).is_err());
    fs::set_permissions(&namespace, fs::Permissions::from_mode(0o700)).unwrap();
    let plan = plan("org.exact.fixture");
    let store = Preferences::open_at(root.path(), &plan.app_id, false).unwrap();
    let catalog = id(&plan, "catalog");
    let key = directory(root.path(), &plan.app_id, false).join(store.key(&plan, catalog).unwrap());
    let foreign = outside.path().join("foreign");
    fs::write(&foreign, b"\"foreign\"").unwrap();
    symlink(&foreign, &key).unwrap();
    assert_eq!(store.load(&plan, catalog), None);
    store.save(&plan, catalog, &Value::str("new"));
    assert_eq!(fs::read(&foreign).unwrap(), b"\"foreign\"");
    assert_eq!(store.load(&plan, catalog), Some(Value::str("new")));
    fs::remove_file(&key).unwrap();
    fs::set_permissions(&foreign, fs::Permissions::from_mode(0o600)).unwrap();
    fs::hard_link(&foreign, &key).unwrap();
    assert_eq!(store.load(&plan, catalog), None);
}

#[test]
fn root_settings_survive_real_host_reopen_and_preserve_previous_file_on_refusal() {
    let root = tempfile::tempdir().unwrap();
    let plan = plan("org.exact.fixture");
    let open = || {
        let store = Arc::new(Preferences::open_at(root.path(), &plan.app_id, false).unwrap());
        let mut host: crate::Host = crate::Host::start_measured(
            plan.clone(),
            (1, "/", move |engine| engine.set_root_settings(store)),
            (),
            (),
            (400, 400),
            exact_core_link::dynamic_images(exact_core_plan::StyleColumn::Neutral),
            Box::new(crate::font::Measurer),
        )
        .unwrap();
        host.settle().unwrap();
        host.frame().unwrap();
        host
    };
    let mut host = open();
    let button = host.find("save").unwrap();
    host.press(button).unwrap();
    host.frame().unwrap();
    assert_eq!(host.text("catalog").as_deref(), Some("saved-catalog"));
    drop(host);
    let host = open();
    assert_eq!(host.text("catalog").as_deref(), Some("saved-catalog"));
    assert_ne!(host.text("transient").as_deref(), Some("not-persisted"));
    let store = Preferences::open_at(root.path(), &plan.app_id, false).unwrap();
    let catalog = id(&plan, "catalog");
    let dir = directory(root.path(), &plan.app_id, false);
    if rustix::process::geteuid().as_raw() != 0 {
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).unwrap();
        assert!(store
            .replace(&store.key(&plan, catalog).unwrap(), b"\"failed\"")
            .is_err());
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(
            store.load(&plan, catalog),
            Some(Value::str("saved-catalog"))
        );
    }
}

#[test]
fn root_settings_scope_refuses_misidentified_and_anonymous_plans() {
    let mut plan = plan("org.exact.fixture");
    let wrongly_named = Scope::new("org.exact.other".into(), false);
    assert!(wrongly_named.open(&plan).is_err());
    plan.app_id.clear();
    assert!(wrongly_named.open(&plan).unwrap().is_none());
}
