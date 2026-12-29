//! Export a checksum-admitted Android SDK graph without altering its AAR/JAR
//! contents. The standard Android Gradle application assembler consumes this
//! closure and retains manifest, resource, shrinker, profile and JNI metadata.
use super::gradle;
use crate::Result;
use exact_module_schema::{Target, local};
use roxmltree::Document;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct Graph {
    product: PathBuf,
    dependencies: Vec<Artifact>,
}

#[derive(Deserialize)]
struct Artifact {
    module: String,
    version: String,
    file: PathBuf,
}

const METADATA_NAMESPACE: &str = "https://schema.gradle.org/dependency-verification";

#[derive(Default)]
struct Metadata {
    binaries: BTreeMap<(String, String), String>,
    manifests: BTreeSet<String>,
}

fn digest_valid(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}

fn field_valid(s: &str) -> bool {
    !s.is_empty() && !s.chars().any(char::is_control)
}

impl Metadata {
    fn parse(xml: &str) -> Result<Self> {
        let doc = Document::parse(xml).map_err(|e| format!("Gradle verification metadata: {e}"))?;
        let root = doc.root_element();
        if !root.has_tag_name((METADATA_NAMESPACE, "verification-metadata")) {
            bail!("Unexpected Gradle dependency verification metadata root");
        }
        let tagged = |n: roxmltree::Node, name: &str| n.has_tag_name((METADATA_NAMESPACE, name));
        let config = root
            .children()
            .find(|n| tagged(*n, "configuration"))
            .ok_or("Missing Gradle verification configuration")?;
        if !config
            .children()
            .any(|n| tagged(n, "verify-metadata") && n.text() == Some("true"))
            || config.descendants().any(|n| tagged(n, "trust"))
        {
            bail!("Require verified Gradle metadata; trusted-artifact exemptions are unsupported");
        }
        let components = root
            .children()
            .find(|n| tagged(*n, "components"))
            .ok_or("Missing Gradle verification components")?;
        let mut result = Self::default();
        for component in components.children().filter(|n| tagged(*n, "component")) {
            let attr = |name| {
                component
                    .attribute(name)
                    .filter(|s| field_valid(s))
                    .ok_or("Missing or invalid Gradle component identity")
            };
            let key = format!("{}:{}:{}", attr("group")?, attr("name")?, attr("version")?);
            for artifact in component.children().filter(|n| tagged(*n, "artifact")) {
                let name = artifact
                    .attribute("name")
                    .filter(|s| field_valid(s))
                    .ok_or("Missing Gradle artifact name")?;
                let hashes = artifact
                    .children()
                    .filter(|n| tagged(*n, "sha256"))
                    .filter_map(|n| n.attribute("value"))
                    .collect::<BTreeSet<_>>();
                if hashes.is_empty() {
                    continue;
                }
                if hashes.len() != 1 || !hashes.iter().all(|s| digest_valid(s)) {
                    bail!("Ambiguous or invalid SHA-256 for {key}/{name}");
                }
                let hash = hashes.first().unwrap().to_string();
                if let Some(old) = result
                    .binaries
                    .insert((key.clone(), name.into()), hash.clone())
                {
                    if old != hash {
                        bail!("Conflicting SHA-256 for {key}/{name}");
                    }
                }
                if name.ends_with(".module") || name.ends_with(".pom") {
                    result.manifests.insert(key.clone());
                }
            }
        }
        Ok(result)
    }

    fn admit(&self, key: &str, name: &str, digest: &str) -> Result<()> {
        if !self.manifests.contains(key)
            || self
                .binaries
                .get(&(key.to_owned(), name.to_owned()))
                .map(String::as_str)
                != Some(digest)
        {
            bail!("Missing verified Gradle metadata or mismatched binary SHA-256 for {key}/{name}");
        }
        Ok(())
    }
}

fn copy_digest(source: &Path, dest: &Path) -> Result<String> {
    let mut from = fs::File::open(source).map_err(|e| format!("{}: {e}", source.display()))?;
    let mut to = fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut digest = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = from.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        digest.update(&buf[..n]);
        to.write_all(&buf[..n]).map_err(|e| e.to_string())?;
    }
    Ok(format!("{:x}", digest.finalize()))
}

fn add_artifact(
    source: &Path,
    key: &str,
    metadata: Option<&Metadata>,
    dir: &Path,
    rows: &mut BTreeMap<String, (String, String)>,
) -> Result<()> {
    if !field_valid(key) {
        bail!("Invalid Gradle artifact identity");
    }
    let name = source
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Invalid artifact filename")?;
    let ext = source
        .extension()
        .and_then(|s| s.to_str())
        .filter(|s| matches!(*s, "jar" | "aar"))
        .ok_or("Require raw SDK JAR/AAR")?;
    let staging = dir.join("incoming");
    let digest = copy_digest(source, &staging)?;
    if let Some(metadata) = metadata {
        metadata.admit(key, name, &digest)?;
    }
    let row = (digest.clone(), ext.to_string());
    let target = dir.join("artifacts").join(format!("{digest}.{ext}"));
    if let Some(existing) = rows.get(key) {
        if existing != &row {
            bail!("Conflicting artifact closure for {key}");
        }
        fs::remove_file(staging).map_err(|e| e.to_string())?;
        return Ok(());
    }
    if target.exists() {
        bail!("Ambiguous shared artifact bytes under distinct identities");
    }
    fs::rename(staging, target).map_err(|e| e.to_string())?;
    rows.insert(key.to_owned(), row);
    Ok(())
}

