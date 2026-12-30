#[path = "../manifest.rs"]
mod manifest;

/// The providers a Windows presenter compiles in. With `EXACT_WINDOWS_APP` set to
/// an app folder, every local package the app's plan uses must have one rooted
/// `modules/<pkg>/windows/lib.rs`; the generated bindings and that source are
/// compiled into this binary with the release they were built from. Without it the
/// presenter binds no provider, so a plan that uses a native view is refused.
fn providers(out: &std::path::Path) {
    println!("cargo:rerun-if-env-changed=EXACT_WINDOWS_APP");
    let source = match std::env::var_os("EXACT_WINDOWS_APP") {
        None => "pub mod providers { pub fn package() -> Option<exact_windows_form::views::Package> { None } }\n".to_owned(),
        Some(app) => {
            let app = std::path::PathBuf::from(app);
            for input in ["app.json", "app.contract", "modules"] {
                println!("cargo:rerun-if-changed={}", app.join(input).display());
            }
            let plan = contract::compile_path(&app.join("app.contract"))
                .unwrap_or_else(|e| panic!("compile the Windows app: {}", e.message));
            exact_module_schema::local::windows_presenter(&app, &plan)
                .unwrap_or_else(|e| panic!("bind the Windows providers: {e}"))
        }
    };
    std::fs::write(out.join("providers.rs"), source).expect("write providers");
}

fn main() {
    manifest::main();
    println!("cargo:rerun-if-changed=app.contract");
    let plan = contract::compile(include_str!("app.contract")).expect("compile Profile");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("profile.plan"), plan.encode()).expect("write Profile");
    providers(&out);
    #[cfg(feature = "note-search")]
    {
        let path = "../../../apps/notes/document/search.contract";
        println!("cargo:rerun-if-changed={path}");
        let search = std::fs::read_to_string(path).expect("read Notes search");
        let plan = contract::compile(&search).expect("compile Notes search");
        std::fs::write(out.join("search.plan"), plan.encode()).expect("write Notes search");
    }
}
