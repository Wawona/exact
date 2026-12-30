//! Locked, root-contained local Rust crates for one Windows provider.
//!
//! An opt-in \`modules/<pkg>/windows/crates.lock.json\` pins the rooted provider
//! and every crate under its own \`windows/crates/<name>/\`. Each crate is one
//! restricted Cargo manifest and one \`src/lib.rs\`. Manifests are read as data;
//! Cargo never resolves or builds these crates, and no build script is run.
//! Without the lock, the provider directory keeps its single-file rules.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) const LOCK: &str = "crates.lock.json";
const FORMAT: &str = "exact.windows.provider-crates.v1";
const MAX_FILE: u64 = 1024 * 1024;
const MAX_CRATES: usize = 32;

struct Object<T>(T);

impl<'de, T: serde::Deserialize<'de>> serde::Deserialize<'de> for Object<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visitor<T>(std::marker::PhantomData<T>);
        impl<'de, T: serde::Deserialize<'de>> serde::de::Visitor<'de> for Visitor<T> {
            type Value = Object<T>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a Windows provider crate lock object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                map: A,
            ) -> Result<Self::Value, A::Error> {
                T::deserialize(serde::de::value::MapAccessDeserializer::new(map)).map(Object)
            }
        }
        d.deserialize_map(Visitor(std::marker::PhantomData))
    }
}

fn crate_objects<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<LockedCrate>, D::Error> {
    let values = <Vec<Object<LockedCrate>> as serde::Deserialize>::deserialize(d)?;
    Ok(values.into_iter().map(|v| v.0).collect())
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Lock {
    format: String,
    package: String,
    provider_sha256: String,
    dependencies: Vec<String>,
    dependency_sha256: String,
    #[serde(deserialize_with = "crate_objects")]
    crates: Vec<LockedCrate>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct LockedCrate {
    name: String,
    manifest: String,
    manifest_sha256: String,
    source: String,
    source_sha256: String,
    dependencies: Vec<String>,
    dependency_sha256: String,
}

/// One verified crate captured for compilation. Crates are returned in
/// dependency order, dependencies before the crates that use them.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct WindowsProviderCrate {
    pub package: String,
    pub name: String,
    /// The unique compiler name of this crate within the packaged binary.
    pub crate_name: String,
    pub edition: String,
    #[serde(skip)]
    pub source: Vec<u8>,
    pub manifest_sha256: String,
    pub source_sha256: String,
    pub dependency_sha256: String,
    /// Declared alias to the compiler name of that dependency.
    pub dependencies: BTreeMap<String, String>,
}

pub(super) struct Captured {
    /// Every additional file, relative to the app, with its captured bytes.
    pub files: BTreeMap<String, Vec<u8>>,
    pub roots: Vec<String>,
    /// Compiler names, filled in by the presenter for its provider index.
    pub crates: Vec<WindowsProviderCrate>,
}

pub(super) fn present(windows: &Path) -> bool {
    fs::symlink_metadata(windows.join(LOCK)).is_ok()
}

fn sha(bytes: &[u8]) -> String {
    crate::digest::sha256_hex(bytes)
}

fn contained(app: &Path, relative: &str, directory: bool) -> Result<PathBuf, String> {
    let mut path = app.to_path_buf();
    let parts: Vec<&str> = relative.split('/').collect();
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() || *part == "." || *part == ".." || part.contains(['\\', ':', '\0']) {
            return Err(format!("invalid Windows provider crate path {relative:?}"));
        }
        path = child(&path, part)?;
        let want_dir = i + 1 < parts.len() || directory;
        let info = fs::symlink_metadata(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if (want_dir && !info.is_dir()) || (!want_dir && !info.is_file()) {
            return Err(format!(
                "{}: expected a regular {} inside the app",
                path.display(),
                if want_dir { "directory" } else { "file" }
            ));
        }
    }
    let real = path.canonicalize().map_err(|e| e.to_string())?;
    if real != path || !real.starts_with(app) {
        return Err(format!(
            "{relative}: Windows provider crate path escapes the app"
        ));
    }
    Ok(path)
}

fn entries(app: &Path, relative: &str) -> Result<BTreeSet<String>, String> {
    let dir = contained(app, relative, true)?;
    let mut out = BTreeSet::new();
    for entry in fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let name = entry
            .map_err(|e| e.to_string())?
            .file_name()
            .into_string()
            .map_err(|_| "provider file name must be UTF-8".to_string())?;
        out.insert(name);
        if out.len() > MAX_CRATES + 3 {
            return Err(format!(
                "{relative}: too many Windows provider crate entries"
            ));
        }
    }
    Ok(out)
}

