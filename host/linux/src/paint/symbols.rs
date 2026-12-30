//! Portable symbol images on the CPU painter, in the Windows (Fluent)
//! shapes of the shared symbol table.
//!
//! The geometry is the shared template lowering the GTK host's glyph records
//! use (exact_vector::symbol); this adapter only resolves a name, caches,
//! and tints. Caches are bounded by entries, retained bytes and retained
//! work. Every request returns either a picture or the reason it cannot draw.
use crate::frame::Picture;
use exact_vector::symbol::{Outline, MAX_DESTINATION, MAX_WORK};
use std::borrow::Borrow;
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::mem::size_of;
use std::rc::Rc;

pub use exact_vector::symbol::FLUENT_SET as SET;
/// The most outlines (including refused names) kept per thread.
pub const OUTLINES: usize = 128;
/// The most tinted bitmaps kept per thread.
pub const PICTURES: usize = 256;
pub use exact_vector::symbol::OUTLINE_BYTES;
pub const PICTURE_BYTES: usize = 4 * 1024 * 1024;
pub const OUTLINE_WORK: u64 = 2_000_000;
pub const PICTURE_WORK: u64 = 32_000_000;
/// The most work units all symbols of one painted frame may use.
pub const FRAME_WORK: u64 = 16_000_000;
pub use exact_vector::symbol::MAX_SOURCE_BYTES;

/// Why a symbol was not drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    UnknownSymbol,
    InvalidOutline,
    SizeLimit,
    WorkLimit,
    InvalidRotation,
    EmptyBox,
}

impl Failure {
    pub fn reason(self) -> &'static str {
        match self {
            Self::UnknownSymbol => "unknown portable symbol",
            Self::InvalidOutline => "symbol outline cannot be drawn",
            Self::SizeLimit => "symbol exceeds the size limit",
            Self::WorkLimit => "symbol exceeds the work limit",
            Self::InvalidRotation => "symbol rotation is not finite",
            Self::EmptyBox => "symbol box is empty",
        }
    }
}

/// What this thread's caches have done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Names resolved and flattened (a parse of path text).
    pub parsed: u64,
    /// Bitmaps sampled from an outline.
    pub rasterized: u64,
    /// Bitmaps served from the cache.
    pub hits: u64,
    /// Requests for a name the table cannot draw.
    pub refused: u64,
    /// Requests refused for a size or work limit.
    pub limited: u64,
    pub evictions: u64,
    /// Work units used, including parsing and cache lookups.
    pub work: u64,
    /// Entries now held.
    pub outlines: usize,
    pub pictures: usize,
    pub outline_bytes: usize,
    pub picture_bytes: usize,
    pub outline_work: u64,
    pub picture_work: u64,
}

/// The symbol results of one frame. Only the first failure is retained.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrameSymbols {
    pub painted: usize,
    /// Painted symbols enlarged from a smaller bounded raster.
    pub scaled: usize,
    pub failed: usize,
    pub failure: Option<(u32, Failure)>,
    pub work: u64,
}

impl FrameSymbols {
    /// An error when this frame could not paint a visible symbol.
    pub fn check(&self) -> Result<(), String> {
        match self.failure {
            Some((node, failure)) => Err(format!(
                "symbol image at node {node}: {} ({} failed)",
                failure.reason(),
                self.failed
            )),
            None => Ok(()),
        }
    }

    pub(crate) fn record(
        &mut self,
        node: u32,
        size: (u32, u32),
        result: &Result<Rc<Picture>, Failure>,
    ) {
        match result {
            Ok(p) => {
                self.painted += 1;
                if (p.width, p.height) != size {
                    self.scaled += 1;
                }
            }
            // A collapsed box has no visible area.
            Err(Failure::EmptyBox) => {}
            Err(f) => {
                self.failed += 1;
                self.failure.get_or_insert((node, *f));
            }
        }
    }
}

type Key = (Rc<str>, u32, u32, u32, u32);

struct Stored<V> {
    value: V,
    bytes: usize,
    work: u64,
}

struct Bounded<K, V> {
    map: HashMap<K, Stored<V>>,
    order: VecDeque<K>,
    bytes: usize,
    work: u64,
}

impl<K, V> Default for Bounded<K, V> {
    fn default() -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
            bytes: 0,
            work: 0,
        }
    }
}

