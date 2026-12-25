//! Device mask and application-safe region are distinct. Geometry here is
//! expressed in logical pixels; native device adapters supply actual metadata.

use crate::{SafeSpan, WatchViewport};

/// Reserved application insets, such as a system-owned edge gesture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WatchInsets {
    /// Left edge.
    pub left: u32,
    /// Top edge.
    pub top: u32,
    /// Right edge.
    pub right: u32,
    /// Bottom edge.
    pub bottom: u32,
}

/// Explicit physical display obstruction. These are capabilities, not
/// guesses based on device names or the aspect ratio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchOcclusion {
    /// Half-open rectangular notch or unavailable display region.
    Rectangle {
        /// Left bound.
        left: u32,
        /// Top bound.
        top: u32,
        /// Exclusive right bound.
        right: u32,
        /// Exclusive bottom bound.
        bottom: u32,
    },
    /// A circular hole or central obstruction.
    Circle {
        /// Center x.
        x: u32,
        /// Center y.
        y: u32,
        /// Radius in logical pixels.
        radius: u32,
    },
}

impl WatchOcclusion {
    fn bounds(self, size: (u32, u32)) -> Option<(u32, u32, u32, u32)> {
        let (w, h) = size;
        match self {
            Self::Rectangle {
                left,
                top,
                right,
                bottom,
            } if left < right && top < bottom && right <= w && bottom <= h => {
                Some((left, top, right, bottom))
            }
            Self::Circle { x, y, radius } if radius > 0 && radius <= w.max(h) && x < w && y < h => {
                Some((
                    x.saturating_sub(radius),
                    y.saturating_sub(radius),
                    x.saturating_add(radius).min(w),
                    y.saturating_add(radius).min(h),
                ))
            }
            _ => None,
        }
    }

    fn contains(self, x: f64, y: f64) -> bool {
        match self {
            Self::Rectangle {
                left,
                top,
                right,
                bottom,
            } => {
                x >= f64::from(left)
                    && x < f64::from(right)
                    && y >= f64::from(top)
                    && y < f64::from(bottom)
            }
            Self::Circle {
                x: cx,
                y: cy,
                radius,
            } => {
                let dx = x - f64::from(cx);
                let dy = y - f64::from(cy);
                dx * dx + dy * dy <= f64::from(radius) * f64::from(radius)
            }
        }
    }
}

/// A watch's physical silhouette plus explicitly supplied hardware and
/// operating-system limitations. No device is automatically declared supported.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatchRegion {
    viewport: WatchViewport,
    insets: WatchInsets,
    occlusions: Vec<WatchOcclusion>,
}

impl WatchRegion {
    /// The physical viewport, with no additional obstruction or reserved areas.
    pub fn unobstructed(viewport: WatchViewport) -> Self {
        Self {
            viewport,
            insets: WatchInsets::default(),
            occlusions: Vec::new(),
        }
    }