fn exact_entries(app: &Path, relative: &str, expected: BTreeSet<String>) -> Result<(), String> {
    let actual = entries(app, relative)?;
    if let Some(extra) = actual.difference(&expected).next() {
        return Err(format!(
            "{relative}: undeclared Windows provider crate input {extra:?}; build scripts and undeclared files are refused"
        ));
    }
    if let Some(missing) = expected.difference(&actual).next() {
        return Err(format!(
            "{relative}: missing Windows provider crate input {missing:?}"
        ));
    }
    Ok(())
}

fn read(app: &Path, relative: &str) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let path = contained(app, relative, false)?;
    let file = fs::File::open(&path).map_err(|e| format!("{relative}: {e}"))?;
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{relative}: {e}"))?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(format!(
            "{relative}: Windows provider crate input exceeds {MAX_FILE} bytes"
        ));
    }
    Ok(bytes)
}

fn valid_name(name: &str) -> Result<(), String> {
    const RESERVED: &[&str] = &[
        "as",
        "break",
        "const",
        "continue",
        "crate",
        "else",
        "enum",
        "extern",
        "false",
        "fn",
        "for",
        "if",
        "impl",
        "in",
        "let",
        "loop",
        "match",
        "mod",
        "move",
        "mut",
        "pub",
        "ref",
        "return",
        "self",
        "static",
        "struct",
        "super",
        "trait",
        "true",
        "type",
        "unsafe",
        "use",
        "where",
        "while",
        "async",
        "await",
        "dyn",
        "abstract",
        "become",
        "box",
        "do",
        "final",
        "macro",
        "override",
        "priv",
        "typeof",
        "unsized",
        "virtual",
        "yield",
        "try",
        "gen",
        "std",
        "core",
        "alloc",
        "test",
        "proc_macro",
        "con",
        "prn",
        "aux",
        "nul",
    ];
    let device = (name.starts_with("com") || name.starts_with("lpt"))
        && name.len() == 4
        && name.as_bytes()[3].is_ascii_digit();
    let bytes = name.as_bytes();
    if bytes.is_empty()
        || bytes.len() > 48
        || !bytes[0].is_ascii_lowercase()
        || !bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
        || RESERVED.contains(&name)
        || name.starts_with("exact_linked_")
        || device
    {
        return Err(format!(
            "invalid Windows provider crate name or path {name:?}; use a lowercase crate identifier"
        ));
    }
    Ok(())
}

fn text<'a>(path: &str, bytes: &'a [u8]) -> Result<&'a str, String> {
    std::str::from_utf8(bytes).map_err(|_| format!("{path} is not UTF-8"))
}

fn pin(path: &str, expected: &str, bytes: &[u8]) -> Result<(), String> {
    if !super::windows::is_sha256_hex(expected) {
        return Err(format!("{path}: invalid locked SHA-256 digest"));
    }
    if sha(bytes) != expected {
        return Err(format!(
            "{path}: SHA-256 does not match the Windows provider crate lock"
        ));
    }
    Ok(())
}

fn table<'a>(
    value: &'a toml::Value,
    what: &str,
    allowed: &[&str],
) -> Result<&'a toml::Table, String> {
    let t = value
        .as_table()
        .ok_or_else(|| format!("{what} must be a TOML table"))?;
    for key in t.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(format!(
                "{what}: unsupported Windows provider crate setting {key:?}"
            ));
        }
    }
    Ok(t)
}

