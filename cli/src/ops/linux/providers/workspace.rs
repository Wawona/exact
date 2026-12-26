//! Compiler-owned provider staging. Preserve Cargo fingerprints when bytes
//! are unchanged, and never follow symlinks or permit unlisted Cargo inputs.
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

pub(super) const WRAPPER: &str = "rustc-wrapper";
pub(super) const WRAPPER_BYTES: &[u8] = include_bytes!("rustc-wrapper.sh");

fn real_directory(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_dir() => Ok(()),
        Ok(_) => Err(io::Error::other(format!(
            "unexpected Linux provider workspace entry {}",
            path.display()
        ))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            builder.create(path)
        }
        Err(e) => Err(e),
    }
}

fn was_provider_file(path: &Path) -> bool {
    let pieces: Vec<_> = path.iter().map(|s| s.to_str()).collect();
    matches!(
        pieces.as_slice(),
        [Some("src"), Some(module), Some(file)]
            if module.strip_prefix("provider").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                && matches!(*file, "implementation.rs" | "schema.json" | "api.rs" | "mod.rs")
    )
}

fn provider_directory(path: &Path) -> bool {
    let pieces: Vec<_> = path.iter().map(|s| s.to_str()).collect();
    matches!(
        pieces.as_slice(),
        [Some("src"), Some(module)]
            if module.strip_prefix("provider").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    )
}

fn validate_and_prune(
    root: &Path,
    dir: &Path,
    files: &BTreeMap<String, Vec<u8>>,
) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let key = path.strip_prefix(root).map_err(io::Error::other)?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if key == Path::new("src") || provider_directory(key) {
                validate_and_prune(root, &path, files)?;
                if provider_directory(key) && fs::read_dir(&path)?.next().is_none() {
                    fs::remove_dir(&path)?;
                }
                continue;
            }
        } else if kind.is_file() {
            if key.to_str().is_some_and(|s| files.contains_key(s))
                || key == Path::new("inputs-debug.d")
                || key == Path::new("inputs-release.d")
            {
                continue;
            }
            if was_provider_file(key) {
                fs::remove_file(&path)?;
                continue;
            }
        }
        return Err(io::Error::other(format!(
            "unexpected Linux provider workspace entry {}",
            key.display()
        )));
    }
    Ok(())
}

fn write_changed(path: &Path, bytes: &[u8]) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_file() => {
            if fs::read(path)? == bytes {
                return Ok(false);
            }
        }
        Ok(_) => return Err(io::Error::other("nonregular staged provider input")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let parent = path.parent().ok_or_else(|| io::Error::other("missing parent"))?;
    let mut pending = tempfile::NamedTempFile::new_in(parent)?;
    pending.write_all(bytes)?;
    pending.persist(path).map_err(|e| e.error)?;
    Ok(true)
}

/// Caller owns the enclosing native-cache workspace lease through publication.
pub(super) fn stage(
    target: &Path,
    sources: &BTreeMap<String, Vec<u8>>,
    manifest: Vec<u8>,
    lock: Vec<u8>,
    toolchain: Vec<u8>,
) -> io::Result<PathBuf> {
    let root = target.join("provider-workspace-v2");
    real_directory(&root)?;
    let mut files = sources.clone();
    for (name, bytes) in [
        ("Cargo.toml", manifest),
        ("Cargo.lock", lock),
        ("rust-toolchain.toml", toolchain),
        (WRAPPER, WRAPPER_BYTES.to_vec()),
    ] {
        files.insert(name.into(), bytes);
    }
    validate_and_prune(&root, &root, &files)?;
    for (name, bytes) in &files {
        let path = root.join(name);
        if let Some(parent) = path.parent() {
            let relative = parent.strip_prefix(&root).map_err(io::Error::other)?;
            let mut dir = root.clone();
            for component in relative.components() {
                dir.push(component);
                real_directory(&dir)?;
            }
        }
        write_changed(&path, bytes)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let wrapper = root.join(WRAPPER);
        if fs::metadata(&wrapper)?.permissions().mode() & 0o777 != 0o700 {
            fs::set_permissions(wrapper, fs::Permissions::from_mode(0o700))?;
        }
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeded_staging_keeps_noop_mtimes_and_removes_only_obsolete_provider_inputs() {
        let temp = tempfile::tempdir().unwrap();
        let mut sources = BTreeMap::from([
            ("src/main.rs".into(), b"main".to_vec()),
            ("src/provider0/implementation.rs".into(), b"provider".to_vec()),
        ]);
        let stage = |sources: &BTreeMap<String, Vec<u8>>| {
            super::stage(temp.path(), sources, vec![], vec![], vec![]).unwrap()
        };
        let root = stage(&sources);
        let main = root.join("src/main.rs");
        fs::File::open(&main)
            .unwrap()
            .set_modified(std::time::SystemTime::UNIX_EPOCH)
            .unwrap();
        let before = fs::metadata(&main).unwrap().modified().unwrap();
        assert_eq!(stage(&sources), root);
        assert_eq!(fs::metadata(&main).unwrap().modified().unwrap(), before);
        sources.remove("src/provider0/implementation.rs");
        sources.insert("src/main.rs".into(), b"changed".to_vec());
        assert_eq!(stage(&sources), root);
        assert_eq!(fs::read(&main).unwrap(), b"changed");
        assert_ne!(fs::metadata(main).unwrap().modified().unwrap(), before);
        assert!(!root.join("src/provider0").exists());
    }

    #[cfg(unix)]
    #[test]
    fn seeded_staging_rejects_extra_cargo_config_and_symlinks() {
        let temp = tempfile::tempdir().unwrap();
        let sources = BTreeMap::from([("src/main.rs".into(), b"main".to_vec())]);
        let stage = || super::stage(temp.path(), &sources, vec![], vec![], vec![]);
        let root = stage().unwrap();
        fs::create_dir(root.join(".cargo")).unwrap();
        assert!(stage().is_err());
        fs::remove_dir(root.join(".cargo")).unwrap();
        fs::remove_file(root.join("src/main.rs")).unwrap();
        let outside = temp.path().join("outside");
        fs::write(&outside, b"unchanged").unwrap();
        std::os::unix::fs::symlink(&outside, root.join("src/main.rs")).unwrap();
        assert!(stage().is_err());
        assert_eq!(fs::read(outside).unwrap(), b"unchanged");
    }
}
