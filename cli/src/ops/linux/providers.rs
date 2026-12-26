//! Build an app-specific Linux presenter from the installed SDK (LLP 1231.000 D29).
mod libraries;
mod workspace;

const NATIVE_VIEW_RUSTFLAGS: &str = "--cfg exact_native --cfg exact_scene_admission";

use exact_linux_api as api;
use exact_module_schema::{codegen, local, Target};
use exact_plan::Plan;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    process::Command,
};

#[derive(Default)]
struct Sources {
    camera: bool,
    clipboard: bool,
    files: BTreeMap<String, Vec<u8>>,
    libraries: BTreeMap<String, Vec<u8>>,
    packages: Vec<String>,
}

impl Sources {
    fn collect(root: &Path, plan: &Plan) -> Result<Self, String> {
        let mut out = Self {
            clipboard: exact_core_link::app_clipboard_writer(plan, &root.join("app.json"))?,
            libraries: libraries::collect(root)?,
            ..Self::default()
        };
        let release = local::inspect(root, plan, Target::Linux)?;
        if !release.protocol_routes.is_empty() {
            return Err("Linux modules do not support protocol callbacks".into());
        }
        for (index, id) in release.implementations.keys().enumerate() {
            let schema = local::load(root, id, Target::Linux)?;
            out.camera |= local::linux_access(&schema)? == local::LinuxAccess::Camera;
            let api = codegen::generate_linux(&schema)?;
            syn::parse_file(&api)
                .map_err(|e| format!("{id} cannot generate Linux bindings: {e}"))?;
            let dir = root.join("modules").join(local::slug(id)?).join("linux");
            let source = fs::read(dir.join("lib.rs")).map_err(|e| format!("{id}: {e}"))?;
            let name = format!("provider{index}");
            for (file, bytes) in [
                ("implementation.rs", source),
                (
                    "schema.json",
                    serde_json::to_vec(&schema).map_err(|e| e.to_string())?,
                ),
                ("api.rs", api.into_bytes()),
                ("mod.rs", PACKAGE.as_bytes().to_vec()),
            ] {
                out.files.insert(format!("src/{name}/{file}"), bytes);
            }
            out.packages.push(name);
        }
        if out.packages.is_empty() && !out.clipboard {
            return Err("no Linux packages selected".into());
        }
        out.files.insert(
            "src/release.json".into(),
            serde_json::to_vec(&release).map_err(|e| e.to_string())?,
        );
        Ok(out)
    }

    fn verified(root: &Path, plan: &Plan, app: &api::App) -> Result<(Self, [u8; 32]), String> {
        let sources = Self::collect(root, plan)?;
        let input = sources.identity();
        if api::providers::identity(app) != Some(input) {
            return Err("Linux provider inputs changed during the build".into());
        }
        Ok((sources, input))
    }

    fn identity(&self) -> [u8; 32] {
        let mut digest = Sha256::new();
        digest.update(api::Provider::Providers.protocol());
        for (path, data) in &self.files {
            digest.update(Sha256::digest(path.as_bytes()));
            digest.update(Sha256::digest(data));
        }
        for (name, bytes) in &self.libraries {
            digest.update(b"native-linux-library-v1");
            digest.update(Sha256::digest(name.as_bytes()));
            digest.update(Sha256::digest(bytes));
        }
        digest.finalize().into()
    }

