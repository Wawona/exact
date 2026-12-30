//! Typed native child views from rooted `modules/<pkg>/windows/lib.rs` providers.
//!
//! This is the one provider binding and mount lifecycle shared by the Windows
//! hosts: the general `exact-windows` host (routes and mounted fields) and the
//! `exact-windows-form` trial both use these types, so neither keeps its own
//! registry or a second record of what is mounted. The crate depends on neither
//! host, so there is no dependency cycle.
//!
//! A Windows presenter is built with its providers compiled in: the generated
//! `api` of each package registers its views under their host tags together with
//! the schema and implementation digests of the release it was built from.
//! [`Registry::bind`] refuses a plan whose views have no bound provider, and a
//! provider that is stale or mismatched with that release, before anything is
//! mounted. [`Mounts`] owns each mounted child: the host creates a frame window
//! per view, the provider creates exactly one child inside it, and unmounting
//! revokes the view's events, drops the provider and destroys the frame with its
//! subtree. Nothing here is Win32 specific; the Win32 frame lives with the form
//! window, so the lifecycle and refusals are tested on every host.
use display::Rect;
use exact_core_plan::vocab::{NodeType, PropId};
use exact_module_schema::{local::Release, Target};
use exact_plan::{BindingKind, NodesId, NodesRow, Plan};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::rc::Rc;

#[cfg(windows)]
pub mod win32;

/// A mounted native view: its node at one generation in one session. A new
/// route visit or conditional instance gets a new generation, so it is a new
/// view: the old mount is retired, and its late events can never reach the new one.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ViewId {
    pub session: u64,
    pub generation: u32,
    pub node: u32,
}

/// A window handle as the provider and the host exchange it.
pub type Hwnd = isize;
/// The engine's property payload: every value arrives as a string.
pub type Props = BTreeMap<String, String>;
pub type Factory = fn(Parent, Events) -> Result<Box<dyn View>, String>;

/// One mounted provider view. Generated code implements it from the typed
/// `Implementation` of `windows/lib.rs`.
pub trait View {
    fn hwnd(&self) -> Hwnd;
    fn apply(&mut self, props: &Props) -> Result<(), String>;
    fn resize(&mut self, _width: i32, _height: i32) {}
    fn notify(&mut self, _code: u32, _control: Hwnd) {}
    /// The window moved to a monitor with another DPI. Areas stay in physical
    /// pixels; a provider that draws text or images may rescale them.
    fn scale(&mut self, _dpi: u32) {}
}

/// The views one package's provider binds, with the release digests its
/// generated adapter was built from.
#[derive(Clone, Copy)]
pub struct Bindings {
    pub package: &'static str,
    pub schema: &'static str,
    pub implementation: &'static str,
    /// The SHA-256 of the exact provider source bytes this binary compiled as
    /// the package's implementation (the generator's single capture of its
    /// rooted `windows/lib.rs`). Stand-in bindings that compiled no provider
    /// source leave it empty, and a packaged artifact with one is refused.
    pub source_sha256: &'static str,
    pub views: &'static [(&'static str, Factory)],
}

/// What a presenter build compiled in: its release and its providers.
#[derive(Clone, Copy)]
pub struct Package {
    pub release: &'static str,
    pub bindings: &'static [Bindings],
}

/// The host-owned frame a provider creates its one child in.
#[derive(Clone, Copy, Debug)]
pub struct Parent(Hwnd);

impl Parent {
    pub fn hwnd(&self) -> Hwnd {
        self.0
    }
}

/// A typed event payload.
#[derive(Clone, Debug, PartialEq)]
pub enum Payload {
    Unit,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    Absent,
}

impl<T: Into<Payload>> From<Option<T>> for Payload {
    fn from(value: Option<T>) -> Self {
        value.map_or(Payload::Absent, Into::into)
    }
}

