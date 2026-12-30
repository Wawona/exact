//! Run the app this binary was packaged with: its compiled plan and its typed
//! Windows providers, linked in by `build.rs` from `EXACT_WINDOWS_APP` (D2).
//!
//! Before anything is admitted or any window opens, the plan artifact must be
//! exactly the one the package was generated for and the compiled providers
//! exactly the ones its identity records (`views::admit_artifact`); then the
//! general host admits the plan for its window, binding every view to its
//! current provider (`Program::for_window`). `--plan` runs another plan
//! artifact through the same checks, so a mismatched artifact is refused.

#[cfg(windows)]
include!(concat!(env!("OUT_DIR"), "/providers.rs"));
#[cfg(windows)]
static PLAN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app.plan"));

#[cfg(windows)]
fn main() -> Result<(), String> {
    let mut plan = PLAN.to_vec();
    let mut args = std::env::args_os().skip(1);
    match (args.next(), args.next(), args.next()) {
        (None, _, _) => {}
        (Some(flag), Some(path), None) if flag == "--plan" => {
            plan = std::fs::read(&path).map_err(|e| format!("cannot read {path:?}: {e}"))?;
        }
        _ => return Err("usage: exact-windows-app [--plan <app.plan>]".into()),
    }
    let package = providers::package()
        .ok_or("no app is packaged; build exact-windows-app with EXACT_WINDOWS_APP=<app folder>")?;
    exact_windows::views::admit_artifact(&plan, providers::MANIFEST, &package)?;
    exact_windows::run_window(
        &plan,
        exact_windows::ViewFields {
            settings: None,
            package: Some(package),
        },
    )
}

#[cfg(not(windows))]
fn main() -> Result<(), String> {
    Err("run exact-windows-app on Windows".into())
}
