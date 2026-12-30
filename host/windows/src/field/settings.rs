//! Persisted root state for mounted fields, through the engine's root settings.
//!
//! The engine loads persisted root slots before initializers and saves them
//! after a settled turn. A mounted field commit writes the stored value first
//! and only then lets the engine apply its action; a failed write leaves the
//! model and the store unchanged. An action the engine does not apply is
//! compensated by restoring the previous stored value, but only when the store
//! still holds the value this commit published: a newer save from another
//! window always wins.
//!
//! Every stored value carries a stamp. Writes are serialized across windows
//! and processes by an advisory lock in the owned settings directory, and a
//! write that expects a stamp is refused as stale when the stored value has
//! moved on. A result says whether the value is only published (visible to
//! readers) or also durable (file and directory flushed).
use exact_plan::{Plan, SlotsId, Value};
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Longest persisted state name, in bytes.
pub const MAX_KEY_BYTES: usize = 128;
/// Longest stored value text, in bytes.
pub const MAX_VALUE_BYTES: usize = 64 * 1024;
const MAX_STAMP_BYTES: usize = 64;
const HEADER: &str = "exact-setting 1 ";
const LOCK: &str = ".settings.lock";
const LOCK_WAIT: Duration = Duration::from_secs(2);
/// Windows reparse points include symbolic links and junctions.
#[cfg(windows)]
const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
/// Open a reparse point itself instead of following it.
#[cfg(windows)]
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;

/// Why the settings store could not answer or change a value. Absence is not
/// an error: it is [Backing::read] returning `Ok(None)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreError {
    /// Not a persisted state name this store accepts.
    InvalidKey(String),
    /// Stored bytes that this store did not write.
    Corrupt(String),
    /// Stored bytes that are not UTF-8.
    InvalidEncoding(String),
    /// A stored or offered value over the size bound.
    TooLarge { limit: usize },
    /// The operating system refused access.
    PermissionDenied(String),
    /// A symbolic link, junction, reparse point, foreign or replaced
    /// directory, or a non-regular entry where a value belongs.
    Unsafe(String),
    /// Another writer held the store's lock for too long.
    Busy(String),
    /// Any other input/output failure.
    Io(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidKey(m) => write!(f, "invalid key: {m}"),
            Self::Corrupt(m) => write!(f, "corrupt: {m}"),
            Self::InvalidEncoding(m) => write!(f, "invalid encoding: {m}"),
            Self::TooLarge { limit } => write!(f, "too large: over {limit} bytes"),
            Self::PermissionDenied(m) => write!(f, "permission denied: {m}"),
            Self::Unsafe(m) => write!(f, "unsafe location: {m}"),
            Self::Busy(m) => write!(f, "busy: {m}"),
            Self::Io(m) => write!(f, "{m}"),
        }
    }
}

/// The version of one stored value.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Stamp(pub String);

/// One stored value and its version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub text: String,
    pub stamp: Stamp,
}

/// How far a committed write is known to have gone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Durability {
    /// The file was flushed, atomically put in place, and its directory flushed.
    Durable,
    /// Readers see the new value, but its persistence across power loss is
    /// not established, for the reason given.
    Published(String),
}

/// What a write expects to replace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expect {
    /// Last writer wins over any value the store can read. Corrupt,
    /// oversized or unreadable stored bytes are reported, never replaced.
    Any,
    /// Only replace the value with this stamp, or with None an absent value.
    Current(Option<Stamp>),
}

/// The outcome of a write that did not fail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Written {
    /// The value was replaced; None when it was removed.
    Committed {
        stamp: Option<Stamp>,
        durability: Durability,
    },
    /// The stored value no longer matched the expectation; nothing changed.
    Stale { current: Option<Stamp> },
}

/// Versioned text storage for persisted root state, keyed by state name.
pub trait Backing: Send + Sync + std::panic::RefUnwindSafe {
    /// The stored value, `Ok(None)` only when it is absent.
    fn read(&self, key: &str) -> Result<Option<Entry>, StoreError>;
    /// Replace or, with None, remove the stored value, atomically with
    /// respect to other writers and only when it matches the expectation.
    fn write(&self, key: &str, value: Option<&str>, expect: Expect) -> Result<Written, StoreError>;
}

/// Check a persisted state name: ASCII letters, digits and underscores.
pub fn check_key(key: &str) -> Result<(), StoreError> {
    if key.is_empty()
        || key.len() > MAX_KEY_BYTES
        || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        let shown: String = key.chars().take(MAX_KEY_BYTES).collect();
        return Err(StoreError::InvalidKey(format!(
            "invalid persisted state name {shown:?}"
        )));
    }
    Ok(())
}

/// Fault points a test can make fail once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(test), allow(dead_code))]
enum Fault {
    Read,
    Write,
    Sync,
    Rename,
    DirectorySync,
}