impl From<bool> for Payload {
    fn from(v: bool) -> Self {
        Self::Bool(v)
    }
}
impl From<i64> for Payload {
    fn from(v: i64) -> Self {
        Self::Int(v)
    }
}
impl From<f64> for Payload {
    fn from(v: f64) -> Self {
        Self::Float(v)
    }
}
impl From<String> for Payload {
    fn from(v: String) -> Self {
        Self::Text(v)
    }
}

impl Payload {
    fn json(&self) -> Option<Option<serde_json::Value>> {
        use serde_json::Value;
        Some(match self {
            Self::Unit => None,
            Self::Absent => Some(Value::Null),
            Self::Bool(b) => Some(Value::Bool(*b)),
            Self::Int(n) => Some(Value::from(*n)),
            Self::Float(f) => Some(Value::from(serde_json::Number::from_f64(*f)?)),
            Self::Text(s) => Some(Value::String(s.clone())),
        })
    }
}

/// Typed readers over one payload. Generated code names every declared prop,
/// so an undeclared or mistyped value is refused rather than ignored.
pub struct Fields<'a>(&'a Props);

impl<'a> Fields<'a> {
    pub fn new(props: &'a Props, declared: &[&str]) -> Result<Self, String> {
        if let Some(key) = props
            .keys()
            .find(|k| !k.starts_with("@exact:") && !declared.contains(&k.as_str()))
        {
            return Err(format!("undeclared Windows view property {key}"));
        }
        Ok(Self(props))
    }

    fn raw(&self, name: &str) -> Result<&'a str, String> {
        self.0
            .get(name)
            .map(String::as_str)
            .ok_or_else(|| format!("missing Windows view property {name}"))
    }

    fn typed<T>(
        &self,
        name: &str,
        parse: impl Fn(&str) -> Option<T>,
        ty: &str,
    ) -> Result<T, String> {
        parse(self.raw(name)?).ok_or_else(|| format!("Windows view property {name} must be {ty}"))
    }

    fn optional<T>(
        &self,
        name: &str,
        read: impl Fn(&Self, &str) -> Result<T, String>,
    ) -> Result<Option<T>, String> {
        if self.0.contains_key(name) {
            read(self, name).map(Some)
        } else {
            Ok(None)
        }
    }

    pub fn string(&self, name: &str) -> Result<String, String> {
        self.raw(name).map(str::to_owned)
    }
    pub fn bool(&self, name: &str) -> Result<bool, String> {
        self.typed(
            name,
            |s| match s {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            },
            "a boolean",
        )
    }
    pub fn int(&self, name: &str) -> Result<i64, String> {
        self.typed(
            name,
            |s| {
                s.parse::<i64>().ok().or_else(|| {
                    let f = s.parse::<f64>().ok()?;
                    (f.fract() == 0. && f.abs() < 9.007_199_254_740_992e15).then_some(f as i64)
                })
            },
            "an int",
        )
    }
    pub fn float(&self, name: &str) -> Result<f64, String> {
        self.typed(
            name,
            |s| s.parse::<f64>().ok().filter(|f| f.is_finite()),
            "a finite float",
        )
    }
    pub fn optional_string(&self, name: &str) -> Result<Option<String>, String> {
        self.optional(name, Self::string)
    }
    pub fn optional_bool(&self, name: &str) -> Result<Option<bool>, String> {
        self.optional(name, Self::bool)
    }
    pub fn optional_int(&self, name: &str) -> Result<Option<i64>, String> {
        self.optional(name, Self::int)
    }
    pub fn optional_float(&self, name: &str) -> Result<Option<f64>, String> {
        self.optional(name, Self::float)
    }
}

/// Pending events per mount, as on the Linux host.
const PENDING: usize = 32;

struct Lease {
    mounted: Cell<bool>,
    pending: Cell<usize>,
}

/// An engine event a mounted view raised, addressed to its node and generation.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub id: ViewId,
    pub value: String,
}