    fn main(&mut self, data: &[u8], scripted: bool) {
        let mut main = String::new();
        let mut packages = String::new();
        let mut views = String::new();
        for name in &self.packages {
            main.push_str(&format!("mod {name};\n"));
            views.push_str(&format!("{name}::api::UI,"));
            packages.push_str(&format!("{name}::package()?,\n"));
        }
        let digest: [u8; 32] = Sha256::digest(data).into();
        let entry = if scripted {
            "run_script_providers"
        } else {
            "run_providers"
        };
        main.push_str(&format!(
            r#"fn main() -> Result<(), String> {{
    exact_linux::desktop::{entry}(
        {digest:?},
        include_bytes!("release.json"),
        vec![{packages}],
        &[{views}],
    )
}}
"#
        ));
        self.files.insert("src/main.rs".into(), main.into_bytes());
    }

    fn verify_inputs(&self, file: &Path) -> Result<(), String> {
        let deps =
            fs::read_to_string(file).map_err(|e| format!("read Linux compiler inputs: {e}"))?;
        let paths = deps
            .lines()
            .next()
            .and_then(|line| line.split_once(": "))
            .ok_or("missing Linux compiler inputs")?
            .1;
        let actual: BTreeSet<_> = paths.split_whitespace().collect();
        let expected: BTreeSet<_> = self.files.keys().map(String::as_str).collect();
        if let Some(path) = actual.difference(&expected).next() {
            return Err(format!(
                "Unexpected input {path:?}. A Linux provider must be self-contained in lib.rs"
            ));
        }
        if let Some(path) = expected.difference(&actual).next() {
            return Err(format!(
                "The Linux compiler omitted the staged input {path:?}"
            ));
        }
        Ok(())
    }
}

const PACKAGE: &str = r#"
pub mod api;
mod implementation;
use exact_linux::providers::Package;
pub fn package()->Result<Package,String>{
    Package::linked(include_bytes!("schema.json"),||Box::new(api::Provider::default()))
}
"#;

pub(super) fn describe(
    root: &Path,
    plan: &Plan,
    dev: bool,
    module: Option<Vec<u8>>,
) -> Result<api::App, String> {
    if root.join("app.ibc").exists() {
        return Err("Build Linux app workers from app.ts, not an existing app.ibc".into());
    }
    let input = Sources::collect(root, plan)?.identity();
    match module {
        Some(bytes) => api::providers::describe_script(root, plan, dev, input, bytes),
        None => api::providers::describe(root, plan, dev, input),
    }
}

const MANIFEST: &str = r#"
[workspace]
resolver = "2"

[package]
name = "exact-linux-provider"
version = "0.1.0"
edition = "2021"
publish = false

[dependencies]
exact-linux = { path = HOSTPATH, features = ["providers", "TRANSPORT"] }

[profile.dev]
debug = 0
panic = "unwind"
incremental = false

[profile.release]
opt-level = 2
panic = "unwind"
strip = true
"#;

pub(super) fn sdk_identity(root: &Path) -> std::io::Result<[u8; 32]> {
    // Cargo checks the vendored sources against Provider.lock. The SDK owns
    // the remaining sources, including the shared engine and kernel tables.
    let mut entries = fs::read_dir(root)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    let mut digest = Sha256::new();
    for entry in entries {
        let name = entry.file_name();
        let kind = entry.file_type()?;
        let path = entry.path();
        digest.update(Sha256::digest(name.as_encoded_bytes()));
        if kind.is_dir() {
            digest.update([0]);
            digest.update(sdk_identity(&path)?);
        } else if kind.is_file() {
            digest.update([1]);
            digest.update(Sha256::digest(fs::read(path)?));
        } else {
            return Err(std::io::Error::other(format!(
                "unexpected SDK entry {}",
                path.display()
            )));
        }
    }
    Ok(digest.finalize().into())
}

fn build_dir(root: &Path, sdk: [u8; 32]) -> std::io::Result<(std::path::PathBuf, fs::File)> {
    exact_native_cache::workspace(&root.join("target/exact-linux/modules/v1"), sdk, 4)
}

#[test]
fn seeded_sdk_replacement_cannot_reuse_the_previous_presenter_build() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let sdk = root.join("linux-sdk");
    fs::create_dir(&sdk).unwrap();
    let source = sdk.join("lib.rs");
    let write = |bytes: &[u8]| {
        fs::write(&source, bytes).unwrap();
        fs::File::options()
            .write(true)
            .open(&source)
            .unwrap()
            .set_modified(std::time::SystemTime::UNIX_EPOCH)
            .unwrap();
        build_dir(root, sdk_identity(&sdk).unwrap()).unwrap().0
    };
    let first = write(b"pub const REVISION: u8 = 1;");
    assert_ne!(write(b"pub const REVISION: u8 = 2;"), first);
    assert_eq!(write(b"pub const REVISION: u8 = 1;"), first);
}

