#![cfg(all(feature = "native-views", feature = "fields"))]
//! The general host's generic provider package (D2, GBOT-023).
//!
//! `exact-windows-app` links one app folder: its compiled plan and, for every
//! local package, the generated typed bindings plus the rooted
//! `modules/<pkg>/windows/lib.rs` (`local::windows_presenter`, the generator the
//! form host also uses), with the package identity it was generated from. The
//! fixture's `local/check` module is an independently authored stock CHECKBOX
//! provider. Linux checks the generated source and identity exactly, the
//! artifact admission and its refusals, and the staged view and native title of
//! the decoded artifact with a recording stand-in provider. Compiling and
//! linking the real provider is a Windows-target build (see the lab), and only a
//! native Windows run is runtime proof; this file claims none.
use exact_module_schema::{codegen, digest::sha256_hex, local, Target};
use exact_windows::views::{
    admit_artifact, Bindings, Events, Factory, Hwnd, Package, Parent, Props, View, PACKAGE_FORMAT,
};
use exact_windows::{field::MountedFields, Program, ViewFields};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const TAG: &str = "local-s5-check-check-box";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/package")
}

fn compile(app: &Path) -> exact_plan::Plan {
    contract::compile_path(&app.join("app.contract")).unwrap_or_else(|e| panic!("{}", e.message))
}

fn leak<T>(value: T) -> &'static T {
    Box::leak(Box::new(value))
}

/// A Rust string literal the generator wrote with `{:?}` (ASCII JSON here).
fn literal(source: &str, prefix: &str) -> String {
    let line = source
        .lines()
        .find_map(|l| l.strip_prefix(prefix))
        .unwrap_or_else(|| panic!("no {prefix}"));
    serde_json::from_str(line.strip_suffix(';').unwrap()).unwrap()
}

/// A stand-in for the compiled CHECKBOX: one child handle, typed props only.
struct Probe(Hwnd);

impl View for Probe {
    fn hwnd(&self) -> Hwnd {
        self.0
    }
    fn apply(&mut self, props: &Props) -> Result<(), String> {
        let fields = exact_windows::views::Fields::new(props, &["label", "checked"])?;
        fields.string("label")?;
        fields.bool("checked")?;
        Ok(())
    }
}

fn open(parent: Parent, _: Events) -> Result<Box<dyn View>, String> {
    Ok(Box::new(Probe(parent.hwnd() + 1)))
}

static VIEWS: &[(&str, Factory)] = &[(TAG, open)];

/// What one build of the fixture generated and what its binary compiles in.
struct Built {
    plan: Vec<u8>,
    source: String,
    manifest: String,
    binding: Bindings,
    release: &'static str,
}

fn built() -> Built {
    let app = fixture();
    let plan = compile(&app);
    let source = local::windows_presenter(&app, &plan).unwrap();
    let schema = local::load(&app, "local/check", Target::Windows).unwrap();
    let api = codegen::generate_windows(&schema).unwrap();
    let release = local::inspect(&app, &plan, Target::Windows).unwrap();
    let binding = Bindings {
        package: "local/check",
        schema: leak(literal(&api, "pub const SCHEMA: &str = ")).as_str(),
        implementation: leak(release.implementations["local/check"].clone()).as_str(),
        source_sha256: leak(sha256_hex(
            &std::fs::read(app.join("modules/check/windows/lib.rs")).unwrap(),
        ))
        .as_str(),
        views: VIEWS,
    };
    Built {
        plan: plan.encode(),
        manifest: literal(&source, "pub const MANIFEST: &str = "),
        release: leak(literal(&source, "const RELEASE: &str = ")).as_str(),
        source,
        binding,
    }
}

fn package(b: &Built, bindings: Vec<Bindings>) -> Package {
    Package {
        release: b.release,
        bindings: Box::leak(bindings.into_boxed_slice()),
    }
}

fn capable(package: Package) -> ViewFields {
    ViewFields {
        settings: None,
        package: Some(package),
    }
}

