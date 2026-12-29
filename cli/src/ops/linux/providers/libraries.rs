//! Explicit app-owned shared objects for portable native provider builds.
//! No ambient library search flags, paths outside the app or release claim.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, io::Read, path::{Component, Path}};

const MAX_LIBRARY: u64 = 128 * 1024 * 1024;
const MAX_TOTAL: u64 = 256 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    file: String,
    sha256: String,
}

fn entries(root: &Path) -> Result<Vec<Entry>, String> {
    let raw = match fs::read(root.join("app.json")) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.to_string()),
    };
    let manifest: serde_json::Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    let Some(value) = manifest.pointer("/host/linux/nativeLibraries") else { return Ok(Vec::new()) };
    let entries: Vec<Entry> = serde_json::from_value(value.clone())
        .map_err(|e| format!("host.linux.nativeLibraries: {e}"))?;
    if entries.len() > 8 { return Err("Linux native library count exceeds eight".into()) }
    Ok(entries)
}

pub(super) fn declared(root: &Path) -> Result<bool, String> {
    Ok(!entries(root)?.is_empty())
}

pub(super) fn valid_name(name: &str) -> bool {
    name.strip_prefix("lib").and_then(|s| s.strip_suffix(".so")).is_some_and(|s| {
        !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    })
}

fn validate_elf(bytes: &[u8]) -> Result<(), String> {
    // Only a little-endian ELF64 shared object matching this native host.
    // The actual linker and packaged --verify check the complete loader
    // closure; this header check rejects foreign and non-shared inputs early.
    let Some(header) = bytes.get(..64) else { return Err("short Linux ELF library".into()) };
    if &header[..4] != b"\x7fELF" || header[4] != 2 || header[5] != 1
        || u16::from_le_bytes([header[16], header[17]]) != 3
    {
        return Err("expected a little-endian ELF64 shared object".into());
    }
    let target = if cfg!(target_arch = "x86_64") { 62 }
        else if cfg!(target_arch = "aarch64") { 183 }
        else { return Err("native Linux library host architecture is unsupported".into()) };
    if u16::from_le_bytes([header[18], header[19]]) != target {
        return Err("native Linux library architecture does not match host".into());
    }
    Ok(())
}

pub(super) fn collect(root: &Path) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut output = BTreeMap::new();
    let mut total = 0u64;
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    for entry in entries(&root)? {
        let relative = Path::new(&entry.file);
        let mut absolute = root.clone();
        for part in relative.components() {
            let Component::Normal(segment) = part else { return Err("native library path must stay inside app".into()) };
            absolute.push(segment);
            let m = fs::symlink_metadata(&absolute).map_err(|e| format!("{}: {e}", entry.file))?;
            if m.file_type().is_symlink() { return Err("native library path may not traverse a symlink".into()) }
        }
        let name = relative.file_name().and_then(|n| n.to_str()).filter(|n| valid_name(n))
            .ok_or("native library requires a safe libNAME.so filename")?;
        let meta = fs::symlink_metadata(&absolute).map_err(|e| e.to_string())?;
        if !meta.file_type().is_file() || meta.len() > MAX_LIBRARY {
            return Err("native library must be regular and within byte budget".into());
        }
        total = total.checked_add(meta.len()).filter(|n| *n <= MAX_TOTAL)
            .ok_or("native Linux library total byte budget")?;
        let mut bytes = Vec::new();
        fs::File::open(&absolute).map_err(|e| e.to_string())?
            .take(MAX_LIBRARY + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        if bytes.len() as u64 != meta.len() || entry.sha256 != format!("{:x}", Sha256::digest(&bytes)) {
            return Err(format!("native Linux library checksum mismatch: {name}"));
        }
        validate_elf(&bytes)?;
        if output.insert(name.into(), bytes).is_some() {
            return Err("native Linux library filenames must be unique".into());
        }
    }
    Ok(output)
}

pub(super) fn install(output: &Path, libraries: &BTreeMap<String, Vec<u8>>) -> std::io::Result<()> {
    if libraries.is_empty() { return Ok(()) }
    let dir = output.join("lib");
    fs::create_dir(&dir)?;
    for (name, bytes) in libraries {
        fs::write(dir.join(name), bytes)?;
    }
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::process::Command;

    fn fixture(root: &Path) -> Vec<u8> {
        let c = root.join("probe.c");
        let so = root.join("libprobe.so");
        fs::write(&c, "int exact_native_probe(void) { return 9; }").unwrap();
        assert!(Command::new("cc").args(["-shared", "-fPIC"]).arg(&c).arg("-o").arg(&so).status().unwrap().success());
        fs::read(so).unwrap()
    }

    fn manifest(root: &Path, path: &str, hash: &str) {
        fs::write(root.join("app.json"), serde_json::json!({
            "host": {"linux": {"nativeLibraries": [{"file":path,"sha256":hash}]}}
        }).to_string()).unwrap();
    }

    #[test]
    fn seeded_native_library_inputs_are_closed_hashed_and_arch_checked() {
        let root = tempfile::tempdir().unwrap();
        let bytes = fixture(root.path());
        let hash = format!("{:x}", Sha256::digest(&bytes));
        manifest(root.path(), "libprobe.so", &hash);
        assert_eq!(collect(root.path()).unwrap()["libprobe.so"], bytes);
        manifest(root.path(), "libprobe.so", &"0".repeat(64));
        assert!(collect(root.path()).unwrap_err().contains("checksum"));
        manifest(root.path(), "../libprobe.so", &hash);
        assert!(collect(root.path()).is_err());
        std::os::unix::fs::symlink(root.path().join("libprobe.so"), root.path().join("libalias.so")).unwrap();
        manifest(root.path(), "libalias.so", &hash);
        assert!(collect(root.path()).unwrap_err().contains("symlink"));
        let mut foreign = bytes;
        foreign[18..20].copy_from_slice(&3u16.to_le_bytes());
        fs::write(root.path().join("libprobe.so"), &foreign).unwrap();
        manifest(root.path(), "libprobe.so", &format!("{:x}", Sha256::digest(&foreign)));
        assert!(collect(root.path()).unwrap_err().contains("architecture"));
    }
}
