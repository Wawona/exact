//! A portable symbol's immutable outline for hosts that paint pixels.
//!
//! The geometry comes from [`crate::lower::template`], the same lowering
//! the GTK host's glyph records use, with the portable table's line rule
//! ([`styled`]). [`Outline`] flattens it once into finite polylines;
//! [`Outline::coverage`] samples it at a box size and quarter or free
//! rotation. No path text is parsed when a symbol is drawn again.
use crate::lower::template;
use crate::record::{Cap, Geometry, Join, Paint, Record, Seg};

/// The width a line symbol of the portable table strokes, in view-box units.
pub const LINE_WIDTH: f32 = 2.;

/// The most points one outline may hold after flattening.
pub const MAX_POINTS: usize = 1 << 14;

/// The largest box side, in pixels, that [`Outline::coverage`] samples.
pub const MAX_SIDE: u32 = 1024;

/// Steps per cubic when flattening.
const CUBIC_STEPS: usize = 12;

/// Samples per pixel edge (4 x 4 per pixel).
const GRID: u32 = 4;

/// [`template`] with the portable table's rule for a line symbol: it
/// strokes the current colour, two units wide, with round caps and joins.
pub fn styled(view_box: &str, d: &str, even_odd: bool, filled: bool) -> Result<Record, String> {
    let mut glyph = template(view_box, d, even_odd)?;
    if !filled {
        for shape in glyph.nodes.iter_mut().filter_map(|node| node.shape.as_mut()) {
            shape.fill = Paint::None;
            shape.stroke = Paint::Current;
            shape.width = LINE_WIDTH;
            shape.cap = Cap::Round;
            shape.join = Join::Round;
        }
    }
    Ok(glyph)
}

/// One template path: its contours, and whether it fills (with its rule)
/// or strokes.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    /// Each contour's points; a closed contour repeats its first point last.
    pub contours: Vec<Vec<[f32; 2]>>,
    /// `Some(even_odd)` when the path fills.
    pub fill: Option<bool>,
    /// Half the stroke width, 0 for none.
    pub half_width: f32,
}

/// A symbol flattened once, in its view box's units.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    pub view_box: [f32; 4],
    pub paths: Vec<Path>,
}

fn finite(points: &[[f32; 2]]) -> bool {
    points.iter().all(|[x, y]| x.is_finite() && y.is_finite())
}

impl Outline {
    /// The outline of a symbol drawn as a template in the current colour.
    pub fn new(view_box: &str, d: &str, even_odd: bool, filled: bool) -> Result<Self, String> {
        Self::of(&styled(view_box, d, even_odd, filled)?)
    }

    /// Flatten a one-colour record. Refuses transforms, opacity, dashes,
    /// any paint but the current colour, a stroke other than round, and
    /// geometry that is not finite or exceeds [`MAX_POINTS`].
    pub fn of(record: &Record) -> Result<Self, String> {
        let view_box = record.view_box.ok_or("symbol has no viewBox")?;
        if !view_box.iter().all(|n| n.is_finite()) || view_box[2] <= 0. || view_box[3] <= 0. {
            return Err("symbol viewBox is not finite and positive".into());
        }
        let mut paths = Vec::with_capacity(record.nodes.len());
        let mut total = 0usize;
        for node in &record.nodes {
            let shape = node.shape.as_ref().ok_or("symbol node has no shape")?;
            if node.transform.is_some() || node.opacity != 1. || !shape.dashes.is_empty() {
                return Err("symbol uses a transform, opacity or dashes".into());
            }
            let fill = match shape.fill {
                Paint::None => None,
                Paint::Current => Some(shape.even_odd),
                _ => return Err("symbol fills with a colour of its own".into()),
            };
            let half_width = match shape.stroke {
                Paint::None => 0.,
                Paint::Current if shape.cap == Cap::Round && shape.join == Join::Round => shape.width / 2.,
                Paint::Current => return Err("symbol stroke is not round".into()),
                _ => return Err("symbol strokes with a colour of its own".into()),
            };
            if !half_width.is_finite() || half_width < 0. || (fill.is_none() && half_width == 0.) {
                return Err("symbol path draws nothing".into());
            }
            let Geometry::Path(_) = shape.geometry else {
                return Err("symbol geometry is not a path".into());
            };
            let contours = flatten(&shape.geometry.segments());
            total += contours.iter().map(Vec::len).sum::<usize>();
            if total > MAX_POINTS {
                return Err("symbol outline is too large".into());
            }
            if !contours.iter().all(|c| finite(c)) {
                return Err("symbol geometry is not finite".into());
            }
            paths.push(Path { contours, fill, half_width });
        }
        if paths.is_empty() {
            return Err("symbol has no paths".into());
        }
        Ok(Self { view_box, paths })
    }