#[test]
fn the_generated_package_and_its_identity_are_exact() {
    let app = fixture();
    let plan = compile(&app);
    // The positive fixture is compiler-lowered: one typed view and one head.
    assert_eq!(plan.views.len(), 1);
    assert_eq!(plan.str(plan.views[0].tag), TAG);
    assert_eq!(plan.str(plan.views[0].package), "local/check");
    let b = built();
    let release = local::inspect(&app, &plan, Target::Windows).unwrap();
    assert_eq!(b.release, serde_json::to_string(&release).unwrap());
    let source_file = std::fs::read(app.join("modules/check/windows/lib.rs")).unwrap();
    let expected = json!({
        "format": "exact.windows.provider-package.v1",
        "target": "windows",
        "app": "example.package",
        "plan_sha256": sha256_hex(&plan.encode()),
        "release_sha256": sha256_hex(b.release.as_bytes()),
        "providers": [{
            "package": "local/check",
            "schema": b.binding.schema,
            "implementation": b.binding.implementation,
            "source_sha256": sha256_hex(&source_file),
            "views": [TAG],
        }],
    });
    let manifest: Value = serde_json::from_str(&b.manifest).unwrap();
    assert_eq!(manifest, expected);
    assert_eq!(PACKAGE_FORMAT, local::WINDOWS_PACKAGE_FORMAT);
    assert_eq!(PACKAGE_FORMAT, expected["format"]);
    assert_eq!(
        literal(&b.source, "pub const PLAN_SHA256: &str = "),
        sha256_hex(&plan.encode())
    );
    // Exactly one provider module: the generated api and the rooted source
    // verbatim, bound through the shared views crate only.
    assert_eq!(b.source.matches("mod provider0 {").count(), 1);
    assert!(!b.source.contains("mod provider1"));
    assert!(b.source.contains("mod provider0 {\npub mod api {\n"));
    assert!(b
        .source
        .contains(std::str::from_utf8(&source_file).unwrap()));
    assert!(b
        .source
        .contains("use super::super::implementation::CheckBox;"));
    assert!(b.source.contains(&format!("({TAG:?}, check_box::open),")));
    assert!(b.source.contains("pub fn toggle(&self, value: bool)"));
    assert!(!b.source.contains("exact_windows_form"));
    assert_eq!(
        b.source.matches("exact_windows_views::Bindings {").count(),
        1
    );
    // The compiled source identity is the generator's one capture of the file.
    assert_eq!(
        literal(&b.source, "pub const SOURCE_SHA256: &str = "),
        sha256_hex(&source_file)
    );
    assert_eq!(b.binding.source_sha256, sha256_hex(&source_file));
    assert!(b
        .source
        .contains("source_sha256: provider0::SOURCE_SHA256, views: provider0::api::VIEWS"));
    let typed = local::WindowsPackageManifest::decode(&b.manifest).unwrap();
    assert_eq!(typed.encode(), b.manifest);
    assert_eq!(typed.providers[0].source_sha256, sha256_hex(&source_file));
    // The identity is stable: a second generation is byte-identical.
    assert_eq!(local::windows_presenter(&app, &plan).unwrap(), b.source);
    println!("PACKAGE-MANIFEST {}", b.manifest);
    println!("PACKAGE-PLAN-SHA256 {}", sha256_hex(&plan.encode()));
    admit_artifact(&b.plan, &b.manifest, &package(&b, vec![b.binding])).unwrap();
}