/// Typed events of one mount. After unmount or failure every emit is dropped.
#[derive(Clone)]
pub struct Events {
    id: ViewId,
    lease: Rc<Lease>,
    outbox: Rc<RefCell<Vec<Message>>>,
}

impl Events {
    pub fn emit(&self, name: &str, payload: Payload) {
        let lease = &self.lease;
        if !lease.mounted.get() || lease.pending.get() >= PENDING {
            return;
        }
        let Some(arg) = payload.json() else { return };
        let args: Vec<_> = arg.into_iter().collect();
        lease.pending.set(lease.pending.get() + 1);
        self.outbox.borrow_mut().push(Message {
            id: self.id,
            value: serde_json::json!({"exact:event": name, "args": args}).to_string(),
        });
    }
}

/// The window operations a mount needs from its host.
pub trait Windowing {
    /// A new frame owned by `owner`, hidden until placed.
    fn frame(&self, owner: Hwnd) -> Result<Hwnd, String>;
    /// Stamp a new frame with its mount's token before the provider opens in
    /// it, so a notification its child raises is captured with that token (see
    /// [`Notification`]). A window tree that captures nothing keeps the default.
    fn bind(&self, _frame: Hwnd, _token: u64) -> Result<(), String> {
        Ok(())
    }
    /// Whether `child` is a direct child of `frame`.
    fn owns(&self, frame: Hwnd, child: Hwnd) -> bool;
    fn place(&self, frame: Hwnd, area: Rect) -> Result<(), String>;
    /// Destroy the frame and everything inside it.
    fn destroy(&self, frame: Hwnd);
}

/// Admit one `NativeView` node for a host that can present native children:
/// a leaf with a constant tag that a local package declares. Returns the tag.
/// Without the native scene the engine stages no payload, so it is refused.
pub fn admit_node<'a>(plan: &'a Plan, id: NodesId, node: &NodesRow) -> Result<&'a str, String> {
    debug_assert_eq!(node.node_type, NodeType::NativeView as u8);
    if !cfg!(exact_native) {
        return Err("Windows native views need the native scene (--cfg exact_native)".into());
    }
    let tag = node
        .bindings
        .iter()
        .map(|id| plan.binding(id))
        .find(|b| b.kind == BindingKind::Prop && b.id == PropId::NativeViewModuleName as u16)
        .and_then(|b| exact_core_plan::native_tables::literal_string(plan, b.expr))
        .ok_or("give each Windows native view a constant module tag")?;
    if plan.view_named(tag).is_none() {
        return Err(format!(
            "{tag} has no local package provider; Windows native views come from modules/<pkg>/windows/lib.rs"
        ));
    }
    if plan.nodes.iter().any(|n| n.parent == Some(id)) {
        return Err(format!("keep {tag} a leaf outside buttons on Windows"));
    }
    Ok(tag)
}

/// Each plan view's tag bound to its provider's factory.
#[derive(Clone, Default)]
pub struct Registry {
    factories: BTreeMap<String, Factory>,
}

fn release(package: &Package) -> Result<Release, String> {
    let release: Release = serde_json::from_str(package.release)
        .map_err(|e| format!("invalid Windows presenter release: {e}"))?;
    if release.target != Target::Windows
        || !release.protocol_routes.is_empty()
        || !release.grants.is_empty()
    {
        return Err("the Windows presenter release is not a typed Windows view release".into());
    }
    Ok(release)
}

