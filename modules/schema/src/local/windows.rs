//! Typed native view admission for local Windows providers.
//!
//! A Windows provider is one rooted `windows/lib.rs`, selected, digested and
//! bound to the release exactly like the Linux provider. The Windows host only
//! projects typed views, so a module that also needs operations, streams,
//! published values, grants, view commands or structured payloads stays refused.
use super::*;

fn scalar(ty: &TypeRef) -> bool {
    match ty {
        TypeRef::Bool | TypeRef::Int { .. } | TypeRef::Float { .. } | TypeRef::String { .. } => {
            true
        }
        TypeRef::Option { inner } => !matches!(**inner, TypeRef::Option { .. }) && scalar(inner),
        _ => false,
    }
}

/// The format of the provider package identity a Windows presenter build
/// embeds. `exact_windows_views::PACKAGE_FORMAT` must equal it; a package
/// generated for another binding format is refused before any window opens.
pub const WINDOWS_PACKAGE_FORMAT: &str = "exact.windows.provider-package.v1";

/// Whether a digest is spelled exactly as this package records one: 64
/// lowercase hexadecimal digits (a SHA-256).
pub fn is_sha256_hex(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The provider package identity a Windows presenter build embeds as
/// `MANIFEST` and `exact_windows_views::admit_artifact` decodes. The fields are
/// declared in key order, so the encoding is the canonical sorted JSON object.
/// Decoding is strict: the manifest and each provider record must be a JSON
/// object (a derived struct decoder alone would also take a positional array
/// such as `[implementation, package, schema, source_sha256, views]`), and an
/// unknown or repeated key, a missing key or an element of the wrong type (a
/// view tag that is not a string) is refused.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct WindowsPackageManifest {
    pub app: String,
    pub format: String,
    pub plan_sha256: String,
    pub providers: Vec<WindowsProviderRecord>,
    pub release_sha256: String,
    pub target: String,
}

/// The build provenance of one compiled provider: its package, schema digest,
/// release implementation digest, the SHA-256 of the exact source bytes the
/// build captured and compiled, and its view tags in binding order.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(remote = "Self", deny_unknown_fields)]
pub struct WindowsProviderRecord {
    pub implementation: String,
    pub package: String,
    pub schema: String,
    pub source_sha256: String,
    pub views: Vec<String>,
}

/// The serde impls of a package identity type: encoding is the derived one;
/// decoding accepts only a JSON object and hands its entries straight to the
/// derived (`remote = "Self"`) typed decoder, which still refuses an unknown,
/// repeated, missing or mistyped field. A sequence (the positional form the
/// derived decoder would otherwise accept) is refused before any field.
macro_rules! identity_object {
    ($ty:ident, $what:literal) => {
        impl serde::Serialize for $ty {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                $ty::serialize(self, serializer)
            }
        }

        impl<'de> serde::Deserialize<'de> for $ty {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct Object;
                impl<'de> serde::de::Visitor<'de> for Object {
                    type Value = $ty;
                    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                        f.write_str($what)
                    }
                    fn visit_map<A: serde::de::MapAccess<'de>>(
                        self,
                        map: A,
                    ) -> Result<$ty, A::Error> {
                        $ty::deserialize(serde::de::value::MapAccessDeserializer::new(map))
                    }
                }
                deserializer.deserialize_map(Object)
            }
        }
    };
}

identity_object!(WindowsPackageManifest, "a Windows package manifest object");
identity_object!(WindowsProviderRecord, "a Windows provider record object");

impl WindowsPackageManifest {
    /// Decode a manifest strictly (see the type). Digest syntax and equality
    /// are checked by the caller against what it actually holds.
    pub fn decode(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| e.to_string())
    }

    pub fn encode(&self) -> String {
        serde_json::to_string(self).expect("a Windows package manifest encodes")
    }
}

/// One lexical token of a provider source, as far as the closure check needs.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Ident { name: String, raw: bool },
    Punct(char),
    Open(char),
    Close(char),
    Literal,
    Lifetime,
}