#[test]
fn the_packaged_artifact_is_admitted_only_in_the_validated_scene() {
    let b = built();
    let admitted = Program::decode_for_window(&b.plan, &capable(package(&b, vec![b.binding])));
    #[cfg(not(exact_native))]
    assert!(
        admitted
            .as_ref()
            .err()
            .is_some_and(|e| e.contains("native scene")),
        "{:?}",
        admitted.err()
    );
    #[cfg(all(exact_native, not(exact_scene_admission)))]
    assert_eq!(
        admitted.err().as_deref(),
        Some(r#"implement missing format-7 constructs: {"node.Head": 1, "prop.headTitle": 1}"#)
    );
    #[cfg(all(exact_native, exact_scene_admission))]
    {
        use exact_windows::{Display, Frame, Input::*};
        let show = |f: Frame, _: (u32, u32)| -> Result<Frame, String> { Ok(f) };
        let program = admitted.unwrap();
        assert!(program.uses_views());
        let calls = capable(package(&b, vec![b.binding]));
        let mut d = Display::for_window(&program, calls, (480, 360), 96, || {}).unwrap();
        d.dispatch(Expose, show).unwrap();
        assert_eq!(d.host.title(), Some("Package Ready (0)"));
        assert_eq!(d.mounted_fields().len(), 1);
        let views = d.native_views();
        assert_eq!(views.len(), 1, "{views:?}");
        assert!(views[0].payload.starts_with(&format!("{TAG}\0")));
        assert!(
            views[0].payload.contains(r#""label":"Ready""#),
            "{}",
            views[0].payload
        );
        assert!(
            views[0].payload.contains(r#""checked":"false""#),
            "{}",
            views[0].payload
        );
        // The provider's typed toggle drives the model and the native title.
        d.view_message(exact_windows::views::Message {
            id: views[0].id,
            value: r#"{"exact:event":"toggle","args":[true]}"#.into(),
        })
        .unwrap();
        d.dispatch(Tick, show).unwrap();
        assert_eq!(d.host.title(), Some("Package Ready (1)"));
        let views = d.native_views();
        assert!(
            views[0].payload.contains(r#""checked":"true""#),
            "{}",
            views[0].payload
        );
        // A mistyped payload is dropped by the engine, never applied.
        let _ = d.view_message(exact_windows::views::Message {
            id: views[0].id,
            value: r#"{"exact:event":"toggle","args":["yes"]}"#.into(),
        });
        let _ = d.dispatch(Tick, show);
        assert_eq!(d.host.title(), Some("Package Ready (1)"));
        assert!(d.native_views()[0].payload.contains(r#""checked":"true""#));
    }
}

#[test]
fn a_missing_provider_or_capability_is_refused_before_a_window() {
    let b = built();
    let none = ViewFields {
        settings: None,
        package: None,
    };
    let missing = Program::decode_for_window(&b.plan, &none).err().unwrap();
    assert!(
        missing.contains("NativeView") || missing.contains("no Windows provider"),
        "{missing}"
    );
    let plain = Program::decode_for_window(&b.plan, &MountedFields)
        .err()
        .unwrap();
    assert!(plain.contains("cannot display NativeView"), "{plain}");
    let empty = package(&b, vec![]);
    let e = admit_artifact(&b.plan, &b.manifest, &empty).unwrap_err();
    assert!(e.contains("compiled providers disagree"), "{e}");
    #[cfg(exact_native)]
    {
        let e = Program::decode_for_window(&b.plan, &capable(empty))
            .err()
            .unwrap();
        assert!(
            e.contains("disagree") || e.contains("no Windows provider"),
            "{e}"
        );
    }
}

fn tampered(b: &Built, edit: impl FnOnce(&mut Value)) -> String {
    let mut m: Value = serde_json::from_str(&b.manifest).unwrap();
    edit(&mut m);
    m.to_string()
}

fn refused(b: &Built, plan: &[u8], manifest: &str, package: &Package, why: &str) {
    let e = admit_artifact(plan, manifest, package).unwrap_err();
    assert!(e.contains(why), "{e} (expected {why})");
    assert!(e.ends_with("rebuild it") || e.contains("release"), "{e}");
    let _ = b;
}

#[test]
fn mismatched_artifacts_manifests_and_providers_are_refused() {
    let b = built();
    let good = package(&b, vec![b.binding]);
    // Another plan artifact: one flipped byte, and a recompiled edited app.
    let mut flipped = b.plan.clone();
    let last = flipped.len() - 1;
    flipped[last] ^= 1;
    refused(&b, &flipped, &b.manifest, &good, "another plan artifact");
    let dir = copy_fixture();
    let text = std::fs::read_to_string(dir.path().join("app.contract")).unwrap();
    std::fs::write(
        dir.path().join("app.contract"),
        text.replace("\"Ready\"", "\"Steady\""),
    )
    .unwrap();
    let other = compile(dir.path()).encode();
    assert_ne!(other, b.plan);
    refused(&b, &other, &b.manifest, &good, "another plan artifact");
    let stock =
        compile(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/stock")).encode();
    refused(&b, &stock, &b.manifest, &good, "another plan artifact");
    // Another binding format (ABI), target, release, app.
    let m = tampered(&b, |m| {
        m["format"] = json!("exact.windows.provider-package.v0")
    });
    refused(&b, &b.plan, &m, &good, "another binding format");
    let m = tampered(&b, |m| m["target"] = json!("linux"));
    refused(&b, &b.plan, &m, &good, "targets \"linux\", not windows");
    let m = tampered(&b, |m| m["release_sha256"] = json!(sha256_hex(b"other")));
    refused(&b, &b.plan, &m, &good, "compiled release disagree");
    let m = tampered(&b, |m| m["app"] = json!("example.other"));
    refused(&b, &b.plan, &m, &good, "names another app");
    refused(&b, &b.plan, "{", &good, "no readable identity");
    refused(&b, &b.plan, "", &good, "no readable identity");
    // A foreign-target release, even with a matching digest.
    let linux: &'static str = leak(
        b.release
            .replace("\"target\":\"windows\"", "\"target\":\"linux\""),
    )
    .as_str();
    assert_ne!(linux, b.release);
    let foreign = Package {
        release: linux,
        bindings: good.bindings,
    };
    let m = tampered(&b, |m| {
        m["release_sha256"] = json!(sha256_hex(linux.as_bytes()))
    });
    let e = admit_artifact(&b.plan, &m, &foreign).unwrap_err();
    assert_eq!(
        e,
        "the Windows presenter release is not a typed Windows view release"
    );
    // Each recorded provider field must equal the compiled binding.
    for (key, value) in [
        ("package", json!("local/other")),
        ("schema", json!(sha256_hex(b"schema"))),
        ("implementation", json!(sha256_hex(b"implementation"))),
        ("source_sha256", json!("short")),
        // A well-formed 64-digit digest of other source bytes.
        ("source_sha256", json!(sha256_hex(b"other provider source"))),
        // The right digest, spelled in another case or with padding.
        (
            "source_sha256",
            json!(b.binding.source_sha256.to_uppercase()),
        ),
        (
            "source_sha256",
            json!(format!(" {}", &b.binding.source_sha256[1..])),
        ),
        ("schema", json!(b.binding.schema.to_uppercase())),
        (
            "implementation",
            json!(b.binding.implementation.to_uppercase()),
        ),
        ("views", json!(["local-s5-check-other"])),
        ("views", json!([])),
        ("views", json!([TAG, "local-s5-check-other"])),
    ] {
        let m = tampered(&b, |m| m["providers"][0][key] = value);
        refused(
            &b,
            &b.plan,
            &m,
            &good,
            "compiled provider for local/check disagree",
        );
    }
    // Strict decoding: a view entry that is not a string, an unknown, missing
    // or repeated key is no readable identity (never filtered or defaulted).
    for (key, value) in [
        ("views", json!([TAG, 1])),
        ("views", json!([TAG, null])),
        ("views", json!([TAG, [TAG]])),
        ("views", json!(TAG)),
        ("source_sha256", json!(null)),
        ("source_sha256", json!(7)),
        ("extra", json!("x")),
    ] {
        let m = tampered(&b, |m| m["providers"][0][key] = value);
        refused(&b, &b.plan, &m, &good, "no readable identity");
    }
    let m = tampered(&b, |m| {
        m["providers"][0]
            .as_object_mut()
            .unwrap()
            .remove("source_sha256");
    });
    refused(&b, &b.plan, &m, &good, "no readable identity");
    // Shape: each provider record (and the manifest itself) must be a JSON
    // object. The positional form with otherwise valid values (the compiled
    // binding's own digests, package and view tags, in field order) is no
    // readable identity; the same values as an object are admitted.
    let r = b.binding;
    let tags: Vec<&str> = r.views.iter().map(|(tag, _)| *tag).collect();
    let positional = json!([r.implementation, r.package, r.schema, r.source_sha256, tags]);
    let m = tampered(&b, |m| m["providers"][0] = positional.clone());
    refused(&b, &b.plan, &m, &good, "no readable identity");
    let e = admit_artifact(&b.plan, &m, &good).unwrap_err();
    assert!(
        e.contains("expected a Windows provider record object"),
        "{e}"
    );
    let object = json!({
        "implementation": r.implementation,
        "package": r.package,
        "schema": r.schema,
        "source_sha256": r.source_sha256,
        "views": tags,
    });
    let m = tampered(&b, |m| m["providers"][0] = object.clone());
    assert_eq!(m, b.manifest);
    admit_artifact(&b.plan, &m, &good).unwrap();
    let recorded = &serde_json::from_str::<Value>(&b.manifest).unwrap()["providers"][0];
    let reordered = b.manifest.replace(
        &recorded.to_string(),
        &format!(
            "{{\"views\":{},\"source_sha256\":{},\"schema\":{},\"package\":{},\"implementation\":{}}}",
            recorded["views"],
            recorded["source_sha256"],
            recorded["schema"],
            recorded["package"],
            recorded["implementation"]
        ),
    );
    assert_ne!(reordered, b.manifest);
    admit_artifact(&b.plan, &reordered, &good).unwrap();
    for shape in [
        json!(null),
        json!(r.package),
        json!([]),
        json!([positional.clone()]),
    ] {
        let m = tampered(&b, |m| m["providers"][0] = shape);
        refused(&b, &b.plan, &m, &good, "no readable identity");
    }
    let whole: Value = serde_json::from_str(&b.manifest).unwrap();
    let keys = [
        "app",
        "format",
        "plan_sha256",
        "providers",
        "release_sha256",
        "target",
    ];
    let whole = Value::Array(keys.iter().map(|k| whole[*k].clone()).collect());
    // (The format pre-check already names a positional manifest; the typed
    // decoder refuses it as well, see the local::windows unit tests.)
    refused(
        &b,
        &b.plan,
        &whole.to_string(),
        &good,
        "another binding format (\"none\"",
    );
    let m = tampered(&b, |m| m["signature"] = json!("trusted"));
    refused(&b, &b.plan, &m, &good, "no readable identity");
    let once = format!("\"source_sha256\":\"{}\"", b.binding.source_sha256);
    assert_eq!(b.manifest.matches(&once).count(), 1);
    let twice = b.manifest.replace(
        &once,
        &format!("\"source_sha256\":\"{}\",{once}", sha256_hex(b"other")),
    );
    refused(&b, &b.plan, &twice, &good, "no readable identity");
    // A view listed twice, in the manifest or in the compiled bindings.
    let m = tampered(&b, |m| m["providers"][0]["views"] = json!([TAG, TAG]));
    refused(&b, &b.plan, &m, &good, "lists a view of local/check twice");
    static TWICE: &[(&str, Factory)] = &[(TAG, open), (TAG, open)];
    let mut doubled = b.binding;
    doubled.views = TWICE;
    refused(
        &b,
        &b.plan,
        &m,
        &package(&b, vec![doubled]),
        "lists a view of local/check twice",
    );
    // Compiled source identities that are not the recorded one: other bytes
    // (a well-formed digest), a stand-in that compiled no source, another case.
    for compiled in [
        sha256_hex(b"other provider source"),
        String::new(),
        b.binding.source_sha256.to_uppercase(),
    ] {
        let mut other = b.binding;
        other.source_sha256 = leak(compiled).as_str();
        refused(
            &b,
            &b.plan,
            &b.manifest,
            &package(&b, vec![other]),
            "compiled provider for local/check disagree",
        );
    }
    // A compiled binding that differs from the manifest (a mismatched symbol table).
    let mut stale = b.binding;
    stale.implementation = leak(sha256_hex(b"stale")).as_str();
    refused(
        &b,
        &b.plan,
        &b.manifest,
        &package(&b, vec![stale]),
        "compiled provider for local/check disagree",
    );
    static OTHER: &[(&str, Factory)] = &[("local-s5-check-radio", open)];
    let mut renamed = b.binding;
    renamed.views = OTHER;
    refused(
        &b,
        &b.plan,
        &b.manifest,
        &package(&b, vec![renamed]),
        "compiled provider for local/check disagree",
    );
    // Duplicate providers: the same package bound twice, or listed twice.
    let twice = package(&b, vec![b.binding, b.binding]);
    let m = tampered(&b, |m| {
        let p = m["providers"][0].clone();
        m["providers"].as_array_mut().unwrap().push(p);
    });
    refused(&b, &b.plan, &m, &twice, "binds a package twice");
    refused(&b, &b.plan, &b.manifest, &twice, "binds a package twice");
    refused(&b, &b.plan, &m, &good, "compiled providers disagree");
    #[cfg(exact_native)]
    {
        let e = Program::decode_for_window(&b.plan, &capable(twice))
            .err()
            .unwrap();
        assert_eq!(e, "Windows providers and the presenter release disagree");
    }
    // The good artifact still passes after every refusal.
    admit_artifact(&b.plan, &b.manifest, &good).unwrap();
}

fn copy_fixture() -> tempfile::TempDir {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy(&entry.path(), &target);
            } else {
                std::fs::copy(entry.path(), target).unwrap();
            }
        }
    }
    let dir = tempfile::tempdir().unwrap();
    copy(&fixture(), dir.path());
    dir
}

#[test]
fn provider_sources_stay_rooted_in_their_digested_file() {
    let provider = |dir: &tempfile::TempDir| dir.path().join("modules/check/windows/lib.rs");
    let presenter =
        |dir: &tempfile::TempDir| local::windows_presenter(dir.path(), &compile(dir.path()));
    for (line, what) in [
        ("include!(\"../../../secret.rs\");", "include!"),
        (
            "const K: &str = include_str ! (\"key.txt\");",
            "include_str!",
        ),
        (
            "static B: &[u8] = include_bytes!(\"blob\");",
            "include_bytes!",
        ),
        (
            "#[path = \"../../../elsewhere.rs\"]\nmod elsewhere {}",
            "#[path]",
        ),
        ("mod helpers;", "an out-of-line module"),
        ("pub(crate) mod helpers ;", "an out-of-line module"),
        ("extern crate alloc;", "extern crate"),
        // A quoted `//` is not a comment: the include after it is code.
        (
            "const URL: &str = \"https://example.invalid/\"; include!(\"../../../secret.rs\");",
            "include!",
        ),
        // A quoted `/*` .. `*/` is not a comment: the module between is code.
        (
            "const OPEN: &str = \"/*\"; mod hidden; const CLOSE: &str = \"*/\";",
            "an out-of-line module",
        ),
        (
            "const Q: char = '\"'; mod hidden; const R: char = '\"';",
            "an out-of-line module",
        ),
        // Nested comments end where Rust ends them.
        (
            "/* outer /* inner */ still a comment */ include!(\"../../../secret.rs\");",
            "include!",
        ),
        // Modules glued to a visibility, split over lines, or with a raw name.
        ("pub(crate)mod hidden;", "an out-of-line module"),
        ("mod\n\thidden\n;", "an out-of-line module"),
        ("mod r#hidden;", "an out-of-line module"),
        ("mod/* gap */hidden/* gap */;", "an out-of-line module"),
        (
            "macro_rules! m { ($n:ident) => { mod $n; }; }",
            "an out-of-line module",
        ),
        // Raw, aliased or attribute-borne includes and paths.
        ("r#include!(\"../../../secret.rs\");", "include!"),
        ("use core::include as inline_source;", "include!"),
        (
            "#[doc = include_str!(\"../../../README.md\")]\nconst D: () = ();",
            "include_str!",
        ),
        (
            "#[cfg_attr(all(), path = \"../x.rs\")]\nmod y {}",
            "#[path]",
        ),
        ("#![path = \"../x\"]", "#![path]"),
        ("extern\ncrate alloc;", "extern crate"),
    ] {
        let dir = copy_fixture();
        let path = provider(&dir);
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, format!("{text}\n{line}\n")).unwrap();
        let e = presenter(&dir).unwrap_err();
        assert_eq!(
            e,
            format!("local/check windows/lib.rs cannot use {what}; a Windows provider is one rooted source file")
        );
    }
    // Prose and inline modules are fine, and change the source digest.
    let dir = copy_fixture();
    let path = provider(&dir);
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        format!("{text}\n// include!(\"x\") mod y;\n/* extern crate z; */\nmod inline {{}}\n"),
    )
    .unwrap();
    let source = presenter(&dir).unwrap();
    assert_ne!(source, built().source);
    // Sources the conservative lexer cannot check are refused, never guessed:
    // an escape from the inline module, unterminated comments or literals, a
    // reserved literal prefix and non-ASCII code.
    for (line, why) in [
        ("} mod escaped {", "unbalanced delimiters"),
        ("fn f() { (] }", "unbalanced delimiters"),
        (
            "/* outer /* inner */ unterminated",
            "an unterminated block comment",
        ),
        ("const S: &str = \"unterminated;", "an unterminated literal"),
        (
            "const S: &str = r##\"unterminated\"#;",
            "an unterminated literal",
        ),
        ("const S: &str = k\"x\";", "a reserved literal prefix"),
        (
            "const \u{e9}: u8 = 0;",
            "a non-ASCII character outside comments and literals",
        ),
    ] {
        let dir = copy_fixture();
        let path = provider(&dir);
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, format!("{text}\n{line}\n")).unwrap();
        let e = presenter(&dir).unwrap_err();
        assert_eq!(
            e,
            format!("local/check windows/lib.rs cannot be checked ({why}); a Windows provider is one rooted source file")
        );
    }
    // Literal contents and nested comments are not code: these are accepted
    // (the Windows build of the same text is the compiler's own check).
    let dir = copy_fixture();
    let path = provider(&dir);
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        format!(
            "{text}\n/* outer /* inner */ include!(\"../../../secret.rs\"); mod y; */\nconst S: &str = \"include!(\\\"x\\\") mod y; // /*\";\nconst R: &str = r#\"\" mod fake; #[path = \"x\"]\"#;\nconst C: char = '\\'';\nconst B: &[u8] = b\"extern crate z;\";\nfn lifetime<'a>(s: &'a str) -> &'a str {{ s }}\nconst N: f64 = 1.5e-3 + 0x1F as f64;\nmod r#inline {{}}\n"
        ),
    )
    .unwrap();
    let source = presenter(&dir).unwrap();
    assert!(source.contains("mod r#inline {}"));
    // A provider file that is a symbolic link (to bytes inside or outside the
    // app) is refused; the source must be the regular file the release digests.
    #[cfg(unix)]
    {
        let dir = copy_fixture();
        let path = provider(&dir);
        let outside = tempfile::tempdir().unwrap();
        let moved = outside.path().join("lib.rs");
        std::fs::rename(&path, &moved).unwrap();
        std::os::unix::fs::symlink(&moved, &path).unwrap();
        let e = presenter(&dir).unwrap_err();
        assert!(
            e.contains("expected a regular file or directory inside the app"),
            "{e}"
        );
        let dir = copy_fixture();
        let windows = dir.path().join("modules/check/windows");
        let real = dir.path().join("modules/check/real-windows");
        std::fs::rename(&windows, &real).unwrap();
        std::os::unix::fs::symlink(&real, &windows).unwrap();
        let e = presenter(&dir).unwrap_err();
        assert!(
            e.contains("expected a regular file or directory inside the app"),
            "{e}"
        );
    }
    // A package with no Windows provider is refused, never stubbed.
    let dir = copy_fixture();
    std::fs::remove_file(provider(&dir)).unwrap();
    let e = presenter(&dir).unwrap_err();
    assert!(e.contains("windows"), "{e}");
    println!("missing provider: {e}");
}