    /// Install validated capability metadata. A conflicting or empty safe
    /// rectangle is rejected instead of exposing a misleading interaction surface.
    pub fn new(
        viewport: WatchViewport,
        insets: WatchInsets,
        occlusions: Vec<WatchOcclusion>,
    ) -> Result<Self, &'static str> {
        let (width, height) = viewport.size();
        if insets
            .left
            .checked_add(insets.right)
            .is_none_or(|n| n >= width)
            || insets
                .top
                .checked_add(insets.bottom)
                .is_none_or(|n| n >= height)
        {
            return Err("reserved insets leave no safe rectangle");
        }
        if occlusions
            .iter()
            .any(|o| o.bounds((width, height)).is_none())
        {
            return Err("invalid physical occlusion");
        }
        Ok(Self {
            viewport,
            insets,
            occlusions,
        })
    }

    /// Underlying physical logical-pixel viewport.
    pub fn viewport(&self) -> WatchViewport {
        self.viewport
    }

    /// Visible display pixels: silhouette minus explicit physical obstructions.
    /// System-owned gesture insets remain visible, but are not app touch targets.
    pub fn visible(&self, x: f64, y: f64) -> bool {
        self.viewport.contains(x, y) && !self.occlusions.iter().any(|o| o.contains(x, y))
    }

    /// Application touch eligibility, not a claim that the hardware exposes a
    /// touch digitizer here. Existing platform event capabilities remain separate.
    pub fn admits_app_touch(&self, x: f64, y: f64) -> bool {
        let (w, h) = self.viewport.size();
        self.visible(x, y)
            && x >= f64::from(self.insets.left)
            && x < f64::from(w - self.insets.right)
            && y >= f64::from(self.insets.top)
            && y < f64::from(h - self.insets.bottom)
    }

    /// Conservative spans also satisfying a caller-supplied native minimum
    /// control size. Geometry alone is not accessibility: a narrow polar
    /// span may be visible but unusable for an actual control.
    pub fn control_spans(
        &self,
        top: u32,
        bottom: u32,
        padding: u32,
        min_width: u32,
        min_height: u32,
    ) -> Vec<SafeSpan> {
        if min_width == 0 || min_height == 0 || bottom.saturating_sub(top) < min_height {
            return Vec::new();
        }
        self.safe_spans(top, bottom, padding)
            .into_iter()
            .filter(|span| span.right - span.left >= min_width)
            .collect()
    }

    /// Conservative single safe rectangle for hosts whose layout environment
    /// exposes four edge insets. A shape-adaptive native container can use
    /// individual control_spans instead. Candidate bands derive from the
    /// panel's corner geometry and measured occlusions, never aspect ratio.
    /// Return None if the region cannot contain the requested control size.
    pub fn rectangular_content_insets(
        &self,
        min_width: u32,
        min_height: u32,
    ) -> Option<WatchInsets> {
        let (w, h) = self.viewport.size();
        let radius = match self.viewport.shape() {
            crate::WatchShape::Round { .. } => w as f64 / 2.0,
            crate::WatchShape::Rectangle { radius } => f64::from(radius),
        };
        let corner = (radius * (1.0 - std::f64::consts::FRAC_1_SQRT_2)).ceil() as u32;
        let base_top = self.insets.top.max(corner);
        let bottom_corner = match self.viewport.shape() {
            crate::WatchShape::Round { flat_tire } => corner.saturating_sub(flat_tire),
            _ => corner,
        };
        let base_bottom = h.saturating_sub(self.insets.bottom.max(bottom_corner));
        let mut boundaries = vec![base_top, base_bottom];
        for o in &self.occlusions {
            let (_, top, _, bottom) = o.bounds((w, h))?;
            for edge in [top.saturating_sub(1), bottom.saturating_add(1)] {
                if edge > base_top && edge < base_bottom {
                    boundaries.push(edge);
                }
            }
        }
        boundaries.sort_unstable();
        boundaries.dedup();
        let mut best = None;
        let mut best_area = 0_u64;
        for (i, &top) in boundaries.iter().enumerate() {
            for &bottom in &boundaries[i + 1..] {
                for span in self.control_spans(top, bottom, 0, min_width, min_height) {
                    let area = u64::from(span.right - span.left) * u64::from(bottom - top);
                    if area > best_area {
                        best_area = area;
                        best = Some(WatchInsets {
                            top,
                            bottom: h - bottom,
                            left: span.left,
                            right: w - span.right,
                        });
                    }
                }
            }
        }
        best
    }

    /// Conservative, possibly disjoint horizontal spans safe for a complete
    /// control band. A physical circular hole is conservatively subtracted
    /// using its bounding box across the vertical band; no control edge can
    /// intersect it. Padding is horizontal along the band, including holes.
    pub fn safe_spans(&self, top: u32, bottom: u32, padding: u32) -> Vec<SafeSpan> {
        let (w, h) = self.viewport.size();
        if top < self.insets.top || bottom > h - self.insets.bottom || top >= bottom {
            return Vec::new();
        }
        let Some(physical) = self.viewport.safe_span(top, bottom, padding) else {
            return Vec::new();
        };
        let Some(left) = self.insets.left.checked_add(padding) else {
            return Vec::new();
        };
        let Some(right) = w
            .checked_sub(self.insets.right)
            .and_then(|r| r.checked_sub(padding))
        else {
            return Vec::new();
        };
        let first = SafeSpan {
            left: physical.left.max(left),
            right: physical.right.min(right),
        };
        if first.left >= first.right {
            return Vec::new();
        }
        let mut spans = vec![first];
        for obstruction in &self.occlusions {
            let (l, t, r, b) = obstruction.bounds((w, h)).expect("validated region");
            if b < top || t > bottom {
                continue;
            }
            // Include a one-pixel conservative separation at the closed
            // circular hole boundary (a rectangle's half-open boundary also
            // benefits from the separation when a widget's hit area touches it).
            let l = l.saturating_sub(padding).saturating_sub(1);
            let r = r.saturating_add(padding).saturating_add(1).min(w);
            let mut next = Vec::with_capacity(spans.len() + 1);
            for span in spans {
                if r <= span.left || l >= span.right {
                    next.push(span);
                    continue;
                }
                let a = SafeSpan {
                    left: span.left,
                    right: span.right.min(l),
                };
                let b = SafeSpan {
                    left: span.left.max(r),
                    right: span.right,
                };
                if a.left < a.right {
                    next.push(a);
                }
                if b.left < b.right {
                    next.push(b);
                }
            }
            spans = next;
        }
        spans
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    fn profiles() -> Vec<(&'static str, WatchRegion)> {
        let plain =
            |size, shape| WatchRegion::unobstructed(WatchViewport::parse(size, shape).unwrap());
        vec![
            ("round-240x240", plain("240x240", "round")),
            ("square-240x240", plain("240x240", "square")),
            ("flat-tire-320x290", plain("320x290", "flat-tire:30")),
            ("rounded-320x360", plain("320x360", "rounded:32")),
            (
                "synthetic-center-hole",
                WatchRegion::new(
                    WatchViewport::parse("320x320", "round").unwrap(),
                    WatchInsets::default(),
                    vec![WatchOcclusion::Circle {
                        x: 160,
                        y: 160,
                        radius: 18,
                    }],
                )
                .unwrap(),
            ),
            (
                "synthetic-notch-and-system-insets",
                WatchRegion::new(
                    WatchViewport::parse("320x360", "rounded:32").unwrap(),
                    WatchInsets {
                        left: 12,
                        top: 14,
                        right: 9,
                        bottom: 20,
                    },
                    vec![WatchOcclusion::Rectangle {
                        left: 125,
                        top: 0,
                        right: 195,
                        bottom: 40,
                    }],
                )
                .unwrap(),
            ),
        ]
    }

    #[test]
    fn hardware_mask_and_system_reserved_touch_are_not_the_same() {
        let region = profiles().pop().unwrap().1;
        assert!(region.visible(70.0, 8.0));
        assert!(!region.admits_app_touch(70.0, 8.0));
        assert!(!region.visible(150.0, 10.0));
        assert!(!region.admits_app_touch(150.0, 10.0));
        assert!(region.admits_app_touch(70.0, 70.0));
        assert!(!region.admits_app_touch(f64::INFINITY, 70.0));
    }

    #[test]
    fn geometry_does_not_claim_a_tiny_control_is_accessible() {
        let region = WatchRegion::unobstructed(WatchViewport::default());
        assert!(!region.safe_spans(1, 40, 0).is_empty());
        assert!(region.control_spans(1, 40, 0, 48, 36).is_empty());
        assert!(region.control_spans(100, 110, 0, 48, 36).is_empty());
        assert!(!region.control_spans(90, 130, 4, 48, 36).is_empty());
    }

    #[test]
    fn central_obstruction_splits_the_safe_control_band() {
        let region = profiles()
            .into_iter()
            .find(|p| p.0 == "synthetic-center-hole")
            .unwrap()
            .1;
        assert!(!region.visible(160.0, 160.0));
        let spans = region.safe_spans(140, 180, 4);
        assert_eq!(spans.len(), 2);
        assert!(spans[0].right < 142 && spans[1].left > 178);
    }

    #[test]
    fn validates_insets_and_obstructions() {
        let viewport = WatchViewport::default();
        assert!(
            WatchRegion::new(
                viewport,
                WatchInsets {
                    left: 240,
                    ..Default::default()
                },
                vec![]
            )
            .is_err()
        );
        assert!(
            WatchRegion::new(
                viewport,
                WatchInsets::default(),
                vec![WatchOcclusion::Rectangle {
                    left: 1,
                    top: 1,
                    right: 241,
                    bottom: 20
                }]
            )
            .is_err()
        );
        assert!(
            WatchRegion::new(
                viewport,
                WatchInsets::default(),
                vec![WatchOcclusion::Circle {
                    x: 120,
                    y: 120,
                    radius: 0
                }]
            )
            .is_err()
        );
    }

    #[test]
    fn full_control_bands_never_cross_physical_or_reserved_regions() {
        for (_, region) in profiles() {
            let (w, h) = region.viewport().size();
            for top in (0..h).step_by(7) {
                let bottom = (top + 32).min(h);
                for span in region.safe_spans(top, bottom, 3) {
                    assert!(span.right <= w);
                    for y in top..bottom {
                        for x in span.left..span.right {
                            assert!(
                                region.admits_app_touch(f64::from(x) + 0.5, f64::from(y) + 0.5)
                            );
                        }
                    }
                }
            }
        }
    }

    fn pgm(path: &Path, region: &WatchRegion, touch: bool) -> std::io::Result<usize> {
        let (w, h) = region.viewport().size();
        let mut data = format!("P5\n{w} {h}\n255\n").into_bytes();
        let mut count = 0;
        for y in 0..h {
            for x in 0..w {
                let p = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                let valid = if touch {
                    region.admits_app_touch(p.0, p.1)
                } else {
                    region.visible(p.0, p.1)
                };
                count += usize::from(valid);
                data.push(if valid { 255 } else { 0 });
            }
        }
        fs::write(path, data)?;
        Ok(count)
    }

    #[test]
    #[ignore = "explicit shape mask fixture generation; supply EXACT_WATCH_MASK_OUTPUT"]
    fn generate_watch_shape_masks() {
        let out = std::path::PathBuf::from(
            std::env::var_os("EXACT_WATCH_MASK_OUTPUT").expect("output directory"),
        );
        fs::create_dir_all(&out).unwrap();
        let mut csv = "profile,width,height,visible_pixels,app_touch_pixels\n".to_owned();
        let mut bands = "profile,top,bottom,left,right\n".to_owned();
        for (name, region) in profiles() {
            let (w, h) = region.viewport().size();
            let visible = pgm(&out.join(format!("{name}-visible.pgm")), &region, false).unwrap();
            let touch = pgm(&out.join(format!("{name}-app-touch.pgm")), &region, true).unwrap();
            assert!(touch <= visible);
            csv.push_str(&format!("{name},{w},{h},{visible},{touch}\n"));
            for top in (24..h).step_by(44) {
                let bottom = (top + 36).min(h);
                for span in region.safe_spans(top, bottom, 4) {
                    bands.push_str(&format!(
                        "{name},{top},{bottom},{},{}\n",
                        span.left, span.right
                    ));
                }
            }
        }
        fs::write(out.join("coverage.csv"), csv).unwrap();
        fs::write(out.join("safe-bands.csv"), bands).unwrap();
    }
}
