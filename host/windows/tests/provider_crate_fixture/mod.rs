//! Shared test-only fixture for locked local Rust crates of the stock CHECKBOX
//! provider, used by the portable `provider_crate_link` suite and by the
//! dedicated `provider_crate_gnu_gate` cross gate. It is generated in a
//! temporary directory from the existing stock fixture and is not a product
//! provider.
#![allow(dead_code)]
use exact_module_schema::{digest::sha256_hex, local};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub struct App(pub tempfile::TempDir);

impl App {
    pub fn path(&self) -> &Path {
        self.0.path()
    }
    pub fn p(&self, relative: &str) -> PathBuf {
        self.0.path().join(relative)
    }
    pub fn w(&self, relative: &str) -> PathBuf {
        self.p("modules/check/windows").join(relative)
    }
    pub fn write(&self, relative: &str, text: &str) {
        let p = self.p(relative);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    pub fn append(&self, relative: &str, text: &str) {
        let p = self.p(relative);
        let mut old = fs::read_to_string(&p).unwrap();
        old.push_str(text);
        fs::write(p, old).unwrap();
    }
    pub fn lock(&self) -> Value {
        serde_json::from_slice(&fs::read(self.w("crates.lock.json")).unwrap()).unwrap()
    }
    pub fn set_lock(&self, lock: &Value) {
        fs::write(
            self.w("crates.lock.json"),
            serde_json::to_vec_pretty(lock).unwrap(),
        )
        .unwrap();
    }
    pub fn edit_lock(&self, f: impl FnOnce(&mut Value)) {
        let mut lock = self.lock();
        f(&mut lock);
        self.set_lock(&lock);
    }
    pub fn plan(&self) -> exact_plan::Plan {
        contract::compile_path(&self.p("app.contract")).unwrap()
    }
}

pub fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy(&e.path(), &dest);
        } else {
            fs::copy(e.path(), dest).unwrap();
        }
    }
}

pub const ROOT: &str = "modules/check/windows/crates/stock_checkbox/src/lib.rs";
pub const ROOT_MANIFEST: &str = "modules/check/windows/crates/stock_checkbox/Cargo.toml";
pub const LEAF: &str = "modules/check/windows/crates/stock_text/src/lib.rs";
pub const LEAF_MANIFEST: &str = "modules/check/windows/crates/stock_text/Cargo.toml";

pub fn manifest(name: &str, deps: &[&str]) -> String {
    let mut s = format!(
        "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\nbuild = false\n\n[lib]\npath = \"src/lib.rs\"\ncrate-type = [\"rlib\"]\n"
    );
    if !deps.is_empty() {
        s.push_str("\n[dependencies]\n");
        for d in deps {
            s.push_str(&format!("{d} = {{ path = \"../{d}\" }}\n"));
        }
    }
    s
}

pub fn dependency_digest(lock: &Value, names: &Value) -> String {
    let mut names: Vec<&str> = names
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    names.sort_unstable();
    let entries: Vec<Value> = names
        .iter()
        .map(|name| {
            let c = lock["crates"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["name"] == *name)
                .unwrap();
            json!([
                name,
                c["manifest_sha256"],
                c["source_sha256"],
                c["dependency_sha256"]
            ])
        })
        .collect();
    sha256_hex(
        &serde_json::to_vec(&json!([
            "exact.windows.provider-crates.dependencies.v1",
            entries
        ]))
        .unwrap(),
    )
}

pub fn file_sha(path: &Path) -> String {
    sha256_hex(&fs::read(path).unwrap())
}

/// Recompute a valid acyclic test lock after changing test inputs.
pub fn relock(app: &App) {
    let mut lock = app.lock();
    lock["provider_sha256"] = json!(file_sha(&app.w("lib.rs")));
    for c in lock["crates"].as_array_mut().unwrap() {
        let name = c["name"].as_str().unwrap().to_string();
        c["manifest_sha256"] = json!(file_sha(&app.w(&format!("crates/{name}/Cargo.toml"))));
        c["source_sha256"] = json!(file_sha(&app.w(&format!("crates/{name}/src/lib.rs"))));
    }
    // The standard test graph is stock_checkbox -> stock_text.
    for i in (0..lock["crates"].as_array().unwrap().len()).rev() {
        let d = dependency_digest(&lock, &lock["crates"][i]["dependencies"]);
        lock["crates"][i]["dependency_sha256"] = json!(d);
    }
    lock["dependency_sha256"] = json!(dependency_digest(&lock, &lock["dependencies"]));
    app.set_lock(&lock);
}

pub fn legacy() -> App {
    let app = App(tempfile::tempdir().unwrap());
    copy(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/package"),
        app.path(),
    );
    app
}

pub fn app() -> App {
    let app = legacy();
    let p = app.w("lib.rs");
    let s = fs::read_to_string(&p).unwrap();
    let old = "props.label.replace('&', \"&&\")";
    assert!(s.contains(old));
    fs::write(
        &p,
        s.replace(old, "stock_checkbox::checkbox_label(&props.label)"),
    )
    .unwrap();
    app.write(ROOT_MANIFEST, &manifest("stock_checkbox", &["stock_text"]));
    app.write(
        ROOT,
        "#[inline(never)]\npub fn checkbox_label(label: &str) -> String {\n    stock_text::literal_label(label)\n}\n",
    );
    app.write(LEAF_MANIFEST, &manifest("stock_text", &[]));
    app.write(
        LEAF,
        "#[inline(never)]\npub fn literal_label(label: &str) -> String {\n    label.replace('&', \"&&\")\n}\n",
    );
    let entry = |name: &str, deps: Value| {
        json!({
            "name": name,
            "manifest": format!("crates/{name}/Cargo.toml"),
            "manifest_sha256": "",
            "source": format!("crates/{name}/src/lib.rs"),
            "source_sha256": "",
            "dependencies": deps,
            "dependency_sha256": "",
        })
    };
    app.set_lock(&json!({
        "format": "exact.windows.provider-crates.v1",
        "package": "local/check",
        "provider_sha256": "",
        "dependencies": ["stock_checkbox"],
        "dependency_sha256": "",
        "crates": [
            entry("stock_checkbox", json!(["stock_text"])),
            entry("stock_text", json!([])),
        ],
    }));
    relock(&app);
    app
}

pub fn literal(source: &str, prefix: &str) -> String {
    let line = source.lines().find_map(|l| l.strip_prefix(prefix)).unwrap();
    serde_json::from_str(line.strip_suffix(';').unwrap()).unwrap()
}

pub fn refused(app: &App, plan: &exact_plan::Plan, expected: &str) {
    let e = local::windows_presenter_linked(app.path(), plan).expect_err(expected);
    assert!(e.contains(expected), "expected {expected:?}, got {e:?}");
}