fn only_path(c: &LockedCrate) -> Result<(), String> {
    let manifest = format!("crates/{}/Cargo.toml", c.name);
    let source = format!("crates/{}/src/lib.rs", c.name);
    if c.manifest != manifest || c.source != source {
        return Err(format!(
            "{}: Windows provider crate paths must be {manifest} and {source}; found {:?} and {:?}",
            c.name, c.manifest, c.source
        ));
    }
    Ok(())
}

/// Read the restricted manifest as data and return its edition.
fn manifest(path: &str, c: &LockedCrate, bytes: &[u8]) -> Result<String, String> {
    let root: toml::Value =
        toml::from_str(text(path, bytes)?).map_err(|e| format!("{path}: {e}"))?;
    let root = table(&root, path, &["package", "lib", "dependencies"])?;
    let package = root
        .get("package")
        .ok_or_else(|| format!("{path}: missing [package]"))?;
    let package = table(
        package,
        &format!("{path} [package]"),
        &["name", "version", "edition", "build", "publish"],
    )?;
    let get = |key: &str| package.get(key).and_then(toml::Value::as_str);
    if get("name") != Some(c.name.as_str()) {
        return Err(format!("{path}: package name does not match {:?}", c.name));
    }
    if package.get("build").and_then(toml::Value::as_bool) != Some(false) {
        return Err(format!(
            "{path}: package.build must be false; Windows provider crate build scripts are refused"
        ));
    }
    if package
        .get("publish")
        .is_some_and(|v| v.as_bool() != Some(false))
    {
        return Err(format!("{path}: package.publish must be false"));
    }
    let version = get("version").unwrap_or("");
    let pieces: Vec<_> = version.split('.').collect();
    if pieces.len() != 3
        || pieces
            .iter()
            .any(|p| p.is_empty() || p.len() > 9 || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(format!("{path}: package.version must be major.minor.patch"));
    }
    let edition = match get("edition") {
        Some(e @ ("2018" | "2021")) => e.to_string(),
        _ => return Err(format!("{path}: package.edition must be 2018 or 2021")),
    };
    if let Some(lib) = root.get("lib") {
        let lib = table(
            lib,
            &format!("{path} [lib]"),
            &["path", "crate-type", "proc-macro"],
        )?;
        if lib
            .get("path")
            .is_some_and(|v| v.as_str() != Some("src/lib.rs"))
        {
            return Err(format!("{path}: lib.path must be src/lib.rs"));
        }
        if let Some(types) = lib.get("crate-type") {
            let rlib = types
                .as_array()
                .is_some_and(|a| a.len() == 1 && matches!(a[0].as_str(), Some("rlib" | "lib")));
            if !rlib {
                return Err(format!(
                    "{path}: only a Rust rlib is supported; procedural macros and native libraries are refused"
                ));
            }
        }
        if lib
            .get("proc-macro")
            .is_some_and(|v| v.as_bool() != Some(false))
        {
            return Err(format!("{path}: procedural macros are refused"));
        }
    }
    let mut found = BTreeSet::new();
    if let Some(deps) = root.get("dependencies") {
        let deps = deps
            .as_table()
            .ok_or_else(|| format!("{path}: [dependencies] must be a TOML table"))?;
        for (name, dep) in deps {
            valid_name(name)?;
            let local = dep
                .as_table()
                .filter(|t| t.len() == 1)
                .and_then(|t| t.get("path"))
                .and_then(toml::Value::as_str);
            let sibling = format!("../{name}");
            if local != Some(sibling.as_str()) {
                return Err(format!(
                    "{path}: dependency {name:?} must be only the local sibling {{ path = {sibling:?} }}; other paths, registry and git dependencies are refused"
                ));
            }
            if !found.insert(name.clone()) {
                return Err(format!("{path}: duplicate dependency {name:?}"));
            }
        }
    }
    let locked: BTreeSet<_> = c.dependencies.iter().cloned().collect();
    if found != locked {
        return Err(format!(
            "{path}: manifest dependencies {found:?} do not match locked dependencies {locked:?}"
        ));
    }
    Ok(edition)
}