// Source staging is leased by Exact. Build output lives in a dedicated,
// initially absent subdirectory so Cargo itself owns and tags the cache.
// Never manufacture a tag or clean an unrecognized existing directory.
fn recover_provider_receipt(
    target: &Path,
    dep_info: &Path,
    release: bool,
    manifest_path: &Path,
    command: impl FnOnce() -> Result<Command, String>,
) -> Result<(), String> {
    match fs::symlink_metadata(target) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Ok(metadata) if metadata.file_type().is_dir() => {}
        Ok(_) => return Err("Linux provider cache is not a real directory".into()),
        Err(e) => return Err(e.to_string()),
    }
    let tag = target.join("CACHEDIR.TAG");
    let regular = fs::symlink_metadata(&tag).is_ok_and(|m| m.file_type().is_file());
    let valid = regular && fs::read(&tag).is_ok_and(|b| {
        b.starts_with(b"Signature: 8a477f597d28d172789f06886806bc55\n")
    });
    if !valid {
        return Err("Linux provider cache missing or invalid CACHEDIR.TAG; refusing existing output".into());
    }
    let profile = target.join(if release { "release" } else { "debug" });
    match fs::symlink_metadata(&profile) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Ok(metadata) if metadata.file_type().is_dir() => {}
        Ok(_) => return Err("Linux provider cache profile is not a real directory".into()),
        Err(e) => return Err(e.to_string()),
    }
    if dep_info.is_file() {
        return Ok(());
    }
    let cleaned = command()?
        .args(["clean", "--manifest-path"])
        .arg(manifest_path)
        .args(["--frozen", "-p", "exact-linux-provider", "--target-dir"])
        .arg(target)
        .output()
        .map_err(|e| e.to_string())?;
    if !cleaned.status.success() {
        return Err(format!(
            "Linux provider receipt recovery failed: {}",
            String::from_utf8_lossy(&cleaned.stderr)
        ));
    }
    Ok(())
}

