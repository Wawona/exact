//! Dedicated actual GNU cross gate for locked local Windows provider crates.
//!
//! This gate is explicitly required and never skips. Run it with:
//!
//!     cargo test --locked -p exact-windows --features provider-crate-gnu-gate \
//!         --test provider_crate_gnu_gate
//!
//! Prerequisites: the toolchain's `rustc` (the one `RUSTC`, or `rustc` on
//! PATH, reports with `--print sysroot`) must have the Rust standard library
//! for `x86_64-pc-windows-gnu` installed (`rustup target add
//! x86_64-pc-windows-gnu`). No MinGW linker is needed: only rlibs are built.
//! A missing prerequisite fails the gate with a message; it is not a skip.
//!
//! Evidence: each crate is compiled twice for the debug and twice for the
//! release profile, and its rlib bytes must match between the two builds of
//! one profile. `closure.json` must record the compiler identity, target,
//! profile, panic strategy and arguments. This is rlib-level cross-compile
//! capability evidence only. It does not claim that a linked debug or release
//! PE image is deterministic, it says nothing about the MSVC targets, and a
//! cross build on this host is not native Windows runtime proof.
mod provider_crate_fixture;

use exact_module_schema::{digest::sha256_hex, local, local::windows_crate_build};
use provider_crate_fixture::*;
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const TARGET: &str = "x86_64-pc-windows-gnu";

/// Check the gate's prerequisites and return the toolchain's `rustc -vV`.
fn prerequisites() -> String {
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let output = Command::new(&rustc)
        .args(["--print", "sysroot"])
        .output()
        .unwrap_or_else(|e| panic!("GNU cross gate prerequisite: run {rustc:?}: {e}"));
    assert!(
        output.status.success(),
        "GNU cross gate prerequisite: {rustc:?} --print sysroot failed"
    );
    let sysroot = PathBuf::from(String::from_utf8(output.stdout).unwrap().trim());
    let compiler = sysroot
        .join("bin")
        .join(if cfg!(windows) { "rustc.exe" } else { "rustc" });
    let output = Command::new(&compiler)
        .args(["--print", "target-libdir", "--target", TARGET])
        .output()
        .unwrap();
    let libdir = PathBuf::from(String::from_utf8(output.stdout).unwrap().trim());
    let std = fs::read_dir(&libdir).ok().is_some_and(|entries| {
        entries.filter_map(Result::ok).any(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            name.starts_with("libstd-") && name.ends_with(".rlib")
        })
    });
    assert!(
        output.status.success() && std,
        "GNU cross gate prerequisite missing: no Rust standard library for {TARGET} in {} (toolchain {}). Install it with `rustup target add {TARGET}`. This gate fails rather than skips.",
        libdir.display(),
        sysroot.display()
    );
    let output = Command::new(&compiler)
        .arg("-vV")
        .env_clear()
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn locked_crates_cross_compile_deterministically_for_windows() {
    let version = prerequisites();
    // Optional proof-only retention; do not change any compile or comparison.
    let evidence = std::env::var_os("EXACT_WINDOWS_GNU_PROOF_DIR").map(PathBuf::from);
    if let Some(root) = &evidence {
        assert!(root.is_absolute() && !root.exists());
        fs::create_dir(root).unwrap();
    }
    let app = app();
    let plan = app.plan();
    let linked = local::windows_presenter_linked(app.path(), &plan).unwrap();
    let mut profiles = Vec::new();
    for release in [false, true] {
        let profile = if release { "release" } else { "debug" };
        let mut reports = Vec::new();
        let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
        for (round, out) in dirs.iter().enumerate() {
            let libs =
                windows_crate_build::compile(out.path(), TARGET, &linked.crates, release, "unwind")
                    .unwrap_or_else(|e| panic!("{profile} {TARGET} cross compile: {e}"));
            let mut hashes = Vec::new();
            for c in &linked.crates {
                let lib = libs.join(format!("lib{}.rlib", c.crate_name));
                let bytes = fs::read(lib).unwrap();
                assert!(bytes.starts_with(b"!<arch>\n"));
                hashes.push(sha256_hex(&bytes));
            }

            let closure: Value = serde_json::from_slice(
                &fs::read(out.path().join("provider-crates/closure.json")).unwrap(),
            )
            .unwrap();
            assert_eq!(
                closure["format"],
                "exact.windows.provider-crates.closure.v1"
            );
            assert_eq!(closure["target"], TARGET);
            assert_eq!(closure["profile"], profile);
            assert_eq!(closure["panic"], "unwind");
            assert_eq!(closure["compiler"]["verbose_version"], version.as_str());
            for key in ["release", "commit_hash", "host", "binary_sha256"] {
                assert!(
                    closure["compiler"][key]
                        .as_str()
                        .is_some_and(|v| !v.is_empty()),
                    "{key}"
                );
            }
            assert_eq!(closure["claims"]["deterministic_whole_pe"], false);
            assert_eq!(closure["claims"]["native_windows_runtime"], false);
            assert_eq!(
                closure["environment"],
                serde_json::json!(["CARGO_NET_OFFLINE"])
            );
            let records = closure["crates"].as_array().unwrap();
            assert_eq!(records.len(), linked.crates.len());
            for (record, hash) in records.iter().zip(&hashes) {
                assert_eq!(record["artifact_sha256"], hash.as_str());
                let args: Vec<&str> = record["rustc_args"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|a| a.as_str().unwrap())
                    .collect();
                let opt = if release {
                    "opt-level=3"
                } else {
                    "opt-level=0"
                };
                for want in ["--target", TARGET, "panic=unwind", opt, "codegen-units=1"] {
                    assert!(args.contains(&want), "{want}: {args:?}");
                }
            }
            if let Some(root) = &evidence {
                let dest = root.join(format!("{profile}-{round}"));
                fs::create_dir(&dest).unwrap();
                fs::copy(out.path().join("provider-crates/closure.json"), dest.join("closure.json")).unwrap();
                for c in &linked.crates {
                    let file = format!("lib{}.rlib", c.crate_name);
                    fs::copy(libs.join(&file), dest.join(&file)).unwrap();
                }
            }
            reports.push(hashes);
        }
        assert_eq!(
            reports[0], reports[1],
            "separate {profile} builds produce identical rlibs"
        );
        profiles.push(reports.remove(0));
    }
    assert_ne!(
        profiles[0], profiles[1],
        "debug and release rlibs are separate evidence"
    );
}