#[derive(Clone, Copy)]
struct Limits {
    count: usize,
    bytes: usize,
    work: u64,
}

const OUTLINE_LIMITS: Limits = Limits {
    count: OUTLINES,
    bytes: OUTLINE_BYTES,
    work: OUTLINE_WORK,
};
const PICTURE_LIMITS: Limits = Limits {
    count: PICTURES,
    bytes: PICTURE_BYTES,
    work: PICTURE_WORK,
};

impl<K: Eq + Hash + Clone, V> Bounded<K, V> {
    fn get<Q: Eq + Hash + ?Sized>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
    {
        self.map.get(key).map(|e| &e.value)
    }

    fn insert(
        &mut self,
        key: K,
        value: V,
        bytes: usize,
        work: u64,
        limits: Limits,
        evictions: &mut u64,
    ) {
        // An entry larger than the whole cache is used by its caller only.
        if bytes > limits.bytes || work > limits.work {
            return;
        }
        if let Some(old) = self.map.remove(&key) {
            self.bytes -= old.bytes;
            self.work -= old.work;
            self.order.retain(|k| k != &key);
        }
        while self.map.len() >= limits.count
            || self.bytes + bytes > limits.bytes
            || self.work + work > limits.work
        {
            let Some(old) = self.order.pop_front() else {
                break;
            };
            if let Some(old) = self.map.remove(&old) {
                self.bytes -= old.bytes;
                self.work -= old.work;
                *evictions += 1;
            }
        }
        self.bytes += bytes;
        self.work += work;
        self.order.push_back(key.clone());
        self.map.insert(key, Stored { value, bytes, work });
    }
}

#[derive(Default)]
struct Cache {
    outlines: Bounded<Rc<str>, Result<Rc<Outline>, Failure>>,
    pictures: Bounded<Key, Rc<Picture>>,
    stats: Stats,
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::default();
}

fn resolve(name: &str) -> Result<(Outline, u64), (Failure, String, u64)> {
    exact_vector::symbol::fluent_outline(name).map_err(|(failure, message, work)| {
        let failure = match failure {
            exact_vector::symbol::FluentFailure::UnknownSymbol => Failure::UnknownSymbol,
            exact_vector::symbol::FluentFailure::InvalidOutline => Failure::InvalidOutline,
            exact_vector::symbol::FluentFailure::SizeLimit => Failure::SizeLimit,
        };
        (failure, message, work)
    })
}

/// The outline name (after symbol:) draws, or why it draws none.
pub fn outline(name: &str) -> Result<Outline, String> {
    resolve(name).map(|(o, _)| o).map_err(|(_, e, _)| e)
}

/// This thread's cache counters.
pub fn stats() -> Stats {
    CACHE.with(|c| {
        let c = c.borrow();
        Stats {
            outlines: c.outlines.map.len(),
            pictures: c.pictures.map.len(),
            outline_bytes: c.outlines.bytes,
            picture_bytes: c.pictures.bytes,
            outline_work: c.outlines.work,
            picture_work: c.pictures.work,
            ..c.stats
        }
    })
}

/// Empty this thread's caches and counters.
pub fn reset() {
    CACHE.with(|c| *c.borrow_mut() = Cache::default());
}

fn entry_bytes<K, V>(name: &str, extra: usize) -> usize {
    // The shared key, both table slots, reference counts and allocator slack.
    size_of::<K>() * 2 + size_of::<Stored<V>>() + 128 + name.len() + extra
}

/// A symbol drawn in ink (0xRRGGBBAA), or the reason it cannot be drawn.
/// A large box may return a smaller picture for the painter to scale.
pub fn render(
    name: &str,
    width: u32,
    height: u32,
    degrees: f32,
    ink: u32,
) -> Result<Rc<Picture>, Failure> {
    let mut budget = FRAME_WORK;
    render_with(name, width, height, degrees, ink, &mut budget)
}

/// Compatibility wrapper around render; the painter uses the distinct result.
pub fn picture(name: &str, width: u32, height: u32, degrees: f32, ink: u32) -> Option<Rc<Picture>> {
    render(name, width, height, degrees, ink).ok()
}

