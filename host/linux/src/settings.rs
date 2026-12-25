//! Native private XDG state for Contract `state ... persist` (LLP 1172.009).
//! Document adapters are independent: an app.ts worker uses the same committed
//! Contract root state as a Rust worker. No platform-specific catalog logic.
use exact_core_plan::RootSettings;
use exact_plan::{Plan, SlotsId, Value};
use exact_plan_observe::{decode, encode, PERSIST_LIMIT};
use rustix::fs::{
    fstat, fsync, mkdirat, open, openat, renameat, unlinkat, AtFlags, FileType, Mode, OFlags,
};
use rustix::io::Errno;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};

static SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub(crate) struct Scope {
    app: String,
    dev: bool,
}

impl Scope {
    pub(crate) fn new(app: String, dev: bool) -> Self {
        Self { app, dev }
    }

    pub(crate) fn open(&self, plan: &Plan) -> Result<Option<Arc<dyn RootSettings>>, String> {
        if !plan.slots.iter().any(|s| s.persist && s.owner.is_none()) {
            return Ok(None);
        }
        // Anonymous previews and unattached plans never share a persistent store.
        if plan.app_id.is_empty() {
            return Ok(None);
        }
        if self.app != plan.app_id {
            return Err("Linux settings app identity differs from the plan".into());
        }
        let base = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute())
                    .map(|p| p.join(".local/state"))
            })
            .ok_or("Set HOME or XDG_STATE_HOME to an absolute path for persistent state")?;
        Ok(Some(Arc::new(Preferences::open_at(
            &base, &self.app, self.dev,
        )?)))
    }
}

struct Preferences {
    app: String,
    dir: File,
}

fn private_directory(parent: &File, name: &str) -> Result<File, String> {
    match mkdirat(parent, name, Mode::from_bits_truncate(0o700)) {
        Ok(()) | Err(Errno::EXIST) => (),
        Err(e) => return Err(e.to_string()),
    }
    let fd = openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(|e| e.to_string())?;
    let meta = fstat(&fd).map_err(|e| e.to_string())?;
    if meta.st_uid != rustix::process::geteuid().as_raw() || meta.st_mode & 0o077 != 0 {
        return Err("Linux settings need a private directory owned by this user".into());
    }
    Ok(File::from(fd))
}

impl Preferences {
    fn open_at(base: &Path, app: &str, dev: bool) -> Result<Self, String> {
        if app.is_empty() || !base.is_absolute() {
            return Err("Linux state needs a named app and absolute state directory".into());
        }
        // The XDG base is a user-specified path (it may point to a mounted home).
        // Every application-owned descendant is opened relative to a held fd,
        // refusing symbolic links and non-private existing directories.
        fs::create_dir_all(base).map_err(|e| e.to_string())?;
        let base = File::from(
            open(
                base,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(|e| e.to_string())?,
        );
        let root = private_directory(&base, "exact-root-settings-v1")?;
        let space = private_directory(&root, if dev { "dev" } else { "apps" })?;
        let name = format!("{:x}", Sha256::digest(app.as_bytes()));
        let dir = private_directory(&space, &name)?;
        Ok(Self {
            app: app.into(),
            dir,
        })
    }

    fn key(&self, plan: &Plan, id: SlotsId) -> Option<String> {
        if plan.app_id != self.app {
            return None;
        }
        let slot = plan.slot(id);
        // Reject nested or transient state even if a host calls this adapter directly.
        if !slot.persist || slot.owner.is_some() {
            return None;
        }
        Some(format!(
            "{:x}.json",
            Sha256::digest(plan.str(slot.name).as_bytes())
        ))
    }

    fn replace(&self, target: &str, bytes: &[u8]) -> Result<(), String> {
        let mut reserved = None;
        for _ in 0..64 {
            let seq = SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let name = format!(".tmp-{}-{seq}", std::process::id());
            match openat(
                &self.dir,
                name.as_str(),
                OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
                Mode::from_bits_truncate(0o600),
            ) {
                Ok(fd) => {
                    reserved = Some((name, fd));
                    break;
                }
                Err(Errno::EXIST) => continue,
                Err(e) => return Err(e.to_string()),
            }
        }
        let (name, fd) = reserved.ok_or("Could not reserve a private settings temporary file")?;
        let mut file = File::from(fd);
        let result = file
            .write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())
            .and_then(|_| {
                renameat(&self.dir, name.as_str(), &self.dir, target).map_err(|e| e.to_string())
            });
        if let Err(e) = result {
            let _ = unlinkat(&self.dir, name.as_str(), AtFlags::empty());
            return Err(e);
        }
        fsync(&self.dir).map_err(|e| e.to_string())
    }
}

impl RootSettings for Preferences {
    fn load(&self, plan: &Plan, id: SlotsId) -> Option<Value> {
        let name = self.key(plan, id)?;
        let fd = openat(
            &self.dir,
            name.as_str(),
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .ok()?;
        let meta = fstat(&fd).ok()?;
        if FileType::from_raw_mode(meta.st_mode) != FileType::RegularFile
            || meta.st_uid != rustix::process::geteuid().as_raw()
            || meta.st_mode & 0o077 != 0
            || meta.st_nlink != 1
            || meta.st_size < 0
            || meta.st_size as u64 > PERSIST_LIMIT as u64
        {
            return None;
        }
        let mut text = Vec::new();
        File::from(fd)
            .take(PERSIST_LIMIT as u64 + 1)
            .read_to_end(&mut text)
            .ok()?;
        (text.len() <= PERSIST_LIMIT)
            .then(|| decode(plan, plan.slot(id).ty, &text))
            .flatten()
    }

    fn save(&self, plan: &Plan, id: SlotsId, value: &Value) {
        let Some(name) = self.key(plan, id) else {
            return;
        };
        if !value.conforms(plan, plan.slot(id).ty) {
            return;
        }
        let mut text = String::new();
        encode(value, &mut text);
        if text.len() > PERSIST_LIMIT {
            return;
        }
        // RootSettings does not return a save acknowledgement to the engine;
        // retain the previous file on failed replacement and surface the fault.
        if let Err(error) = self.replace(&name, text.as_bytes()) {
            eprintln!("Linux root settings save failed: {error}");
        }
    }
}

#[cfg(test)]
mod tests;