/// One file per state in an owned directory.
///
/// A replacement is written to a new, exclusively created, uniquely named
/// sibling, flushed, and renamed over the value; the directory is then
/// flushed where the platform allows it. Nothing is removed before it is
/// replaced, and only the writer's own staging file is ever removed. Links,
/// junctions and reparse points are refused for the directory and the value,
/// and on Unix the directory must belong to this user and be writable by no
/// one else. On Windows the rename is not followed by a directory flush, so a
/// committed write reports [Durability::Published].
pub struct FileBacking {
    dir: PathBuf,
    #[cfg(test)]
    faults: Mutex<Vec<Fault>>,
    #[cfg(test)]
    steps: Mutex<Vec<&'static str>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Identity(u64, u64);

impl FileBacking {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            #[cfg(test)]
            faults: Mutex::default(),
            #[cfg(test)]
            steps: Mutex::default(),
        }
    }

    /// The settings directory.
    pub fn directory(&self) -> &Path {
        &self.dir
    }

    #[cfg(test)]
    fn inject(&self, fault: Fault) {
        self.faults.lock().unwrap().push(fault);
    }

    fn step(&self, _step: &'static str) {
        #[cfg(test)]
        self.steps.lock().unwrap().push(_step);
    }

    fn fault(&self, _at: Fault) -> io::Result<()> {
        #[cfg(test)]
        {
            let mut faults = self.faults.lock().unwrap();
            if let Some(i) = faults.iter().position(|f| *f == _at) {
                faults.remove(i);
                return Err(io::Error::other(format!("injected {_at:?} failure")));
            }
        }
        Ok(())
    }

    fn path(&self, key: &str) -> Result<PathBuf, StoreError> {
        check_key(key)?;
        Ok(self.dir.join(format!("{key}.value")))
    }

    /// The owned directory's identity, creating it when asked. `Ok(None)`
    /// when it is absent and not created.
    fn directory_identity(&self, create: bool) -> Result<Option<Identity>, StoreError> {
        match fs::symlink_metadata(&self.dir) {
            Ok(meta) => owned_directory(&meta).map(Some),
            Err(e) if e.kind() == io::ErrorKind::NotFound && create => {
                let parent = self.dir.parent().filter(|p| !p.as_os_str().is_empty());
                if let Some(parent) = parent {
                    fs::create_dir_all(parent)
                        .map_err(|e| classify("create the settings parent", e))?;
                }
                match create_private_directory(&self.dir) {
                    Err(e) if e.kind() != io::ErrorKind::AlreadyExists => {
                        return Err(classify("create the settings directory", e))
                    }
                    _ => {}
                }
                if let Some(parent) = parent {
                    sync_directory(parent).map_err(|e| classify("flush the settings parent", e))?;
                }
                let meta = fs::symlink_metadata(&self.dir)
                    .map_err(|e| classify("inspect the settings directory", e))?;
                owned_directory(&meta).map(Some)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(classify("inspect the settings directory", e)),
        }
    }

    fn read_entry(&self, key: &str) -> Result<Option<Entry>, StoreError> {
        let path = self.path(key)?;
        self.fault(Fault::Read)
            .map_err(|e| classify("read the stored value", e))?;
        if self.directory_identity(false)?.is_none() {
            return Ok(None);
        }
        match fs::symlink_metadata(&path) {
            Ok(meta) => regular(&meta)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(classify("inspect the stored value", e)),
        }
        let file = match open_value(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(classify("open the stored value", e)),
        };
        let meta = file
            .metadata()
            .map_err(|e| classify("inspect the stored value", e))?;
        regular(&meta)?;
        let limit = (HEADER.len() + MAX_STAMP_BYTES + 1 + MAX_VALUE_BYTES) as u64;
        if meta.len() > limit {
            return Err(StoreError::TooLarge {
                limit: MAX_VALUE_BYTES,
            });
        }
        let mut bytes = Vec::new();
        file.take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| classify("read the stored value", e))?;
        if bytes.len() as u64 > limit {
            return Err(StoreError::TooLarge {
                limit: MAX_VALUE_BYTES,
            });
        }
        parse(bytes).map(Some)
    }

    /// Hold the directory's advisory write lock, waiting a bounded time.
    fn lock(&self) -> Result<File, StoreError> {
        let path = self.dir.join(LOCK);
        match fs::symlink_metadata(&path) {
            Ok(meta) => regular(&meta)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(classify("inspect the settings lock", e)),
        }
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        no_follow(&mut options);
        let file = options
            .open(&path)
            .map_err(|e| classify("open the settings lock", e))?;
        regular(
            &file
                .metadata()
                .map_err(|e| classify("inspect the settings lock", e))?,
        )?;
        let start = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(file),
                Err(fs::TryLockError::WouldBlock) if start.elapsed() < LOCK_WAIT => {
                    std::thread::sleep(Duration::from_millis(2));
                }
                Err(fs::TryLockError::WouldBlock) => {
                    return Err(StoreError::Busy(format!(
                        "another writer held the settings lock for {LOCK_WAIT:?}"
                    )))
                }
                Err(fs::TryLockError::Error(e)) => {
                    return Err(classify("lock the settings directory", e))
                }
            }
        }
    }

    fn write_entry(
        &self,
        key: &str,
        value: Option<&str>,
        expect: Expect,
    ) -> Result<Written, StoreError> {
        let path = self.path(key)?;
        if value.is_some_and(|v| v.len() > MAX_VALUE_BYTES) {
            return Err(StoreError::TooLarge {
                limit: MAX_VALUE_BYTES,
            });
        }
        let before = self.directory_identity(true)?;
        let _lock = self.lock()?;
        // Even an unconditional write replaces only a value this store can
        // read: corrupt, oversized or unreadable bytes stay where they are.
        let current = self.read_entry(key)?.map(|e| e.stamp);
        if let Expect::Current(expected) = &expect {
            if current != *expected {
                return Ok(Written::Stale { current });
            }
        }
        match fs::symlink_metadata(&path) {
            Ok(meta) => regular(&meta)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(classify("inspect the stored value", e)),
        }
        let stamp = match value {
            Some(text) => Some(self.replace(&path, key, text)?),
            None => {
                match fs::remove_file(&path) {
                    Err(e) if e.kind() != io::ErrorKind::NotFound => {
                        return Err(classify("remove the stored value", e))
                    }
                    _ => {}
                }
                None
            }
        };
        let durability = self.flush_directory();
        if self.directory_identity(false)? != before {
            return Err(StoreError::Unsafe(
                "the settings directory was replaced during a write".into(),
            ));
        }
        Ok(Written::Committed { stamp, durability })
    }

    /// Stage the value in a new exclusive sibling, flush it, and rename it
    /// over the value. On failure only that sibling is removed.
    fn replace(&self, path: &Path, key: &str, text: &str) -> Result<Stamp, StoreError> {
        let (temporary, mut file, stamp) = self.create_staging(key)?;
        let staged = (|| -> io::Result<()> {
            self.fault(Fault::Write)?;
            file.write_all(HEADER.as_bytes())?;
            file.write_all(stamp.0.as_bytes())?;
            file.write_all(b"\n")?;
            file.write_all(text.as_bytes())?;
            self.fault(Fault::Sync)?;
            file.sync_all()?;
            self.step("file flushed");
            Ok(())
        })();
        drop(file);
        let published = staged.and_then(|()| {
            self.fault(Fault::Rename)?;
            fs::rename(&temporary, path)?;
            self.step("renamed");
            Ok(())
        });
        if let Err(e) = published {
            // Created exclusively above: this staging file is ours.
            let _ = fs::remove_file(&temporary);
            return Err(classify("replace the stored value", e));
        }
        Ok(stamp)
    }

    fn create_staging(&self, key: &str) -> Result<(PathBuf, File, Stamp), StoreError> {
        for _ in 0..8 {
            let stamp = new_stamp();
            let temporary = self.dir.join(format!(".{key}.{}.staging", stamp.0));
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            no_follow(&mut options);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            match options.open(&temporary) {
                Ok(file) => return Ok((temporary, file, stamp)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(classify("create a staging file", e)),
            }
        }
        Err(StoreError::Io(
            "could not create a unique staging file".into(),
        ))
    }

    fn flush_directory(&self) -> Durability {
        let flushed = self
            .fault(Fault::DirectorySync)
            .and_then(|()| sync_directory(&self.dir));
        match flushed {
            Ok(()) if cfg!(unix) => {
                self.step("directory flushed");
                Durability::Durable
            }
            Ok(()) => Durability::Published(
                "Windows offers no directory flush through std::fs; the replacement is \
                 visible but its directory entry is not proven durable"
                    .into(),
            ),
            Err(e) => Durability::Published(format!(
                "the replacement is visible but flushing its directory failed: {e}"
            )),
        }
    }
}