/// The digest of a list of direct dependencies: each one's name, manifest,
/// source and transitive dependency digest, in name order.
fn dependency_digest(
    owner: &str,
    dependencies: &[String],
    crates: &BTreeMap<&str, &LockedCrate>,
) -> Result<String, String> {
    let mut sorted: Vec<&str> = dependencies.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    if sorted.windows(2).any(|w| w[0] == w[1]) {
        return Err(format!(
            "{owner}: duplicate Windows provider crate dependency"
        ));
    }
    let mut entries = Vec::new();
    for name in sorted {
        valid_name(name)?;
        let dep = crates.get(name).ok_or_else(|| {
            format!("{owner}: unknown or missing Windows provider crate dependency {name:?}")
        })?;
        entries.push((
            name,
            dep.manifest_sha256.as_str(),
            dep.source_sha256.as_str(),
            dep.dependency_sha256.as_str(),
        ));
    }
    digest_entries(owner, entries)
}

/// The locked encoding of direct dependency identities, in name order.
fn digest_entries(
    owner: &str,
    mut entries: Vec<(&str, &str, &str, &str)>,
) -> Result<String, String> {
    entries.sort_unstable_by(|a, b| a.0.cmp(b.0));
    if entries.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err(format!(
            "{owner}: duplicate Windows provider crate dependency"
        ));
    }
    let bytes = serde_json::to_vec(&("exact.windows.provider-crates.dependencies.v1", entries))
        .map_err(|e| e.to_string())?;
    Ok(sha(&bytes))
}

/// Revalidate a crate graph handed to the public compile seam, before any
/// compiler runs. `WindowsProviderCrate` has public fields, so a caller can
/// change a captured crate and recompute its digest; this check does not
/// trust that the value came from [`capture`]. For every crate, in the given
/// order, it requires:
/// - a valid crate name, package and edition, and a compiler name that is the
///   name itself or the presenter's `exact_linked_<index>_<name>`, unique;
/// - well-formed digests and a source whose SHA-256 is `source_sha256`;
/// - the same source closure restrictions as capture (no foreign interfaces,
///   native link attributes, includes, out-of-line modules, path attributes,
///   `extern crate`, assembly or compile-time environment reads);
/// - each dependency to be an earlier crate of the same package, named by its
///   alias, and the set of dependencies to reproduce `dependency_sha256`
///   from those crates' manifest, source and dependency digests.
///
/// Trust boundary: this validates an in-memory value. It is not a security
/// sandbox for trusted provider Rust, and it is not safe against a concurrent
/// writer: the output directory and the toolchain must not be changed while
/// the compile runs. A manifest digest cannot be checked here without the
/// manifest bytes; it is bound only through the dependency digests.
pub(super) fn revalidate(crates: &[WindowsProviderCrate]) -> Result<(), String> {
    let mut seen: BTreeMap<&str, &WindowsProviderCrate> = BTreeMap::new();
    for c in crates {
        let owner = format!("{} {}", c.package, c.crate_name);
        valid_name(&c.name).map_err(|e| format!("{owner}: {e}"))?;
        slug(&c.package).map_err(|e| format!("{owner}: {e}"))?;
        let linked = c
            .crate_name
            .strip_prefix("exact_linked_")
            .and_then(|rest| rest.split_once('_'))
            .is_some_and(|(index, name)| {
                !index.is_empty()
                    && index.len() <= 4
                    && index.bytes().all(|b| b.is_ascii_digit())
                    && (index == "0" || !index.starts_with('0'))
                    && name == c.name
            });
        if !(c.crate_name == c.name || linked) {
            return Err(format!(
                "{owner}: compiler name does not belong to crate {:?}",
                c.name
            ));
        }
        if seen.contains_key(c.crate_name.as_str()) {
            return Err(format!("{owner}: duplicate Windows provider crate"));
        }
        if !matches!(c.edition.as_str(), "2018" | "2021") {
            return Err(format!("{owner}: unsupported edition {:?}", c.edition));
        }
        for digest in [&c.manifest_sha256, &c.source_sha256, &c.dependency_sha256] {
            if !super::windows::is_sha256_hex(digest) {
                return Err(format!("{owner}: invalid locked SHA-256 digest"));
            }
        }
        if sha(&c.source) != c.source_sha256 {
            return Err(format!(
                "{}: captured crate source digest changed",
                c.crate_name
            ));
        }
        let source = std::str::from_utf8(&c.source)
            .map_err(|_| format!("{owner}: crate source is not UTF-8"))?;
        super::windows::crate_source_closure(&owner, source)?;
        let mut entries = Vec::new();
        for (alias, dep) in &c.dependencies {
            valid_name(alias).map_err(|e| format!("{owner}: {e}"))?;
            let d = seen
                .get(dep.as_str())
                .filter(|d| d.name == *alias && d.package == c.package);
            let Some(d) = d else {
                return Err(format!(
                    "{owner}: undeclared or changed dependency identity {alias} = {dep:?}; dependencies must be earlier crates of the same provider"
                ));
            };
            entries.push((
                alias.as_str(),
                d.manifest_sha256.as_str(),
                d.source_sha256.as_str(),
                d.dependency_sha256.as_str(),
            ));
        }
        if digest_entries(&owner, entries)? != c.dependency_sha256 {
            return Err(format!(
                "{owner}: dependencies {:?} do not reproduce the locked dependency identity",
                c.dependencies.keys().collect::<Vec<_>>()
            ));
        }
        seen.insert(c.crate_name.as_str(), c);
    }
    Ok(())
}