fn export_graph(graph: Graph, metadata: &Metadata, package_id: &str, dir: &Path) -> Result<usize> {
    fs::create_dir(dir.join("artifacts")).map_err(|e| e.to_string())?;
    let mut rows = BTreeMap::new();
    for dep in graph.dependencies {
        let key = format!("{}:{}", dep.module, dep.version);
        add_artifact(&dep.file, &key, Some(metadata), dir, &mut rows)?;
    }
    // Product AAR is built from the checked local SDK source, not a Maven artifact.
    add_artifact(
        &graph.product,
        &format!("{package_id}:sdk"),
        None,
        dir,
        &mut rows,
    )?;
    let text = rows
        .iter()
        .map(|(key, (hash, ext))| format!("{key}\t{hash}\t{ext}\n"))
        .collect::<String>();
    fs::write(dir.join("artifacts.tsv"), text).map_err(|e| e.to_string())?;
    Ok(rows.len())
}

/// Resolve the existing locked Gradle SDK using Exact's existing offline strict
/// resolver. Publish only the checksum-bound raw closure into a new directory.
pub fn export_gradle_sdk(app: &Path, package_id: &str, out: &Path) -> Result<usize> {
    let slug = local::slug(package_id)?;
    let root = app.canonicalize().map_err(|e| e.to_string())?;
    local::load(&root, package_id, Target::Android)?;
    let sdk = root.join("modules").join(slug).join("android/SDK");
    let inputs = local::inputs(&root, package_id)?;
    if !inputs.iter().any(|p| p.starts_with(&sdk)) {
        bail!("Selected module has no Android SDK");
    }
    let parent = out
        .parent()
        .ok_or("Missing fresh export parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&root) || out.symlink_metadata().is_ok() {
        bail!("Gradle SDK export requires a fresh directory outside the app");
    }
    let work = tempfile::tempdir_in(&parent).map_err(|e| e.to_string())?;
    gradle::resolve(&sdk, &inputs, work.path())?;
    let metadata_path = work.path().join("SDK/gradle/verification-metadata.xml");
    let metadata = Metadata::parse(&fs::read_to_string(metadata_path).map_err(|e| e.to_string())?)?;
    let graph: Graph = serde_json::from_slice(
        &fs::read(work.path().join("graph.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let staged = work.path().join("raw");
    fs::create_dir(&staged).map_err(|e| e.to_string())?;
    let count = export_graph(graph, &metadata, package_id, &staged)?;
    let mut source = BTreeMap::new();
    for input in &inputs {
        let relative = input
            .strip_prefix(&root)
            .map_err(|_| "SDK input escaped app root")?;
        let name = relative.to_str().ok_or("SDK input path must be UTF-8")?;
        let bytes = fs::read(input).map_err(|e| e.to_string())?;
        source.insert(name, format!("{:x}", Sha256::digest(bytes)));
    }
    let receipt = serde_json::json!({
        "package": package_id,
        "artifacts": count,
        "sources": source,
        "artifact_list_sha256": format!("{:x}", Sha256::digest(
            fs::read(staged.join("artifacts.tsv")).map_err(|e| e.to_string())?)),
    });
    fs::write(
        staged.join("sdk-export.json"),
        serde_json::to_vec(&receipt).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::rename(staged, out).map_err(|e| format!("Publish SDK closure: {e}"))?;
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(hash: &str, extra: &str) -> String {
        format!(
            r#"<verification-metadata xmlns="{METADATA_NAMESPACE}"><configuration>
        <verify-metadata>true</verify-metadata>{extra}</configuration><components><component
        group="g" name="a" version="1"><artifact name="a.aar"><sha256 value="{hash}"/></artifact>
        <artifact name="a.pom"><sha256 value="{hash}"/></artifact></component></components></verification-metadata>"#
        )
    }

    #[test]
    fn strict_metadata_binds_actual_raw_artifact() {
        let tmp = tempfile::tempdir().unwrap();
        let artifact = tmp.path().join("a.aar");
        fs::write(&artifact, b"unmodified fixture artifact bytes").unwrap();
        let digest = format!("{:x}", Sha256::digest(fs::read(&artifact).unwrap()));
        let metadata = Metadata::parse(&fixture(&digest, "")).unwrap();
        metadata.admit("g:a:1", "a.aar", &digest).unwrap();
        assert!(metadata.admit("g:a:1", "a.aar", &"0".repeat(64)).is_err());
        assert!(metadata.admit("g:b:1", "a.aar", &digest).is_err());
        assert!(
            Metadata::parse(&fixture(
                &digest,
                "<trusted-artifacts><trust group=\"g\"/></trusted-artifacts>"
            ))
            .is_err()
        );
        let dir = tmp.path().join("out");
        fs::create_dir_all(dir.join("artifacts")).unwrap();
        let mut rows = BTreeMap::new();
        add_artifact(&artifact, "g:a:1", Some(&metadata), &dir, &mut rows).unwrap();
        add_artifact(&artifact, "g:a:1", Some(&metadata), &dir, &mut rows).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(
            fs::read(dir.join(format!("artifacts/{digest}.aar"))).unwrap(),
            fs::read(&artifact).unwrap()
        );
        fs::write(&artifact, b"tampered").unwrap();
        assert!(add_artifact(&artifact, "g:a:1", Some(&metadata), &dir, &mut rows).is_err());
    }
}
