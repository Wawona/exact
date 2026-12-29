//! Physical watch geometry, independent of the panel's aspect ratio.
//!
//! The virtual circle for a flat-tire watch extends below the physical panel.
//! All coordinates use the logical pixels of the host's actual viewport.

/// Physical display silhouette, obtained from the device rather than inferred
/// from resolution. A square screen is not necessarily round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchShape {
    /// Circle, with an optional number of missing pixels at the bottom.
    Round {
        /// Missing bottom pixels of the virtual circle.
        flat_tire: u32,
    },
    /// Rectangular panel with a known corner radius (zero for sharp corners).
    Rectangle {
        /// Physical corner radius in logical pixels.
        radius: u32,
    },
}

/// Validated display geometry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WatchViewport {
    width: u32,
    height: u32,
    shape: WatchShape,
}

/// A usable horizontal interval, with an exclusive right boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SafeSpan {
    /// First safe x coordinate.
    pub left: u32,
    /// Exclusive last x coordinate.
    pub right: u32,
}

impl Default for WatchViewport {
    fn default() -> Self {
        Self::new(240, 240, WatchShape::Round { flat_tire: 0 }).unwrap()
    }
}

impl WatchViewport {
    /// Reject invalid dimensions or a contradictory device silhouette.
    pub fn new(width: u32, height: u32, shape: WatchShape) -> Result<Self, &'static str> {
        if width == 0 || height == 0 || width > i32::MAX as u32 || height > i32::MAX as u32 {
            return Err("invalid viewport dimensions");
        }
        match shape {
            WatchShape::Round { flat_tire } if height.checked_add(flat_tire) != Some(width) => {
                return Err("round panel height plus flat tire must equal its diameter");
            }
            WatchShape::Rectangle { radius } if radius > width.min(height) / 2 => {
                return Err("corner radius exceeds half the short edge");
            }
            _ => {}
        }
        Ok(Self {
            width,
            height,
            shape,
        })
    }

    /// Explicit override for headless harnesses. No size-based shape inference.
    /// Syntax: round, flat-tire:N, square, rectangle, rounded:N.
    pub fn parse(size: &str, shape: &str) -> Result<Self, &'static str> {
        let (w, h) = size.split_once('x').ok_or("expected WIDTHxHEIGHT")?;
        let w = w.parse().map_err(|_| "invalid width")?;
        let h = h.parse().map_err(|_| "invalid height")?;
        let shape = match shape {
            "round" => WatchShape::Round { flat_tire: 0 },
            "square" if w == h => WatchShape::Rectangle { radius: 0 },
            "rectangle" => WatchShape::Rectangle { radius: 0 },
            _ => {
                let (kind, value) = shape.split_once(':').ok_or("invalid watch shape")?;
                let value = value.parse().map_err(|_| "invalid shape parameter")?;
                match kind {
                    "flat-tire" => WatchShape::Round { flat_tire: value },
                    "rounded" => WatchShape::Rectangle { radius: value },
                    _ => return Err("invalid watch shape"),
                }
            }
        };
        Self::new(w, h, shape)
    }

    /// Physical logical-pixel dimensions.
    pub fn size(self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Physical silhouette.
    pub fn shape(self) -> WatchShape {
        self.shape
    }

    /// Whether a pointer coordinate is inside the visible panel.
    /// Call before resolving a new press; an active gesture can still end
    /// outside the silhouette. Nonfinite or off-panel coordinates are rejected.
    pub fn contains(self, x: f64, y: f64) -> bool {
        if !x.is_finite()
            || !y.is_finite()
            || x < 0.0
            || y < 0.0
            || x >= f64::from(self.width)
            || y >= f64::from(self.height)
        {
            return false;
        }
        let inset = self.inset_at(y);
        x >= inset && x <= f64::from(self.width) - inset
    }

    /// Conservative horizontal safe span for a control covering the full
    /// vertical band [top, bottom). This keeps all four corners on-panel,
    /// rather than using the widest span at the vertical midpoint.
    pub fn safe_span(self, top: u32, bottom: u32, padding: u32) -> Option<SafeSpan> {
        if top >= bottom || bottom > self.height {
            return None;
        }
        let inset = self
            .inset_at(f64::from(top))
            .max(self.inset_at(f64::from(bottom)));
        let left = (inset.ceil() as u32).checked_add(padding)?;
        let right = self.width.checked_sub(left)?;
        (left < right).then_some(SafeSpan { left, right })
    }

    fn inset_at(self, y: f64) -> f64 {
        let (radius, dy) = match self.shape {
            WatchShape::Round { .. } => {
                let radius = f64::from(self.width) / 2.0;
                (radius, (y - radius).abs())
            }
            WatchShape::Rectangle { radius } => {
                let radius = f64::from(radius);
                (
                    radius,
                    (radius - y)
                        .max(y - (f64::from(self.height) - radius))
                        .max(0.0),
                )
            }
        };
        radius - (radius * radius - dy * dy).max(0.0).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_and_square_have_different_tap_boundaries() {
        let circle = WatchViewport::default();
        let square = WatchViewport::parse("240x240", "square").unwrap();
        assert!(!circle.contains(0.5, 0.5));
        assert!(square.contains(0.5, 0.5));
        assert!(circle.contains(120.0, 120.0));
        assert_ne!(circle.safe_span(20, 60, 4), square.safe_span(20, 60, 4));
    }

    #[test]
    fn flat_tire_keeps_virtual_circle_and_rejects_missing_area() {
        let v = WatchViewport::parse("320x290", "flat-tire:30").unwrap();
        assert!(v.contains(160.0, 289.0));
        assert!(!v.contains(160.0, 295.0));
        assert!(!v.contains(0.0, 289.0));
        assert!(v.safe_span(250, 290, 4).is_some());
        assert!(v.safe_span(280, 300, 0).is_none());
    }

    #[test]
    fn rounded_rectangle_and_sharp_rectangle_differ() {
        let rounded = WatchViewport::parse("320x360", "rounded:32").unwrap();
        let sharp = WatchViewport::parse("320x360", "rectangle").unwrap();
        assert!(!rounded.contains(1.0, 1.0));
        assert!(sharp.contains(1.0, 1.0));
        assert_eq!(
            rounded.safe_span(50, 80, 4),
            Some(SafeSpan {
                left: 4,
                right: 316
            })
        );
    }

    #[test]
    fn rejects_bad_geometry_and_nonfinite_points() {
        for (size, shape) in [
            ("0x0", "round"),
            ("240x320", "round"),
            ("240x320", "square"),
            ("240x240", "flat-tire:30"),
            ("240x320", "rounded:121"),
            ("240x240", "something"),
            ("4294967295x100", "rectangle"),
        ] {
            assert!(WatchViewport::parse(size, shape).is_err());
        }
        let v = WatchViewport::default();
        assert!(!v.contains(f64::NAN, 10.0));
        assert!(!v.contains(10.0, f64::INFINITY));
        assert!(v.safe_span(100, 140, u32::MAX).is_none());
        assert!(v.safe_span(10, 10, 0).is_none());
    }

    #[test]
    fn safe_spans_never_extend_out_of_the_panel() {
        for (size, shape) in [
            ("240x240", "round"),
            ("320x290", "flat-tire:30"),
            ("320x360", "rounded:32"),
            ("240x240", "square"),
        ] {
            let v = WatchViewport::parse(size, shape).unwrap();
            for top in 0..v.height {
                let bottom = (top + 32).min(v.height);
                if let Some(s) = v.safe_span(top, bottom, 1) {
                    for y in [f64::from(top) + 0.5, f64::from(bottom) - 0.5] {
                        assert!(v.contains(f64::from(s.left) + 0.5, y));
                        assert!(v.contains(f64::from(s.right) - 0.5, y));
                    }
                }
            }
        }
    }
}