/// Real Cargo/rustc exercise of staging, freshness and the strict input gate.
#[cfg(target_os = "linux")]
#[test]
fn seeded_provider_incremental_compile_and_direct_input_closure() {
    let temp = tempfile::tempdir().unwrap();
    let (target, _lease) = build_dir(temp.path(), [7; 32]).unwrap();
    let cargo_target = target.join("cargo-v1");
    let toolchain = include_bytes!("../../../../rust-toolchain.toml");
    let manifest = b"[workspace]\n[package]\nname=\"exact-linux-provider\"\nversion=\"0.1.0\"\nedition=\"2021\"\n";
    let lock = b"version=4\n[[package]]\nname=\"exact-linux-provider\"\nversion=\"0.1.0\"\n";
    let mut sources = Sources::default();
    let run = |sources: &Sources, label: &str| {
        let root = workspace::stage(
            &target, &sources.files, manifest.to_vec(), lock.to_vec(), toolchain.to_vec(),
        ).unwrap();
        let dep_info = root.join("inputs-debug.d");
        let isolated = tempfile::tempdir().unwrap();
        fs::write(isolated.path().join("rust-toolchain.toml"), toolchain).unwrap();
        let start = std::time::Instant::now();
        let command = || {
            let mut cmd = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
            cmd
            .current_dir(isolated.path())
            .env_remove("RUSTFLAGS")
            .env_remove("CARGO_ENCODED_RUSTFLAGS")
            .env_remove("RUSTC_WRAPPER")
            .env_remove("RUSTC_WORKSPACE_WRAPPER")
            .env_remove("CARGO_BUILD_TARGET")
            .env_remove("RUSTUP_TOOLCHAIN")
            .env("RUSTC_WORKSPACE_WRAPPER", root.join(workspace::WRAPPER))
            .env("EXACT_LINUX_DEP_INFO", &dep_info);
            Ok(cmd)
        };
        recover_provider_receipt(&cargo_target, &dep_info, false, &root.join("Cargo.toml"), &command).unwrap();
        let result = command().unwrap()
            .args(["build", "--manifest-path"])
            .arg(root.join("Cargo.toml"))
            .args(["--frozen", "--target-dir"])
            .arg(&cargo_target)
            .arg("--message-format=json-render-diagnostics")
            .output().unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
        let fresh = String::from_utf8_lossy(&result.stdout)
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .find(|v| v["reason"] == "compiler-artifact"
                && v["target"]["name"] == "exact-linux-provider")
            .and_then(|v| v["fresh"].as_bool()).unwrap();
        eprintln!("{label} cargo compile/link ms={} root_fresh={fresh}", start.elapsed().as_millis());
        (fresh, sources.verify_inputs(&dep_info))
    };
    sources.files.insert("src/main.rs".into(), b"fn main(){println!(\"one\");}".to_vec());
    let (fresh, closure) = run(&sources, "cold");
    assert!(!fresh);
    closure.unwrap();
    assert!(cargo_target.join("CACHEDIR.TAG").is_file(), "Cargo must own its nested cache");
    let (fresh, closure) = run(&sources, "noop");
    assert!(fresh);
    closure.unwrap();
    sources.files.insert("src/main.rs".into(), b"fn main(){println!(\"two\");}".to_vec());
    let (fresh, closure) = run(&sources, "changed");
    assert!(!fresh);
    closure.unwrap();
    let result = Command::new(cargo_target.join("debug/exact-linux-provider")).output().unwrap();
    assert_eq!(result.stdout, b"two\n");
    let (fresh, closure) = run(&sources, "noop-after-change");
    assert!(fresh);
    closure.unwrap();
    fs::remove_file(target.join("provider-workspace-v2/inputs-debug.d")).unwrap();
    let (fresh, closure) = run(&sources, "missing-receipt-recovery");
    assert!(!fresh, "missing receipt must force compiler to rebuild");
    closure.unwrap();
    let (fresh, closure) = run(&sources, "noop-after-recovery");
    assert!(fresh);
    closure.unwrap();
    fs::write(target.join("unexpected-input"), "probe").unwrap();
    sources.files.insert("src/main.rs".into(),
        b"fn main(){println!(\"{}\",include_str!(\"../../unexpected-input\"));}".to_vec());
    let (fresh, closure) = run(&sources, "external-include");
    assert!(!fresh);
    assert!(closure.unwrap_err().contains("Unexpected input"));
}

#[cfg(target_os = "linux")]
#[test]
fn seeded_provider_missing_receipt_refuses_existing_invalid_cache() {
    let temp = tempfile::tempdir().unwrap();
    let (target, _lease) = build_dir(temp.path(), [8; 32]).unwrap();
    let sources = BTreeMap::from([("src/main.rs".into(), b"fn main() {}".to_vec())]);
    let root = workspace::stage(
        &target, &sources,
        b"[workspace]\n[package]\nname=\"exact-linux-provider\"\nversion=\"0.1.0\"\nedition=\"2021\"\n".to_vec(),
        b"version=4\n[[package]]\nname=\"exact-linux-provider\"\nversion=\"0.1.0\"\n".to_vec(),
        include_bytes!("../../../../rust-toolchain.toml").to_vec(),
    ).unwrap();
    let isolated = tempfile::tempdir().unwrap();
    fs::copy(root.join("rust-toolchain.toml"), isolated.path().join("rust-toolchain.toml")).unwrap();
    let cargo_target = target.join("cargo-v1");
    fs::create_dir_all(cargo_target.join("debug")).unwrap();
    let sentinel = cargo_target.join("debug/unrelated");
    fs::write(&sentinel, b"must survive").unwrap();
    let err = recover_provider_receipt(
        &cargo_target, &root.join("inputs-debug.d"), false, &root.join("Cargo.toml"),
        || {
            let mut cargo = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
            cargo.current_dir(isolated.path()).env_remove("RUSTUP_TOOLCHAIN");
            Ok(cargo)
        }
    ).unwrap_err();
    assert!(err.contains("CACHEDIR.TAG"), "{err}");
    assert_eq!(fs::read(&sentinel).unwrap(), b"must survive");
    fs::write(cargo_target.join("CACHEDIR.TAG"), b"wrong").unwrap();
    let err = recover_provider_receipt(
        &cargo_target, &root.join("inputs-debug.d"), false, &root.join("Cargo.toml"),
        || panic!("invalid tag must refuse before Cargo is invoked"),
    ).unwrap_err();
    assert!(err.contains("CACHEDIR.TAG"), "{err}");
    let alias = target.join("cache-alias");
    std::os::unix::fs::symlink(&cargo_target, &alias).unwrap();
    let err = recover_provider_receipt(
        &alias, &root.join("inputs-debug.d"), false, &root.join("Cargo.toml"),
        || panic!("symlink cache must refuse before Cargo is invoked"),
    ).unwrap_err();
    assert!(err.contains("not a real directory"), "{err}");
    assert_eq!(fs::read(sentinel).unwrap(), b"must survive");
}