impl Registry {
    /// Bind every view the plan uses, or refuse the plan.
    pub fn bind(plan: &Plan, package: Option<&Package>) -> Result<Self, String> {
        let mut registry = Self::default();
        if plan.views.is_empty() && package.is_none_or(|p| p.bindings.is_empty()) {
            return Ok(registry);
        }
        let Some(package) = package else {
            let tag = plan.str(plan.views[0].tag);
            return Err(format!(
                "no Windows provider is bound for {tag}; build the presenter with the app's modules/<pkg>/windows/lib.rs"
            ));
        };
        let release = release(package)?;
        let bound: BTreeSet<_> = package.bindings.iter().map(|b| b.package).collect();
        if bound.len() != package.bindings.len()
            || !release
                .implementations
                .keys()
                .map(String::as_str)
                .eq(bound.iter().copied())
        {
            return Err("Windows providers and the presenter release disagree".into());
        }
        for binding in package.bindings {
            let id = binding.package;
            if release.implementations.get(id).map(String::as_str) != Some(binding.implementation) {
                return Err(format!(
                    "Windows provider for {id} is stale; rebuild the presenter"
                ));
            }
            let mut exports = release
                .surface
                .entries
                .iter()
                .filter(|e| e.package_id == id)
                .peekable();
            if exports.peek().is_none() || exports.any(|e| e.target_schema_digest != binding.schema)
            {
                return Err(format!(
                    "Windows provider schema changed for {id}; rebuild the presenter"
                ));
            }
        }
        for row in plan.views.iter() {
            let tag = plan.str(row.tag);
            let package_id = plan.str(row.package);
            let mut found = package
                .bindings
                .iter()
                .filter(|b| b.package == package_id)
                .flat_map(|b| b.views)
                .filter(|(key, _)| *key == tag);
            let (_, open) = found.next().ok_or_else(|| {
                format!("no Windows provider is bound for {tag} from {package_id}")
            })?;
            if found.next().is_some() {
                return Err(format!("ambiguous Windows view {tag}"));
            }
            registry.factories.insert(tag.to_owned(), *open);
        }
        Ok(registry)
    }

    pub fn tags(&self) -> impl Iterator<Item = &str> {
        self.factories.keys().map(String::as_str)
    }
}

/// The provider package identity format this binding layer accepts. A
/// package generated for another format (another binding ABI) is refused.
pub const PACKAGE_FORMAT: &str = exact_module_schema::local::WINDOWS_PACKAGE_FORMAT;

/// Check a packaged presenter artifact before anything is admitted or any
/// window opens: the plan bytes must be exactly the plan the package was
/// generated for, and the compiled provider bindings must be exactly the ones
/// its manifest records (package, schema digest, implementation digest, the
/// SHA-256 of the provider source bytes compiled in, and view tags, in order,
/// each package and each view once), for the same Windows release. The
/// manifest is decoded strictly as a typed
/// [`WindowsPackageManifest`](exact_module_schema::local::WindowsPackageManifest):
/// the manifest and each provider record must be JSON objects (no positional
/// array), unknown, repeated or mistyped entries are refused, and every recorded digest
/// must be 64 lowercase hex digits equal to the compiled one.
/// [`Registry::bind`] then checks that release against the plan's views.
pub fn admit_artifact(plan: &[u8], manifest: &str, package: &Package) -> Result<(), String> {
    use exact_module_schema::digest::sha256_hex;
    use exact_module_schema::local::{is_sha256_hex, WindowsPackageManifest};
    let refuse = |why: &str| Err(format!("the Windows provider package {why}; rebuild it"));
    // The format and target are read first, so a package for another binding
    // format is named as such even when its identity has other fields.
    let loose: serde_json::Value = match serde_json::from_str(manifest) {
        Ok(m) => m,
        Err(_) => return refuse("has no readable identity"),
    };
    let text = |key: &str| loose.get(key).and_then(|v| v.as_str());
    if text("format") != Some(PACKAGE_FORMAT) {
        return refuse(&format!(
            "was generated for another binding format ({:?}, this host reads {PACKAGE_FORMAT:?})",
            text("format").unwrap_or("none")
        ));
    }
    if text("target") != Some("windows") {
        return refuse(&format!(
            "targets {:?}, not windows",
            text("target").unwrap_or("none")
        ));
    }
    let manifest = match WindowsPackageManifest::decode(manifest) {
        Ok(m) => m,
        Err(e) => return refuse(&format!("has no readable identity ({e})")),
    };
    if manifest.plan_sha256 != sha256_hex(plan) {
        return refuse("was generated for another plan artifact");
    }
    if manifest.release_sha256 != sha256_hex(package.release.as_bytes()) {
        return refuse("and its compiled release disagree");
    }
    let release = release(package)?;
    if manifest.app != release.surface.artifact_id {
        return refuse("names another app than its release");
    }
    let packages: BTreeSet<_> = package.bindings.iter().map(|b| b.package).collect();
    if packages.len() != package.bindings.len() {
        return refuse("binds a package twice");
    }
    if manifest.providers.len() != package.bindings.len() {
        return refuse("and its compiled providers disagree");
    }
    for (recorded, binding) in manifest.providers.iter().zip(package.bindings) {
        let compiled: Vec<&str> = binding.views.iter().map(|(tag, _)| *tag).collect();
        let distinct = |tags: &[&str]| tags.iter().collect::<BTreeSet<_>>().len() == tags.len();
        let tags: Vec<&str> = recorded.views.iter().map(String::as_str).collect();
        if !distinct(&tags) || !distinct(&compiled) {
            return refuse(&format!("lists a view of {} twice", binding.package));
        }
        let digests = [
            (&recorded.schema, binding.schema),
            (&recorded.implementation, binding.implementation),
            (&recorded.source_sha256, binding.source_sha256),
        ];
        if recorded.package != binding.package
            || digests
                .iter()
                .any(|(r, c)| !is_sha256_hex(r) || !is_sha256_hex(c) || r.as_str() != *c)
            || tags != compiled
        {
            return refuse(&format!(
                "and its compiled provider for {} disagree",
                binding.package
            ));
        }
    }
    Ok(())
}

