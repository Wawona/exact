//! Test-only locked local Rust crates for the stock CHECKBOX provider.
//! Every extended provider here is generated in a temporary directory from the
//! existing stock fixture. None is a product provider. A Windows-target
//! cross-build is not native Windows runtime proof.
//!
//! This is the ordinary, portable host suite: it never runs a compiler for a
//! Windows target, so it passes on a host without Windows rust-std. The actual
//! `x86_64-pc-windows-gnu` cross compile is the dedicated, explicitly required
//! gate in `provider_crate_gnu_gate.rs`.
mod provider_crate_fixture;

use exact_module_schema::{
    digest::sha256_hex,
    local::{self, windows_crate_build, WindowsPackageManifest, WindowsProviderCrate},
    Target,
};
use provider_crate_fixture::*;
use serde_json::{json, Value};
use std::fs;

#[test]
fn locked_local_crates_are_bound_to_the_existing_package_identity() {
    let app = app();
    let plan = app.plan();
    let a = local::windows_presenter_linked(app.path(), &plan).unwrap();
    let b = local::windows_presenter_linked(app.path(), &plan).unwrap();
    assert_eq!(a.source, b.source);
    assert_eq!(a.crates, b.crates);
    let names: Vec<_> = a.crates.iter().map(|c| c.crate_name.as_str()).collect();
    assert_eq!(
        names,
        ["exact_linked_0_stock_text", "exact_linked_0_stock_checkbox"]
    );
    assert!(a
        .source
        .contains("extern crate exact_linked_0_stock_checkbox as stock_checkbox;"));
    assert!(!a
        .source
        .contains("extern crate exact_linked_0_stock_text as"));

    let m =
        WindowsPackageManifest::decode(&literal(&a.source, "pub const MANIFEST: &str = ")).unwrap();
    assert_eq!(m.format, local::WINDOWS_PACKAGE_FORMAT);
    let before = local::inspect(app.path(), &plan, Target::Windows).unwrap();
    assert_eq!(
        m.providers[0].implementation,
        before.implementations["local/check"]
    );

    let inputs = local::inputs(app.path(), "local/check").unwrap();
    for path in [
        ROOT,
        ROOT_MANIFEST,
        LEAF,
        LEAF_MANIFEST,
        "modules/check/windows/crates.lock.json",
    ] {
        assert!(
            inputs.contains(&fs::canonicalize(app.p(path)).unwrap()),
            "{path}"
        );
    }

    // A relocked change is accepted only as a new implementation.
    app.append(LEAF, "// changed test input\n");
    refused(&app, &plan, "SHA-256 does not match");
    relock(&app);
    let after = local::inspect(app.path(), &plan, Target::Windows).unwrap();
    assert!(before.check(&after).is_err());
    let c = local::windows_presenter_linked(app.path(), &plan).unwrap();
    assert_ne!(a.source, c.source);

    // Presenters that cannot link these crates refuse rather than omit them.
    let e = local::windows_presenter(app.path(), &plan).unwrap_err();
    assert!(e.contains("only the canonical exact-windows-app"), "{e}");
}

#[test]
fn single_file_providers_and_unrelated_extensions_keep_prior_rules() {
    let app = legacy();
    let plan = app.plan();
    let a = local::windows_presenter_linked(app.path(), &plan).unwrap();
    assert!(a.crates.is_empty());
    assert_eq!(
        a.source,
        local::windows_presenter(app.path(), &plan).unwrap()
    );

    for extra in ["build.rs", "Cargo.toml", "crates/x", "other.rs"] {
        let app = legacy();
        app.write(&format!("modules/check/windows/{extra}"), "");
        refused(&app, &plan, "Windows providers take only lib.rs");
    }
    // The extension is Windows-only.
    let extended = self::app();
    fs::create_dir_all(extended.p("modules/check/linux")).unwrap();
    extended.write("modules/check/linux/lib.rs", "");
    extended.write("modules/check/linux/crates.lock.json", "{}");
    let e = local::load(extended.path(), "local/check", Target::Linux).unwrap_err();
    assert!(e.contains("Linux providers take only lib.rs"), "{e}");
}

