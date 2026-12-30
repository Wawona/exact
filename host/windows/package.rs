//! The general host's generic provider package (D2).
//!
//! With `EXACT_WINDOWS_APP` set to an app folder, the `exact-windows-app` binary
//! links that app: its compiled plan, and for every local package the plan uses,
//! the generated typed bindings plus the package's one rooted
//! `modules/<pkg>/windows/lib.rs` (`exact_module_schema::local::windows_presenter`,
//! the same generator `exact-windows-form` uses), with the release digests and
//! the package identity (`PLAN_SHA256`, `MANIFEST`) they were generated from.
//! There is no loader, no second registry and no runtime code import: a provider
//! is compiled Rust in this binary or it is absent. A provider may opt in to
//! locked, root-contained local Rust crates through windows/crates.lock.json;
//! those crates are compiled here as rlibs and linked into the same binary.
//!
//! Refused here, before anything links: a non-Windows target, a plan whose
//! native views are built without `--cfg exact_native`, a plan with `head` titles
//! built without `--cfg exact_scene_admission`, a package with no Windows
//! provider, and a provider source that names another file. Without the
//! variable the binary packages nothing and refuses to run.
use std::path::PathBuf;

const NONE: &str = "pub mod providers {\n    pub const PLAN_SHA256: &str = \"\";\n    pub const MANIFEST: &str = \"\";\n    pub fn package() -> Option<exact_windows_views::Package> {\n        None\n    }\n}\n";

pub fn main() {
    println!("cargo:rerun-if-env-changed=EXACT_WINDOWS_APP");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let write = |plan: &[u8], source: &str| {
        std::fs::write(out.join("app.plan"), plan).expect("write the packaged plan");
        std::fs::write(out.join("providers.rs"), source).expect("write the providers");
    };
    exact_module_schema::local::windows_crate_build::clear(&out)
        .unwrap_or_else(|e| panic!("clear Windows provider crates: {e}"));
    let Some(app) = std::env::var_os("EXACT_WINDOWS_APP") else {
        return write(b"", NONE);
    };
    let app = PathBuf::from(app);
    for input in ["app.json", "app.contract", "modules"] {
        println!("cargo:rerun-if-changed={}", app.join(input).display());
    }
    let target = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target != "windows" {
        panic!("a Windows provider package links only into a Windows target, not {target:?}");
    }
    let plan = contract::compile_path(&app.join("app.contract"))
        .unwrap_or_else(|e| panic!("compile the packaged app: {}", e.message));
    let native = std::env::var_os("CARGO_CFG_EXACT_NATIVE").is_some();
    let admission = std::env::var_os("CARGO_CFG_EXACT_SCENE_ADMISSION").is_some();
    if !plan.views.is_empty() && !native {
        panic!(
            "the packaged plan presents native provider views; build it with --cfg exact_native"
        );
    }
    let head = exact_core_plan::vocab::NodeType::Head as u8;
    if native && !admission && plan.nodes.iter().any(|n| n.node_type == head) {
        panic!("the packaged plan has head titles; build it with --cfg exact_native --cfg exact_scene_admission");
    }
    let generated = exact_module_schema::local::windows_presenter_linked(&app, &plan)
        .unwrap_or_else(|e| panic!("bind the Windows providers: {e}"));
    if !generated.crates.is_empty() {
        let target = std::env::var("TARGET").unwrap_or_default();
        let release = std::env::var("PROFILE").as_deref() == Ok("release");
        let panic = std::env::var("CARGO_CFG_PANIC").unwrap_or_else(|_| "unwind".into());
        let libs = exact_module_schema::local::windows_crate_build::compile(
            &out,
            &target,
            &generated.crates,
            release,
            &panic,
        )
        .unwrap_or_else(|e| panic!("compile Windows provider crates: {e}"));
        let libs = libs
            .to_str()
            .filter(|p| !p.contains(['\n', '\r']))
            .expect("provider crate output path must be UTF-8 on one line");
        println!("cargo:rustc-link-search=crate={libs}");
        println!("cargo:rustc-link-search=dependency={libs}");
    }
    write(&plan.encode(), &generated.source);
}