/// One staged native view: its node, its area in the window, and the engine's
/// `tag\0props` payload.
#[derive(Clone, Debug, PartialEq)]
pub struct NativeView {
    pub id: ViewId,
    pub area: Rect,
    pub payload: String,
}

impl NativeView {
    fn split(&self) -> Result<(&str, Props), String> {
        let (tag, json) = self
            .payload
            .split_once('\0')
            .ok_or("invalid Windows view payload")?;
        let props = serde_json::from_str(json)
            .map_err(|e| format!("invalid Windows view properties: {e}"))?;
        Ok((tag, props))
    }
}

/// Mount tokens are never reused in a process, so a notification captured
/// for one mount cannot match another, even if its frame handle is reused.
static TOKENS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// A provider child's notification, captured by its frame while the child
/// was sending it: the window that owns the frame, the frame, the frame's mount
/// token at that moment, the child (a direct child of the frame, on the
/// frame's thread, in this process) and its notification code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Notification {
    pub owner: Hwnd,
    pub frame: Hwnd,
    pub token: u64,
    pub control: Hwnd,
    pub code: u32,
}

/// Why a mounted view shows nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Live,
    Failed(String),
}

struct Mount {
    tag: String,
    frame: Hwnd,
    token: u64,
    lease: Rc<Lease>,
    previous: Option<String>,
    area: Option<Rect>,
    view: Option<Box<dyn View>>,
    state: State,
}

impl Mount {
    fn retire(&mut self, why: Option<String>) {
        self.lease.mounted.set(false);
        if let Some(view) = self.view.take() {
            let _ = catch_unwind(AssertUnwindSafe(|| drop(view)));
        }
        if let Some(why) = why {
            self.state = State::Failed(why);
        }
    }
}

/// The views mounted in one form window. Dropping it unmounts all of them.
pub struct Mounts<W: Windowing> {
    windowing: W,
    owner: Hwnd,
    registry: Registry,
    mounted: BTreeMap<ViewId, Mount>,
    outbox: Rc<RefCell<Vec<Message>>>,
}