#[test]
fn changed_provider_manifest_source_and_dependency_locks_are_refused() {
    let plan = app().plan();
    for path in [
        "modules/check/windows/lib.rs",
        ROOT,
        ROOT_MANIFEST,
        LEAF,
        LEAF_MANIFEST,
    ] {
        let app = app();
        app.append(path, "\n");
        refused(&app, &plan, "SHA-256 does not match");
    }
    {
        let app = app();
        app.edit_lock(|l| l["crates"][0]["dependency_sha256"] = json!("0".repeat(64)));
        refused(&app, &plan, "dependency digest");
    }
    {
        let app = app();
        app.edit_lock(|l| l["dependency_sha256"] = json!("0".repeat(64)));
        refused(&app, &plan, "provider dependency digest");
    }
    {
        // Updating only a leaf's own digest leaves its dependents' locks stale.
        let app = app();
        app.append(LEAF, "// changed\n");
        let digest = file_sha(&app.p(LEAF));
        app.edit_lock(|l| l["crates"][1]["source_sha256"] = json!(digest));
        refused(&app, &plan, "dependency digest");
    }
    {
        let app = app();
        app.edit_lock(|l| l["provider_sha256"] = json!("ABC"));
        refused(&app, &plan, "invalid locked SHA-256");
    }
}

#[test]
fn escaping_and_symlinked_crate_inputs_are_refused() {
    let plan = app().plan();
    for bad in [
        "../lib.rs",
        "../../../../outside.rs",
        "/tmp/outside.rs",
        "C:/outside.rs",
        "C:\\outside.rs",
        "crates\\stock_checkbox\\src\\lib.rs",
        "crates/stock_checkbox/src/../src/lib.rs",
        "crates/stock_text/src/lib.rs",
    ] {
        let app = app();
        app.edit_lock(|l| l["crates"][0]["source"] = json!(bad));
        refused(&app, &plan, "Windows provider crate paths must be");
    }
    {
        let app = app();
        app.edit_lock(|l| l["crates"][0]["manifest"] = json!("../Cargo.toml"));
        refused(&app, &plan, "Windows provider crate paths must be");
    }
    {
        let app = app();
        app.edit_lock(|l| l["crates"][0]["name"] = json!("../outside"));
        refused(&app, &plan, "invalid Windows provider crate name or path");
    }
    for bad in [
        "../../outside",
        "/tmp/outside",
        "../stock_text/../stock_text",
        "C:/outside",
    ] {
        let app = app();
        let p = app.p(ROOT_MANIFEST);
        let s = fs::read_to_string(&p).unwrap();
        fs::write(p, s.replace("\"../stock_text\"", &format!("{bad:?}"))).unwrap();
        relock(&app);
        refused(&app, &plan, "must be only the local sibling");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        for path in [
            "modules/check/windows/crates.lock.json",
            "modules/check/windows/crates",
            "modules/check/windows/crates/stock_checkbox",
            "modules/check/windows/crates/stock_checkbox/src",
            ROOT,
            ROOT_MANIFEST,
        ] {
            let app = app();
            let outside = tempfile::tempdir().unwrap();
            let moved = outside.path().join("moved");
            fs::rename(app.p(path), &moved).unwrap();
            symlink(&moved, app.p(path)).unwrap();
            refused(
                &app,
                &plan,
                "expected a regular file or directory inside the app",
            );
        }
    }
}

#[test]
fn duplicate_unknown_missing_cyclic_and_unreachable_dependencies_are_refused() {
    let plan = app().plan();
    {
        let app = app();
        app.edit_lock(|l| {
            let c = l["crates"][0].clone();
            l["crates"].as_array_mut().unwrap().push(c);
        });
        refused(&app, &plan, "duplicate Windows provider crate");
    }
    for field in ["direct", "transitive"] {
        let app = app();
        app.edit_lock(|l| {
            if field == "direct" {
                l["dependencies"] = json!(["stock_checkbox", "stock_checkbox"]);
            } else {
                l["crates"][0]["dependencies"] = json!(["stock_text", "stock_text"]);
            }
        });
        refused(&app, &plan, "duplicate Windows provider crate dependency");
    }
    {
        let app = app();
        app.edit_lock(|l| l["dependencies"] = json!(["unknown_crate"]));
        refused(&app, &plan, "unknown or missing");
    }
    {
        let app = app();
        app.edit_lock(|l| l["crates"][0]["dependencies"] = json!(["unknown_crate"]));
        refused(&app, &plan, "unknown or missing");
    }
    {
        let app = app();
        fs::remove_file(app.p(LEAF)).unwrap();
        refused(&app, &plan, "missing Windows provider crate input");
    }
    {
        let app = app();
        fs::remove_dir_all(app.w("crates/stock_text")).unwrap();
        refused(&app, &plan, "missing Windows provider crate input");
    }
    {
        let app = app();
        fs::remove_file(app.w("lib.rs")).unwrap();
        refused(&app, &plan, "missing Windows provider crate input");
    }
    {
        let app = app();
        app.edit_lock(|l| l["crates"][1]["dependencies"] = json!(["stock_checkbox"]));
        refused(&app, &plan, "dependency cycle");
    }
    {
        let app = app();
        app.write(ROOT_MANIFEST, &manifest("stock_checkbox", &[]));
        app.edit_lock(|l| l["crates"][0]["dependencies"] = json!([]));
        relock(&app);
        refused(&app, &plan, "not reachable");
    }
    {
        let app = app();
        app.write(ROOT_MANIFEST, &manifest("stock_checkbox", &[]));
        relock(&app);
        refused(&app, &plan, "do not match locked dependencies");
    }
    {
        let app = app();
        app.edit_lock(|l| l["package"] = json!("local/other"));
        refused(&app, &plan, "lock is for");
    }
}

