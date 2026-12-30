//! Exact Wear stock-host identity; source-only export and actual AGP package share
//! one manifest, ABI, Plan, provider/resource binding and admitted SDK closure.
use crate::{AndroidAbi, Result, TARGET_SDK};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::{BTreeMap, BTreeSet}, fs, path::Path};

pub(crate) const STOCK_FACTORY: &str = "exact.wear.material3.ExactWearStockRendererFactoryImpl";
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct HostIdentity {
    pub format: u32,
    pub contract_app_id: String,
    pub application_id: String,
    pub abi: String,
    pub min_sdk: u32,
    pub target_sdk: u32,
    pub wear: bool,
    pub manifest_sha256: String,
    pub plan_sha256: String,
    pub modules_sha256: String,
    pub resources_sha256: String,
    pub sdk_closure_sha256: String,
    pub sdk_native_sha256: String,
    pub stock_factory: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StockSdk {
    format: u32,
    capability: String,
    factory: String,
    sdk_artifact_sha256: String,
    closure_sha256: String,
}
pub(crate) struct BoundHost {
    pub identity: HostIdentity,
    pub abi: AndroidAbi,
    pub assets: BTreeMap<String, Vec<u8>>,
    pub native: Vec<u8>,
    pub sdk_native: BTreeMap<String, String>,
}

pub(crate) fn digest(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }
fn valid_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn safe_path(value: &str) -> bool {
    !value.is_empty() && value.split('/').all(|part| {
        !part.is_empty() && part != "." && part != ".."
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    })
}
fn package_id(value: &str) -> bool {
    value.contains('.') && value.split('.').all(|part| {
        part.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    })
}
fn file(root: &Path, name: &str) -> Result<Vec<u8>> {
    if !safe_path(name) { return Err(format!("invalid host member {name}")); }
    let mut path = root.to_path_buf();
    let parts: Vec<_> = name.split('/').collect();
    for (i, part) in parts.iter().enumerate() {
        path.push(part);
        let kind = fs::symlink_metadata(&path).map_err(|e| format!("{name}: {e}"))?.file_type();
        if (i + 1 == parts.len() && !kind.is_file()) || (i + 1 < parts.len() && !kind.is_dir()) {
            return Err(format!("non-regular host member {name}"));
        }
    }
    fs::read(&path).map_err(|e| format!("{name}: {e}"))
}
fn all_files(root: &Path, dir: &Path, out: &mut BTreeSet<String>) -> Result<()> {
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        let path = entry.path();
        if kind.is_dir() { all_files(root, &path, out)?; }
        else if kind.is_file() {
            let name = path.strip_prefix(root).map_err(|e| e.to_string())?
                .to_str().ok_or("non-UTF8 host path")?.replace('\\', "/");
            if !safe_path(&name) || !out.insert(name) { return Err("invalid host tree".into()); }
        } else { return Err("non-regular host output or symlink refused".into()); }
    }
    Ok(())
}
fn receipt(root: &Path) -> Result<BTreeMap<String, String>> {
    if !fs::symlink_metadata(root).map_err(|e| e.to_string())?.file_type().is_dir() {
        return Err("host export must be a real directory".into());
    }
    let rows = String::from_utf8(file(root, "sha256.txt")?).map_err(|e| e.to_string())?;
    let mut expected = BTreeMap::new();
    for row in rows.lines() {
        let (sha, path) = row.split_once("  ./").ok_or("invalid host checksum row")?;
        if !valid_digest(sha) || !safe_path(path) || path == "sha256.txt"
            || expected.insert(path.to_owned(), sha.to_owned()).is_some() {
            return Err("invalid or duplicate host checksum row".into());
        }
        if digest(&file(root, path)?) != sha { return Err(format!("stale host checksum {path}")); }
    }
    let mut actual = BTreeSet::new();
    all_files(root, root, &mut actual)?;
    actual.remove("sha256.txt");
    if actual != expected.keys().cloned().collect() { return Err("host export closure differs from receipt".into()); }
    Ok(expected)
}
fn sdk_closure(bytes: &[u8]) -> Result<()> {
    let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
    let mut names = BTreeSet::new();
    let mut artifacts = BTreeSet::new();
    for line in text.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        if fields.len() != 3 || fields[0].is_empty() || !valid_digest(fields[1])
            || !matches!(fields[2], "jar" | "aar") || !names.insert(fields[0])
            || !artifacts.insert((fields[1], fields[2])) {
            return Err("bad or duplicate host SDK closure row".into());
        }
    }
    if names.is_empty() { return Err("empty host SDK closure".into()); }
    Ok(())
}
fn sdk_native(bytes: &[u8], abi: AndroidAbi) -> Result<BTreeMap<String, String>> {
    let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
    let mut files = BTreeMap::new();
    for line in text.lines() {
        let (path, sha) = line.split_once('\t').ok_or("bad SDK native receipt row")?;
        let name = path.strip_prefix(abi.library_prefix()).ok_or("SDK native ABI mismatch")?;
        if !safe_path(path) || name.contains('/') || !name.starts_with("lib") || !name.ends_with(".so")
            || path == abi.hybrid_library() || !valid_digest(sha)
            || files.insert(path.to_owned(), sha.to_owned()).is_some() {
            return Err("invalid or duplicate SDK native member".into());
        }
    }
    if files.is_empty() { return Err("Wear SDK native closure missing".into()); }
    Ok(files)
}