    /// Retained heap and inline bytes of this outline.
    pub fn bytes(&self) -> usize {
        use core::mem::size_of;
        size_of::<Self>()
            + self.paths.capacity() * size_of::<Path>()
            + self
                .paths
                .iter()
                .map(|p| {
                    p.contours.capacity() * size_of::<Vec<[f32; 2]>>()
                        + p.contours.iter().map(|c| c.capacity() * size_of::<[f32; 2]>()).sum::<usize>()
                })
                .sum::<usize>()
    }

    /// Coverage of a box, row by row, 0..=255.
    /// The view box is fitted inside the box keeping its aspect (centred),
    /// then turned degrees clockwise about the box centre. Above DETAIL_SIDE
    /// the bounded raster is enlarged to the requested box.
    pub fn coverage(&self, width: u32, height: u32, degrees: f32) -> Result<Vec<u8>, String> {
        if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
            return Err("symbol box is empty or too large".into());
        }
        let r = self.raster(width, height, degrees, MAX_WORK, &mut 0).map_err(|e| e.reason.to_string())?;
        if (r.width, r.height) == (width, height) {
            return Ok(r.coverage);
        }
        let mut out = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            for x in 0..width {
                let sx = x as u64 * r.width as u64 / width as u64;
                let sy = y as u64 * r.height as u64 / height as u64;
                out.push(r.coverage[(sy * r.width as u64 + sx) as usize]);
            }
        }
        Ok(out)
    }

    /// A bounded raster, at most DETAIL_SIDE on its longest side.
    /// Complex outlines fall back to smaller rasters; exhausting the limit
    /// is an error. used accumulates every attempt, including failed ones.
    pub fn raster(
        &self,
        width: u32,
        height: u32,
        degrees: f32,
        limit: u64,
        used: &mut u64,
    ) -> Result<Raster, RasterError> {
        if width == 0 || height == 0 {
            return Err(RasterError::invalid("symbol box is empty"));
        }
        if width > MAX_DESTINATION || height > MAX_DESTINATION {
            return Err(RasterError::limit("symbol box is too large"));
        }
        if !degrees.is_finite() {
            return Err(RasterError::invalid("symbol rotation is not finite"));
        }
        let v = self.view_box;
        if !v.iter().all(|n| n.is_finite()) || v[2] <= 0. || v[3] <= 0. {
            return Err(RasterError::invalid("symbol viewBox is not finite and positive"));
        }
        let mut points = 0usize;
        if self.paths.len() > MAX_POINTS {
            return Err(RasterError::limit("symbol outline is too large"));
        }
        for p in &self.paths {
            if p.contours.len() > MAX_POINTS {
                return Err(RasterError::limit("symbol outline is too large"));
            }
            if !p.half_width.is_finite() || p.half_width < 0. {
                return Err(RasterError::invalid("symbol stroke is not finite and non-negative"));
            }
            for c in &p.contours {
                points = points.saturating_add(c.len());
                if points > MAX_POINTS {
                    return Err(RasterError::limit("symbol outline is too large"));
                }
            }
        }
        let total = limit.min(MAX_WORK);
        let mut spent = 0u64;
        let mut side = DETAIL_SIDE.min(width.max(height));
        // Sample rows alone have a minimum cost. Do not spend the budget on a
        // raster that cannot finish, and retain it for smaller rasters.
        let minimum = |side: u32| {
            let (w, h) = fit_side(width, height, side);
            u64::from(h) * u64::from(GRID) * (u64::from(w) * u64::from(GRID) + 1) + points as u64
        };
        for attempt in 0..4 {
            let remaining = total - spent;
            if remaining == 0 {
                break;
            }
            // A failed attempt may leave too little even for the next size.
            while side > 8 && minimum(side) > remaining {
                side = (side / 2).max(1);
            }
            let last = attempt == 3 || side <= 8;
            // Leave part of the budget for a smaller raster if this one is too complex.
            let mut allowance = if last { remaining } else { remaining - remaining / 4 };
            if minimum(side) > allowance {
                allowance = remaining;
            }
            let (w, h) = fit_side(width, height, side);
            let mut budget = Budget { used: 0, limit: allowance };
            let result = self.scan(w, h, degrees, &mut budget);
            spent += budget.used;
            *used = used.saturating_add(budget.used);
            match result {
                Ok(coverage) => {
                    return Ok(Raster { width: w, height: h, coverage, scaled: (w, h) != (width, height) });
                }
                Err(e) if e.retry && !last => {
                    side = (side / 2).max(1);
                }
                Err(e) => return Err(e),
            }
        }
        Err(RasterError::limit("symbol raster exceeds its work limit"))
    }

    fn scan(&self, width: u32, height: u32, degrees: f32, budget: &mut Budget) -> Result<Vec<u8>, RasterError> {
        let [vx, vy, vw, vh] = self.view_box.map(f64::from);
        let (w, h) = (f64::from(width), f64::from(height));
        let scale = (w / vw).min(h / vh);
        let (sin, cos) = (-degrees).to_radians().sin_cos();
        let (sin, cos) = snap_quarter(sin, cos);
        let (sin, cos) = (f64::from(sin), f64::from(cos));
        let (ox, oy) = (vx + vw / 2., vy + vh / 2.);
        let transform = |[x, y]: [f32; 2]| -> Result<[f64; 2], RasterError> {
            let (rx, ry) = ((f64::from(x) - ox) * scale, (f64::from(y) - oy) * scale);
            let p = [w / 2. + rx * cos + ry * sin, h / 2. - rx * sin + ry * cos];
            if p.iter().all(|n| n.is_finite()) {
                Ok(p)
            } else {
                Err(RasterError::invalid("symbol geometry is not finite"))
            }
        };
        let mut edges: Vec<Edge> = Vec::new();
        for (index, p) in self.paths.iter().enumerate() {
            budget.charge(1)?;
            let radius = f64::from(p.half_width) * scale;
            if !radius.is_finite() {
                return Err(RasterError::limit("symbol stroke is too large"));
            }
            for c in &p.contours {
                budget.charge(1)?;
                for i in 0..c.len() {
                    budget.charge(1)?;
                    let a = transform(c[i])?;
                    let b = transform(c[(i + 1) % c.len()])?;
                    let fill = p.fill.is_some() && a[1] != b[1];
                    let stroke = radius > 0. && i + 1 < c.len();
                    if !fill && !stroke {
                        continue;
                    }
                    let pad = if stroke { radius } else { 0. };
                    let lo = a[1].min(b[1]) - pad;
                    let hi = a[1].max(b[1]) + pad;
                    if hi < 0. || lo > h {
                        continue;
                    }
                    edges.push(Edge {
                        a,
                        b,
                        lo,
                        hi,
                        path: index as u32,
                        radius: if stroke { radius } else { 0. },
                        fill,
                    });
                }
            }
        }
        budget.charge(sort_cost(edges.len()))?;
        edges.sort_unstable_by(|a, b| a.lo.total_cmp(&b.lo));
        let samples = width as usize * GRID as usize;
        let mut diff = vec![0i32; samples + 1];
        let mut out = vec![0u8; (width * height) as usize];
        let mut active: Vec<usize> = Vec::new();
        let mut crossings: Vec<(u32, f64, i32)> = Vec::new();
        let mut next = 0;
        let rows = height as usize * GRID as usize;
        for sy in 0..rows {
            let y = (sy as f64 + 0.5) / f64::from(GRID);
            // Abandon an attempt as soon as its remaining rows cannot fit.
            let needed = ((rows - sy) as u64) * (samples as u64 + 1);
            if needed > budget.limit.saturating_sub(budget.used) {
                return Err(RasterError { limit: true, reason: "symbol raster exceeds its work limit", retry: true });
            }
            budget.charge(2 * active.len() as u64 + 1)?;
            active.retain(|&i| edges[i].hi >= y);
            while next < edges.len() && edges[next].lo <= y {
                budget.charge(1)?;
                if edges[next].hi >= y {
                    active.push(next);
                }
                next += 1;
            }
            budget.charge(active.len() as u64)?;
            crossings.clear();
            for &i in &active {
                let e = &edges[i];
                let ([ax, ay], [bx, by]) = (e.a, e.b);
                if e.fill && (ay <= y) != (by <= y) {
                    let x = ax + (y - ay) / (by - ay) * (bx - ax);
                    crossings.push((e.path, x, if by > ay { 1 } else { -1 }));
                }
                if e.radius > 0. && y >= ay.min(by) - e.radius && y <= ay.max(by) + e.radius {
                    budget.charge(3)?;
                    let r = e.radius;
                    for [cx, cy] in [e.a, e.b] {
                        let dy = y - cy;
                        if dy.abs() <= r {
                            let dx = (r * r - dy * dy).max(0.).sqrt();
                            mark(&mut diff, cx - dx, cx + dx, true);
                        }
                    }
                    let (dx, dy) = (bx - ax, by - ay);
                    let len = dx.hypot(dy);
                    if len > 0. {
                        let (ux, uy) = (dx / len, dy / len);
                        let mut range = (f64::NEG_INFINITY, f64::INFINITY);
                        // Relative to a: 0 <= along <= len, -r <= across <= r.
                        constrain(&mut range, ux, (y - ay) * uy, 0., len);
                        constrain(&mut range, -uy, (y - ay) * ux, -r, r);
                        if range.0 <= range.1 {
                            mark(&mut diff, ax + range.0, ax + range.1, true);
                        }
                    }
                }
            }
            budget.charge(sort_cost(crossings.len()) + crossings.len() as u64)?;
            crossings.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
            let mut at = 0;
            while at < crossings.len() {
                let path = crossings[at].0;
                let even_odd = self.paths[path as usize].fill == Some(true);
                let mut winding = 0;
                let mut previous = f64::NEG_INFINITY;
                let inside = |n: i32| if even_odd { n % 2 != 0 } else { n != 0 };
                while at < crossings.len() && crossings[at].0 == path {
                    let (_, x, dir) = crossings[at];
                    if inside(winding) {
                        mark(&mut diff, previous, x, false);
                    }
                    winding += dir;
                    previous = x;
                    at += 1;
                }
                if inside(winding) {
                    mark(&mut diff, previous, f64::INFINITY, false);
                }
            }
            budget.charge(samples as u64)?;
            let mut sum = 0;
            let row = (sy / GRID as usize) * width as usize;
            for x in 0..samples {
                sum += diff[x];
                diff[x] = 0;
                if sum > 0 {
                    out[row + x / GRID as usize] += 1;
                }
            }
            diff[samples] = 0;
        }
        for c in &mut out {
            *c = ((u32::from(*c) * 255 + 8) / (GRID * GRID)) as u8;
        }
        Ok(out)
    }
}

