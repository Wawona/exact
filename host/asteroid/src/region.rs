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

/// One ordered horizontal control band, entirely inside the application touch region.
/// The visual background may extend past these bounds; controls may not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControlBand {
    /// Inclusive top logical pixel.
    pub top: u32,
    /// Exclusive bottom logical pixel.
    pub bottom: u32,
    /// Safe horizontal interval at every vertical coordinate of the band.
    pub span: SafeSpan,
}

/// An author's preferred vertical band and number of equal-sized controls.
/// Preferred bounds may move to the nearest feasible region; controls will
/// never be clipped or moved outside the watch's touch-safe silhouette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BandPreference {
    /// Number of full controls in this ordered row.
    pub count: u32,
    /// Preferred top logical pixel.
    pub top: u32,
    /// Preferred exclusive bottom logical pixel.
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

    /// Horizontal bounds of a passive adaptive scroll shell. This is the
    /// actual display bounding span minus system gesture insets, not a safe
    /// rectangular action region. Every visible row still needs a full-band
    /// shape-safe span. Obstructed displays stay conservative until actual
    /// native occlusion clipping is supported.
    pub fn passive_inline_shell(&self)->Option<SafeSpan>{
        if !self.occlusions.is_empty(){return None;}
        let(w,_)=self.viewport.size();
        let right=w.checked_sub(self.insets.right)?;
        (right.saturating_sub(self.insets.left)>=40).then_some(SafeSpan{left:self.insets.left,right})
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

    /// Fit an ordered sequence of rows to independently measured horizontal spans.
    /// Each row receives enough room for its requested count of contiguous
    /// minimum-width controls and an optional inter-control gap. Prefer the
    /// largest common touch height, then the greatest summed safe width,
    /// then a centered layout. No shape is inferred and no row is clipped.
    /// This bounded reference solver is intended for small wearable grids,
    /// not an arbitrary desktop layout or scroll container.
    pub fn fit_ordered_control_bands(
        &self,
        counts: &[u32],
        min_width: u32,
        min_height: u32,
        gap: u32,
    ) -> Option<Vec<ControlBand>> {
        let (w, h) = self.viewport.size();
        if counts.is_empty() || counts.len() > 32 || w > 2048 || h > 2048
            || min_width == 0 || min_height == 0 {
            return None;
        }
        let required: Vec<u32> = counts.iter().map(|&count| {
            count.checked_mul(min_width)?
                .checked_add(count.checked_sub(1)?.checked_mul(gap)?)
        }).collect::<Option<_>>()?;
        let rows = counts.len() as u32;
        let gaps = (rows - 1).checked_mul(gap)?;
        let available = h.checked_sub(self.insets.top)?.checked_sub(self.insets.bottom)?;
        let max_height = available.checked_sub(gaps)? / rows;
        if max_height < min_height || required.iter().any(|&n| n > w) {
            return None;
        }
        for height in (min_height..=max_height).rev() {
            let total = height * rows + gaps;
            let mut best: Option<(u32, u32, Vec<ControlBand>)> = None;
            for start in self.insets.top..=h - self.insets.bottom - total {
                let mut result = Vec::with_capacity(counts.len());
                let mut width_sum = 0;
                for (index, &needed) in required.iter().enumerate() {
                    let top = start + index as u32 * (height + gap);
                    let bottom = top + height;
                    let Some(span) = self.safe_spans(top, bottom, 0).into_iter()
                        .filter(|x| x.right - x.left >= needed)
                        .max_by_key(|s| (s.right - s.left, u32::MAX - (s.left + s.right).abs_diff(w)))
                    else { break; };
                    width_sum += span.right - span.left;
                    result.push(ControlBand { top, bottom, span });
                }
                if result.len() != counts.len() { continue; }
                let center_distance = (2 * start + total).abs_diff(h);
                if best.as_ref().is_none_or(|(sum, distance, _)| {
                    width_sum > *sum || (width_sum == *sum && center_distance < *distance)
                }) {
                    best = Some((width_sum, center_distance, result));
                }
            }
            if let Some((_, _, rows)) = best { return Some(rows); }
        }
        None
    }

    /// Fit authored ordered bands near their preferred positions and heights.
    /// A bounded dynamic program minimizes total vertical displacement, with
    /// widest safe spans as a tiebreaker. The row heights remain authored
    /// (raised only to the explicit minimum); the physical region determines
    /// feasibility. If no complete placement fits, return None rather than
    /// sacrificing target size or overlapping a reserved gesture/occlusion.
    pub fn fit_preferred_control_bands(
        &self,
        preferences: &[BandPreference],
        min_width: u32,
        min_height: u32,
        horizontal_gap: u32,
        vertical_gap: u32,
    ) -> Option<Vec<ControlBand>> {
        let (w, h) = self.viewport.size();
        if preferences.is_empty() || preferences.len() > 32 || w > 2048 || h > 2048
            || min_width == 0 || min_height == 0 { return None; }
        #[derive(Clone, Copy)]
        struct Choice {
            cost: u32,
            width: u32,
            previous: Option<usize>,
            band: ControlBand,
        }
        fn better(a: Choice, b: Choice) -> bool {
            (a.cost, u32::MAX - a.width) < (b.cost, u32::MAX - b.width)
        }
        let mut layers: Vec<Vec<Option<Choice>>> = Vec::with_capacity(preferences.len());
        for pref in preferences {
            let height = pref.bottom.checked_sub(pref.top)?.max(min_height);
            let needed = pref.count.checked_mul(min_width)?
                .checked_add(pref.count.checked_sub(1)?.checked_mul(horizontal_gap)?)?;
            if height > h || needed > w || pref.top > h { return None; }
            let mut layer = vec![None; h as usize + 1];
            let prior = layers.last();
            let mut prior_cursor = 0;
            let mut best_prior: Option<(usize, Choice)> = None;
            for top in 0..=h-height {
                if let Some(prior) = prior {
                    while prior_cursor <= top as usize {
                        if let Some(choice) = prior[prior_cursor] {
                            if choice.band.bottom.checked_add(vertical_gap)? > top { break; }
                            if best_prior.is_none_or(|(_, best)| better(choice, best)) {
                                best_prior = Some((prior_cursor, choice));
                            }
                        } else if prior_cursor as u32 > top { break; }
                        prior_cursor += 1;
                    }
                    if best_prior.is_none() { continue; }
                }
                let bottom = top + height;
                let Some(span) = self.safe_spans(top, bottom, 0).into_iter()
                    .filter(|s| s.right - s.left >= needed)
                    .max_by_key(|s| (s.right - s.left, u32::MAX - (s.left + s.right).abs_diff(w)))
                else { continue; };
                let previous = best_prior.map(|(index, _)| index);
                let (cost, width) = best_prior.map_or((0, 0), |(_, c)| (c.cost, c.width));
                layer[top as usize] = Some(Choice {
                    cost: cost + pref.top.abs_diff(top),
                    width: width + span.right - span.left,
                    previous,
                    band: ControlBand { top, bottom, span },
                });
            }
            if layer.iter().all(Option::is_none) { return None; }
            layers.push(layer);
        }
        let (mut index, _) = layers.last()?.iter().enumerate().filter_map(|(i,c)| c.map(|c|(i,c)))
            .min_by_key(|(_, c)| (c.cost, u32::MAX - c.width))?;
        let mut result = Vec::with_capacity(layers.len());
        for layer in layers.iter().rev() {
            let choice = layer[index]?;
            result.push(choice.band);
            if let Some(previous) = choice.previous { index = previous; }
        }
        result.reverse();
        Some(result)
    }

    /// Derive one contour row's actual full-band safe rectangle from its
    /// current measured screen Y coordinates. Prefer a span containing the
    /// panel midpoint, then the widest remaining valid span. No dimensions
    /// are scaled and no partly clipped/too-small row receives a hit target.
    /// The scrolling host supplies the complete visible band after applying
    /// its acknowledged offset; an old projection must not be reused.
    pub fn contour_row_band(&self, top:u32, bottom:u32, padding:u32,
        min_width:u32,min_height:u32)->Option<ControlBand>{
        let (w,_)=self.viewport.size();
        self.contour_row_in_span(top,bottom,padding,min_width,min_height,SafeSpan{left:0,right:w})
    }

    fn contour_row_in_span(&self,top:u32,bottom:u32,padding:u32,
        min_width:u32,min_height:u32,port:SafeSpan)->Option<ControlBand>{
        let center=self.viewport.size().0/2;
        let span=self.control_spans(top,bottom,padding,min_width,min_height).into_iter()
            .filter_map(|s|{
                let clipped=SafeSpan{left:s.left.max(port.left),right:s.right.min(port.right)};
                (clipped.right.checked_sub(clipped.left)? >= min_width).then_some(clipped)
            })
            .max_by_key(|s|(s.left<=center&&center<s.right,s.right-s.left,
                core::cmp::Reverse(s.left.abs_diff(center).min(s.right.abs_diff(center)))))?;
        Some(ControlBand{top,bottom,span})
    }

    /// Resolve a measured shared content row at a current acknowledged scroll
    /// offset. The passive port only needs to be inside the panel's bounding
    /// box; every complete actionable row is separately constrained by the
    /// physical contour. Partly revealed, retired, outside or zero-range
    /// invalid samples return no interactive band. Reduced motion can snap
    /// to this same exact geometry; safe bounds never depend on animation.
    pub fn contour_row_at_scroll(&self, port:crate::Rect, content_top:f32,row_height:f32,
        content_height:f32,offset:f32,padding:u32,min_width:u32,min_height:u32)->Option<ControlBand>{
        let (w,h)=self.viewport.size();
        if port.is_empty()||port.x<0||port.y<0||port.x.checked_add(port.w)?>w as i32
            ||port.y.checked_add(port.h)?>h as i32
            ||[content_top,row_height,content_height,offset].iter().any(|n|!n.is_finite()||*n<0.)
            ||row_height<min_height as f32||row_height<=0.||content_top+row_height>content_height
            ||offset>(content_height-port.h as f32).max(0.)
        {return None;}
        let top=port.y as f32+content_top-offset;
        let bottom=top+row_height;
        if top<port.y as f32||bottom>(port.y+port.h) as f32{return None;}
        self.contour_row_in_span(top.floor() as u32,bottom.ceil() as u32,padding,min_width,min_height,
            SafeSpan{left:port.x as u32,right:(port.x+port.w) as u32})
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
    fn ordered_bands_preserve_stock_five_key_rows_on_small_round_display() {
        for (_, region) in profiles().into_iter().take(4) {
            let rows = region.fit_ordered_control_bands(&[1, 5, 5, 5, 3], 40, 32, 2)
                .expect("five-key rows must fit these unblocked displays");
            for (row, count) in rows.iter().zip([1, 5, 5, 5, 3]) {
                assert!(row.span.right - row.span.left >= count * 40 + (count - 1) * 2);
                assert!(row.bottom - row.top >= 32);
                for y in row.top..row.bottom {
                    for x in row.span.left..row.span.right {
                        assert!(region.admits_app_touch(f64::from(x) + 0.5, f64::from(y) + 0.5));
                    }
                }
            }
            assert!(rows.windows(2).all(|p| p[0].bottom + 2 <= p[1].top));
        }
        let round = &profiles()[0].1;
        let rows = round.fit_ordered_control_bands(&[1, 5, 5, 5, 3], 40, 32, 2).unwrap();
        assert_ne!(rows[0].span, rows[2].span);
        assert!(round.fit_ordered_control_bands(&[1, 6, 6, 6, 3], 40, 32, 2).is_none());
    }

    #[test]
    fn preferred_bands_retain_measured_flat_tire_bottom_margin() {
        let region = WatchRegion::unobstructed(WatchViewport::parse("320x300", "flat-tire:20").unwrap());
        let preferred = [(1,15,69),(5,73,119),(5,125,172),(5,178,225),(3,231,278)]
            .map(|(count,top,bottom)| BandPreference { count,top,bottom });
        let result = region.fit_preferred_control_bands(&preferred,48,32,6,2).unwrap();
        assert_eq!(result[4].bottom,278);
        for (row,pref) in result.iter().zip(preferred) {
            assert!(row.top.abs_diff(pref.top) <= 2);
            for y in row.top..row.bottom {
                for x in row.span.left..row.span.right {
                    assert!(region.admits_app_touch(f64::from(x)+0.5, f64::from(y)+0.5));
                }
            }
        }
        assert!(result.windows(2).all(|p| p[0].bottom+2<=p[1].top));
    }

    #[test]
    fn preferred_bands_adapt_near_small_round_stock_positions_without_small_keys() {
        let region = WatchRegion::unobstructed(WatchViewport::default());
        let preferred = [(1,12,56),(5,58,96),(5,101,138),(5,143,181),(3,186,223)]
            .map(|(count,top,bottom)| BandPreference { count,top,bottom });
        let result = region.fit_preferred_control_bands(&preferred,40,32,2,2).unwrap();
        assert!(result[1].top.abs_diff(58)<=6);
        assert!(result[4].bottom.abs_diff(223)<=6);
        for (row,pref) in result.iter().zip(preferred) {
            assert!(row.span.right-row.span.left >= pref.count*40+(pref.count-1)*2);
            assert!(row.bottom-row.top>=32);
        }
        let reserved = WatchRegion::new(region.viewport(),WatchInsets { left:60,right:60,top:20,bottom:20 }, vec![]).unwrap();
        assert!(reserved.fit_preferred_control_bands(&preferred,40,32,2,2).is_none());
    }

    #[test]
    fn ordered_bands_refuse_small_or_fully_reserved_touch_region() {
        let tiny = WatchRegion::unobstructed(WatchViewport::parse("120x120", "round").unwrap());
        assert!(tiny.fit_ordered_control_bands(&[1, 5, 5, 5, 3], 40, 32, 2).is_none());
        let reserved = WatchRegion::new(
            WatchViewport::parse("240x240", "round").unwrap(),
            WatchInsets { left: 45, right: 45, top: 8, bottom: 8 },
            vec![],
        ).unwrap();
        assert!(reserved.fit_ordered_control_bands(&[1, 5, 5, 5, 3], 40, 32, 2).is_none());
        assert!(reserved.fit_ordered_control_bands(&[1, 3, 3], 40, 32, 2).is_some());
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