#[test]
fn lock_decoding_is_strict() {
    let plan = app().plan();
    {
        let app = app();
        app.edit_lock(|l| l["command"] = json!("arbitrary-program"));
        refused(&app, &plan, "unknown field");
    }
    {
        let app = app();
        app.edit_lock(|l| l["crates"][0]["rustflags"] = json!(["-C", "linker=other"]));
        refused(&app, &plan, "unknown field");
    }
    {
        let app = app();
        app.edit_lock(|l| {
            l.as_object_mut().unwrap().remove("provider_sha256");
        });
        refused(&app, &plan, "missing field");
    }
    {
        let app = app();
        let text = fs::read_to_string(app.w("crates.lock.json")).unwrap();
        let text = text.replacen('{', "{\"package\":\"local/check\",", 1);
        fs::write(app.w("crates.lock.json"), text).unwrap();
        refused(&app, &plan, "duplicate field");
    }
}

#[test]
fn positional_locks_are_refused() {
    let app = app();
    let plan = app.plan();
    let l = app.lock();
    app.edit_lock(|lock| {
        let c = l["crates"][0].clone();
        lock["crates"][0] = json!([
            c["name"],
            c["manifest"],
            c["manifest_sha256"],
            c["source"],
            c["source_sha256"],
            c["dependencies"],
            c["dependency_sha256"]
        ]);
    });
    refused(&app, &plan, "Windows provider crate lock object");
    app.set_lock(&json!([
        l["format"],
        l["package"],
        l["provider_sha256"],
        l["dependencies"],
        l["dependency_sha256"],
        l["crates"]
    ]));
    refused(&app, &plan, "Windows provider crate lock object");
}

#[test]
fn build_scripts_external_dependencies_and_extra_files_are_refused() {
    let plan = app().plan();
    for (replacement, expected) in [
        ("build = \"build.rs\"", "build scripts are refused"),
        ("build = true", "build scripts are refused"),
        ("", "build scripts are refused"),
    ] {
        let app = app();
        let p = app.p(ROOT_MANIFEST);
        let s = fs::read_to_string(&p).unwrap();
        fs::write(p, s.replace("build = false", replacement)).unwrap();
        relock(&app);
        refused(&app, &plan, expected);
    }
    for extra in [
        "\n[build-dependencies]\nother = \"1\"\n",
        "\n[dev-dependencies]\n",
        "\n[features]\ndefault = []\n",
        "\n[target.'cfg(windows)'.dependencies]\n",
        "\n[[bin]]\nname = \"run\"\npath = \"src/lib.rs\"\n",
        "\n[workspace]\n",
    ] {
        let app = app();
        app.append(ROOT_MANIFEST, extra);
        relock(&app);
        refused(&app, &plan, "unsupported Windows provider crate setting");
    }
    for dependency in [
        "\"1.0\"",
        "{ version = \"1.0\" }",
        "{ git = \"https://example.invalid/crate.git\" }",
        "{ path = \"../stock_text\", features = [] }",
    ] {
        let app = app();
        let p = app.p(ROOT_MANIFEST);
        let s = fs::read_to_string(&p).unwrap();
        fs::write(p, s.replace("{ path = \"../stock_text\" }", dependency)).unwrap();
        relock(&app);
        refused(&app, &plan, "must be only the local sibling");
    }
    {
        let app = app();
        let p = app.p(ROOT_MANIFEST);
        let s = fs::read_to_string(&p).unwrap();
        fs::write(p, s.replace("[\"rlib\"]", "[\"proc-macro\"]")).unwrap();
        relock(&app);
        refused(&app, &plan, "procedural macros");
    }
    for extra in [
        "crates/stock_checkbox/build.rs",
        "crates/stock_checkbox/src/other.rs",
        "crates/stock_checkbox/.cargo/config.toml",
        "crates/undeclared/Cargo.toml",
        "build.rs",
    ] {
        let app = app();
        app.write(&format!("modules/check/windows/{extra}"), "");
        let expected = if extra == "build.rs" {
            "Windows providers take only lib.rs"
        } else {
            "undeclared Windows provider crate input"
        };
        refused(&app, &plan, expected);
    }
}