/// Capture and verify the optional locked crates of module directory \`root\`.
/// \`provider\` is the already captured rooted provider, when the caller has one.
pub(super) fn capture(
    app: &Path,
    id: &str,
    provider: Option<&[u8]>,
) -> Result<Option<Captured>, String> {
    let app = app.canonicalize().map_err(|e| e.to_string())?;
    let module = slug(id)?;
    let base = format!("modules/{module}/windows");
    let windows = app.join(&base);
    if !present(&windows) {
        return Ok(None);
    }
    exact_entries(
        &app,
        &base,
        ["lib.rs", LOCK, "crates"]
            .into_iter()
            .map(String::from)
            .collect(),
    )?;
    let lock_path = format!("{base}/{LOCK}");
    let lock_bytes = read(&app, &lock_path)?;
    let lock = serde_json::from_slice::<Object<Lock>>(&lock_bytes)
        .map_err(|e| format!("{lock_path}: invalid Windows provider crate lock: {e}"))?
        .0;
    if lock.format != FORMAT {
        return Err(format!("{lock_path}: unsupported format {:?}", lock.format));
    }
    if lock.package != id {
        return Err(format!(
            "{lock_path}: lock is for {:?}, not {id:?}",
            lock.package
        ));
    }
    if lock.crates.is_empty() || lock.crates.len() > MAX_CRATES || lock.dependencies.is_empty() {
        return Err(format!(
            "{lock_path}: declare between 1 and {MAX_CRATES} crates and at least one provider dependency"
        ));
    }
    let provider_path = format!("{base}/lib.rs");
    match provider {
        Some(bytes) => pin(&provider_path, &lock.provider_sha256, bytes)?,
        None => {
            let bytes = read(&app, &provider_path)?;
            pin(&provider_path, &lock.provider_sha256, &bytes)?;
        }
    }

    let mut crates = BTreeMap::new();
    for c in &lock.crates {
        valid_name(&c.name)?;
        only_path(c)?;
        if crates.insert(c.name.as_str(), c).is_some() {
            return Err(format!(
                "{lock_path}: duplicate Windows provider crate {:?}",
                c.name
            ));
        }
    }
    exact_entries(
        &app,
        &format!("{base}/crates"),
        crates.keys().map(|s| s.to_string()).collect(),
    )?;

    let mut files = BTreeMap::new();
    files.insert(lock_path.clone(), lock_bytes);

    // Depth-first deterministic order; a cycle or an unreachable crate is refused.
    fn visit<'a>(
        name: &'a str,
        crates: &BTreeMap<&'a str, &'a LockedCrate>,
        stack: &mut Vec<&'a str>,
        done: &mut BTreeSet<&'a str>,
        order: &mut Vec<&'a str>,
    ) -> Result<(), String> {
        valid_name(name)?;
        let c = crates.get(name).ok_or_else(|| {
            format!("unknown or missing Windows provider crate dependency {name:?}")
        })?;
        if let Some(start) = stack.iter().position(|n| *n == name) {
            let mut cycle = stack[start..].to_vec();
            cycle.push(name);
            return Err(format!(
                "Windows provider crate dependency cycle: {}",
                cycle.join(" -> ")
            ));
        }
        if done.contains(name) {
            return Ok(());
        }
        stack.push(name);
        let mut deps: Vec<&str> = c.dependencies.iter().map(String::as_str).collect();
        deps.sort_unstable();
        for dep in deps {
            visit(dep, crates, stack, done, order)?;
        }
        stack.pop();
        done.insert(name);
        order.push(name);
        Ok(())
    }
    let mut order = Vec::new();
    let mut done = BTreeSet::new();
    let mut roots: Vec<&str> = lock.dependencies.iter().map(String::as_str).collect();
    roots.sort_unstable();
    for root in &roots {
        visit(root, &crates, &mut Vec::new(), &mut done, &mut order)?;
    }
    if let Some(unused) = crates.keys().find(|name| !done.contains(*name)) {
        return Err(format!(
            "{lock_path}: Windows provider crate {unused:?} is not reachable from the provider"
        ));
    }

    let mut out = Vec::new();
    for name in order {
        let c = crates[name];
        let dir = format!("{base}/crates/{name}");
        exact_entries(
            &app,
            &dir,
            ["Cargo.toml", "src"]
                .into_iter()
                .map(String::from)
                .collect(),
        )?;
        exact_entries(
            &app,
            &format!("{dir}/src"),
            ["lib.rs"].into_iter().map(String::from).collect(),
        )?;
        let manifest_path = format!("{base}/{}", c.manifest);
        let source_path = format!("{base}/{}", c.source);
        let manifest_bytes = read(&app, &manifest_path)?;
        let source = read(&app, &source_path)?;
        pin(&manifest_path, &c.manifest_sha256, &manifest_bytes)?;
        pin(&source_path, &c.source_sha256, &source)?;
        let expected = dependency_digest(name, &c.dependencies, &crates)?;
        if c.dependency_sha256 != expected {
            return Err(format!(
                "{lock_path}: dependency digest of {name:?} does not match its locked dependencies"
            ));
        }
        let edition = manifest(&manifest_path, c, &manifest_bytes)?;
        super::windows::crate_source_closure(
            &format!("{id} {name}"),
            text(&source_path, &source)?,
        )?;
        out.push(WindowsProviderCrate {
            package: id.to_string(),
            name: name.to_string(),
            crate_name: name.to_string(),
            edition,
            source: source.clone(),
            manifest_sha256: c.manifest_sha256.clone(),
            source_sha256: c.source_sha256.clone(),
            dependency_sha256: c.dependency_sha256.clone(),
            dependencies: c
                .dependencies
                .iter()
                .map(|d| (d.clone(), d.clone()))
                .collect(),
        });
        files.insert(manifest_path, manifest_bytes);
        files.insert(source_path, source);
    }
    let expected = dependency_digest(id, &lock.dependencies, &crates)?;
    if lock.dependency_sha256 != expected {
        return Err(format!(
            "{lock_path}: provider dependency digest does not match its locked dependencies"
        ));
    }
    Ok(Some(Captured {
        files,
        roots: roots.into_iter().map(String::from).collect(),
        crates: out,
    }))
}

/// Additional release inputs of a module, for the existing release digest.
pub(super) fn inputs(app: &Path, root: &Path) -> Result<Vec<PathBuf>, String> {
    if !present(&root.join("windows")) {
        return Ok(Vec::new());
    }
    let module = root
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("invalid local module directory")?;
    let id = format!("local/{module}");
    let captured = capture(app, &id, None)?.ok_or("missing Windows provider crate lock")?;
    let prefix_app = root
        .parent()
        .and_then(Path::parent)
        .ok_or("invalid local module directory")?;
    Ok(captured
        .files
        .keys()
        .map(|relative| prefix_app.join(relative))
        .collect())
}