/// A conservative Rust lexer for the closure check: comments (with nesting),
/// string, raw string, byte, C-string and character literals, lifetimes, raw
/// identifiers, numbers, punctuation and balanced delimiters. Anything it does
/// not recognise is an error, so the check fails closed instead of guessing;
/// outside comments and literals only ASCII is accepted.
fn lex(source: &str) -> Result<Vec<Token>, &'static str> {
    let s: Vec<char> = source.chars().collect();
    let at = |k: usize| s.get(k).copied();
    let ident_start = |c: Option<char>| c.is_some_and(|c| c == '_' || c.is_ascii_alphabetic());
    let ident_char = |c: Option<char>| c.is_some_and(|c| c == '_' || c.is_ascii_alphanumeric());
    // The index after a quoted body that started at i (just past the quote).
    let quoted = |mut i: usize, quote: char| -> Result<usize, &'static str> {
        loop {
            match at(i) {
                None => return Err("an unterminated literal"),
                Some('\\') => i += 2,
                Some(c) if c == quote => return Ok(i + 1),
                Some(_) => i += 1,
            }
        }
    };
    let suffix = |mut i: usize| {
        while ident_char(at(i)) {
            i += 1;
        }
        i
    };
    let mut out = Vec::new();
    let mut open = Vec::new();
    let mut i = 0;
    while let Some(c) = at(i) {
        if c.is_whitespace() {
            i += 1;
        } else if c == '/' && at(i + 1) == Some('/') {
            while at(i).is_some_and(|c| c != '\n') {
                i += 1;
            }
        } else if c == '/' && at(i + 1) == Some('*') {
            let mut depth = 0usize;
            loop {
                match (at(i), at(i + 1)) {
                    (Some('/'), Some('*')) => {
                        depth += 1;
                        i += 2;
                    }
                    (Some('*'), Some('/')) => {
                        depth -= 1;
                        i += 2;
                        if depth == 0 {
                            break;
                        }
                    }
                    (Some(_), _) => i += 1,
                    (None, _) => return Err("an unterminated block comment"),
                }
            }
        } else if c == '"' {
            i = suffix(quoted(i + 1, '"')?);
            out.push(Token::Literal);
        } else if c == '\'' {
            if at(i + 1) == Some('\\') {
                i = suffix(quoted(i + 1, '\'')?);
                out.push(Token::Literal);
            } else if at(i + 1).is_some_and(|c| c != '\'') && at(i + 2) == Some('\'') {
                i = suffix(i + 3);
                out.push(Token::Literal);
            } else if ident_start(at(i + 1)) {
                i = suffix(i + 1);
                out.push(Token::Lifetime);
            } else {
                return Err("an unrecognised character literal");
            }
        } else if c.is_ascii_digit() {
            i += 1;
            loop {
                match at(i) {
                    Some(c) if c == '_' || c.is_ascii_alphanumeric() => i += 1,
                    Some('.') if at(i + 1).is_some_and(|c| c.is_ascii_digit()) => i += 1,
                    Some('+' | '-') if matches!(at(i - 1), Some('e' | 'E')) => i += 1,
                    _ => break,
                }
            }
            out.push(Token::Literal);
        } else if ident_start(Some(c)) {
            let start = i;
            i = suffix(i);
            let word: String = s[start..i].iter().collect();
            match (word.as_str(), at(i)) {
                ("r", Some('#')) if ident_start(at(i + 1)) => {
                    let start = i + 1;
                    i = suffix(start);
                    let name = s[start..i].iter().collect();
                    out.push(Token::Ident { name, raw: true });
                }
                ("r" | "br" | "cr", Some('"' | '#')) => {
                    let mut hashes = 0;
                    while at(i) == Some('#') {
                        hashes += 1;
                        i += 1;
                    }
                    if at(i) != Some('"') {
                        return Err("an unrecognised raw literal");
                    }
                    i += 1;
                    loop {
                        match at(i) {
                            None => return Err("an unterminated literal"),
                            Some('"') if (1..=hashes).all(|k| at(i + k) == Some('#')) => {
                                i += 1 + hashes;
                                break;
                            }
                            Some(_) => i += 1,
                        }
                    }
                    i = suffix(i);
                    out.push(Token::Literal);
                }
                ("b" | "c", Some('"')) => {
                    i = suffix(quoted(i + 1, '"')?);
                    out.push(Token::Literal);
                }
                ("b", Some('\'')) => {
                    i = suffix(quoted(i + 1, '\'')?);
                    out.push(Token::Literal);
                }
                (_, Some('"' | '\'' | '#')) => return Err("a reserved literal prefix"),
                _ => out.push(Token::Ident {
                    name: word,
                    raw: false,
                }),
            }
        } else if !c.is_ascii() {
            return Err("a non-ASCII character outside comments and literals");
        } else {
            i += 1;
            match c {
                '(' | '[' | '{' => {
                    open.push(c);
                    out.push(Token::Open(c));
                }
                ')' | ']' | '}' => {
                    let want = match c {
                        ')' => '(',
                        ']' => '[',
                        _ => '{',
                    };
                    if open.pop() != Some(want) {
                        return Err("unbalanced delimiters");
                    }
                    out.push(Token::Close(c));
                }
                c if c.is_ascii_punctuation() => out.push(Token::Punct(c)),
                _ => return Err("an unexpected character"),
            }
        }
    }
    if !open.is_empty() {
        return Err("unbalanced delimiters");
    }
    Ok(out)
}