#[test]
fn the_compiled_source_is_the_one_capture_the_release_digested() {
    let app = fixture();
    let plan = compile(&app);
    let b = built();
    let source_file = std::fs::read(app.join("modules/check/windows/lib.rs")).unwrap();
    // Capturing the file's own bytes is exactly the generator's output.
    let mut reads = 0;
    let same = local::windows_presenter_capturing(&app, &plan, &mut |path| {
        reads += 1;
        std::fs::read(path)
    })
    .unwrap();
    assert_eq!(same, b.source);
    assert_eq!(reads, 1, "the provider bytes are captured once");
    // Bytes other than the ones the release digested are refused, even when
    // they pass the closure check and the file reads back unchanged after.
    let edited = [source_file.as_slice(), b"\n// edited\n"].concat();
    let e =
        local::windows_presenter_capturing(&app, &plan, &mut |_| Ok(edited.clone())).unwrap_err();
    assert_eq!(
        e,
        "local/check windows/lib.rs changed during the build: the captured bytes are not the ones the release digested"
    );
    // A real A -> B -> A race on the file: the release is inspected (A), the
    // file is swapped to B while the build reads it, and restored to A before
    // the release is inspected again. B is never packaged.
    let dir = copy_fixture();
    let plan = compile(dir.path());
    let e = local::windows_presenter_capturing(dir.path(), &plan, &mut |path| {
        let a = std::fs::read(path)?;
        std::fs::write(
            path,
            [a.as_slice(), b"\nconst SWAPPED: () = ();\n"].concat(),
        )?;
        let got = std::fs::read(path)?;
        std::fs::write(path, &a)?;
        Ok(got)
    })
    .unwrap_err();
    assert!(e.contains("changed during the build"), "{e}");
    assert_eq!(
        std::fs::read(dir.path().join("modules/check/windows/lib.rs")).unwrap(),
        source_file
    );
    // Undecodable or unreadable captures are refused.
    let e =
        local::windows_presenter_capturing(&app, &plan, &mut |_| Ok(vec![0xff, 0xfe])).unwrap_err();
    assert_eq!(e, "local/check windows/lib.rs is not UTF-8");
    let e = local::windows_presenter_capturing(&app, &plan, &mut |_| {
        Err(std::io::Error::other("capture failed"))
    })
    .unwrap_err();
    assert_eq!(e, "local/check: capture failed");
    println!("SOURCE-SHA256 {}", sha256_hex(&source_file));
}