#[test]
fn separate_crates_cannot_read_or_link_undeclared_inputs() {
    let plan = app().plan();
    for code in [
        "include!(\"other.rs\");",
        "pub const X: &str = include_str!(\"/etc/hosts\");",
        "pub const X: &[u8] = r#include_bytes!(\"x\");",
        "mod other;",
        "#[path = \"other.rs\"] mod other {}",
        "extern crate exact_linked_0_stock_checkbox;",
        "extern crate std as other;",
        "pub const X: &str = env!(\"PATH\");",
        "pub const X: Option<&str> = option_env!(\"PATH\");",
        "#[link(name = \"other\")] extern \"C\" { fn other(); }",
        "std::arch::global_asm!(\".incbin \\\"other\\\"\");",
        "#![feature(rustc_private)]",
        "#[no_mangle] pub fn other() {}",
    ] {
        let app = app();
        app.append(ROOT, &format!("\n{code}\n"));
        relock(&app);
        let e = local::windows_presenter_linked(app.path(), &plan).unwrap_err();
        assert!(
            e.contains("cannot use") || e.contains("cannot name"),
            "{code}: {e}"
        );
    }
    {
        let app = app();
        app.append(
            "modules/check/windows/lib.rs",
            "\nuse ::exact_linked_0_stock_text as hidden;\n",
        );
        relock(&app);
        refused(&app, &plan, "cannot name generated crate");
    }
}

/// Recompute every source digest and dependency identity in order, as a
/// synthetic caller of the public compile seam could.
fn reseal(crates: &mut [WindowsProviderCrate]) {
    for i in 0..crates.len() {
        crates[i].source_sha256 = sha256_hex(&crates[i].source);
        let mut entries: Vec<Value> = Vec::new();
        for (alias, dep) in &crates[i].dependencies {
            if let Some(d) = crates[..i].iter().find(|d| d.crate_name == *dep) {
                entries.push(json!([
                    alias,
                    d.manifest_sha256,
                    d.source_sha256,
                    d.dependency_sha256
                ]));
            }
        }
        crates[i].dependency_sha256 = sha256_hex(
            &serde_json::to_vec(&json!([
                "exact.windows.provider-crates.dependencies.v1",
                entries
            ]))
            .unwrap(),
        );
    }
}

/// The public seam refuses before it writes a snapshot or runs any compiler:
/// stale output is cleared and no provider-crates directory is created.
fn refused_before_rustc(crates: &[WindowsProviderCrate], target: &str, expected: &str) {
    let out = tempfile::tempdir().unwrap();
    fs::create_dir_all(out.path().join("provider-crates/lib")).unwrap();
    fs::write(out.path().join("provider-crates/lib/stale.rlib"), b"stale").unwrap();
    let e = windows_crate_build::compile(out.path(), target, crates, false, "unwind")
        .expect_err(expected);
    assert!(e.contains(expected), "expected {expected:?}, got {e:?}");
    assert!(
        !out.path().join("provider-crates").exists(),
        "refused before any snapshot or compiler invocation: {e}"
    );
}