/// Refuse a provider source that names code outside its own digested, rooted
/// `windows/lib.rs`: an out-of-line module, a `#[path]` attribute (also inside
/// `cfg_attr`), any `include!`-family name (also aliased or raw), or an
/// `extern crate`. The source is spliced into the presenter as one inline
/// module, so everything it compiles is the file the release digested; anything
/// else it uses must be a crate the presenter binary itself links, which the
/// compiler checks.
///
/// The check reads real Rust tokens (`lex`): comments are skipped with nesting,
/// and literal contents are data, so neither a quoted `//` or `/*` nor prose can
/// hide or trip a check. It is conservative: a token it cannot classify, a
/// `mod` not followed by a name and an inline body, unbalanced delimiters (which
/// could escape the inline module) or non-ASCII code are refused. This bounds
/// which files the build compiles; it is not a sandbox for the trusted Rust.
pub fn windows_source_closure(id: &str, source: &str) -> Result<(), String> {
    let refuse = |what: &str| {
        Err(format!(
            "{id} windows/lib.rs cannot use {what}; a Windows provider is one rooted source file"
        ))
    };
    let tokens = match lex(source) {
        Ok(tokens) => tokens,
        Err(why) => {
            return Err(format!(
                "{id} windows/lib.rs cannot be checked ({why}); a Windows provider is one rooted source file"
            ))
        }
    };
    let word = |k: usize| match tokens.get(k) {
        Some(Token::Ident { name, raw: false }) => Some(name.as_str()),
        _ => None,
    };
    for (k, token) in tokens.iter().enumerate() {
        match token {
            Token::Ident { name, .. }
                if matches!(name.as_str(), "include" | "include_str" | "include_bytes") =>
            {
                return refuse(&format!("{name}!"));
            }
            Token::Ident { raw: false, name } if name == "extern" => {
                if word(k + 1) == Some("crate") || tokens.get(k + 1) == Some(&Token::Punct('$')) {
                    return refuse("extern crate");
                }
            }
            // `mod name;` loads another file; only inline `mod name { .. }` is allowed.
            Token::Ident { raw: false, name } if name == "mod" => {
                let named = matches!(tokens.get(k + 1), Some(Token::Ident { .. }));
                if !named || tokens.get(k + 2) != Some(&Token::Open('{')) {
                    return refuse("an out-of-line module");
                }
            }
            Token::Punct('#') => {
                let inner = tokens.get(k + 1) == Some(&Token::Punct('!'));
                let body = k + 1 + usize::from(inner);
                if tokens.get(body) != Some(&Token::Open('[')) {
                    continue;
                }
                let mut depth = 0usize;
                for t in &tokens[body..] {
                    match t {
                        Token::Open(_) => depth += 1,
                        Token::Close(_) => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        Token::Ident { name, .. } if name == "path" => {
                            return refuse(if inner { "#![path]" } else { "#[path]" });
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Additional closure rules for a separately compiled provider crate: no
/// foreign interfaces, native link attributes, assembly, procedural macros or
/// compile-time environment reads. Like the provider check, this bounds the
/// compiler inputs; it is not a sandbox.
pub(super) fn crate_source_closure(id: &str, source: &str) -> Result<(), String> {
    windows_source_closure(id, source)
        .map_err(|e| format!("{id}: local Windows provider crate: {e}"))?;
    let tokens = lex(source).map_err(|e| format!("{id}: {e}"))?;
    for token in &tokens {
        if let Token::Ident { name, .. } = token {
            if matches!(
                name.as_str(),
                "extern"
                    | "asm"
                    | "global_asm"
                    | "naked_asm"
                    | "env"
                    | "option_env"
                    | "link"
                    | "link_name"
                    | "link_section"
                    | "link_ordinal"
                    | "link_args"
                    | "no_mangle"
                    | "export_name"
                    | "proc_macro"
                    | "proc_macro_derive"
                    | "proc_macro_attribute"
                    | "no_core"
                    | "crate_type"
                    | "macro_export"
                    | "feature"
            ) {
                return Err(format!(
                    "{id}: local Windows provider crate cannot use {name}"
                ));
            }
            if name.starts_with("exact_linked_") {
                return Err(format!(
                    "{id}: local Windows provider crate cannot name generated crate {name}"
                ));
            }
        }
    }
    Ok(())
}

/// The contained path of a package's one rooted Windows provider: each step
/// from the canonical app root is a real directory or regular file (no
/// symbolic link), and the file resolves inside the app.
///
/// Trust boundary: this is a path check made before the capture reads the
/// path (`fs::read` follows links); it is not bound to the descriptor that is
/// read. A process that can rewrite the app tree while the build runs could
/// swap a step for a symbolic link between the check and the read. What it
/// cannot do is make the build compile or record bytes the release did not
/// digest: the captured bytes must reproduce the release implementation
/// digest, the release is inspected again afterwards, and `admit_artifact`
/// checks only the embedded identity, never the file system. The app tree is
/// the author's build input (as trusted as editing `windows/lib.rs` itself),
/// not a sandbox boundary.
fn provider_source(app: &Path, id: &str) -> Result<PathBuf, String> {
    let app = app.canonicalize().map_err(|e| e.to_string())?;
    let file = child(
        &child(&child(&child(&app, "modules")?, slug(id)?)?, "windows")?,
        "lib.rs",
    )?;
    let real = file.canonicalize().map_err(|e| e.to_string())?;
    if !file.is_file() || real != file || !real.starts_with(&app) {
        return Err(format!(
            "{id} windows/lib.rs must be a regular file inside the app"
        ));
    }
    Ok(file)
}

/// The Rust source a Windows presenter build includes: one module per local
/// package the plan uses, holding the generated `api` and the rooted
/// `windows/lib.rs` as its `implementation`, plus the release they were bound
/// against. Each provider's bytes are captured once (`fs::read`); the spliced
/// `implementation` and `SOURCE_SHA256` are that capture, and the release's
/// implementation digest is recomputed from it, so bytes that differ from the
/// ones the release digested (an edit between reads, even one reverted before
/// the release is inspected again) are refused. The release is inspected again
/// after the providers are read, so other edits during the build are refused too.
///
/// The bindings name only the shared `exact_windows_views` crate, so the same
/// source links into either Windows presenter (`exact-windows-form` or the
/// general `exact-windows` host). It also carries the package identity:
/// `PLAN_SHA256` (the encoded plan the package was generated for) and
/// `MANIFEST` ([`WindowsPackageManifest`]), which
/// `exact_windows_views::admit_artifact` checks against the plan bytes and the
/// compiled bindings before any window opens.
pub fn windows_presenter(app: &Path, plan: &exact_plan::Plan) -> Result<String, String> {
    windows_presenter_capturing(app, plan, &mut |path| fs::read(path))
}

/// A generated presenter and the verified crates the canonical provider
/// package must compile and link with it.
#[derive(Debug, Clone)]
pub struct LinkedWindowsPresenter {
    pub source: String,
    pub crates: Vec<super::windows_crates::WindowsProviderCrate>,
}

/// Generate the presenter of the canonical provider package,
/// including any locked local Rust crates its providers declare.
pub fn windows_presenter_linked(
    app: &Path,
    plan: &exact_plan::Plan,
) -> Result<LinkedWindowsPresenter, String> {
    generate_presenter(app, plan, &mut |path| fs::read(path), true)
}

/// [`windows_presenter`] with an explicit capture of each provider's bytes
/// (given its contained path). Whatever the capture returns is what the
/// package compiles and records, and it must be what the release digested.
///
/// The single-file presenter. A provider that declares locked local crates is
/// refused here, because this presenter cannot link them; use
/// windows_presenter_linked with a package that compiles those crates.
pub fn windows_presenter_capturing(
    app: &Path,
    plan: &exact_plan::Plan,
    capture: &mut dyn FnMut(&Path) -> std::io::Result<Vec<u8>>,
) -> Result<String, String> {
    generate_presenter(app, plan, capture, false).map(|p| p.source)
}

fn generate_presenter(
    app: &Path,
    plan: &exact_plan::Plan,
    capture: &mut dyn FnMut(&Path) -> std::io::Result<Vec<u8>>,
    link_crates: bool,
) -> Result<LinkedWindowsPresenter, String> {
    use std::fmt::Write as _;
    let release = inspect(app, plan, Target::Windows)?;
    if !release.protocol_routes.is_empty() || !release.grants.is_empty() {
        return Err("Windows providers take no grants or protocol routes".into());
    }
    let mut modules = String::new();
    let mut bindings = String::new();
    let mut providers = Vec::new();
    let mut all_crates = Vec::new();
    for (index, (id, implementation)) in release.implementations.iter().enumerate() {
        let schema = load(app, id, Target::Windows)?;
        let api = crate::codegen::generate_windows(&schema)?;
        let path = provider_source(app, id)?;
        let bytes = capture(&path).map_err(|e| format!("{id}: {e}"))?;
        let source =
            String::from_utf8(bytes).map_err(|_| format!("{id} windows/lib.rs is not UTF-8"))?;
        windows_source_closure(id, &source)?;
        let linked = super::windows_crates::capture(app, id, Some(source.as_bytes()))?;
        let mut aliases = String::new();
        let mut extra = BTreeMap::new();
        if let Some(linked) = linked {
            if !link_crates {
                return Err(format!(
                    "{id} declares locked local Windows provider crates; only the canonical exact-windows-app provider package links them"
                ));
            }
            for token in lex(&source).map_err(|e| format!("{id}: {e}"))? {
                if let Token::Ident { name, .. } = token {
                    if name.starts_with("exact_linked_") {
                        return Err(format!(
                            "{id} windows/lib.rs cannot name generated crate {name}"
                        ));
                    }
                }
            }
            let unique = |name: &str| format!("exact_linked_{index}_{name}");
            for name in &linked.roots {
                writeln!(aliases, "extern crate {} as {name};", unique(name)).unwrap();
            }
            for mut c in linked.crates {
                c.crate_name = unique(&c.name);
                for dep in c.dependencies.values_mut() {
                    *dep = unique(dep);
                }
                all_crates.push(c);
            }
            extra = linked.files;
        }
        if release::windows_implementation(app, id, source.as_bytes(), &extra)? != *implementation {
            return Err(format!(
                "{id} windows/lib.rs changed during the build: the captured bytes are not the ones the release digested"
            ));
        }
        let source_sha256 = crate::digest::sha256_hex(source.as_bytes());
        let digest =
            crate::digest::target_schema_digest(&schema, "default", "core", Target::Windows)?;
        let views: Vec<String> = schema.views.iter().map(|v| view_tag(id, &v.name)).collect();
        providers.push(WindowsProviderRecord {
            implementation: implementation.clone(),
            package: id.clone(),
            schema: digest,
            source_sha256: source_sha256.clone(),
            views,
        });
        writeln!(
            modules,
            "mod provider{index} {{\npub mod api {{\n{api}\n}}\nmod implementation {{\n{source}\n{aliases}}}\n/// The SHA-256 of the exact source bytes compiled as `implementation`.\npub const SOURCE_SHA256: &str = {source_sha256:?};\n}}"
        )
        .unwrap();
        writeln!(
            bindings,
            "exact_windows_views::Bindings {{ package: provider{index}::api::PACKAGE, schema: provider{index}::api::SCHEMA, implementation: {implementation:?}, source_sha256: provider{index}::SOURCE_SHA256, views: provider{index}::api::VIEWS }},"
        )
        .unwrap();
    }
    if inspect(app, plan, Target::Windows)? != release {
        return Err("Windows provider inputs changed during the build".into());
    }
    let app_id = release.surface.artifact_id.clone();
    let release = serde_json::to_string(&release).map_err(|e| e.to_string())?;
    let plan_sha256 = crate::digest::sha256_hex(&plan.encode());
    let manifest = WindowsPackageManifest {
        app: app_id,
        format: WINDOWS_PACKAGE_FORMAT.into(),
        plan_sha256: plan_sha256.clone(),
        providers,
        release_sha256: crate::digest::sha256_hex(release.as_bytes()),
        target: "windows".into(),
    }
    .encode();
    let source = format!(
        "#[allow(clippy::all, dead_code)]\npub mod providers {{\n{modules}\nconst RELEASE: &str = {release:?};\n/// The SHA-256 of the encoded plan this package was generated for.\npub const PLAN_SHA256: &str = {plan_sha256:?};\n/// The package identity `exact_windows_views::admit_artifact` checks.\npub const MANIFEST: &str = {manifest:?};\nstatic BINDINGS: &[exact_windows_views::Bindings] = &[\n{bindings}];\npub fn package() -> Option<exact_windows_views::Package> {{\n    Some(exact_windows_views::Package {{ release: RELEASE, bindings: BINDINGS }})\n}}\n}}\n"
    );
    Ok(LinkedWindowsPresenter {
        source,
        crates: all_crates,
    })
}

/// Refuse a local module the Windows host cannot project as a typed native view.
pub fn windows_view(schema: &ModuleSchema) -> Result<(), String> {
    let id = &schema.package_id;
    let refuse = |what: &str| {
        Err(format!(
            "{id} cannot use {what} on Windows; Windows local providers export typed views only"
        ))
    };
    let [slice] = schema.slices.as_slice() else {
        return Err(format!("{id} requires a single local slice"));
    };
    if !slice.grants.is_empty() {
        return refuse("grants");
    }
    if !schema.operations.is_empty() {
        return refuse("operations");
    }
    if !schema.streams.is_empty() {
        return refuse("streams");
    }
    if !schema.published_values.is_empty() {
        return refuse("published values");
    }
    if !schema.activation_roots.is_empty() || !schema.coordinators.is_empty() {
        return refuse("activation roots or coordinators");
    }
    if schema.views.is_empty() {
        return Err(format!("{id} exports no view for its Windows provider"));
    }
    for view in &schema.views {
        let name = &view.name;
        if !view.grants.is_empty() {
            return refuse(&format!("grants in view {name}"));
        }
        if !view.commands.is_empty() {
            return refuse(&format!("commands in view {name}"));
        }
        if let Some(prop) = view.props.iter().find(|p| !scalar(&p.ty)) {
            return Err(format!(
                "{id} view {name} property {} must be a boolean, int, float or string on Windows",
                prop.name
            ));
        }
        if let Some(event) = view
            .events
            .iter()
            .find(|e| e.payload != TypeRef::Unit && !scalar(&e.payload))
        {
            return Err(format!(
                "{id} view {name} event {} must carry no payload or one boolean, int, float or string on Windows",
                event.name
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(source: &str) -> Result<(), String> {
        windows_source_closure("local/t", source)
    }

    fn refused(source: &str, what: &str) {
        assert_eq!(
            check(source).unwrap_err(),
            format!("local/t windows/lib.rs cannot use {what}; a Windows provider is one rooted source file"),
            "{source}"
        );
    }

    #[test]
    fn windows_closure_reads_rust_tokens_not_text() {
        for (source, what) in [
            ("const U: &str = \"a//b\"; include!(\"x.rs\");", "include!"),
            (
                "const U: &str = \"/*\"; mod m; const V: &str = \"*/\";",
                "an out-of-line module",
            ),
            ("/* a /* b */ c */ include_bytes!(\"x\");", "include_bytes!"),
            ("const C: char = '\"'; mod m;", "an out-of-line module"),
            ("const C: u8 = b'\\''; mod m;", "an out-of-line module"),
            ("const S: &str = r#\"\"#; mod m;", "an out-of-line module"),
            ("fn f() {}mod m;", "an out-of-line module"),
            ("pub(crate)mod m;", "an out-of-line module"),
            ("mod r#m;", "an out-of-line module"),
            ("mod\r\n\tm\u{2028};", "an out-of-line module"),
            ("mod m {} mod n;", "an out-of-line module"),
            ("r#include!(\"x\");", "include!"),
            ("use std::include_str as s;", "include_str!"),
            ("#[cfg_attr(all(), path = \"x\")] mod m {}", "#[path]"),
            ("#![cfg_attr(all(), path = \"x\")]", "#![path]"),
            ("extern crate core;", "extern crate"),
            (
                "macro_rules! e { ($c:ident) => { extern $c core; }; }",
                "extern crate",
            ),
        ] {
            refused(source, what);
        }
        for source in [
            "// include!(\"x\") mod m;\n",
            "/* a /* b */ include!(\"x\"); mod m; */",
            "/** doc /* nested */ */ fn f() {}",
            "const S: &str = \"include!(\\\"x\\\") mod m; #[path] /* //\";",
            "const R: &str = r##\"\"# mod m; \"##;",
            "const B: &[u8] = br#\"extern crate z;\"#;",
            "fn f<'a>(s: &'a str) -> &'a str { let _c = 'x'; let _e = '\\n'; s }",
            "mod r#m { mod n {} }",
            "#[path_like] #[allow(unused)] fn path() {}",
            "const X: f64 = 1.0e-3 + 2_0.5;",
            "extern \"C\" { fn f(); }",
        ] {
            check(source).unwrap_or_else(|e| panic!("{source}: {e}"));
        }
        for source in [
            "}",
            "(]",
            "/* /* */",
            "\"x",
            "r#\"x\"",
            "k#x",
            "fn \u{e9}() {}",
            "'",
        ] {
            let e = check(source).unwrap_err();
            assert!(e.contains("cannot be checked ("), "{source}: {e}");
        }
    }

    #[test]
    fn windows_digests_are_exact_lowercase_sha256() {
        let good = crate::digest::sha256_hex(b"x");
        assert!(is_sha256_hex(&good));
        for bad in [
            &good[1..],
            &format!("{good}0"),
            &good.to_uppercase(),
            &format!(" {}", &good[1..]),
            "",
        ] {
            assert!(!is_sha256_hex(bad), "{bad}");
        }
    }
    #[test]
    fn windows_identity_records_decode_only_from_json_objects() {
        use serde_json::json;
        let d = |c: char| c.to_string().repeat(64);
        let tag = "local-s5-check-check-box";
        let record = WindowsProviderRecord {
            implementation: d('a'),
            package: "local/check".into(),
            schema: d('b'),
            source_sha256: d('c'),
            views: vec![tag.into()],
        };
        let manifest = WindowsPackageManifest {
            app: "example.check".into(),
            format: WINDOWS_PACKAGE_FORMAT.into(),
            plan_sha256: d('d'),
            providers: vec![record.clone()],
            release_sha256: d('e'),
            target: "windows".into(),
        };
        // Positive: the canonical sorted object round-trips; the same object
        // with its keys in another order decodes to the same identity.
        let text = manifest.encode();
        assert!(
            text.starts_with("{\"app\":\"example.check\",\"format\":"),
            "{text}"
        );
        assert!(
            text.contains("\"providers\":[{\"implementation\":"),
            "{text}"
        );
        assert_eq!(WindowsPackageManifest::decode(&text).unwrap(), manifest);
        let reordered = text.replace(
            &format!(
                "{{\"implementation\":\"{}\",\"package\":\"local/check\",",
                d('a')
            ),
            &format!(
                "{{\"package\":\"local/check\",\"implementation\":\"{}\",",
                d('a')
            ),
        );
        assert_ne!(reordered, text);
        assert_eq!(
            WindowsPackageManifest::decode(&reordered).unwrap(),
            manifest
        );
        // The positional form with otherwise valid values: the derived decoder
        // alone takes it (the gap), the identity decoder refuses it.
        let positional = json!([d('a'), "local/check", d('b'), d('c'), [tag]]);
        assert_eq!(
            WindowsProviderRecord::deserialize(&positional).unwrap(),
            record
        );
        assert!(<WindowsProviderRecord as serde::Deserialize>::deserialize(&positional).is_err());
        let mut v: Value = serde_json::from_str(&text).unwrap();
        v["providers"][0] = positional;
        let e = WindowsPackageManifest::decode(&v.to_string()).unwrap_err();
        assert!(
            e.contains("expected a Windows provider record object"),
            "{e}"
        );
        let whole = json!([
            "example.check",
            WINDOWS_PACKAGE_FORMAT,
            d('d'),
            [json!(record)],
            d('e'),
            "windows"
        ]);
        assert!(WindowsPackageManifest::deserialize(&whole).is_ok());
        let e = WindowsPackageManifest::decode(&whole.to_string()).unwrap_err();
        assert!(
            e.contains("expected a Windows package manifest object"),
            "{e}"
        );
        // Other shapes are refused too.
        for shape in [
            json!(null),
            json!(d('a')),
            json!(7),
            json!([]),
            json!([[d('a')]]),
        ] {
            let mut v: Value = serde_json::from_str(&text).unwrap();
            v["providers"][0] = shape.clone();
            assert!(
                WindowsPackageManifest::decode(&v.to_string()).is_err(),
                "{shape}"
            );
        }
        // Still strict inside the object: unknown, missing, repeated, mistyped.
        let edit = |f: &dyn Fn(&mut serde_json::Map<String, Value>)| {
            let mut v: Value = serde_json::from_str(&text).unwrap();
            f(v["providers"][0].as_object_mut().unwrap());
            WindowsPackageManifest::decode(&v.to_string())
        };
        let e = edit(&|r| {
            r.insert("extra".into(), json!("x"));
        })
        .unwrap_err();
        assert!(e.contains("unknown field `extra`"), "{e}");
        let e = edit(&|r| {
            r.remove("source_sha256");
        })
        .unwrap_err();
        assert!(e.contains("missing field `source_sha256`"), "{e}");
        let e = edit(&|r| {
            r.insert("views".into(), json!([tag, 1]));
        })
        .unwrap_err();
        assert!(e.contains("invalid type"), "{e}");
        let once = format!("\"source_sha256\":\"{}\"", d('c'));
        assert_eq!(text.matches(&once).count(), 1);
        let twice = text.replace(&once, &format!("\"source_sha256\":\"{}\",{once}", d('f')));
        let e = WindowsPackageManifest::decode(&twice).unwrap_err();
        assert!(e.contains("duplicate field `source_sha256`"), "{e}");
        let twice = text.replace(
            "\"target\":\"windows\"",
            "\"target\":\"windows\",\"target\":\"windows\"",
        );
        let e = WindowsPackageManifest::decode(&twice).unwrap_err();
        assert!(e.contains("duplicate field `target`"), "{e}");
    }
}
