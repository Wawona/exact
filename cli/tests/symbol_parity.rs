//! The real \`exact\` CLI checking Windows symbol turns and the fail-closed paths.
//! These are compile-time checks; they do not run a native Windows application.
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

include!("symbol_parity/cases.rs");

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "symbol-parity-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let s = Self(dir);
        s.write(
            "app.json",
            br#"{"name":"Parity","app":{"id":"test.parity","name":"Parity"},"host":{"windows":{"painter":"cpu"},"web":{},"linux":{}}}"#,
        );
        s
    }

    fn write(&self, name: &str, bytes: &[u8]) {
        let p = self.0.join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_exact"))
            .args(args)
            .current_dir(&self.0)
            .env(
                "EXACT_ROOT",
                Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap(),
            )
            .output()
            .unwrap()
    }

    fn check(&self, host: &str, source: &[u8]) -> (i32, String) {
        self.write("app.contract", source);
        let mut args = vec!["check"];
        if !host.is_empty() {
            args.push(host);
        }
        args.push("--json");
        let out = self.run(&args);
        let parsed: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
            panic!(
                "{e}: {}\n{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
        });
        let code = out.status.code().unwrap();
        assert_eq!(parsed["exit_code"].as_i64(), Some(code as i64), "{parsed}");
        (code, parsed["findings"].to_string())
    }

    fn windows(&self, lines: &str) -> (i32, String) {
        self.check("windows", app(lines).as_bytes())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn passes(cases: &[&str]) {
    let s = Scratch::new();
    for line in cases {
        let (code, findings) = s.windows(line);
        assert_eq!(code, 0, "{line}: {findings}");
    }
}

fn refuses(cases: &[(&str, &str)]) {
    let s = Scratch::new();
    for &(line, diagnostic) in cases {
        let (code, findings) = s.windows(line);
        assert_eq!(code, 1, "{line}: {findings}");
        assert!(
            !findings.is_empty() && findings != "[]" && findings.contains(diagnostic),
            "{line}: expected {diagnostic:?}, got {findings}"
        );
    }
}

#[test]
fn windows_admits_stock_literals_with_finite_planar_turns() {
    passes(LITERALS);
}

#[test]
fn windows_admits_choices_between_two_literal_symbols() {
    passes(CHOICES);
}

#[test]
fn windows_refuses_turned_pictures() {
    refuses(PICTURES);
}

#[test]
fn windows_refuses_guessed_unknown_and_dynamic_sources() {
    refuses(UNKNOWN);
    refuses(DYNAMIC);
}

#[test]
fn windows_refuses_invalid_axes_and_non_image_turns() {
    refuses(AXES);
    refuses(NON_IMAGES);
}

#[test]
fn windows_refuses_malformed_and_oversized_sources() {
    refuses(MALFORMED);
    let s = Scratch::new();
    for bad in [
        app("image \"symbol:pin").into_bytes(),
        vec![0xff, 0xfe, 0xff],
    ] {
        let (code, findings) = s.check("windows", &bad);
        assert_ne!(code, 0, "{findings}");
        assert_ne!(findings, "[]");
    }
    let limit = exact_vector::symbol::MAX_SOURCE_BYTES;
    let at_limit = icon_source(limit);
    let (code, findings) = s.windows(&format!(
        "image \"symbol:{at_limit}\" width=24 height=24 rotate=45"
    ));
    assert_eq!(code, 0, "source at the limit: {findings}");
    let over = icon_source(limit + 1);
    let (code, findings) = s.windows(&format!(
        "image \"symbol:{over}\" width=24 height=24 rotate=45"
    ));
    assert_eq!(code, 1, "source over the limit: {findings}");
    assert!(findings.contains(TURN), "{findings}");
}

#[test]
fn other_targets_keep_their_own_admission() {
    let s = Scratch::new();
    for host in ["linux", "web", "ios", "macos", "android"] {
        let (code, findings) = s.check(host, app("text \"hello\"").as_bytes());
        assert_eq!(code, 0, "{host}: {findings}");
    }
    let turned = LITERALS[1];
    let plain = "image \"symbol:pin\" width=24 height=24";
    assert_eq!(s.check("linux", app(plain).as_bytes()).0, 0);
    let (code, findings) = s.check("linux", app(turned).as_bytes());
    assert_eq!(code, 1, "{findings}");
    assert!(
        findings.contains("Linux engine does not admit"),
        "{findings}"
    );
    let (code, findings) = s.check("web", app(turned).as_bytes());
    assert_eq!(code, 1, "{findings}");
    assert!(
        findings.contains("This image has no text alternative"),
        "{findings}"
    );
    assert!(!findings.contains(TURN), "{findings}");

    // Inspect the same target links that \`exact check\` uses, including targets
    // that have no public check name.
    for lines in [LITERALS[0], CHOICES[0], PICTURES[0].0, "text \"hello\""] {
        let plan = contract::compile(&app(lines)).unwrap();
        let windows = contract::target_links("windows", &plan).0.image_turns;
        assert_eq!(
            windows,
            exact_core_plan::symbol_turns::turns_only_symbols(&plan)
        );
        for host in [
            "linux", "web", "ios", "macos", "android", "watchos", "unknown",
        ] {
            let (links, admission) = contract::target_links(host, &plan);
            let column = if host == "ios" {
                exact_core_plan::StyleColumn::Ios
            } else {
                exact_core_plan::StyleColumn::Web
            };
            let base = exact_core_link::dynamic_images(column);
            assert_eq!(links.image_turns, base.image_turns, "{host}: {lines}");
            let expected = match host {
                "macos" => exact_core_plan::AdmissionHost::AppKit,
                "ios" => exact_core_plan::AdmissionHost::UIKit,
                "android" => exact_core_plan::AdmissionHost::AndroidHybrid,
                _ => exact_core_plan::AdmissionHost::CURRENT,
            };
            assert!(
                std::mem::discriminant(&admission) == std::mem::discriminant(&expected),
                "{host}"
            );
        }
    }
    let out = s.run(&["check", "watchos"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        text(&out).contains("cli.host-unsupported"),
        "{}",
        text(&out)
    );
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn windows_still_refuses_a_missing_product_provider() {
    let s = Scratch::new();
    s.write(
        "app.json",
        br#"{"name":"Parity","app":{"id":"test.parity","name":"Parity"},"host":{"windows":{"painter":"cpu"},"web":{},"linux":{}},"packages":["local/wawona-present"]}"#,
    );
    s.write(
        "modules/wawona-present/module.contract",
        b"module:\n  view wayland-present:\n    prop machineId: string\n",
    );
    let source = format!(
        "use wayland-present from \"local/wawona-present\"\n\n{}",
        app(&format!(
            "{}\nwayland-present machineId=\"test\"",
            LITERALS[0]
        ))
    );
    let (code, findings) = s.check("windows", source.as_bytes());
    assert_eq!(code, 1, "{findings}");
    assert!(
        findings.contains(
            "local/wawona-present needs a windows provider at modules/wawona-present/windows/lib.rs"
        ),
        "{findings}"
    );
    assert!(!s.0.join("modules/wawona-present/windows").exists());
}

#[test]
fn windows_build_still_refuses_without_a_packager() {
    let s = Scratch::new();
    s.write("app.contract", app(LITERALS[0]).as_bytes());
    let out = s.run(&["build", "windows", "--plan"]);
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert!(
        text(&out).contains("No Windows packager is available in this toolchain."),
        "{}",
        text(&out)
    );
    assert!(!s.0.join("app.plan").exists());
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
}

// Reuse the test runner's build directory. Cargo releases its build lock
// before running integration tests.
#[test]
fn shared_core_and_symbol_crates_build_for_their_intended_environments() {
    let target = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let build = |packages: &[&str], flags: &str| {
        let mut command = Command::new(env!("CARGO"));
        command
            .current_dir(root())
            .args(["check", "--offline", "--locked", "-q", "--lib"]);
        for package in packages {
            command.args(["-p", package]);
        }
        command
            .env("CARGO_TARGET_DIR", &target)
            .env("RUSTFLAGS", flags)
            .env_remove("CARGO_ENCODED_RUSTFLAGS")
            .output()
            .unwrap()
    };
    // The core, plan and schema are no_std in this configuration. The Windows
    // symbol-turn proof and exact-vector are build-time/std pieces: only the
    // ordinary configuration includes them.
    let core = build(
        &["exact-plan", "exact-schema", "exact-core-plan"],
        "--cfg exact_core_no_std",
    );
    assert!(core.status.success(), "{}", text(&core));
    let tree = Command::new(env!("CARGO"))
        .current_dir(root())
        .args([
            "tree",
            "--offline",
            "--locked",
            "-p",
            "exact-core-plan",
            "-e",
            "normal",
            "--prefix",
            "none",
        ])
        .env("RUSTFLAGS", "--cfg exact_core_no_std")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .output()
        .unwrap();
    assert!(tree.status.success(), "{}", text(&tree));
    assert!(
        !String::from_utf8_lossy(&tree.stdout)
            .lines()
            .any(|l| l.starts_with("exact-vector ")),
        "{}",
        text(&tree)
    );
    let vector = build(&["exact-vector", "exact-schema", "exact-core-plan"], "");
    assert!(vector.status.success(), "{}", text(&vector));
}