impl<W: Windowing> Mounts<W> {
    pub fn new(windowing: W, owner: Hwnd, registry: Registry) -> Self {
        Self {
            windowing,
            owner,
            registry,
            mounted: BTreeMap::new(),
            outbox: Rc::default(),
        }
    }

    /// Mount, update and unmount to match one staged page.
    pub fn reconcile(&mut self, views: &[NativeView]) -> Result<(), String> {
        let staged: BTreeSet<_> = views.iter().map(|v| v.id).collect();
        if staged.len() != views.len() {
            return Err("a Windows view was staged twice".into());
        }
        let gone: Vec<_> = self
            .mounted
            .keys()
            .filter(|id| !staged.contains(id))
            .copied()
            .collect();
        for id in gone {
            self.unmount(id);
        }
        for view in views {
            let (tag, props) = view.split()?;
            if !self.mounted.contains_key(&view.id) {
                let mount = self.mount(view.id, tag)?;
                self.mounted.insert(view.id, mount);
            }
            let windowing = &self.windowing;
            let mount = self.mounted.get_mut(&view.id).unwrap();
            if mount.tag != tag {
                return Err(format!("Windows view {} changed its tag", mount.tag));
            }
            if mount.area != Some(view.area) {
                windowing.place(mount.frame, view.area)?;
                mount.area = Some(view.area);
                if let Some(child) = &mut mount.view {
                    if catch_unwind(AssertUnwindSafe(|| child.resize(view.area.w, view.area.h)))
                        .is_err()
                    {
                        mount.retire(Some("the provider panicked while resizing".into()));
                    }
                }
            }
            if mount.previous.as_deref() == Some(view.payload.as_str()) {
                continue;
            }
            mount.previous = Some(view.payload.clone());
            if let Some(child) = &mut mount.view {
                match catch_unwind(AssertUnwindSafe(|| child.apply(&props))) {
                    Ok(Ok(())) => {}
                    Ok(Err(why)) => mount.retire(Some(why)),
                    Err(_) => mount.retire(Some("the provider panicked while updating".into())),
                }
            }
        }
        Ok(())
    }

    fn mount(&mut self, id: ViewId, tag: &str) -> Result<Mount, String> {
        let open = *self
            .registry
            .factories
            .get(tag)
            .ok_or_else(|| format!("unregistered Windows view {tag}"))?;
        let frame = self.windowing.frame(self.owner)?;
        let token = TOKENS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if let Err(e) = self.windowing.bind(frame, token) {
            self.windowing.destroy(frame);
            return Err(e);
        }
        let lease = Rc::new(Lease {
            mounted: Cell::new(true),
            pending: Cell::new(0),
        });
        let events = Events {
            id,
            lease: lease.clone(),
            outbox: self.outbox.clone(),
        };
        let mut mount = Mount {
            tag: tag.to_owned(),
            frame,
            token,
            lease,
            previous: None,
            area: None,
            view: None,
            state: State::Live,
        };
        match catch_unwind(AssertUnwindSafe(|| open(Parent(frame), events))) {
            Ok(Ok(view)) => {
                let child = view.hwnd();
                mount.view = Some(view);
                if !self.windowing.owns(frame, child) {
                    mount.retire(Some(format!("{tag} mounted a window outside its frame")));
                }
            }
            Ok(Err(why)) => mount.retire(Some(why)),
            Err(_) => mount.retire(Some("the provider panicked while mounting".into())),
        }
        Ok(mount)
    }

    fn unmount(&mut self, id: ViewId) {
        if let Some(mut mount) = self.mounted.remove(&id) {
            mount.retire(None);
            self.windowing.destroy(mount.frame);
        }
    }