impl Backing for FileBacking {
    fn read(&self, key: &str) -> Result<Option<Entry>, StoreError> {
        self.read_entry(key)
    }

    fn write(&self, key: &str, value: Option<&str>, expect: Expect) -> Result<Written, StoreError> {
        self.write_entry(key, value, expect)
    }
}

fn new_stamp() -> Stamp {
    use std::hash::BuildHasher;
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let salt = std::collections::hash_map::RandomState::new().hash_one((n, nanos));
    Stamp(format!("{:x}-{nanos:x}-{n:x}-{salt:x}", std::process::id()))
}

fn parse(bytes: Vec<u8>) -> Result<Entry, StoreError> {
    let text = String::from_utf8(bytes)
        .map_err(|e| StoreError::InvalidEncoding(format!("stored value is not UTF-8: {e}")))?;
    let rest = text
        .strip_prefix(HEADER)
        .ok_or_else(|| StoreError::Corrupt("stored value has no settings header".into()))?;
    let (stamp, value) = rest
        .split_once('\n')
        .ok_or_else(|| StoreError::Corrupt("stored value header is unterminated".into()))?;
    if stamp.is_empty()
        || stamp.len() > MAX_STAMP_BYTES
        || !stamp.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
    {
        return Err(StoreError::Corrupt("stored value stamp is invalid".into()));
    }
    if value.len() > MAX_VALUE_BYTES {
        return Err(StoreError::TooLarge {
            limit: MAX_VALUE_BYTES,
        });
    }
    Ok(Entry {
        stamp: Stamp(stamp.to_owned()),
        text: value.to_owned(),
    })
}

fn classify(context: &str, error: io::Error) -> StoreError {
    let message = format!("could not {context}: {error}");
    #[cfg(unix)]
    if error.raw_os_error() == Some(libc::ELOOP) {
        return StoreError::Unsafe(message);
    }
    match error.kind() {
        io::ErrorKind::PermissionDenied => StoreError::PermissionDenied(message),
        _ => StoreError::Io(message),
    }
}

fn linked(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    meta.file_type().is_symlink()
}

/// A value or lock entry must be a plain regular file.
fn regular(meta: &fs::Metadata) -> Result<(), StoreError> {
    if linked(meta) {
        return Err(StoreError::Unsafe(
            "a settings entry is a link, junction or reparse point".into(),
        ));
    }
    if !meta.is_file() {
        return Err(StoreError::Unsafe(
            "a settings entry is not a regular file".into(),
        ));
    }
    Ok(())
}