/// The longest side sampled directly; larger boxes reuse a smaller raster.
pub const DETAIL_SIDE: u32 = 128;
/// The largest destination side the painter scales a symbol to.
pub const MAX_DESTINATION: u32 = 8192;
/// The most work units spent on one raster, including smaller fallbacks.
pub const MAX_WORK: u64 = 2_000_000;

/// Coverage and the size at which it was sampled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub coverage: Vec<u8>,
    pub scaled: bool,
}

/// Why no raster was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RasterError {
    pub limit: bool,
    pub reason: &'static str,
    retry: bool,
}

impl RasterError {
    fn invalid(reason: &'static str) -> Self {
        Self { limit: false, reason, retry: false }
    }
    fn limit(reason: &'static str) -> Self {
        Self { limit: true, reason, retry: false }
    }
}

/// The initial raster size for a destination box.
pub fn raster_size(width: u32, height: u32) -> (u32, u32) {
    fit_side(width, height, DETAIL_SIDE)
}

fn fit_side(width: u32, height: u32, side: u32) -> (u32, u32) {
    let longest = width.max(height);
    if longest <= side {
        return (width, height);
    }
    let fit = |n: u32| ((u64::from(n) * u64::from(side) + u64::from(longest) / 2) / u64::from(longest)).max(1) as u32;
    (fit(width), fit(height))
}