    /// Route a notification captured when a provider child raised it. Only
    /// the mount its frame was bound to, by token, in this window receives
    /// it, and only while the control is still that live mount's own child. A
    /// late notification from a retired or replaced mount, one whose frame
    /// handle was reused by a newer mount, another window's frame, a foreign or
    /// forged control, or token 0 reaches nothing. Nothing here dereferences
    /// or guesses a raw handle: the frame and token were recorded together by
    /// the frame that received the notification.
    pub fn deliver(&mut self, n: Notification) {
        if n.owner != self.owner || n.token == 0 {
            return;
        }
        let windowing = &self.windowing;
        let Some(mount) = self.mounted.values_mut().find(|m| m.token == n.token) else {
            return;
        };
        if mount.frame != n.frame
            || !mount.lease.mounted.get()
            || !windowing.owns(n.frame, n.control)
        {
            return;
        }
        if let Some(view) = &mut mount.view {
            if view.hwnd() != n.control {
                return;
            }
            if catch_unwind(AssertUnwindSafe(|| view.notify(n.code, n.control))).is_err() {
                mount.retire(Some("the provider panicked while handling input".into()));
            }
        }
    }

    /// The token a live mount's frame was bound with.
    pub fn token(&self, id: ViewId) -> Option<u64> {
        self.mounted.get(&id).map(|m| m.token)
    }

    /// Route a child's `WM_COMMAND` notification, synchronously, to the view
    /// that owns its frame now. Use only while the child is still sending it;
    /// a queued notification goes through [`Mounts::deliver`].
    pub fn notify(&mut self, frame: Hwnd, code: u32, control: Hwnd) {
        let windowing = &self.windowing;
        if let Some(mount) = self.mounted.values_mut().find(|m| m.frame == frame) {
            if !mount.lease.mounted.get() || !windowing.owns(frame, control) {
                return;
            }
            if let Some(view) = &mut mount.view {
                if catch_unwind(AssertUnwindSafe(|| view.notify(code, control))).is_err() {
                    mount.retire(Some("the provider panicked while handling input".into()));
                }
            }
        }
    }

    /// Events raised since the last call, oldest first, from live mounts only.
    pub fn take(&mut self) -> Vec<Message> {
        let messages = std::mem::take(&mut *self.outbox.borrow_mut());
        for mount in self.mounted.values() {
            mount.lease.pending.set(0);
        }
        messages
            .into_iter()
            .filter(|m| {
                self.mounted
                    .get(&m.id)
                    .is_some_and(|mount| mount.lease.mounted.get())
            })
            .collect()
    }

    /// Tell every live provider the window's DPI changed. A panic retires it.
    pub fn rescale(&mut self, dpi: u32) {
        for mount in self.mounted.values_mut() {
            if let Some(view) = &mut mount.view {
                if catch_unwind(AssertUnwindSafe(|| view.scale(dpi))).is_err() {
                    mount.retire(Some("the provider panicked while rescaling".into()));
                }
            }
        }
    }

    /// The provider's child window, while its mount is live and still owns it.
    pub fn child(&self, id: ViewId) -> Option<Hwnd> {
        let mount = self.mounted.get(&id)?;
        let child = mount.view.as_ref()?.hwnd();
        (mount.lease.mounted.get() && self.windowing.owns(mount.frame, child)).then_some(child)
    }

    /// The mounted views, oldest node first.
    pub fn ids(&self) -> impl Iterator<Item = ViewId> + '_ {
        self.mounted.keys().copied()
    }

    pub fn state(&self, id: ViewId) -> Option<&State> {
        self.mounted.get(&id).map(|m| &m.state)
    }

    pub fn frame(&self, id: ViewId) -> Option<Hwnd> {
        self.mounted.get(&id).map(|m| m.frame)
    }

    pub fn len(&self) -> usize {
        self.mounted.len()
    }

    pub fn is_empty(&self) -> bool {
        self.mounted.is_empty()
    }
}

impl<W: Windowing> Drop for Mounts<W> {
    fn drop(&mut self) {
        let ids: Vec<_> = self.mounted.keys().copied().collect();
        for id in ids {
            self.unmount(id);
        }
    }
}