pub(crate) fn bind(host: &Path, app: &Path) -> Result<BoundHost> {
    let rows = receipt(host)?;
    let identity: HostIdentity = serde_json::from_slice(&file(host, "ExactHostIdentity.json")?)
        .map_err(|e| format!("invalid host identity: {e}"))?;
    let abi = AndroidAbi::parse(&identity.abi)?;
    let raw_manifest = file(app, "app.json")?;
    let manifest: serde_json::Value = serde_json::from_slice(&raw_manifest).map_err(|e| e.to_string())?;
    let contract_id = manifest["app"]["id"].as_str().ok_or("missing app.id")?;
    let android = &manifest["host"]["android"];
    let effective_id = match android.get("applicationId") {
        Some(value) => value.as_str().ok_or("invalid Android applicationId")?.to_owned(),
        None => contract_id.replace('-', "_"),
    };
    if identity.format != 1 || !identity.wear || android["wear"] != true
        || identity.contract_app_id != contract_id || identity.application_id != effective_id
        || !package_id(&identity.application_id) || identity.target_sdk != TARGET_SDK
        || identity.min_sdk != crate::hybrid_verify::minimum_sdk(&manifest, false)?
        || identity.min_sdk < 29 || identity.min_sdk > identity.target_sdk
        || identity.stock_factory != STOCK_FACTORY || digest(&raw_manifest) != identity.manifest_sha256 {
        return Err("actual product manifest, package identity, ABI/API or stock factory binding mismatch".into());
    }
    let required = ["assets/app.plan", "assets/app.plan.admission.json", "assets/ExactModules.json",
        "assets/ExactResources.json", "app-classes.jar", "app-modules.jar",
        "required-sdk-artifacts.tsv", "sdk-native-libs.tsv", "host-stock-sdk.json", "UNPACKAGED-HOST", "ExactHostIdentity.json"];
    for name in required {
        if !rows.contains_key(name) { return Err(format!("missing host member {name}")); }
    }
    if app.join("app.ts").is_file() && !rows.contains_key("assets/app.ibc") {
        return Err("actual TypeScript app missing Ibex payload".into());
    }
    for (name, sha) in [
        ("assets/app.plan", &identity.plan_sha256),
        ("assets/ExactModules.json", &identity.modules_sha256),
        ("assets/ExactResources.json", &identity.resources_sha256),
        ("required-sdk-artifacts.tsv", &identity.sdk_closure_sha256),
        ("sdk-native-libs.tsv", &identity.sdk_native_sha256),
    ] {
        if !valid_digest(sha) || rows.get(name) != Some(sha) { return Err(format!("stale identity binding {name}")); }
    }
    let closure = file(host, "required-sdk-artifacts.tsv")?;
    sdk_closure(&closure)?;
    let stock: StockSdk = serde_json::from_slice(&file(host, "host-stock-sdk.json")?)
        .map_err(|e| format!("invalid admitted stock SDK identity: {e}"))?;
    if stock.format != 1 || stock.capability != "wear-material3" || stock.factory != STOCK_FACTORY
        || stock.closure_sha256 != identity.sdk_closure_sha256 || !valid_digest(&stock.sdk_artifact_sha256)
        || !std::str::from_utf8(&closure).map_err(|e| e.to_string())?.lines()
            .any(|row| row.split('\t').skip(1).eq([stock.sdk_artifact_sha256.as_str(), "aar"]))
    { return Err("stock SDK identity is outside admitted host closure".into()); }
    let sdk_native = sdk_native(&file(host, "sdk-native-libs.tsv")?, abi)?;
    let mut assets = BTreeMap::new();
    for path in rows.keys().filter(|path| path.starts_with("assets/")) {
        assets.insert(path.to_owned(), file(host, path)?);
    }
    let native_name = abi.hybrid_library();
    if !rows.contains_key(native_name) { return Err("actual host native ELF missing".into()); }
    let native = file(host, native_name)?;
    Ok(BoundHost { identity, abi, assets, native, sdk_native })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    fn write(root: &Path, path: &str, data: &[u8]) {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file,data).unwrap();
    }
    fn seal(root: &Path) {
        let mut paths=BTreeSet::new();
        all_files(root,root,&mut paths).unwrap();
        paths.remove("sha256.txt");
        let mut lines=String::new();
        for name in paths { lines.push_str(&format!("{}  ./{}\n",digest(&file(root,&name).unwrap()),name)); }
        write(root,"sha256.txt",lines.as_bytes());
    }
    fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf, HostIdentity) {
        let dir=tempfile::tempdir().unwrap();
        let host=dir.path().join("host"); let app=dir.path().join("app");
        let manifest=br#"{"app":{"id":"example.wear","name":"Test"},"host":{"android":{"wear":true,"minSdkVersion":29}}}"#;
        write(&app,"app.json",manifest); write(&app,"app.ts",b"fixture");
        for name in ["assets/app.plan","assets/app.plan.admission.json","assets/ExactModules.json","assets/ExactResources.json","assets/app.ibc","app-classes.jar","app-modules.jar","UNPACKAGED-HOST","lib/x86_64/libexact_android.so"] {
            write(&host,name,name.as_bytes());
        }
        write(&host,"required-sdk-artifacts.tsv",format!("sdk:one\t{}\taar\n","a".repeat(64)).as_bytes());
        write(&host,"sdk-native-libs.tsv",format!("lib/x86_64/libandroidx.graphics.path.so\t{}\n","b".repeat(64)).as_bytes());
        let stock=serde_json::json!({"format":1,"capability":"wear-material3","factory":STOCK_FACTORY,
            "sdkArtifactSha256":"a".repeat(64),"closureSha256":digest(&file(&host,"required-sdk-artifacts.tsv").unwrap())});
        write(&host,"host-stock-sdk.json",&serde_json::to_vec(&stock).unwrap());
        let sha=|name:&str| digest(&file(&host,name).unwrap());
        let identity=HostIdentity { format:1,contract_app_id:"example.wear".into(),application_id:"example.wear".into(),
            abi:"x86_64".into(),min_sdk:29,target_sdk:TARGET_SDK,wear:true,manifest_sha256:digest(manifest),
            plan_sha256:sha("assets/app.plan"),modules_sha256:sha("assets/ExactModules.json"),resources_sha256:sha("assets/ExactResources.json"),
            sdk_closure_sha256:sha("required-sdk-artifacts.tsv"),sdk_native_sha256:sha("sdk-native-libs.tsv"),
            stock_factory:STOCK_FACTORY.into() };
        write_identity(&host,&identity);
        (dir,host,app,identity)
    }
    fn write_identity(host:&Path, identity:&HostIdentity) {
        write(host,"ExactHostIdentity.json",&serde_json::to_vec(identity).unwrap());seal(host);
    }
    #[test]
    fn exact_host_identity_accepts_complete_bound_fixture() {
        let (_dir,host,app,_)=fixture();
        let bound=bind(&host,&app).unwrap();
        assert_eq!(bound.identity.application_id,"example.wear");
        assert!(bound.assets.contains_key("assets/app.ibc"));
    }
    #[test]
    fn rejects_manifest_app_id_mismatch_and_abi_mismatch() {
        let (_dir,host,app,mut identity)=fixture();
        identity.application_id="example.other".into();write_identity(&host,&identity);
        assert!(bind(&host,&app).is_err());
        identity.application_id="example.wear".into();identity.abi="arm64-v8a".into();write_identity(&host,&identity);
        assert!(bind(&host,&app).is_err());
    }
    #[test]
    fn rejects_missing_app_asset_and_module_even_with_resealed_receipt() {
        let (_dir,host,app,_)=fixture();
        fs::remove_file(host.join("assets/app.ibc")).unwrap();seal(&host);
        assert!(bind(&host,&app).is_err());
        let (_dir,host,app,_)=fixture();
        fs::remove_file(host.join("assets/ExactModules.json")).unwrap();seal(&host);
        assert!(bind(&host,&app).is_err());
    }
    #[test]
    fn rejects_stale_host_checksum_and_stale_identity() {
        let (_dir,host,app,_)=fixture();
        write(&host,"assets/app.plan",b"changed");
        assert!(bind(&host,&app).is_err());
        seal(&host);
        assert!(bind(&host,&app).is_err());
    }
    #[test]
    fn rejects_unadmitted_stock_sdk_artifact() {
        let (_dir,host,app,_)=fixture();
        let mut stock: serde_json::Value=serde_json::from_slice(&file(&host,"host-stock-sdk.json").unwrap()).unwrap();
        stock["sdkArtifactSha256"]=serde_json::json!("c".repeat(64));
        write(&host,"host-stock-sdk.json",&serde_json::to_vec(&stock).unwrap());seal(&host);
        assert!(bind(&host,&app).is_err());
    }
    #[test]
    fn rejects_bad_closure_after_rebinding_its_hash() {
        let (_dir,host,app,mut identity)=fixture();
        let bad=format!("sdk:one\t{}\taar\nsdk:one\t{}\taar\n","a".repeat(64),"b".repeat(64));
        write(&host,"required-sdk-artifacts.tsv",bad.as_bytes());
        identity.sdk_closure_sha256=digest(bad.as_bytes());write_identity(&host,&identity);
        assert!(bind(&host,&app).is_err());
    }
}