struct Budget {
    used: u64,
    limit: u64,
}
impl Budget {
    fn charge(&mut self, n: u64) -> Result<(), RasterError> {
        if n > self.limit.saturating_sub(self.used) {
            return Err(RasterError { limit: true, reason: "symbol raster exceeds its work limit", retry: true });
        }
        self.used += n;
        Ok(())
    }
}

struct Edge {
    a: [f64; 2],
    b: [f64; 2],
    lo: f64,
    hi: f64,
    path: u32,
    radius: f64,
    fill: bool,
}

fn sort_cost(n: usize) -> u64 {
    if n < 2 {
        n as u64
    } else {
        n as u64 * u64::from(usize::BITS - (n - 1).leading_zeros())
    }
}

/// Mark the sample centres (i + 1/2) / 4 inside an interval.
fn mark(diff: &mut [i32], left: f64, right: f64, inclusive: bool) {
    if left > right || (!inclusive && left == right) {
        return;
    }
    let n = (diff.len() - 1) as f64;
    let g = f64::from(GRID);
    let start = (left * g - 0.5).ceil().clamp(0., n) as usize;
    let end = if inclusive {
        ((right * g - 0.5).floor() + 1.).clamp(0., n) as usize
    } else {
        (right * g - 0.5).ceil().clamp(0., n) as usize
    };
    if start < end {
        diff[start] += 1;
        diff[end] -= 1;
    }
}

