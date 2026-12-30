//! Compile verified provider crates with the toolchain's own Rust compiler.
//! No Cargo resolution, network access, build script or provider-selected
//! executable is involved.
use super::windows_crates::WindowsProviderCrate;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn io<T>(result: std::io::Result<T>, what: &str) -> Result<T, String> {
    result.map_err(|e| format!("{what}: {e}"))
}

/// The toolchain compiler that will run, and its reported identity.
fn compiler() -> Result<(PathBuf, serde_json::Value), String> {
    let cargo_rustc = std::env::var_os("RUSTC").unwrap_or_else(|| OsString::from("rustc"));
    let output = io(
        Command::new(&cargo_rustc)
            .args(["--print", "sysroot"])
            .output(),
        "locate the toolchain Rust compiler",
    )?;
    if !output.status.success() {
        return Err(format!(
            "locate the toolchain Rust compiler: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let sysroot = String::from_utf8(output.stdout).map_err(|e| e.to_string())?;
    let path = PathBuf::from(sysroot.trim())
        .join("bin")
        .join(if cfg!(windows) { "rustc.exe" } else { "rustc" });
    if !path.is_absolute() || !path.is_file() {
        return Err("the toolchain Rust compiler is not an absolute file".into());
    }
    let output = io(
        Command::new(&path).arg("-vV").env_clear().output(),
        "read the toolchain Rust compiler version",
    )?;
    let version = String::from_utf8(output.stdout).map_err(|e| e.to_string())?;
    let field = |key: &str| {
        version
            .lines()
            .find_map(|l| l.strip_prefix(key).and_then(|v| v.strip_prefix(": ")))
            .map(str::to_string)
    };
    let (Some(release), Some(commit), Some(host)) =
        (field("release"), field("commit-hash"), field("host"))
    else {
        return Err(format!(
            "unrecognized toolchain Rust compiler version: {version:?}"
        ));
    };
    if !output.status.success() {
        return Err("read the toolchain Rust compiler version".into());
    }
    let binary = io(fs::read(&path), "read the toolchain Rust compiler")?;
    let identity = serde_json::json!({
        "release": release,
        "commit_hash": commit,
        "host": host,
        "llvm_version": field("LLVM version"),
        "verbose_version": version,
        "binary_sha256": super::super::digest::sha256_hex(&binary),
    });
    Ok((path, identity))
}

/// Strict compiler dep-info for one snapshot: the source's `.d` record and
/// its `.rlib` record, each exactly once, and at most rustc's phony record
/// for the same source. Blank lines only separate records. Anything else (no
/// records, an unknown or extra input, another output, an environment or
/// checksum record) is refused.
fn strict_dep_info(lib_name: &str, dep_info: &str) -> Result<(), String> {
    let depfile = ["lib.d: lib.rs".to_string(), "./lib.d: lib.rs".to_string()];
    let rlib = [
        format!("{lib_name}: lib.rs"),
        format!("./{lib_name}: lib.rs"),
    ];
    let (mut d, mut r, mut phony) = (0, 0, 0);
    for line in dep_info.lines().filter(|line| !line.is_empty()) {
        if depfile.iter().any(|a| a == line) {
            d += 1;
        } else if rlib.iter().any(|a| a == line) {
            r += 1;
        } else if line == "lib.rs:" {
            phony += 1;
        } else {
            return Err(format!("unknown compiler dep-info record {line:?}"));
        }
    }
    if d != 1 || r != 1 || phony > 1 {
        return Err(format!(
            "compiler dep-info must record lib.rs for lib.d and {lib_name} exactly once"
        ));
    }
    Ok(())
}

/// Remove only the previous output of this mechanism.
pub fn clear(out: &Path) -> Result<(), String> {
    let dir = out.join("provider-crates");
    match fs::symlink_metadata(&dir) {
        Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {
            io(fs::remove_dir_all(&dir), "clear previous provider crates")
        }
        Ok(_) => Err(format!(
            "{}: expected a provider crate output directory",
            dir.display()
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

/// Compile the captured crates in dependency order and return the directory
/// containing their rlibs.
///
/// This is a public seam over a value with public fields. Before any compiler
/// is located or run, and before any snapshot is written, the whole graph is
/// revalidated (source digests, source closure restrictions and exact
/// dependency identities; see `windows_crates::revalidate`). Compiler
/// dep-info is then checked strictly. The trust boundary is nonconcurrent
/// (the output directory must not be written by another process during the
/// compile) and it is not a security sandbox for trusted provider Rust.
///
/// `closure.json` records the compiler identity, target, profile, panic
/// strategy, environment and the exact compiler arguments of each crate. It
/// is evidence about these rlibs only; it does not claim that a linked debug
/// or release PE image is deterministic, nor native Windows runtime support.
pub fn compile(
    out: &Path,
    target: &str,
    crates: &[WindowsProviderCrate],
    release: bool,
    panic: &str,
) -> Result<PathBuf, String> {
    clear(out)?;
    if crates.is_empty() {
        return Err("no Windows provider crates to compile".into());
    }
    if !matches!(
        target,
        "x86_64-pc-windows-gnu"
            | "x86_64-pc-windows-msvc"
            | "x86_64-pc-windows-gnullvm"
            | "i686-pc-windows-gnu"
            | "i686-pc-windows-msvc"
            | "aarch64-pc-windows-msvc"
            | "aarch64-pc-windows-gnullvm"
    ) {
        return Err(format!(
            "unsupported Windows provider crate target {target:?}"
        ));
    }
    if !matches!(panic, "unwind" | "abort") {
        return Err(format!("unsupported panic strategy {panic:?}"));
    }
    super::windows_crates::revalidate(crates)?;
    let (rustc, identity_of_rustc) = compiler()?;
    let root = out.join("provider-crates");
    let libs = root.join("lib");
    io(fs::create_dir_all(&libs), "create provider crate output")?;
    let mut compiled: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut records = Vec::new();
    let mut environment: Vec<String> = Vec::new();

    for c in crates {
        let valid = |s: &str| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        };
        if !valid(&c.crate_name)
            || compiled.contains_key(&c.crate_name)
            || !matches!(c.edition.as_str(), "2018" | "2021")
            || !c.dependencies.keys().all(|k| valid(k))
        {
            return Err(format!(
                "invalid or duplicate compiled provider crate {:?}",
                c.crate_name
            ));
        }
        let sha = super::super::digest::sha256_hex(&c.source);
        if sha != c.source_sha256 {
            return Err(format!(
                "{}: captured crate source digest changed",
                c.crate_name
            ));
        }
        let snapshot = root.join("src").join(&c.crate_name);
        io(
            fs::create_dir_all(&snapshot),
            "create provider crate snapshot",
        )?;
        io(
            fs::write(snapshot.join("lib.rs"), &c.source),
            "write provider crate snapshot",
        )?;
        let lib_name = format!("lib{}.rlib", c.crate_name);
        let lib = libs.join(&lib_name);
        let identity = serde_json::to_vec(&(
            target,
            &c.package,
            &c.crate_name,
            &c.manifest_sha256,
            &c.source_sha256,
            &c.dependency_sha256,
        ))
        .map_err(|e| e.to_string())?;
        let metadata = super::super::digest::sha256_hex(&identity);

        let mut args: Vec<OsString> = vec![
            "--crate-type".into(),
            "rlib".into(),
            "--crate-name".into(),
            c.crate_name.as_str().into(),
            "--edition".into(),
            c.edition.as_str().into(),
            "--target".into(),
            target.into(),
            "--emit=dep-info=lib.d,link".into(),
            "--out-dir".into(),
            ".".into(),
            format!(
                "--remap-path-prefix={}=/exact-provider-crates",
                root.display()
            )
            .into(),
            "-C".into(),
            format!("metadata={metadata}").into(),
            "-C".into(),
            format!("panic={panic}").into(),
            "-C".into(),
            if release {
                "opt-level=3"
            } else {
                "opt-level=0"
            }
            .into(),
            "-C".into(),
            "codegen-units=1".into(),
            "-C".into(),
            if release {
                "embed-bitcode=yes"
            } else {
                "embed-bitcode=no"
            }
            .into(),
        ];
        for (alias, dep) in &c.dependencies {
            let _ = compiled
                .get(dep)
                .ok_or_else(|| format!("{}: dependency {alias} was not compiled", c.crate_name))?;
            let mut value = OsString::from(format!("{alias}="));
            value.push(format!("../../lib/lib{dep}.rlib"));
            args.push("--extern".into());
            args.push(value);
        }
        // Transitive rlibs are found only as metadata of declared dependencies.
        let search = OsString::from("dependency=../../lib");
        args.push("-L".into());
        args.push(search);
        args.push("lib.rs".into());

        let mut command = Command::new(&rustc);
        command.args(&args).current_dir(&snapshot).env_clear();
        command.env("CARGO_NET_OFFLINE", "true");
        #[cfg(windows)]
        for key in ["SystemRoot", "WINDIR"] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        environment = vec!["CARGO_NET_OFFLINE".to_string()];
        #[cfg(windows)]
        for key in ["SystemRoot", "WINDIR"] {
            if std::env::var_os(key).is_some() {
                environment.push(key.to_string());
            }
        }
        let output = io(
            command.output(),
            "compile the locked Windows provider crate",
        )?;
        if !output.status.success() {
            return Err(format!(
                "{}: compile local crate {}:\n{}",
                c.package,
                c.name,
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        let dep_info = io(
            fs::read_to_string(snapshot.join("lib.d")),
            "read provider crate compiler inputs",
        )?;
        strict_dep_info(&lib_name, &dep_info).map_err(|e| {
            format!(
                "{}: unexpected compiler inputs for local crate: {e}: {dep_info:?}",
                c.crate_name
            )
        })?;
        io(
            fs::rename(snapshot.join(&lib_name), &lib),
            "stage compiled provider crate",
        )?;
        let artifact = io(fs::read(&lib), "read compiled provider crate")?;
        records.push(serde_json::json!({
            "crate": c,
            "artifact": format!("lib/{lib_name}"),
            "artifact_sha256": super::super::digest::sha256_hex(&artifact),
            "compiler_inputs": dep_info,
            "rustc_args": args
                .iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect::<Vec<_>>(),
        }));
        compiled.insert(c.crate_name.clone(), lib);
    }
    let report = serde_json::json!({
        "format": "exact.windows.provider-crates.closure.v1",
        "target": target,
        "profile": if release { "release" } else { "debug" },
        "panic": panic,
        "compiler": identity_of_rustc,
        "environment": environment,
        "flags_note": "rustc_args are the complete compiler arguments; the environment is cleared except the recorded variables, so RUSTFLAGS and Cargo profile settings do not apply",
        "claims": {
            "rlibs_only": true,
            "deterministic_whole_pe": false,
            "native_windows_runtime": false,
        },
        "crates": records,
    });
    let mut bytes = serde_json::to_vec_pretty(&report).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    io(
        fs::write(root.join("closure.json"), bytes),
        "write provider crate closure",
    )?;
    Ok(libs)
}

#[cfg(test)]
mod tests {
    use super::strict_dep_info;

    const LIB: &str = "libexact_linked_0_stock_text.rlib";

    #[test]
    fn strict_dep_info_accepts_rustc_records() {
        for ok in [
            "lib.d: lib.rs\n\n./libexact_linked_0_stock_text.rlib: lib.rs\n\nlib.rs:\n",
            "./libexact_linked_0_stock_text.rlib: lib.rs\n\n./lib.d: lib.rs\n",
            "libexact_linked_0_stock_text.rlib: lib.rs\nlib.d: lib.rs\nlib.rs:\n",
        ] {
            strict_dep_info(LIB, ok).unwrap_or_else(|e| panic!("{ok:?}: {e}"));
        }
    }

    #[test]
    fn strict_dep_info_refuses_blank_missing_arbitrary_and_unknown_records() {
        for bad in [
            "",
            "\n",
            "\n\n\n",
            "lib.rs:\n",
            "lib.rs:\n\nlib.rs:\n",
            "lib.d: lib.rs\n\nlib.rs:\n",
            "./libexact_linked_0_stock_text.rlib: lib.rs\n",
            "lib.d: lib.rs\n./libexact_linked_0_stock_text.rlib: lib.rs\nlib.d: lib.rs\n",
            "lib.d: lib.rs\n./libexact_linked_0_stock_text.rlib: lib.rs\nlib.rs:\nlib.rs:\n",
            "lib.d: lib.rs other.rs\n./libexact_linked_0_stock_text.rlib: lib.rs other.rs\n\nlib.rs:\n\nother.rs:\n",
            "lib.d: lib.rs\n./libexact_linked_0_stock_text.rlib: lib.rs\nother.rs:\n",
            "lib.d: lib.rs\n./libexact_linked_0_stock_text.rlib: lib.rs\n# env-dep:PATH=/bin\n",
            "lib.d: lib.rs\n./libother.rlib: lib.rs\n",
            "lib.d: lib.rs\n./libexact_linked_0_stock_text.rlib: lib.rs\n./libother.rlib: lib.rs\n",
            "lib.d: lib.rs\n ./libexact_linked_0_stock_text.rlib: lib.rs\n",
            "lib.d: lib.rs\n./libexact_linked_0_stock_text.rlib: lib.rs \n",
            "arbitrary text\n",
        ] {
            assert!(strict_dep_info(LIB, bad).is_err(), "{bad:?}");
        }
    }
}