/// Exercise the real root rustc linker, relocated bundle loader, and direct
/// compiler input closure with a genuine C shared object (not a product core).
#[cfg(target_os = "linux")]
#[test]
fn seeded_native_library_portable_bundle_resolves_only_staged_object() {
    let temp = tempfile::tempdir().unwrap();
    let app = temp.path().join("app");
    let target = temp.path().join("target");
    let bundle = temp.path().join("bundle");
    for path in [&app, &target, &bundle] { fs::create_dir(path).unwrap(); }
    let c = app.join("probe.c");
    let so = app.join("libexact_native_probe.so");
    fs::write(&c, "int exact_native_probe(void) { return 9; }").unwrap();
    assert!(Command::new("cc").args(["-shared", "-fPIC"]).arg(&c).arg("-o").arg(&so).status().unwrap().success());
    let digest = format!("{:x}", Sha256::digest(&fs::read(&so).unwrap()));
    fs::write(app.join("app.json"), serde_json::json!({
        "host": {"linux": {"nativeLibraries": [{"file":"libexact_native_probe.so","sha256":digest}]}}
    }).to_string()).unwrap();
    let mut source = Sources::default();
    source.files.insert("src/main.rs".into(), br#"
        #[link(name="exact_native_probe")]
        unsafe extern "C" { fn exact_native_probe() -> i32; }
        fn main() { println!("{}", unsafe { exact_native_probe() }); }
    "#.to_vec());
    let without = source.identity();
    source.libraries = libraries::collect(&app).unwrap();
    assert_ne!(source.identity(), without);
    let manifest = b"[workspace]\n[package]\nname=\"exact-linux-provider\"\nversion=\"0.1.0\"\nedition=\"2021\"\n";
    let lock = b"version=4\n[[package]]\nname=\"exact-linux-provider\"\nversion=\"0.1.0\"\n";
    let toolchain = include_bytes!("../../../../rust-toolchain.toml");
    let stage = workspace::stage_with_libraries(&target, &source.files, &source.libraries,
        manifest.to_vec(), lock.to_vec(), toolchain.to_vec()).unwrap();
    let receipt = stage.join("inputs-debug.d");
    let isolated = tempfile::tempdir().unwrap();
    fs::write(isolated.path().join("rust-toolchain.toml"), toolchain).unwrap();
    let built = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .current_dir(isolated.path())
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("RUSTC_WRAPPER")
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        .env_remove("CARGO_BUILD_TARGET")
        .env_remove("RUSTUP_TOOLCHAIN")
        .env("RUSTC_WORKSPACE_WRAPPER", stage.join(workspace::WRAPPER))
        .env("EXACT_LINUX_DEP_INFO", &receipt)
        .env("EXACT_LINUX_NATIVE_LIB_DIR", stage.join("native"))
        .args(["build", "--manifest-path"]).arg(stage.join("Cargo.toml"))
        .args(["--frozen", "--target-dir"]).arg(&target)
        .output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    source.verify_inputs(&receipt).unwrap();
    fs::copy(target.join("debug/exact-linux-provider"), bundle.join("app")).unwrap();
    libraries::install(&bundle, &source.libraries).unwrap();
    let launch = || Command::new(bundle.join("app"))
        .env_remove("LD_LIBRARY_PATH").env_remove("LD_PRELOAD").env_remove("LD_AUDIT")
        .output().unwrap();
    let success = launch();
    assert!(success.status.success(), "{}", String::from_utf8_lossy(&success.stderr));
    assert_eq!(success.stdout, b"9\n");
    fs::remove_file(bundle.join("lib/libexact_native_probe.so")).unwrap();
    assert!(!launch().status.success(), "must not resolve arbitrary source-directory library");
}

pub(super) fn native_libraries_declared(root: &Path) -> Result<bool, String> {
    libraries::declared(root)
}

pub(super) fn camera(root: &Path, plan: &Plan, app: &api::App) -> Result<bool, String> {
    let (sources, _) = Sources::verified(root, plan, app)?;
    Ok(sources.camera)
}

pub(super) fn link(
    root: &Path,
    app: &api::App,
    plan: &Plan,
    release: bool,
    output: &Path,
) -> Result<(), String> {
    let (mut sources, input) = Sources::verified(root, plan, app)?;
    if release && !sources.libraries.is_empty() {
        return Err("App-owned Linux shared objects are portable development bundles only; release dependency closure is not verified".into());
    }
    let sdk = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("linux-sdk");
    let io = |e: std::io::Error| format!("Linux module SDK {}: {e}", sdk.display());
    let host = sdk.join("host/linux");
    use api::providers::Transport;
    let (extra, lock) = match api::providers::transport(app, plan) {
        Transport::Offline => ("desktop", "Provider.lock"),
        Transport::Reads => ("reads", "reads.lock"),
        Transport::Sends => ("sends", "sends.lock"),
    };
    let mut features = extra.to_owned();
    let mut lock = lock.to_owned();
    let scripted = matches!(app.payload, Some(api::Payload::ProviderScript(..)));
    if scripted {
        features.push_str(r#"", "script"#);
        lock = format!("script-{lock}");
    }
    for (name, needed) in [("camera", sources.camera), ("clipboard", sources.clipboard)] {
        if needed {
            features.push_str(&format!(r#"", "{name}"#));
            lock = format!("{name}-{lock}");
        }
    }
    let manifest = MANIFEST.replace("TRANSPORT", &features).replace(
        "HOSTPATH",
        &toml::Value::String(host.to_str().ok_or("Linux SDK path needs UTF-8")?.into()).to_string(),
    );
    let lock = fs::read(sdk.join(&lock)).map_err(|e| format!("Linux SDK {lock}: {e}"))?;
    let toolchain = fs::read(sdk.join("rust-toolchain.toml")).map_err(io)?;
    let version = sdk_identity(&sdk).map_err(io)?;
    if toolchain != include_bytes!("../../../../rust-toolchain.toml") {
        return Err("Linux SDK requires a different Rust toolchain".into());
    }
    let mut hash = Sha256::new();
    for part in [
        &input[..],
        &lock,
        &toolchain,
        &version,
        features.as_bytes(),
        MANIFEST.as_bytes(),
        workspace::WRAPPER_BYTES,
        if plan.views.is_empty() { b"" } else { NATIVE_VIEW_RUSTFLAGS.as_bytes() },
        b"provider-workspace-v2",
        &[release as u8, !plan.views.is_empty() as u8],
    ] {
        hash.update(Sha256::digest(part));
    }
    let mut bound = app.clone();
    let id = hash.finalize().into();
    bound.payload = Some(match bound.payload.take() {
        Some(api::Payload::ProviderScript(_, module)) => api::Payload::ProviderScript(id, module),
        _ => api::Payload::Providers(id),
    });
    let data = api::encode(&bound, plan)?;
    sources.main(&data, scripted);
    let (target, _lease) = build_dir(root, version).map_err(io)?;
    let target = target.canonicalize().map_err(io)?;
    let cwd = workspace::stage_with_libraries(
        &target,
        &sources.files,
        &sources.libraries,
        manifest.into_bytes(),
        lock,
        toolchain,
    )
    .map_err(io)?;
    let dep_info = cwd.join(if release {
        "inputs-release.d"
    } else {
        "inputs-debug.d"
    });
    // Stable manifest, but unchanged isolated Cargo configuration boundary.
    let cargo_cwd = tempfile::tempdir().map_err(io)?;
    fs::copy(
        cwd.join("rust-toolchain.toml"),
        cargo_cwd.path().join("rust-toolchain.toml"),
    ).map_err(io)?;
    let manifest_path = cwd.join("Cargo.toml");
    let command = || {
        let mut cargo = Command::new("cargo");
        cargo
            .current_dir(cargo_cwd.path())
            .env_remove("RUSTFLAGS")
            .env_remove("CARGO_ENCODED_RUSTFLAGS")
            .env_remove("RUSTC_WRAPPER")
            .env_remove("RUSTC_WORKSPACE_WRAPPER")
            .env_remove("CARGO_BUILD_TARGET")
            .env_remove("RUSTUP_TOOLCHAIN")
            .env("RUSTC_WORKSPACE_WRAPPER", cwd.join(workspace::WRAPPER))
            .env("EXACT_LINUX_DEP_INFO", &dep_info)
            .env_remove("EXACT_LINUX_NATIVE_LIB_DIR");
        if !sources.libraries.is_empty() {
            cargo.env("EXACT_LINUX_NATIVE_LIB_DIR", cwd.join("native"));
        }
        if !plan.views.is_empty() {
            // GTK consumes scene DocumentTitle and applies it to GtkWindow.
            // Native provider compilation must admit the same scene metadata
            // as the CLI rather than rejecting implemented semantics at verify.
            cargo.env("RUSTFLAGS", NATIVE_VIEW_RUSTFLAGS);
        }
        let vendor = sdk.with_file_name("linux-vendor");
        if vendor.is_dir() {
            let path = toml::Value::String(
                vendor.to_str().ok_or("Linux vendor path needs UTF-8")?.into(),
            );
            cargo
                .arg("--config")
                .arg(r#"source.crates-io.replace-with="vendored""#)
                .arg("--config")
                .arg(format!("source.vendored.directory={path}"));
        }
        Ok::<_, String>(cargo)
    };
    let cargo_target = target.join("cargo-v1");
    recover_provider_receipt(&cargo_target, &dep_info, release, &manifest_path, &command)?;
    let started = std::time::Instant::now();
    let mut cargo = command()?;
    cargo
        .args(["build", "--manifest-path"])
        .arg(&manifest_path)
        .args(["--frozen", "--target-dir"])
        .arg(&cargo_target)
        .arg("--message-format=json-render-diagnostics");
    if release {
        cargo.arg("--release");
    }
    let result = cargo.output().map_err(io)?;
    if !result.status.success() {
        return Err(format!(
            "Linux module compilation failed: {}",
            String::from_utf8_lossy(&result.stderr)
        ));
    }
    // Preserve the direct rustc closure gate, not Cargo's transitive .d list.
    sources.verify_inputs(&dep_info)?;
    if std::env::var_os("EXACT_LINUX_BUILD_TRACE").is_some() {
        let mut fresh = 0;
        let mut rebuilt = 0;
        let mut provider = None;
        for event in String::from_utf8_lossy(&result.stdout)
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .filter(|v| v["reason"] == "compiler-artifact")
        {
            if let Some(hit) = event["fresh"].as_bool() {
                if hit { fresh += 1; } else { rebuilt += 1; }
                if event["target"]["name"] == "exact-linux-provider" {
                    provider = Some(hit);
                }
            }
        }
        eprintln!(
            "Linux provider cargo compile/link ms={} fresh={fresh} rebuilt={rebuilt} root_fresh={provider:?}",
            started.elapsed().as_millis()
        );
    }
    let package_started = std::time::Instant::now();
    let exe = cargo_target
        .join(if release { "release" } else { "debug" })
        .join("exact-linux-provider");
    fs::copy(exe, output.join("app")).map_err(io)?;
    libraries::install(output, &sources.libraries).map_err(io)?;
    fs::write(output.join("app.exact"), data).map_err(io)?;
    if std::env::var_os("EXACT_LINUX_BUILD_TRACE").is_some() {
        eprintln!("Linux provider package copy ms={}", package_started.elapsed().as_millis());
    }
    Ok(())
}