fn constrain(range: &mut (f64, f64), coefficient: f64, constant: f64, lo: f64, hi: f64) {
    if coefficient == 0. {
        if constant < lo || constant > hi {
            *range = (f64::INFINITY, f64::NEG_INFINITY);
        }
    } else {
        let (a, b) = ((lo - constant) / coefficient, (hi - constant) / coefficient);
        range.0 = range.0.max(a.min(b));
        range.1 = range.1.min(a.max(b));
    }
}

/// Exact quarter turns stay exact, so a +-90 degree turn of a pixel-aligned
/// symbol lands on the same pixels.
fn snap_quarter(sin: f32, cos: f32) -> (f32, f32) {
    let snap = |v: f32| {
        if v.abs() < 1e-6 {
            0.
        } else if (v.abs() - 1.).abs() < 1e-6 {
            v.signum()
        } else {
            v
        }
    };
    (snap(sin), snap(cos))
}

/// Polylines from segments; a lone move draws a dot when stroked.
fn flatten(segs: &[Seg]) -> Vec<Vec<[f32; 2]>> {
    let mut out: Vec<Vec<[f32; 2]>> = Vec::new();
    let mut current: Vec<[f32; 2]> = Vec::new();
    let mut start = [0f32; 2];
    let mut at = [0f32; 2];
    let push = |out: &mut Vec<Vec<[f32; 2]>>, c: &mut Vec<[f32; 2]>| {
        if !c.is_empty() {
            if c.len() == 1 {
                let p = c[0];
                c.push(p);
            }
            out.push(core::mem::take(c));
        }
    };
    for &seg in segs {
        match seg {
            Seg::Move(x, y) => {
                push(&mut out, &mut current);
                start = [x, y];
                at = start;
                current.push(at);
            }
            Seg::Line(x, y) => {
                if current.is_empty() {
                    current.push(at);
                }
                at = [x, y];
                current.push(at);
            }
            Seg::Cubic(x1, y1, x2, y2, x, y) => {
                if current.is_empty() {
                    current.push(at);
                }
                let p0 = at;
                for i in 1..=CUBIC_STEPS {
                    let t = i as f32 / CUBIC_STEPS as f32;
                    let u = 1. - t;
                    let (a, b, c, d) = (u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t);
                    current.push([a * p0[0] + b * x1 + c * x2 + d * x, a * p0[1] + b * y1 + c * y2 + d * y]);
                }
                at = [x, y];
            }
            Seg::Close => {
                if !current.is_empty() {
                    current.push(start);
                }
                push(&mut out, &mut current);
                at = start;
            }
        }
    }
    push(&mut out, &mut current);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_and_fill_rules_and_rejections() {
        let line = Outline::new("0 0 24 24", "M4 12L20 12", false, false).unwrap();
        assert_eq!(line.paths[0].fill, None);
        assert_eq!(line.paths[0].half_width, 1.);
        let fill = Outline::new("0 0 24 24", "M4 4H20V20H4Z", true, true).unwrap();
        assert_eq!(fill.paths[0].fill, Some(true));
        let cov = fill.coverage(24, 24, 0.).unwrap();
        assert_eq!(cov[12 * 24 + 12], 255);
        assert_eq!(cov[1 * 24 + 1], 0);
        assert!(Outline::new("0 0 0 24", "M0 0L1 1", false, false).is_err());
        assert!(Outline::new("0 0 24 24", "M0 0L1e39 1", false, false).is_err());
        assert!(fill.coverage(0, 4, 0.).is_err());
        assert!(fill.coverage(4, 4, f32::NAN).is_err());
        assert!(fill.coverage(MAX_SIDE + 1, 4, 0.).is_err());
    }

    #[test]
    fn limited_work_falls_back_to_a_smaller_raster_or_refuses() {
        let fill = Outline::new("0 0 24 24", "M4 4H20V20H4Z", true, true).unwrap();
        let mut full = 0;
        let a = fill.raster(128, 128, 0., MAX_WORK, &mut full).unwrap();
        assert!(!a.scaled);
        let mut limited = 0;
        let b = fill.raster(128, 128, 30., full / 2, &mut limited).unwrap();
        assert!(b.scaled && b.width < 128);
        assert!(b.coverage.contains(&255));
        assert!(limited <= full / 2);
        let mut none = 0;
        assert!(fill.raster(128, 128, 0., 0, &mut none).is_err());
        assert_eq!(none, 0);

        let rings = "M2 2H22V22H2Z M7 7H17V17H7Z";
        let even = Outline::new("0 0 24 24", rings, true, true).unwrap();
        let nonzero = Outline::new("0 0 24 24", rings, false, true).unwrap();
        assert_eq!(even.coverage(24, 24, 0.).unwrap()[12 * 24 + 12], 0);
        assert_eq!(nonzero.coverage(24, 24, 0.).unwrap()[12 * 24 + 12], 255);
        assert_eq!(even.coverage(24, 24, 0.).unwrap()[4 * 24 + 4], 255);

        let line = Outline::new("0 0 24 24", "M3 12H21", false, false).unwrap();
        let turned = line.coverage(48, 48, 45.).unwrap();
        assert!(turned[36 * 48 + 36] > 200);
        assert!(turned[12 * 48 + 12] > 200);
        assert_eq!(turned[12 * 48 + 36], 0);
    }
}