fn owned_directory(meta: &fs::Metadata) -> Result<Identity, StoreError> {
    if linked(meta) {
        return Err(StoreError::Unsafe(
            "the settings directory is a link, junction or reparse point".into(),
        ));
    }
    if !meta.is_dir() {
        return Err(StoreError::Unsafe(
            "the settings directory is not a directory".into(),
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        // SAFETY: geteuid has no preconditions and cannot fail.
        if meta.uid() != unsafe { libc::geteuid() } {
            return Err(StoreError::Unsafe(
                "the settings directory belongs to another user".into(),
            ));
        }
        if meta.mode() & 0o022 != 0 {
            return Err(StoreError::Unsafe(
                "the settings directory is writable by other users".into(),
            ));
        }
        Ok(Identity(meta.dev(), meta.ino()))
    }
    #[cfg(windows)]
    {
        // Stable std exposes no file index; the creation time is a weaker identity.
        use std::os::windows::fs::MetadataExt;
        Ok(Identity(meta.creation_time(), 0))
    }
    #[cfg(not(any(unix, windows)))]
    Ok(Identity(0, 0))
}

fn create_private_directory(path: &Path) -> io::Result<()> {
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)
}

fn no_follow(options: &mut OpenOptions) {
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(
        options,
        libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK,
    );
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::custom_flags(options, FILE_FLAG_OPEN_REPARSE_POINT);
    let _ = options;
}

fn open_value(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    no_follow(&mut options);
    options.open(path)
}

#[cfg(unix)]
fn sync_directory(path: &Path) -> io::Result<()> {
    File::open(path)?.sync_all()
}

/// Windows has no directory flush through std::fs.
#[cfg(not(unix))]
fn sync_directory(_: &Path) -> io::Result<()> {
    Ok(())
}

fn encode(value: &Value) -> Option<String> {
    Some(match value {
        Value::Bool(b) => format!("b:{b}"),
        Value::Number(n) if n.is_finite() => format!("n:{n}"),
        v => format!("s:{}", v.as_str()?),
    })
}

fn decode(text: &str) -> Option<Value> {
    let (kind, rest) = text.split_at_checked(2)?;
    match kind {
        "b:" => rest.parse().ok().map(Value::Bool),
        "n:" => rest
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .map(Value::Number),
        "s:" => Some(Value::str(rest)),
        _ => None,
    }
}

/// A field value written before its action runs.
#[derive(Debug)]
pub(crate) struct Prepared {
    /// The stored text this commit replaced.
    previous: Option<String>,
    /// The stamp this commit published.
    published: Stamp,
}

impl Prepared {
    #[cfg(test)]
    fn previous(&self) -> Option<&str> {
        self.previous.as_deref()
    }
}

/// The engine's root settings for one window, with field commits staged
/// through [Settings::prepare] before the engine applies them.
pub(crate) struct Settings {
    backing: Arc<dyn Backing>,
    /// A field value already written, awaiting the engine's save.
    staged: Mutex<Option<(SlotsId, String)>>,
    failures: Mutex<Vec<String>>,
    notices: Mutex<Vec<String>>,
}

impl Settings {
    pub(crate) fn new(backing: Arc<dyn Backing>) -> Self {
        Self {
            backing,
            staged: Mutex::default(),
            failures: Mutex::default(),
            notices: Mutex::default(),
        }
    }

    /// Reads and writes that failed.
    pub(crate) fn failures(&self) -> Vec<String> {
        self.failures.lock().unwrap().clone()
    }

    /// Writes that were published without proven durability, and
    /// compensations skipped because another window saved a newer value.
    pub(crate) fn notices(&self) -> Vec<String> {
        self.notices.lock().unwrap().clone()
    }

    fn fail(&self, failure: String) -> String {
        self.failures.lock().unwrap().push(failure.clone());
        failure
    }

    /// The stored entry a write may replace. Bytes the store cannot read and
    /// a stored value that is not a setting are recorded as a failure and are
    /// never replaced: only absence or a readable setting can be overwritten.
    fn replaceable(&self, key: &str, purpose: &str) -> Result<Option<Entry>, String> {
        match self.backing.read(key) {
            Ok(Some(entry)) if decode(&entry.text).is_none() => Err(self.fail(format!(
                "refused to {purpose} `{key}`: the stored value is corrupt (not a setting) and was left in place"
            ))),
            Ok(current) => Ok(current),
            Err(e) => Err(self.fail(format!(
                "refused to {purpose} `{key}`: the stored value could not be read and was left in place: {e}"
            ))),
        }
    }

    fn published(&self, key: &str, durability: &Durability) {
        if let Durability::Published(reason) = durability {
            self.notices.lock().unwrap().push(format!(
                "`{key}` is published but not proven durable: {reason}"
            ));
        }
    }

    /// Write a field's next value before its action runs, replacing exactly
    /// the stored value it read. Returns what compensation needs.
    pub(crate) fn prepare(
        &self,
        plan: &Plan,
        slot: SlotsId,
        value: &str,
    ) -> Result<Prepared, String> {
        let key = plan.str(plan.slot(slot).name);
        let text = format!("s:{value}");
        for _ in 0..4 {
            let current = self.replaceable(key, "save")?;
            let expect = Expect::Current(current.as_ref().map(|e| e.stamp.clone()));
            match self.backing.write(key, Some(&text), expect) {
                Ok(Written::Committed {
                    stamp: Some(published),
                    durability,
                }) => {
                    self.published(key, &durability);
                    *self.staged.lock().unwrap() = Some((slot, value.to_owned()));
                    return Ok(Prepared {
                        previous: current.map(|e| e.text),
                        published,
                    });
                }
                Ok(Written::Committed { stamp: None, .. }) => {
                    return Err(self.fail(format!(
                        "could not save `{key}`: the store did not stamp the value"
                    )))
                }
                // Another window saved between the read and the write.
                Ok(Written::Stale { .. }) => continue,
                Err(e) => return Err(self.fail(format!("could not save `{key}`: {e}"))),
            }
        }
        Err(self.fail(format!(
            "could not save `{key}`: other windows kept changing it"
        )))
    }

    /// Finish a prepared commit. When the engine did not apply the value,
    /// restore the previous stored text unless a newer save replaced it.
    pub(crate) fn finish(
        &self,
        plan: &Plan,
        slot: SlotsId,
        prepared: Prepared,
        applied: bool,
    ) -> Result<(), String> {
        self.staged.lock().unwrap().take();
        if applied {
            return Ok(());
        }
        let key = plan.str(plan.slot(slot).name);
        let expect = Expect::Current(Some(prepared.published));
        match self
            .backing
            .write(key, prepared.previous.as_deref(), expect)
        {
            Ok(Written::Committed { durability, .. }) => {
                self.published(key, &durability);
                Ok(())
            }
            Ok(Written::Stale { .. }) => {
                self.notices.lock().unwrap().push(format!(
                    "`{key}` was not restored: another window saved a newer value"
                ));
                Ok(())
            }
            Err(e) => Err(self.fail(format!("could not restore `{key}`: {e}"))),
        }
    }
}

impl exact_core_plan::RootSettings for Settings {
    fn load(&self, plan: &Plan, id: SlotsId) -> Option<Value> {
        let key = plan.str(plan.slot(id).name);
        // The engine's load has no failure channel; record failures visibly
        // and let the declared initializer stand.
        match self.backing.read(key) {
            Ok(None) => None,
            Ok(Some(entry)) => decode(&entry.text).or_else(|| {
                self.fail(format!(
                    "could not load `{key}`: stored value is not a setting"
                ));
                None
            }),
            Err(e) => {
                self.fail(format!("could not load `{key}`: {e}"));
                None
            }
        }
    }

    fn save(&self, plan: &Plan, id: SlotsId, value: &Value) {
        {
            let mut staged = self.staged.lock().unwrap();
            if staged
                .as_ref()
                .is_some_and(|(slot, text)| *slot == id && value.as_str() == Some(text))
            {
                // Already written before the engine applied the field's action.
                staged.take();
                return;
            }
        }
        let key = plan.str(plan.slot(id).name);
        // The engine's save has no failure channel; record failures visibly.
        let Some(text) = encode(value) else {
            self.fail(format!(
                "Windows field settings cannot store the value of `{key}`"
            ));
            return;
        };
        // The save is unconditional, but it replaces only what it read and
        // found readable. A corrupt or unreadable record is never overwritten,
        // even after load let the declared initializer stand in for it.
        for _ in 0..4 {
            let Ok(current) = self.replaceable(key, "save") else {
                return;
            };
            let expect = Expect::Current(current.map(|e| e.stamp));
            match self.backing.write(key, Some(&text), expect) {
                Ok(Written::Committed { durability, .. }) => {
                    self.published(key, &durability);
                    return;
                }
                // Another window saved between the read and the write; this
                // later save still wins once it has read that value.
                Ok(Written::Stale { .. }) => continue,
                Err(e) => {
                    self.fail(format!("could not save `{key}`: {e}"));
                    return;
                }
            }
        }
        self.fail(format!(
            "could not save `{key}`: other windows kept changing it"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use exact_core_plan::RootSettings;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, AtomicUsize};

    /// Stamped test storage that can refuse writes or let "another window"
    /// save just before its next write.
    #[derive(Default)]
    struct Memory {
        values: Mutex<HashMap<String, Entry>>,
        fail: AtomicBool,
        writes: AtomicUsize,
        next: AtomicUsize,
        intervene: Mutex<Option<(String, String)>>,
    }

    impl Memory {
        fn text(&self, key: &str) -> Option<String> {
            self.values.lock().unwrap().get(key).map(|e| e.text.clone())
        }
        fn put(&self, key: &str, value: Option<&str>) {
            self.write(key, value, Expect::Any).unwrap();
        }
    }

    impl Backing for Memory {
        fn read(&self, key: &str) -> Result<Option<Entry>, StoreError> {
            check_key(key)?;
            Ok(self.values.lock().unwrap().get(key).cloned())
        }
        fn write(
            &self,
            key: &str,
            value: Option<&str>,
            expect: Expect,
        ) -> Result<Written, StoreError> {
            check_key(key)?;
            if self.fail.load(Ordering::SeqCst) {
                return Err(StoreError::Io("disk full".into()));
            }
            let pending = self.intervene.lock().unwrap().take();
            if let Some((k, v)) = pending {
                self.write(&k, Some(&v), Expect::Any)?;
            }
            let mut values = self.values.lock().unwrap();
            let current = values.get(key).map(|e| e.stamp.clone());
            if let Expect::Current(expected) = expect {
                if expected != current {
                    return Ok(Written::Stale { current });
                }
            }
            self.writes.fetch_add(1, Ordering::SeqCst);
            let stamp = match value {
                Some(text) => {
                    let stamp = Stamp(format!("{:x}", self.next.fetch_add(1, Ordering::SeqCst)));
                    let entry = Entry {
                        text: text.into(),
                        stamp: stamp.clone(),
                    };
                    values.insert(key.into(), entry);
                    Some(stamp)
                }
                None => {
                    values.remove(key);
                    None
                }
            };
            Ok(Written::Committed {
                stamp,
                durability: Durability::Durable,
            })
        }
    }

    fn slot(plan: &Plan, name: &str) -> SlotsId {
        SlotsId(
            plan.slots
                .iter()
                .position(|s| plan.str(s.name) == name)
                .unwrap() as u32,
        )
    }

    fn host_plan() -> (Plan, SlotsId, SlotsId) {
        let plan = contract::compile(
            "component App:\n  state host = \"\" persist\n  state on = true persist\n  view:\n    text \"x\"\n",
        )
        .unwrap();
        let (host, on) = (slot(&plan, "host"), slot(&plan, "on"));
        (plan, host, on)
    }

    fn store() -> (tempfile::TempDir, FileBacking) {
        let dir = tempfile::tempdir().unwrap();
        let files = FileBacking::new(dir.path().join("settings"));
        (dir, files)
    }

    fn text(files: &FileBacking, key: &str) -> Option<String> {
        files.read(key).unwrap().map(|e| e.text)
    }

    fn put(files: &FileBacking, key: &str, value: Option<&str>) -> Written {
        files.write(key, value, Expect::Any).unwrap()
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn prepared_commits_are_compensated_and_failures_are_recorded() {
        let (plan, host, on) = host_plan();
        let memory = Arc::new(Memory::default());
        memory.put("host", Some("s:old"));
        let settings = Settings::new(memory.clone());
        assert_eq!(settings.load(&plan, host), Some(Value::str("old")));

        // Written before the engine applies it; the engine's save is not repeated.
        let prepared = settings.prepare(&plan, host, "new").unwrap();
        assert_eq!(prepared.previous(), Some("s:old"));
        assert_eq!(memory.text("host").as_deref(), Some("s:new"));
        settings.save(&plan, host, &Value::str("new"));
        assert_eq!(memory.writes.load(Ordering::SeqCst), 2);
        settings.finish(&plan, host, prepared, true).unwrap();
        assert_eq!(memory.text("host").as_deref(), Some("s:new"));

        // An action the engine did not apply restores the previous value.
        let prepared = settings.prepare(&plan, host, "newer").unwrap();
        settings.finish(&plan, host, prepared, false).unwrap();
        assert_eq!(memory.text("host").as_deref(), Some("s:new"));
        memory.put("host", None);
        let prepared = settings.prepare(&plan, host, "x").unwrap();
        assert_eq!(prepared.previous(), None);
        settings.finish(&plan, host, prepared, false).unwrap();
        assert_eq!(memory.text("host"), None);

        // A refused write changes nothing and is recorded.
        memory.fail.store(true, Ordering::SeqCst);
        assert!(settings.prepare(&plan, host, "y").is_err());
        assert_eq!(memory.text("host"), None);
        assert_eq!(settings.failures().len(), 1);
        // The engine's infallible save records its failures too.
        settings.save(&plan, on, &Value::Bool(false));
        assert_eq!(settings.failures().len(), 2);
        memory.fail.store(false, Ordering::SeqCst);
        settings.save(&plan, on, &Value::Bool(false));
        assert_eq!(memory.text("on").as_deref(), Some("b:false"));
        assert_eq!(settings.load(&plan, on), Some(Value::Bool(false)));
        settings.save(&plan, host, &Value::List(vec![Value::str("a")].into()));
        assert_eq!(settings.failures().len(), 3);
        assert_eq!(memory.text("host"), None);
        assert!(settings.notices().is_empty());
    }

    #[test]
    fn engine_save_fails_closed_over_corrupt_or_unreadable_state() {
        let (plan, host, on) = host_plan();
        let (_dir, files) = store();
        let files = Arc::new(files);
        put(&files, "on", Some("b:true"));
        let path = files.directory().join("host.value");
        let cases: [&[u8]; 4] = [
            // Headerless bytes, as an older or foreign writer left them.
            b"s:legacy without a header",
            // A valid record whose value is not a setting.
            b"exact-setting 1 ab\nq:not a setting",
            // A record that is not UTF-8.
            b"exact-setting 1 ab\ns:\xff\xfe",
            // A record with a malformed stamp.
            b"exact-setting 1 zz!\ns:v",
        ];
        for (n, original) in cases.into_iter().enumerate() {
            fs::write(&path, original).unwrap();
            let settings = Settings::new(files.clone());
            // Load lets the declared initializer stand and records why.
            assert_eq!(settings.load(&plan, host), None);
            assert_eq!(settings.failures().len(), 1, "case {n}");
            // The engine's unconditional save after that fallback must not
            // replace the record; it records an explicit failure instead.
            settings.save(&plan, host, &Value::str("initial"));
            assert_eq!(fs::read(&path).unwrap(), original, "case {n}");
            let failures = settings.failures();
            assert_eq!(failures.len(), 2, "case {n}: {failures:?}");
            assert!(
                failures[1].starts_with("refused to save `host`")
                    && failures[1].contains("left in place"),
                "case {n}: {failures:?}"
            );
            // A field commit is refused the same way.
            assert!(settings.prepare(&plan, host, "typed").is_err());
            assert_eq!(fs::read(&path).unwrap(), original, "case {n}");
            // The backing itself never replaces a record it cannot read, even
            // when asked for last-writer-wins. (Case 1 is a readable record
            // whose value only the settings layer rejects.)
            if n != 1 {
                assert!(files.write("host", Some("s:x"), Expect::Any).is_err());
                assert_eq!(fs::read(&path).unwrap(), original, "case {n}");
            }
            // Other, readable settings still save.
            settings.save(&plan, on, &Value::Bool(false));
            assert_eq!(text(&files, "on").as_deref(), Some("b:false"));
            settings.save(&plan, on, &Value::Bool(true));
            assert_eq!(settings.failures().len(), 3, "case {n}");
            assert!(names(files.directory())
                .iter()
                .all(|name| !name.ends_with(".staging")));
        }
        // An unreadable location (a directory where the value belongs) is
        // reported and left in place too.
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        let settings = Settings::new(files.clone());
        settings.save(&plan, host, &Value::str("x"));
        assert!(path.is_dir());
        assert!(settings.failures()[0].contains("could not be read"));

        // A backing that does not parse its records is checked by the
        // settings layer: a stored value that is not a setting is kept.
        let memory = Arc::new(Memory::default());
        memory.put("host", Some("garbage"));
        let settings = Settings::new(memory.clone());
        assert_eq!(settings.load(&plan, host), None);
        settings.save(&plan, host, &Value::str("initial"));
        assert_eq!(memory.text("host").as_deref(), Some("garbage"));
        assert!(settings.failures()[1].contains("corrupt"));
        // Absence is not corruption: a missing value is created.
        memory.put("host", None);
        settings.save(&plan, host, &Value::str("initial"));
        assert_eq!(memory.text("host").as_deref(), Some("s:initial"));
        assert_eq!(settings.failures().len(), 2);
    }

    #[test]
    fn compensation_never_overwrites_a_newer_save_and_stale_input_rereads() {
        let (plan, host, _) = host_plan();
        let memory = Arc::new(Memory::default());
        memory.put("host", Some("s:old"));
        let (a, b) = (Settings::new(memory.clone()), Settings::new(memory.clone()));

        // Window b saves while window a's commit is still unapplied: a's
        // compensation must not restore "old" over b's newer value.
        let prepared = a.prepare(&plan, host, "from-a").unwrap();
        b.save(&plan, host, &Value::str("from-b"));
        a.finish(&plan, host, prepared, false).unwrap();
        assert_eq!(memory.text("host").as_deref(), Some("s:from-b"));
        assert!(a.notices()[0].contains("another window saved a newer value"));
        assert!(a.failures().is_empty() && b.failures().is_empty());

        // Stale native input: another window saves between this window's read
        // and write. The compare-and-swap refuses, the commit re-reads, and
        // compensation restores what it actually replaced.
        *memory.intervene.lock().unwrap() = Some(("host".into(), "s:between".into()));
        let prepared = a.prepare(&plan, host, "typed").unwrap();
        assert_eq!(prepared.previous(), Some("s:between"));
        assert_eq!(memory.text("host").as_deref(), Some("s:typed"));
        a.finish(&plan, host, prepared, false).unwrap();
        assert_eq!(memory.text("host").as_deref(), Some("s:between"));
    }

    #[test]
    fn file_backing_replaces_and_removes_values() {
        let (_dir, files) = store();
        assert_eq!(files.read("sshHost"), Ok(None));
        assert!(matches!(
            put(&files, "sshHost", Some("s:example.org")),
            Written::Committed {
                stamp: Some(_),
                durability: Durability::Durable
            }
        ));
        assert_eq!(text(&files, "sshHost").as_deref(), Some("s:example.org"));
        put(&files, "sshHost", Some("s:10.0.0.2"));
        assert_eq!(text(&files, "sshHost").as_deref(), Some("s:10.0.0.2"));
        assert!(matches!(
            put(&files, "sshHost", None),
            Written::Committed { stamp: None, .. }
        ));
        assert_eq!(files.read("sshHost"), Ok(None));
        put(&files, "sshHost", None);
        for key in ["../escape", "", "a.b", &"a".repeat(MAX_KEY_BYTES + 1)] {
            assert!(matches!(
                files.write(key, Some("s:x"), Expect::Any),
                Err(StoreError::InvalidKey(_))
            ));
            assert!(matches!(files.read(key), Err(StoreError::InvalidKey(_))));
        }
        put(&files, &"a".repeat(MAX_KEY_BYTES), Some("s:x"));
        // The file is flushed before it is renamed, then the directory.
        files.steps.lock().unwrap().clear();
        put(&files, "sshHost", Some("s:ordered"));
        let steps = std::mem::take(&mut *files.steps.lock().unwrap());
        assert_eq!(
            steps,
            ["file flushed", "renamed", "directory flushed"][..if cfg!(unix) { 3 } else { 2 }]
        );
        assert!(names(files.directory())
            .iter()
            .all(|n| !n.ends_with(".staging")));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(files.directory())
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o700);
        }
    }

    #[test]
    fn file_backing_distinguishes_absent_corrupt_encoding_and_bounds() {
        let (_dir, files) = store();
        assert_eq!(files.read("k"), Ok(None));
        put(&files, "k", Some("s:v"));
        let path = files.directory().join("k.value");
        fs::write(&path, "s:legacy without a header").unwrap();
        assert!(matches!(files.read("k"), Err(StoreError::Corrupt(_))));
        fs::write(&path, b"exact-setting 1 ab\ns:\xff\xfe").unwrap();
        assert!(matches!(
            files.read("k"),
            Err(StoreError::InvalidEncoding(_))
        ));
        fs::write(&path, "exact-setting 1 zz!\ns:v").unwrap();
        assert!(matches!(files.read("k"), Err(StoreError::Corrupt(_))));
        let long = format!("exact-setting 1 ab\ns:{}", "x".repeat(MAX_VALUE_BYTES));
        fs::write(&path, long).unwrap();
        assert!(matches!(files.read("k"), Err(StoreError::TooLarge { .. })));
        fs::write(&path, vec![b'x'; MAX_VALUE_BYTES + 200]).unwrap();
        assert!(matches!(files.read("k"), Err(StoreError::TooLarge { .. })));
        let over = "x".repeat(MAX_VALUE_BYTES + 1);
        assert!(matches!(
            files.write("k", Some(&over), Expect::Any),
            Err(StoreError::TooLarge { .. })
        ));
        // A compare-and-swap over unreadable bytes reports them, never
        // mistaking them for absence, and leaves them in place.
        fs::write(&path, "garbage").unwrap();
        assert!(matches!(
            files.write("k", Some("s:new"), Expect::Current(None)),
            Err(StoreError::Corrupt(_))
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), "garbage");
        // A directory where the value belongs is refused, not read as absent.
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(matches!(files.read("k"), Err(StoreError::Unsafe(_))));
        assert!(matches!(
            files.write("k", Some("s:x"), Expect::Any),
            Err(StoreError::Unsafe(_))
        ));
    }

    #[cfg(unix)]
    #[test]
    fn file_backing_reports_permission_failures() {
        use std::os::unix::fs::PermissionsExt;
        let (_dir, files) = store();
        put(&files, "k", Some("s:v"));
        let path = files.directory().join("k.value");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        let unreadable = files.read("k");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(
            matches!(unreadable, Err(StoreError::PermissionDenied(_))),
            "{unreadable:?}"
        );
        assert_eq!(text(&files, "k").as_deref(), Some("s:v"));
        let dir = files.directory().to_owned();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).unwrap();
        let refused = files.write("k", Some("s:w"), Expect::Any);
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(
            matches!(refused, Err(StoreError::PermissionDenied(_))),
            "{refused:?}"
        );
        assert_eq!(text(&files, "k").as_deref(), Some("s:v"));
    }

    #[cfg(unix)]
    #[test]
    fn file_backing_refuses_links_and_foreign_directories() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let t = tempfile::tempdir().unwrap();
        let outside = "exact-setting 1 ab\ns:outside";
        let real = t.path().join("real");
        fs::create_dir(&real).unwrap();
        fs::set_permissions(&real, fs::Permissions::from_mode(0o700)).unwrap();
        fs::write(real.join("k.value"), outside).unwrap();

        // A linked settings directory.
        symlink(&real, t.path().join("linked")).unwrap();
        let linked = FileBacking::new(t.path().join("linked"));
        assert!(matches!(linked.read("k"), Err(StoreError::Unsafe(_))));
        assert!(matches!(
            linked.write("k", Some("s:x"), Expect::Any),
            Err(StoreError::Unsafe(_))
        ));
        assert_eq!(fs::read_to_string(real.join("k.value")).unwrap(), outside);

        // A linked value and a linked lock.
        let (_d, files) = store();
        put(&files, "other", Some("s:o"));
        let target = t.path().join("target");
        fs::write(&target, outside).unwrap();
        symlink(&target, files.directory().join("k.value")).unwrap();
        assert!(matches!(files.read("k"), Err(StoreError::Unsafe(_))));
        assert!(matches!(
            files.write("k", Some("s:x"), Expect::Any),
            Err(StoreError::Unsafe(_))
        ));
        assert!(fs::symlink_metadata(files.directory().join("k.value"))
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(fs::read_to_string(&target).unwrap(), outside);
        fs::remove_file(files.directory().join(LOCK)).unwrap();
        symlink(&target, files.directory().join(LOCK)).unwrap();
        assert!(matches!(
            files.write("other", Some("s:x"), Expect::Any),
            Err(StoreError::Unsafe(_))
        ));
        assert_eq!(text(&files, "other").as_deref(), Some("s:o"));

        // A directory others may write, and a file where the directory belongs.
        let open = t.path().join("open");
        fs::create_dir(&open).unwrap();
        fs::set_permissions(&open, fs::Permissions::from_mode(0o777)).unwrap();
        let shared = FileBacking::new(&open);
        assert!(matches!(shared.read("k"), Err(StoreError::Unsafe(_))));
        assert!(matches!(
            shared.write("k", Some("s:x"), Expect::Any),
            Err(StoreError::Unsafe(_))
        ));
        assert!(names(&open).is_empty());
        let plain = t.path().join("plain");
        fs::write(&plain, "x").unwrap();
        assert!(matches!(
            FileBacking::new(&plain).read("k"),
            Err(StoreError::Unsafe(_))
        ));
    }

    #[test]
    fn injected_failures_keep_the_committed_value_and_foreign_staging_files() {
        let (_dir, files) = store();
        put(&files, "host", Some("s:kept"));
        let dir = files.directory().to_owned();
        let foreign = [".host.value.tmp", ".host.0-0-0-0.staging", "host.value.tmp"];
        for name in foreign {
            fs::write(dir.join(name), format!("foreign {name}")).unwrap();
        }
        for fault in [Fault::Write, Fault::Sync, Fault::Rename] {
            files.inject(fault);
            let error = files
                .write("host", Some("s:lost"), Expect::Any)
                .unwrap_err();
            assert!(
                matches!(&error, StoreError::Io(m) if m.contains("injected")),
                "{fault:?}: {error}"
            );
            assert_eq!(text(&files, "host").as_deref(), Some("s:kept"));
        }
        files.inject(Fault::Read);
        assert!(matches!(files.read("host"), Err(StoreError::Io(_))));
        assert_eq!(text(&files, "host").as_deref(), Some("s:kept"));
        // A compare-and-swap whose read fails changes nothing.
        let kept = files.read("host").unwrap().unwrap().stamp;
        files.inject(Fault::Read);
        assert!(files
            .write("host", Some("s:lost"), Expect::Current(Some(kept)))
            .is_err());
        assert_eq!(text(&files, "host").as_deref(), Some("s:kept"));
        // A failed directory flush is reported as published, not durable.
        files.inject(Fault::DirectorySync);
        assert!(matches!(
            put(&files, "host", Some("s:visible")),
            Written::Committed {
                durability: Durability::Published(_),
                ..
            }
        ));
        assert_eq!(text(&files, "host").as_deref(), Some("s:visible"));
        // Only the writer's own staging files were removed.
        for name in foreign {
            assert_eq!(
                fs::read_to_string(dir.join(name)).unwrap(),
                format!("foreign {name}")
            );
        }
        assert_eq!(
            names(&dir),
            [
                ".host.0-0-0-0.staging",
                ".host.value.tmp",
                ".settings.lock",
                "host.value",
                "host.value.tmp"
            ]
        );
    }

    #[test]
    fn a_held_lock_is_reported_busy_not_bypassed() {
        let (_dir, files) = store();
        put(&files, "k", Some("s:a"));
        let lock = File::options()
            .read(true)
            .write(true)
            .open(files.directory().join(LOCK))
            .unwrap();
        lock.lock().unwrap();
        assert!(matches!(
            files.write("k", Some("s:b"), Expect::Any),
            Err(StoreError::Busy(_))
        ));
        assert_eq!(text(&files, "k").as_deref(), Some("s:a"));
        drop(lock);
        put(&files, "k", Some("s:b"));
        assert_eq!(text(&files, "k").as_deref(), Some("s:b"));
    }

    #[test]
    fn concurrent_windows_serialize_compare_and_swap_commits() {
        const WINDOWS: usize = 4;
        const EACH: usize = 20;
        let (_dir, first) = store();
        put(&first, "count", Some("n:0"));
        let root = first.directory().to_owned();
        let handles: Vec<_> = (0..WINDOWS)
            .map(|w| {
                let root = root.clone();
                std::thread::spawn(move || {
                    // Each window adopts the same root through its own backing.
                    let files = FileBacking::new(root);
                    for i in 0..EACH {
                        loop {
                            let entry = files.read("count").unwrap().unwrap();
                            let n: usize = entry.text[2..].parse().unwrap();
                            let next = format!("n:{}", n + 1);
                            let expect = Expect::Current(Some(entry.stamp));
                            match files.write("count", Some(&next), expect).unwrap() {
                                Written::Committed { .. } => break,
                                Written::Stale { .. } => continue,
                            }
                        }
                        files
                            .write("last", Some(&format!("s:{w}-{i}")), Expect::Any)
                            .unwrap();
                    }
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
        let total = format!("n:{}", WINDOWS * EACH);
        assert_eq!(text(&first, "count").as_deref(), Some(total.as_str()));
        let last = text(&first, "last").unwrap();
        assert!(last.ends_with(&format!("-{}", EACH - 1)), "{last}");
        assert_eq!(
            names(&root),
            [".settings.lock", "count.value", "last.value"]
        );
    }

    #[test]
    fn windows_on_one_root_adopt_values_and_newer_saves_win() {
        let (plan, host, _) = host_plan();
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("settings");
        let a = Settings::new(Arc::new(FileBacking::new(&root)));
        let b_files = Arc::new(FileBacking::new(&root));
        let b = Settings::new(b_files.clone());
        assert_eq!(a.load(&plan, host), None);
        let prepared = a.prepare(&plan, host, "a.example").unwrap();
        a.finish(&plan, host, prepared, true).unwrap();
        // The second window adopts the same root.
        assert_eq!(b.load(&plan, host), Some(Value::str("a.example")));

        // A newer save from b wins over a's compensation.
        let prepared = a.prepare(&plan, host, "a.second").unwrap();
        assert_eq!(prepared.previous(), Some("s:a.example"));
        b.save(&plan, host, &Value::str("b.newer"));
        a.finish(&plan, host, prepared, false).unwrap();
        assert_eq!(a.load(&plan, host), Some(Value::str("b.newer")));
        assert!(a.notices().iter().any(|n| n.contains("another window")));
        // Without interference compensation restores.
        let prepared = b.prepare(&plan, host, "b.refused").unwrap();
        b.finish(&plan, host, prepared, false).unwrap();
        assert_eq!(a.load(&plan, host), Some(Value::str("b.newer")));

        // A failed read refuses the commit before anything is written.
        b_files.inject(Fault::Read);
        let refused = b.prepare(&plan, host, "never").unwrap_err();
        assert!(refused.contains("could not read"), "{refused}");
        assert_eq!(a.load(&plan, host), Some(Value::str("b.newer")));
        // A corrupt value is reported, never mistaken for absence or replaced.
        fs::write(root.join("host.value"), "garbage").unwrap();
        assert_eq!(a.load(&plan, host), None);
        assert!(a.failures().iter().any(|f| f.contains("corrupt")));
        assert!(b.prepare(&plan, host, "x").unwrap_err().contains("corrupt"));
        assert_eq!(
            fs::read_to_string(root.join("host.value")).unwrap(),
            "garbage"
        );
        #[cfg(unix)]
        assert!(!a
            .notices()
            .iter()
            .chain(b.notices().iter())
            .any(|n| n.contains("not proven durable")));
    }
}