#[test]
fn public_compile_seam_revalidates_the_graph_before_rustc() {
    const GNU: &str = "x86_64-pc-windows-gnu";
    let app = app();
    let plan = app.plan();
    let linked = local::windows_presenter_linked(app.path(), &plan).unwrap();
    assert_eq!(linked.crates[0].crate_name, "exact_linked_0_stock_text");
    assert_eq!(linked.crates[1].crate_name, "exact_linked_0_stock_checkbox");
    // Resealing an unchanged graph reproduces the lock exactly, so each refusal
    // below is made by the seam's own checks, not by a stale digest.
    let mut same = linked.crates.clone();
    reseal(&mut same);
    assert_eq!(same, linked.crates);

    refused_before_rustc(
        &linked.crates,
        "x86_64-unknown-linux-gnu",
        "unsupported Windows provider crate target",
    );

    // Changed source without a new digest (prior behavior).
    let mut changed = linked.crates.clone();
    changed[0].source.push(b'\n');
    refused_before_rustc(&changed, GNU, "captured crate source digest changed");

    // Changed source with a recomputed digest and dependency identities.
    for code in [
        "#[link(name = \"kernel32\")] extern \"system\" { fn GetTickCount() -> u32; }",
        "pub const X: &str = include_str!(\"/etc/hosts\");",
        "include!(\"other.rs\");",
        "pub const X: &[u8] = include_bytes!(\"../../lib/libstale.rlib\");",
        "pub const X: &str = env!(\"PATH\");",
        "#[no_mangle] pub extern \"C\" fn other() {}",
        "std::arch::global_asm!(\".incbin \\\"other\\\"\");",
        "extern crate exact_linked_0_stock_checkbox;",
        // Undeclared source files.
        "mod other;",
        "#[path = \"/etc/hosts\"] mod other;",
    ] {
        for index in [0, 1] {
            let mut crates = linked.crates.clone();
            crates[index]
                .source
                .extend_from_slice(format!("\n{code}\n").as_bytes());
            reseal(&mut crates);
            assert_eq!(
                crates[index].source_sha256,
                sha256_hex(&crates[index].source)
            );
            refused_before_rustc(&crates, GNU, "local Windows provider crate");
        }
    }

    // A benign change of a dependency, rehashed without its dependents.
    let mut crates = linked.crates.clone();
    crates[0].source.extend_from_slice(b"\npub fn other() {}\n");
    crates[0].source_sha256 = sha256_hex(&crates[0].source);
    refused_before_rustc(
        &crates,
        GNU,
        "do not reproduce the locked dependency identity",
    );

    // Undeclared and changed dependency identities.
    let mut crates = linked.crates.clone();
    crates[1].dependencies.clear();
    refused_before_rustc(
        &crates,
        GNU,
        "do not reproduce the locked dependency identity",
    );
    let mut crates = linked.crates.clone();
    crates[1]
        .dependencies
        .insert("hidden".into(), "exact_linked_0_hidden".into());
    refused_before_rustc(&crates, GNU, "undeclared or changed dependency identity");
    let mut crates = linked.crates.clone();
    crates[0].dependencies.insert(
        "stock_checkbox".into(),
        "exact_linked_0_stock_checkbox".into(),
    );
    reseal(&mut crates);
    refused_before_rustc(&crates, GNU, "undeclared or changed dependency identity");
    let mut crates = linked.crates.clone();
    crates[1].dependencies = [(
        "stock_text".to_string(),
        "exact_linked_1_stock_text".to_string(),
    )]
    .into_iter()
    .collect();
    refused_before_rustc(&crates, GNU, "undeclared or changed dependency identity");
    let mut crates = linked.crates.clone();
    crates[1].dependencies = [("other".to_string(), "exact_linked_0_stock_text".to_string())]
        .into_iter()
        .collect();
    reseal(&mut crates);
    refused_before_rustc(&crates, GNU, "undeclared or changed dependency identity");
    let mut crates = linked.crates.clone();
    crates[0].package = "local/other".into();
    reseal(&mut crates);
    refused_before_rustc(&crates, GNU, "undeclared or changed dependency identity");
    let mut crates = linked.crates.clone();
    crates.reverse();
    refused_before_rustc(&crates, GNU, "undeclared or changed dependency identity");

    // Names and other fields the compiler would trust.
    let mut crates = linked.crates.clone();
    crates[0].crate_name = "std".into();
    refused_before_rustc(&crates, GNU, "compiler name does not belong");
    let mut crates = linked.crates.clone();
    crates[1].crate_name = crates[0].crate_name.clone();
    refused_before_rustc(&crates, GNU, "compiler name does not belong");
    let mut crates = linked.crates.clone();
    crates.push(crates[0].clone());
    refused_before_rustc(&crates, GNU, "duplicate Windows provider crate");
    let mut crates = linked.crates.clone();
    crates[0].edition = "2015".into();
    refused_before_rustc(&crates, GNU, "unsupported edition");
    let mut crates = linked.crates.clone();
    crates[0].manifest_sha256 = "x".into();
    refused_before_rustc(&crates, GNU, "invalid locked SHA-256 digest");

    let out = tempfile::tempdir().unwrap();
    windows_crate_build::clear(out.path()).unwrap();
    assert!(!out.path().join("provider-crates").exists());
}