/// The shapes the shared CPU painter draws: the table's Windows (Segoe Fluent)
/// set, falling back to the portable path for a role that set does not redraw.
pub const FLUENT_SET: exact_schema::SymbolSet = exact_schema::SymbolSet::Fluent;
/// The longest source name or path text resolved before parsing.
pub const MAX_SOURCE_BYTES: usize = 256 * 1024;
/// The retained outline memory one resolved symbol may occupy, including its name.
pub const OUTLINE_BYTES: usize = 2 * 1024 * 1024;

/// Why a Fluent outline was not resolved. The message is the painter's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FluentFailure {
    UnknownSymbol,
    InvalidOutline,
    SizeLimit,
}

/// Resolve `name` (the role after `symbol:`) to the outline the shared CPU
/// painter builds, applying the same source and outline bounds.
pub fn fluent_outline(name: &str) -> Result<(Outline, u64), (FluentFailure, String, u64)> {
    if name.len() > MAX_SOURCE_BYTES {
        return Err((FluentFailure::SizeLimit, "symbol source is too large".into(), 1));
    }
    let Some(art) = exact_schema::symbol_path_in(name, FLUENT_SET) else {
        return Err((
            FluentFailure::UnknownSymbol,
            format!("no portable symbol {name}"),
            1 + name.len() as u64,
        ));
    };
    if art.d.len() > MAX_SOURCE_BYTES || art.view_box.len() > MAX_SOURCE_BYTES {
        return Err((FluentFailure::SizeLimit, "symbol path is too large".into(), 1));
    }
    let work = 1 + art.d.len() as u64 + name.len() as u64;
    let outline = Outline::new(art.view_box, art.d, art.even_odd, art.filled).map_err(|e| {
        let failure = if e == "symbol outline is too large" {
            FluentFailure::SizeLimit
        } else {
            FluentFailure::InvalidOutline
        };
        (failure, format!("symbol {name}: {e}"), work)
    })?;
    if outline.bytes() + name.len() + 128 > OUTLINE_BYTES {
        return Err((
            FluentFailure::SizeLimit,
            format!("symbol {name}: outline exceeds cache memory limit"),
            work,
        ));
    }
    Ok((outline, work))
}

/// The outline `name` (after `symbol:`) draws, or why it draws none.
pub fn fluent_outline_result(name: &str) -> Result<Outline, String> {
    fluent_outline(name).map(|(o, _)| o).map_err(|(_, e, _)| e)
}