pub(crate) fn render_with(
    name: &str,
    width: u32,
    height: u32,
    degrees: f32,
    ink: u32,
    budget: &mut u64,
) -> Result<Rc<Picture>, Failure> {
    let mut used = 0u64;
    let result = CACHE.with(|cell| {
        let mut c = cell.borrow_mut();
        let result = (|| {
            let c = &mut *c;
            if width == 0 || height == 0 {
                return Err(Failure::EmptyBox);
            }
            if !degrees.is_finite() {
                return Err(Failure::InvalidRotation);
            }
            if width > MAX_DESTINATION || height > MAX_DESTINATION || name.len() > MAX_SOURCE_BYTES
            {
                return Err(Failure::SizeLimit);
            }
            let lookup = 1 + (name.len() as u64 / 16);
            if lookup > *budget {
                return Err(Failure::WorkLimit);
            }
            used += lookup;
            let (rw, rh) = exact_vector::symbol::raster_size(width, height);
            let turn = degrees.rem_euclid(360.);
            let shared: Rc<str> = match c.outlines.map.get_key_value(name) {
                Some((key, _)) => key.clone(),
                None => {
                    let art = exact_schema::symbol_path_in(name, SET);
                    let estimate = 1
                        + name.len() as u64
                        + art.map_or(0, |a| a.d.len().min(MAX_SOURCE_BYTES) as u64);
                    if estimate > *budget - used {
                        return Err(Failure::WorkLimit);
                    }
                    c.stats.parsed += 1;
                    let (found, work) = match resolve(name) {
                        Ok((o, work)) => (Ok(Rc::new(o)), work),
                        Err((f, _, work)) => (Err(f), work),
                    };
                    used += work;
                    let key: Rc<str> = name.into();
                    let extra = found.as_ref().map_or(0, |o| o.bytes());
                    let bytes = entry_bytes::<Rc<str>, Result<Rc<Outline>, Failure>>(name, extra);
                    c.outlines.insert(
                        key.clone(),
                        found,
                        bytes,
                        work,
                        OUTLINE_LIMITS,
                        &mut c.stats.evictions,
                    );
                    key
                }
            };
            let outline = match c.outlines.get(name) {
                Some(Ok(o)) => o.clone(),
                Some(Err(f)) => {
                    let f = *f;
                    if matches!(f, Failure::UnknownSymbol | Failure::InvalidOutline) {
                        c.stats.refused += 1;
                    }
                    return Err(f);
                }
                None => return Err(Failure::SizeLimit),
            };
            let key: Key = (shared, rw, rh, turn.to_bits(), ink);
            if let Some(found) = c.pictures.get(&key) {
                c.stats.hits += 1;
                return Ok(found.clone());
            }
            let remaining = (*budget - used).min(MAX_WORK);
            if remaining == 0 {
                return Err(Failure::WorkLimit);
            }
            let mut raster_work = 0;
            let raster = outline.raster(rw, rh, turn, remaining, &mut raster_work);
            used += raster_work;
            let raster = raster.map_err(|e| {
                if e.reason == "symbol rotation is not finite" {
                    Failure::InvalidRotation
                } else if e.reason == "symbol raster exceeds its work limit" {
                    Failure::WorkLimit
                } else if e.limit {
                    Failure::SizeLimit
                } else {
                    Failure::InvalidOutline
                }
            })?;
            c.stats.rasterized += 1;
            let (rgb, alpha) = (ink & 0xffff_ff00, ink & 255);
            let pixels: Vec<u32> = raster
                .coverage
                .into_iter()
                .map(|cov| rgb | ((u32::from(cov) * alpha + 127) / 255))
                .collect();
            let bytes =
                entry_bytes::<Key, Rc<Picture>>(name, size_of::<Picture>() + pixels.capacity() * 4);
            let picture = Rc::new(Picture {
                width: raster.width,
                height: raster.height,
                pixels,
            });
            // A result degraded only because this frame had little work left
            // must not replace the normal quality for later frames.
            if remaining == MAX_WORK || (picture.width, picture.height) == (rw, rh) {
                c.pictures.insert(
                    key,
                    picture.clone(),
                    bytes,
                    raster_work.max(1),
                    PICTURE_LIMITS,
                    &mut c.stats.evictions,
                );
            }
            Ok(picture)
        })();
        c.stats.work += used;
        if matches!(result, Err(Failure::SizeLimit | Failure::WorkLimit)) {
            c.stats.limited += 1;
        }
        result
    });
    *budget -= used;
    result
}
