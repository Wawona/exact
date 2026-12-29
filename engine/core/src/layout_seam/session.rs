use super::*;
use crate::{demand::ViewQuery, journal::Write, CoreSession, Turn};
use alloc::{boxed::Box, collections::LinkedList, rc::Rc};

/// Bounded native replacement of only compiler-owned adaptive-list metrics.
/// The engine binds actual semantic occurrences and generated declarations
/// before this reaches the layout driver. No app cascade or style identity is
/// changed by this presentation lease.
#[derive(Clone,Copy,Debug,Default,PartialEq)]
pub struct NativeAdaptiveMetricPatch {
    /// Native minimum row height, in logical points.
    pub minimum_height:Option<f32>,
    /// Top and bottom native content padding, independently scoped.
    pub block_padding:[Option<f32>;2],
    /// Right and left generated outer-card margins.
    pub inline_margin:[Option<f32>;2],
    /// Generated top/right/bottom/left card edge dimensions.
    pub border_width:[Option<f32>;4],
}

impl NativeAdaptiveMetricPatch {
    fn apply(self,style:&mut ComputedStyle)->Result<(),CoreFault>{
        let point=|v:f32|->Result<StyleValue,CoreFault>{
            if !v.is_finite()||v<0.||v>2048.||point_units(v).is_err(){return Err(CoreFault::InvalidPlan);}
            Ok(StyleValue::Points(v.to_bits()))
        };
        let protected=|style:&ComputedStyle,id:StylePropId|->Result<(),CoreFault>{
            if style.written(id){Err(CoreFault::InvalidPlan)}else{Ok(())}
        };
        if let Some(v)=self.minimum_height{
            protected(style,StylePropId::MIN_HEIGHT)?;
            if v<40.{return Err(CoreFault::InvalidPlan);}
            // Never turn a genuine explicit maximum into an impossible
            // native minimum. Relative maxima require actual remeasurement,
            // so this isolated static lease refuses them rather than guessing.
            let max=style.limits[1][1];
            if max!=StyleValue::Auto{
                let resolved=match max{StyleValue::Length(n)=>Some(n as f32/64.),StyleValue::Points(bits)=>Some(f32::from_bits(bits)),_=>None};
                if resolved.is_none_or(|m|!m.is_finite()||m<v){return Err(CoreFault::InvalidPlan);}
            }
            style.limits[0][1]=point(v)?;
        }
        for (index,id,offer) in [(0,StylePropId::PAD_TOP,self.block_padding[0]),(2,StylePropId::PAD_BOTTOM,self.block_padding[1])]{
            if let Some(v)=offer{protected(style,id)?;style.padding[index]=point(v)?;}
        }
        for (index,id,offer) in [(1,StylePropId::MARGIN_RIGHT,self.inline_margin[0]),(3,StylePropId::MARGIN_LEFT,self.inline_margin[1])]{
            if let Some(v)=offer{protected(style,id)?;style.margin[index]=point(v)?;}
        }
        for(index,id)in [StylePropId::BORDER_WIDTH_TOP,StylePropId::BORDER_WIDTH_RIGHT,StylePropId::BORDER_WIDTH_BOTTOM,StylePropId::BORDER_WIDTH_LEFT].into_iter().enumerate(){
            if let Some(v)=self.border_width[index]{protected(style,id)?;point(v)?;style.border_width[index]=v.to_bits();}
        }
        Ok(())
    }
}

/// Native-admitted inline containing span inside the real measured parent.
/// All dimensions are logical points. The presenter certifies the actual
/// parent content extent and shape-safe span; the solver still resolves and
/// lays out the row, not a presenter-side visual transform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativeAdaptiveInlineSpan {
    /// Actual parent's measured content inline extent.
    pub parent_inline: f32,
    /// Physical-left origin of the admitted span in that parent.
    pub start: f32,
    /// Available inline extent of the admitted span.
    pub extent: f32,
}

impl NativeAdaptiveInlineSpan {
    fn valid(self) -> bool {
        [self.parent_inline, self.start, self.extent].into_iter()
            .all(|n| n.is_finite() && (0. ..=2048.).contains(&n))
            && self.extent >= 40. && self.start + self.extent <= self.parent_inline
    }

    // Percentages resolve against the supplied containing block, not the
    // wider physical parent. More complex unresolved values must use a
    // later complete solver constraint rather than guessed arithmetic.
    fn resolve(self, value: StyleValue) -> Result<Option<f32>, CoreFault> {
        let result = match value {
            StyleValue::Auto => return Ok(None),
            StyleValue::Length(n) => n as f32 / 64.,
            StyleValue::Points(bits) => f32::from_bits(bits),
            StyleValue::Percent(bp) => self.extent * bp as f32 / 10_000.,
            _ => return Err(CoreFault::InvalidPlan),
        };
        if !result.is_finite() || !(0. ..=2048.).contains(&result) {
            return Err(CoreFault::InvalidPlan);
        }
        Ok(Some(result))
    }

    fn apply(self, style: &mut ComputedStyle) -> Result<(), CoreFault> {
        if !self.valid() || !style.border_box { return Err(CoreFault::InvalidPlan); }
        let point = |v: f32| -> Result<StyleValue, CoreFault> {
            if !v.is_finite() || !(0. ..=2048.).contains(&v) || point_units(v).is_err() {
                return Err(CoreFault::InvalidPlan);
            }
            Ok(StyleValue::Points(v.to_bits()))
        };
        let left = self.resolve(style.margin[3])?.unwrap_or(0.);
        let right = self.resolve(style.margin[1])?.unwrap_or(0.);
        let available = self.extent - left - right;
        let authored_min = self.resolve(style.limits[0][0])?;
        let authored_max = self.resolve(style.limits[1][0])?;
        let minimum = authored_min.unwrap_or(0.).max(40.);
        let maximum = authored_max.unwrap_or(available).min(available);
        if minimum > maximum { return Err(CoreFault::InvalidPlan); }
        let declared = self.resolve(style.width)?;
        let wanted = declared.unwrap_or(available);
        let fixed = matches!(style.width, StyleValue::Length(_) | StyleValue::Points(_));
        // Fixed author dimensions may fit but may not be shrunk/enlarged
        // to manufacture shape compatibility. Relative/auto width follows
        // the author's own min/max against this containing span.
        if fixed && !(minimum..=maximum).contains(&wanted) { return Err(CoreFault::InvalidPlan); }
        // A percentage, unlike auto, must not overflow its authored margins.
        let author_max = authored_max.unwrap_or(f32::MAX);
        let resolved = wanted.max(authored_min.unwrap_or(0.)).min(author_max);
        if resolved > available || resolved < minimum { return Err(CoreFault::InvalidPlan); }
        let slack = available - resolved;
        style.width = point(resolved)?;
        // The actual box and margins together occupy the measured parent;
        // the safe span can be asymmetric without centering around a fake
        // screen midpoint. Author margins are retained inside that span.
        style.margin[3] = point(self.start + left + slack / 2.)?;
        style.margin[1] = point(self.parent_inline - self.start - self.extent + right + slack / 2.)?;
        if let Some(n) = authored_min { style.limits[0][0] = point(n)?; }
        if let Some(n) = authored_max { style.limits[1][0] = point(n)?; }
        // CSS percentage padding/margins use the inline containing basis,
        // even for block-side edges. Resolve actual relative values here so
        // the solver cannot apply them again against the physical parent.
        for padding in &mut style.padding {
            if matches!(*padding, StyleValue::Percent(_)) { *padding = point(self.resolve(*padding)?.ok_or(CoreFault::InvalidPlan)?)?; }
            else if !matches!(*padding, StyleValue::Auto | StyleValue::Length(_) | StyleValue::Points(_)) { return Err(CoreFault::InvalidPlan); }
        }
        for index in [0, 2] {
            let margin = style.margin[index];
            if matches!(margin, StyleValue::Percent(_)) { style.margin[index] = point(self.resolve(margin)?.ok_or(CoreFault::InvalidPlan)?)?; }
            else if !matches!(margin, StyleValue::Auto | StyleValue::Length(_) | StyleValue::Points(_)) { return Err(CoreFault::InvalidPlan); }
        }
        Ok(())
    }
}

/// Verified passive scroll shell extending from its actual measured safe
/// parent's content box toward the physical display bounds. This never
/// enlarges a direct action, changes global environment insets, or declares
/// a display shape. The native host owns physical clipping/input admission.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NativeAdaptiveViewportShell {
    /// Current parent's actual content inline extent.
    pub parent_inline: f32,
    /// Physical extension beyond the parent's left content edge.
    pub left_extension: f32,
    /// Physical extension beyond the parent's right content edge.
    pub right_extension: f32,
}

impl NativeAdaptiveViewportShell {
    fn valid(self)->bool {
        [self.parent_inline,self.left_extension,self.right_extension].into_iter()
            .all(|n|n.is_finite()&&(0. ..=2048.).contains(&n))
            &&self.parent_inline>=40.
            &&self.parent_inline+self.left_extension+self.right_extension<=2048.
    }
    fn apply(self,style:&mut ComputedStyle)->Result<(),CoreFault>{
        let zero=|v|match v{
            StyleValue::Auto|StyleValue::Length(0)=>true,
            StyleValue::Points(bits)=>f32::from_bits(bits)==0.,
            _=>false,
        };
        if !self.valid()||!style.border_box
            ||!matches!(style.width,StyleValue::Auto|StyleValue::Percent(10_000))
            ||!zero(style.margin[1])||!zero(style.margin[3])
            ||!zero(style.padding[1])||!zero(style.padding[3])
            ||!zero(style.border)||style.painted_border()!=[0.;4]
            ||!zero(style.limits[0][0])||style.limits[1][0]!=StyleValue::Auto
            // Contract's all-host containing-block lowering deliberately
            // gives ScrollView implied relative position. It is still
            // normal flow and its zero-offset origin is verified by the
            // real solver. Never admit an authored positioned shell,
            // sticky/absolute placement or explicit relative offset.
            ||!(style.position==0||style.position==1&&!style.written(StylePropId::POSITION))
            ||style.insets!=[StyleValue::Auto;4]
        {return Err(CoreFault::InvalidPlan);}
        // Explicit original fill/auto is resolved against the physical shell
        // basis. Negative signed margin is a real layout placement, not an
        // enlarged QML paint transform; its actual solver position is checked
        // before the scene can publish.
        let width=self.parent_inline+self.left_extension+self.right_extension;
        style.width=StyleValue::Points(width.to_bits());
        style.margin[3]=StyleValue::Points((-self.left_extension).to_bits());
        style.margin[1]=StyleValue::Points((-self.right_extension).to_bits());
        Ok(())
    }
}

/// Complete, opt-in native adaptive presentation for one admitted occurrence.
/// The caller must supply all live contributors together; this is a replacement,
/// not an incremental edit. Authored style remains the cascade authority.
/// Metrics apply first, actual native control minima are a lower bound, and
/// contour is the final width/centering change. None revokes the full lease.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NativeAdaptivePresentationPatch {
    /// Compiler-owned native adaptive-list metric replacements.
    pub metrics: Option<NativeAdaptiveMetricPatch>,
    /// Genuine native control minimum [width, height], in logical points.
    pub minimum: Option<[f32; 2]>,
    /// Legacy admitted border-box width and extra left/right margins.
    pub contour: Option<[f32; 3]>,
    /// Shape-safe measured containing span, with authored width semantics.
    /// Mutually exclusive with the legacy fixed contour sample.
    pub inline_span: Option<NativeAdaptiveInlineSpan>,
    /// Passive root scroll shell only, never a row or control.
    /// Mutually exclusive with every actionable contributor on its slot.
    pub viewport_shell: Option<NativeAdaptiveViewportShell>,
}

impl NativeAdaptivePresentationPatch {
    fn apply(self, style: &mut ComputedStyle) -> Result<(), CoreFault> {
        if let Some(shell)=self.viewport_shell {
            if self.metrics.is_some()||self.minimum.is_some()||self.contour.is_some()||self.inline_span.is_some(){
                return Err(CoreFault::InvalidPlan);
            }
            return shell.apply(style);
        }
        if self.metrics.is_none() && self.minimum.is_none() && self.contour.is_none() && self.inline_span.is_none() {
            return Err(CoreFault::InvalidPlan);
        }
        // The native minimum and contour samples are physical border-box
        // dimensions. Prior standalone minima conservatively allowed a
        // content-box minimum, which could add author padding on top of
        // stock target size. Do not compose that ambiguity: keep legacy
        // metric-only semantics but refuse a content-box control until a
        // separately measured content-to-border conversion is admitted.
        if !style.border_box && (self.minimum.is_some() || self.contour.is_some() || self.inline_span.is_some()) {
            return Err(CoreFault::InvalidPlan);
        }
        if self.inline_span.is_some_and(|span|!span.valid()) || (self.contour.is_some() && self.inline_span.is_some()) {
            return Err(CoreFault::InvalidPlan);
        }
        let fixed = |value| match value {
            StyleValue::Auto => Some(0.),
            StyleValue::Length(n) => Some(n as f32 / 64.),
            StyleValue::Points(bits) => Some(f32::from_bits(bits)),
            _ => None,
        };
        let point = |v: f32| -> Result<StyleValue, CoreFault> {
            if !v.is_finite() || !(0. ..=2048.).contains(&v) || point_units(v).is_err() {
                return Err(CoreFault::InvalidPlan);
            }
            Ok(StyleValue::Points(v.to_bits()))
        };
        let resolved_length = |axis, value| {
            if axis == 0 {
                if let Some(span) = self.inline_span {
                    return span.resolve(value).ok().map(|v|v.unwrap_or(0.));
                }
            }
            fixed(value)
        };
        let limit = |style: &ComputedStyle, axis: usize, proposed: f32| -> Result<(), CoreFault> {
            let max = style.limits[1][axis];
            if max != StyleValue::Auto && resolved_length(axis,max).is_none_or(|m| !m.is_finite() || m < proposed) {
                return Err(CoreFault::InvalidPlan);
            }
            Ok(())
        };
        if let Some(metrics) = self.metrics {
            metrics.apply(style)?;
        }
        if let Some(minimum) = self.minimum {
            for (axis, native) in minimum.into_iter().enumerate() {
                // Measured stock size and true control touch minimum are not
                // alternative owners of the box. Never overwrite the larger.
                if native < 40. || !native.is_finite() {
                    return Err(CoreFault::InvalidPlan);
                }
                let baseline = resolved_length(axis,style.limits[0][axis]).filter(|v|v.is_finite()&&*v>=0.).ok_or(CoreFault::InvalidPlan)?;
                let proposed = native.max(baseline);
                limit(style, axis, proposed)?;
                style.limits[0][axis] = point(proposed)?;
            }
        }
        if let Some([width, left, right]) = self.contour {
            // A width explicitly constrained by the author cannot be silently
            // reinterpreted as an available adaptive width. A semantic contour
            // presenter instead needs a real flexible/generated row geometry.
            if !style.border_box || style.written(StylePropId::WIDTH) {
                return Err(CoreFault::InvalidPlan);
            }
            let minimum = fixed(style.limits[0][0]).filter(|v|v.is_finite()&&*v>=0.).ok_or(CoreFault::InvalidPlan)?.max(40.);
            if width < minimum || !width.is_finite() {
                return Err(CoreFault::InvalidPlan);
            }
            limit(style, 0, width)?;
            point(width + left + right)?;
            point(left)?;
            point(right)?;
            let base_left = fixed(style.margin[3]).ok_or(CoreFault::InvalidPlan)?;
            let base_right = fixed(style.margin[1]).ok_or(CoreFault::InvalidPlan)?;
            style.width = point(width)?;
            // Preserve authored outer inset and add only the certified
            // contour margins. A generated inset already retired by metrics
            // must not be reconstructed from the pre-offer cascade.
            style.margin[3] = point(base_left + left)?;
            style.margin[1] = point(base_right + right)?;
        }
        if let Some(span) = self.inline_span {
            span.apply(style)?;
        }
        Ok(())
    }
}

#[inline]
fn style_val_hash(v: StyleValue) -> u64 {
    match v {
        StyleValue::Length(n) => 1u64 | (u64::from(n as u32) << 8),
        StyleValue::Percent(n) => 2u64 | (u64::from(n as u32) << 8),
        StyleValue::Auto => 3,
        StyleValue::Points(b) => 4u64 | (u64::from(b) << 8),
        StyleValue::Factor(b) => 5u64 | (u64::from(b) << 8),
        StyleValue::Keyword(k) => 6u64 | (u64::from(k) << 8),
        StyleValue::Color(c) => 7u64 | (u64::from(c) << 8),
        StyleValue::Calc(c) => {
            8u64 | (u64::from(c.length as u32) << 8) ^ (u64::from(c.basis_points as u32) << 32)
        }
        StyleValue::Em(b) => 9u64 | (u64::from(b) << 8),
        StyleValue::Rem(b) => 10u64 | (u64::from(b) << 8),
        StyleValue::Inset(i) => {
            11u64 | (u64::from(i.edge) << 8) | (u64::from(i.adjustment as u32) << 16)
        }
        _ => 15,
    }
}

#[inline]
pub(super) fn style_hash(s: &ComputedStyle) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mix = |h: &mut u64, v: u64| {
        *h ^= v;
        *h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    let flags = u64::from(s.display as u8)
        | (u64::from(s.flex_direction as u8) << 4)
        | (u64::from(s.align as u8) << 8)
        | (u64::from(s.direction as u8) << 12)
        | (u64::from(s.position) << 16)
        | (u64::from(s.appearance) << 24)
        | (u64::from(s.relative) << 32)
        | (u64::from(s.border_box) << 33)
        | (u64::from(s.named) << 34)
        | (u64::from(s.inherits) << 40);
    mix(&mut h, flags);
    mix(&mut h, u64::from(s.color) | (u64::from(s.dark) << 32));
    mix(
        &mut h,
        u64::from(s.font_size as u32)
            | (u64::from(s.text.weight) << 32)
            | (u64::from(s.text.flags()) << 48)
            | (u64::from(s.text.alignment) << 56),
    );
    mix(
        &mut h,
        u64::from(s.grow_bits) | (u64::from(s.shrink_bits) << 32),
    );
    mix(
        &mut h,
        u64::from(s.justify)
            | (u64::from(s.overflow[0]) << 16)
            | (u64::from(s.overflow[1]) << 32)
            | (u64::from(u32::from_ne_bytes(s.border_style)) << 48),
    );
    mix(&mut h, style_val_hash(s.width));
    mix(&mut h, style_val_hash(s.height));
    mix(&mut h, style_val_hash(s.padding[0]));
    mix(&mut h, style_val_hash(s.margin[0]));
    mix(&mut h, style_val_hash(s.gap[0]));
    mix(
        &mut h,
        u64::from(s.border_width[0]) ^ (u64::from(s.border_width[2]) << 32),
    );
    h
}

/// Each pool entry owns a fallibly allocated value or shares the driver's immutable
/// copy. The driver can omit paint fields, so compare the entire style first.
pub(super) enum StoredStyle {
    Local(Vec<ComputedStyle>),
    Driver(Rc<ComputedStyle>),
}

impl StoredStyle {
    pub(super) fn new(
        style: ComputedStyle,
        retained: Option<Rc<ComputedStyle>>,
    ) -> Result<Self, CoreFault> {
        if let Some(copy) = retained.filter(|copy| **copy == style) {
            return Ok(Self::Driver(copy));
        }
        let mut local = Vec::new();
        local.try_reserve_exact(1)?;
        local.push(style);
        Ok(Self::Local(local))
    }

    pub(super) fn get(&self) -> &ComputedStyle {
        match self {
            Self::Local(value) => &value[0],
            Self::Driver(value) => value,
        }
    }
}

impl LayoutRow {
    #[inline]
    pub(crate) fn try_copy(&self) -> Result<Self, CoreFault> {
        Ok(Self {
            text: self.text.clone(),
            site: self.site.clone(),
            state: self.state.try_copy()?,
            style: self.style.clone(),
            subscribers: self.subscribers.try_copy()?,
            inline: self.inline.try_copy()?,
            interior: self
                .interior
                .as_deref()
                .map(|[v]| try_box(*v))
                .transpose()?,
            ..*self
        })
    }
    pub(super) fn output(&self) -> LayoutOutput {
        self.output_with_style(&self.style.get())
    }
    pub(super) fn output_with_style(&self, style: &ComputedStyle) -> LayoutOutput {
        use crate::style_ir::StyleValue::{Auto, Length};
        let sticky_top = style.position == 3
            && matches!(style.insets, [Length(0), Auto, Auto, Auto])
            && matches!(style.margin, [Length(0), _, Length(0), _]);
        let pinned_bottom = cfg!(exact_native)
            && style.position == 2
            && style.insets[0] == Auto
            && style.insets[2] != Auto;
        LayoutOutput {
            precise: None,
            #[cfg(exact_typography)]
            content_baseline: self.content_baseline,
            text: style.text,
            appearance: style.appearance
                | (u8::from(style.appearance != 0 && style.written(StylePropId::APPEARANCE)) << 3)
                | (u8::from(style.position == 3) << 4)
                | (u8::from(sticky_top) << 5)
                | if pinned_bottom {
                    LayoutOutput::PINNED_BOTTOM
                } else {
                    0
                },
            relative: style.relative,
            parent: self.parent,
            rect: self.rect,
            baseline: self.baseline,
            color: style.color,
            dark: style.dark,
            font_size: style.font_size,
            direction: style.direction,
            display: style.display,
        }
    }
    pub(super) fn extended(
        &self,
        borders: Option<BorderReader>,
        body: BodyFont,
    ) -> Option<Extended> {
        self.extended_with_style(&self.style.get(), borders, body)
    }
    pub(super) fn extended_with_style(
        &self,
        style: &ComputedStyle,
        borders: Option<BorderReader>,
        body: BodyFont,
    ) -> Option<Extended> {
        let e = Extended {
            paint_body: if self.reads_body {
                body.points().to_bits()
            } else {
                0
            },
            border: borders.map_or_else(Default::default, |read| read(style)),
            bounds: match self.interior.as_deref() {
                Some([LayoutInterior::Scroll(bounds)]) => *bounds,
                interior => {
                    let mut bounds = ScrollBounds::default();
                    if let Some([LayoutInterior::FieldInsets(edges)]) = interior {
                        bounds.padding = *edges;
                    }
                    #[cfg(all(exact_native, exact_android_canvas))]
                    if matches!(self.kind, LayoutKind::Field | LayoutKind::TextArea) {
                        [bounds.top, _, bounds.overflow_bottom, _] = style.scroll_margins();
                    }
                    bounds
                }
            },
            typography: style.typography(),
            interactive: style.interactive(),
            #[cfg(exact_typography)]
            decoration: style.effective_decoration(),
            snap: style.snap(),
            scroll_flags: self.scroll_flags(),
        };
        (e.bits() != 0 || e.has_extra()).then_some(e)
    }
}

/// Only replacing a winning inline pixel length by another preserves
/// the cascade, including its authored bits and inheritance subscriptions.
#[derive(Clone, Copy)]
pub(crate) enum InlineChanges {
    Clean,
    Offsets(u8),
    Cascade,
}

impl InlineChanges {
    fn merge(self, next: Self) -> Self {
        match (self, next) {
            (Self::Clean, x) | (x, Self::Clean) => x,
            (Self::Offsets(a), Self::Offsets(b)) => Self::Offsets(a | b),
            _ => Self::Cascade,
        }
    }
}

impl LayoutSeam {
    fn shifted(
        &mut self,
        id: SlotId,
        mask: u8,
        journal: &mut TxnJournal,
        driver: &mut Option<Box<dyn LayoutDriver>>,
    ) -> Result<(), CoreFault> {
        let row = self.row(id)?;
        let mut style = row.style.get().clone();
        for (index, property) in [
            StylePropId::TOP,
            StylePropId::RIGHT,
            StylePropId::BOTTOM,
            StylePropId::LEFT,
        ]
        .into_iter()
        .enumerate()
        {
            if mask & (1 << index) != 0 {
                let Some(StyleOperand::Value(value)) = row.inline.get(property) else {
                    return Err(CoreFault::MalformedStyle);
                };
                style.apply(property, value, 0.)?;
            }
        }
        if style.insets == row.style.get().insets {
            return Ok(());
        }
        // These four lengths neither inherit nor feed another property.
        // Store the new style on the box and leave its subscribers alone.
        self.clear_mount_memo();
        self.replace_native_adaptive_style(id,None,journal)?;
        let retained = match driver.as_mut() {
            Some(d) => d.set_and_retain_style(id, &style)?,
            None => None,
        };
        let ready = Shared(self.pool.put(StoredStyle::new(style, retained)?)?);
        self.edit(id, journal)?.style = ready;
        self.needs_flush = true;
        self.sync_paragraph_runs(id, None, driver)
    }

    /// Share identical non-empty inline declarations between a repeated row and its peer.
    pub(crate) fn share_inline_style(&mut self, id: SlotId, peer: SlotId) {
        if id == peer || id.slot == peer.slot {
            return;
        }
        let equal = match (self.rows.get(id), self.rows.get(peer)) {
            (Some(a), Some(b)) => !a.inline.is_empty() && a.inline == b.inline,
            _ => false,
        };
        if !equal {
            return;
        }
        let mut peer_inline = {
            let Some((_, row)) = self.rows.rows.get_mut(peer.slot).and_then(Option::as_mut) else {
                return;
            };
            core::mem::take(&mut row.inline)
        };
        if let Some((_, row)) = self.rows.rows.get_mut(id.slot).and_then(Option::as_mut) {
            row.inline.share_with(&mut peer_inline);
        }
        if let Some((_, row)) = self.rows.rows.get_mut(peer.slot).and_then(Option::as_mut) {
            row.inline = peer_inline;
        }
    }

    /// Only a completed peer with the same cascade inputs can supply a result.
    /// Both rows are live in this session and use its current fonts and environment.
    fn matching_style(&self, id: SlotId, peer: SlotId) -> Option<Shared> {
        if id == peer {
            return None;
        }
        let row = self.rows.get(id)?;
        self.peer_style(
            peer,
            row.parent,
            row.kind,
            &row.site,
            &row.state,
            &row.inline,
        )
    }

    pub(super) fn peer_style(
        &self,
        peer: SlotId,
        parent: Option<SlotId>,
        kind: LayoutKind,
        site: &StyleSite,
        state: &SelectorState,
        inline: &InlineStyle,
    ) -> Option<Shared> {
        let other = self.rows.get(peer)?;
        if kind != other.kind
            || site.ptr_key() != other.site.ptr_key()
            || (*state != other.state && site.reads_state())
            || *inline != other.inline
        {
            return None;
        }
        if parent != other.parent {
            let parent = self.rows.get(parent?)?;
            let previous = self.rows.get(other.parent?)?;
            if !parent.style.0.identical(&previous.style.0) {
                return None;
            }
        }
        Some(other.style.clone())
    }
}

impl CoreSession {
    /// Apply a viewport to every root in one layout turn.
    pub fn resize_roots(
        &mut self,
        roots: &[crate::SlotId],
        space: Constraints,
    ) -> Result<(), crate::CoreVerdict> {
        let body = self.layout.body;
        self.resize_session(roots, space, body)
    }
    /// Apply a viewport and a body font to every root in one layout turn.
    pub fn resize_session(
        &mut self,
        roots: &[crate::SlotId],
        space: Constraints,
        body: BodyFont,
    ) -> Result<(), crate::CoreVerdict> {
        self.turn(|turn| {
            turn.set_font_viewport([space.width as f32 / 64., space.height as f32 / 64.])?;
            turn.set_body_font(roots, body)?;
            roots
                .iter()
                .try_for_each(|&id| turn.constrain_root(id, space))
        })
    }
}

enum HostText {
    Platform(points::PlatformText),
    Custom(Box<dyn TextMeasurer>),
}

/// Host measurements shared by the session's layout leaves.
#[derive(Default, Clone)]
pub struct TextSource {
    host: Option<Rc<HostText>>,
    #[cfg(exact_button_metrics)]
    buttons: Option<Rc<ButtonMetrics>>,
    #[cfg(exact_switch_control)]
    pub switch_size: Option<[i32; 2]>,
    #[cfg(all(exact_host_appkit, exact_select_control))]
    pub popup_font: BodyFont,
}

impl TextSource {
    #[cfg(exact_button_metrics)]
    pub fn buttons(&self) -> Option<&Rc<ButtonMetrics>> {
        self.buttons.as_ref()
    }

    /// The session uses the built-in hostless grid.
    pub fn uses_default_grid(&self) -> bool {
        self.host.is_none()
    }

    /// The session uses a custom host `TextMeasurer` rather than the built-in grid or platform host.
    pub fn uses_custom_measurer(&self) -> bool {
        matches!(self.host.as_deref(), Some(HostText::Custom(_)))
    }
}

impl core::ops::Deref for TextSource {
    type Target = dyn TextMeasurer;

    fn deref(&self) -> &Self::Target {
        match self.host.as_deref() {
            Some(HostText::Platform(host)) => host,
            Some(HostText::Custom(host)) => host.as_ref(),
            None => &MONOSPACE,
        }
    }
}

/// The text source and per-session layout driver owned by `CoreSession`.
#[derive(Default)]
pub(crate) struct LayoutLinks {
    pub(super) text: TextSource,
    pub(crate) borders: Option<BorderReader>,
    pub(crate) driver: Option<Box<dyn LayoutDriver>>,
    native_button_sizing: bool,
    retiring: Option<Box<LinkedList<LayoutRetirement>>>,
}

impl LayoutLinks {
    pub(crate) fn poll_retired(&mut self) {
        if self
            .retiring
            .as_mut()
            .is_some_and(|owners| Self::poll_queue(owners))
        {
            self.retiring = None;
        }
    }

    fn poll_queue(owners: &mut LinkedList<LayoutRetirement>) -> bool {
        if owners.front_mut().is_some_and(|poll| poll()) {
            owners.pop_front();
        }
        owners.is_empty()
    }

    pub(crate) fn with_borders(borders: Option<BorderReader>) -> Self {
        Self {
            borders,
            ..Default::default()
        }
    }
}

/// Late-binding Tier-2 shaper attachment hook passed into layout driver construction.
#[cfg(exact_tier2_text)]
pub type ShaperAttachHook =
    Box<dyn FnOnce(Box<dyn LayoutDriver>) -> Result<Box<dyn LayoutDriver>, alloc::string::String>>;

/// Inputs consumed when booting a fresh layout session.
pub struct SessionInputs {
    #[cfg(exact_markdown_runs)]
    pub markdown_runs: Option<MarkdownRuns>,
    /// Host dimensions before rounding the layout constraints.
    pub viewport_points: Option<[f32; 2]>,
    pub insets: [i32; 4],
    /// Optional full document layout environment for boot (`LLP 1245.000` S1).
    pub layout_env: Option<LayoutEnv>,
    /// Preferences for the first exactViewport record, independent of geometry.
    pub viewport_preferences: u32,
    pub id: u64,
    pub measure: Option<MeasurePoints>,
    #[cfg(exact_button_metrics)]
    pub buttons: Option<Rc<ButtonMetrics>>,
    #[cfg(exact_switch_control)]
    pub switch_size: Option<[i32; 2]>,
    pub column: named::FontColumn,
    pub body: BodyFont,
    pub border_grid: Option<BorderGrid>,
    pub driver: Option<LayoutDriverFactory>,
    /// Opt-in native button caption sizing policy (`LLP 1258.003` D1).
    pub native_button_sizing: bool,
    #[cfg(exact_tier2_text)]
    pub driver_instance: Option<Box<dyn LayoutDriver>>,
    #[cfg(exact_tier2_text)]
    pub shaper_attach: Option<ShaperAttachHook>,
}
impl From<u64> for SessionInputs {
    fn from(id: u64) -> Self {
        Self {
            id,
            #[cfg(exact_markdown_runs)]
            markdown_runs: None,
            viewport_points: None,
            insets: [0; 4],
            layout_env: None,
            viewport_preferences: 0,
            measure: None,
            #[cfg(exact_button_metrics)]
            buttons: None,
            #[cfg(exact_switch_control)]
            switch_size: None,
            column: Default::default(),
            body: Default::default(),
            border_grid: None,
            driver: None,
            native_button_sizing: false,
            #[cfg(exact_tier2_text)]
            driver_instance: None,
            #[cfg(exact_tier2_text)]
            shaper_attach: None,
        }
    }
}
impl SessionInputs {
    pub fn with_column(id: u64, index: usize) -> Option<Self> {
        Some(Self {
            column: named::FontColumn::from_index(index)?,
            ..Self::from(id)
        })
    }
    pub fn session(self) -> CoreSession {
        self.with_links(Some(read_border), Some(named::NAMED_STYLES))
    }
    /// Link only the readers for the plan's borders and named text styles.
    pub fn with_links(
        self,
        borders: Option<BorderReader>,
        styles: Option<named::NamedStyles>,
    ) -> CoreSession {
        let mut result = CoreSession::with_borders(self.id, borders);
        result.layout.link(self.column, styles);
        result.layout.body = self.body;
        #[cfg(exact_markdown_runs)]
        {
            result.layout.markdown_runs = self.markdown_runs;
        }
        result.layout.border_grid = self.border_grid;
        let platform = |f| Rc::new(HostText::Platform(points::PlatformText(f)));
        result.layout_links.text = TextSource {
            host: self.measure.map(platform),
            #[cfg(exact_button_metrics)]
            buttons: self.buttons,
            #[cfg(exact_switch_control)]
            switch_size: self.switch_size,
            #[cfg(all(exact_host_appkit, exact_select_control))]
            popup_font: self.body,
        };
        result.layout_links.native_button_sizing = self.native_button_sizing;
        result.set_layout_factory(self.driver);
        result
    }
}
impl CoreSession {
    /// Link the declarations whose paint reads the body, including repeated mounts.
    pub fn link_body_paint(&mut self, reads: impl Fn(u32, Option<u32>) -> bool + 'static) {
        let held = self
            .layout
            .named
            .get_or_insert_with(|| named::BODY_READERS.hold());
        held.paint = Some(Box::new(reads));
    }

    /// Drop the previous design's lookup after its live mounts have been rebound.
    pub fn clear_body_paint(&mut self) {
        if let Some(held) = self.layout.named.as_mut() {
            held.paint = None;
        }
    }

    /// Set native button caption sizing for current and future layout drivers (`LLP 1258.003` D1).
    pub fn set_native_button_sizing(&mut self, enabled: bool) {
        self.layout_links.native_button_sizing = enabled;
        if let Some(driver) = self.layout_links.driver.as_mut() {
            driver.set_native_button_sizing(enabled);
        }
    }

    /// Detach the current and displaced layout drivers so a closing host can poll their storage.
    pub fn take_layout_retirement(&mut self) -> Option<LayoutRetirement> {
        let links = &mut self.layout_links;
        let current = links.driver.take().map(|driver| driver.retire());
        let Some(mut owners) = links.retiring.take() else {
            return current;
        };
        owners.extend(current);
        Some(Box::new(move || LayoutLinks::poll_queue(&mut owners)))
    }

    /// The installed solver, for comparing a retained layout with a fresh job.
    pub fn layout_driver(&self) -> Option<&dyn LayoutDriver> {
        self.layout_links.driver.as_deref()
    }
    pub fn set_layout_driver(&mut self, mut driver: Option<Box<dyn LayoutDriver>>) {
        if let Some(driver) = &mut driver {
            driver.set_native_button_sizing(self.layout_links.native_button_sizing);
            driver.set_text_source(&self.layout_links.text);
            driver
                .set_root_font(self.layout.body)
                .expect("an empty layout driver accepts the session root font");
            if let Some(insets) = self.layout.insets.as_deref() {
                let _ = driver.set_env(&insets.env);
            }
        }
        if let Some(previous) = core::mem::replace(&mut self.layout_links.driver, driver) {
            self.layout_links
                .retiring
                .get_or_insert_default()
                .push_back(previous.retire());
        }
    }
    /// A keyed region's parent is a container: a live slot laid out as a text, or not laid
    /// out at all, is the wrong type (`1190/mount-container`).
    pub(crate) fn require_region_parent(&self, id: SlotId) -> Result<(), CoreFault> {
        #[cfg(test)]
        if self.seeds.any_mount {
            return Ok(());
        }
        self.layout
            .require_container(id)
            .map_err(|_| CoreFault::TypeMismatch)
    }
    pub fn set_layout_factory(&mut self, factory: Option<LayoutDriverFactory>) {
        self.set_layout_driver(factory.map(|make| make()));
    }
    pub fn with_text_measurer(session_id: u64, measurer: Box<dyn TextMeasurer>) -> Self {
        let mut s = Self::new(session_id);
        s.layout_links.text.host = Some(Rc::new(HostText::Custom(measurer)));
        s
    }
    /// The layout driver reported scrollport bounds on flush. A scroll reads only the settled row.
    pub fn scroll_port(&self, id: SlotId) -> Option<ScrollPort> {
        let output = self.layout.output(id)?;
        Some(output.scroll_port(self.layout.extended_with(id, self.layout_links.borders)))
    }
    /// A node's settled layout record, as the next revision would publish it.
    pub fn layout_output(&self, id: SlotId) -> Option<LayoutOutput> {
        self.layout.output(id)
    }
    /// The border paint and scroll bounds settled beside a node's layout record, where it
    /// has either.
    pub fn layout_extended(&self, id: SlotId) -> Option<crate::layout_seam::Extended> {
        self.layout.extended_with(id, self.layout_links.borders)
    }
    /// The body font the session's styles are computed at.
    pub fn body_font(&self) -> BodyFont {
        self.layout.body
    }
    /// Current session-owned document layout environment, when enabled.
    pub fn layout_env(&self) -> Option<&LayoutEnv> {
        self.layout.layout_env()
    }
    pub fn layout_counters(&self) -> LayoutCounters {
        self.layout.counters()
    }
    pub fn computed_style(&self, id: SlotId) -> Option<core::cell::Ref<'_, ComputedStyle>> {
        self.layout.style(id)
    }
    /// Encoded Tier-2 glyph lines from the installed layout driver, when present.
    pub fn glyph_lines(&self, id: SlotId) -> Option<alloc::string::String> {
        let driver = self.layout_links.driver.as_deref()?;
        let deco = self
            .layout
            .style(id)
            .map(|s| {
                #[cfg(exact_typography)]
                {
                    s.effective_decoration()
                }
                #[cfg(not(exact_typography))]
                {
                    s.text_decoration_line()
                }
            })
            .unwrap_or(0);
        driver.glyph_lines_styled(id, deco)
    }
    /// Advance the layout driver's host environment revision (Dynamic Type / Bold
    /// Text / locale / registered fonts) and immediately re-shape & flush settled
    /// layout so subsequent scene publication sees the updated glyph lines even at
    /// an unchanged viewport (`LLP 1236.000` D4).
    pub fn set_layout_env_revision(&mut self, rev: u64) {
        if let Some(driver) = self.layout_links.driver.as_deref_mut() {
            driver.set_env_revision(rev);
            let _ = self.turn(|turn| {
                turn.session.layout.needs_flush = true;
                Ok(())
            });
        }
    }
    #[cfg(exact_button_metrics)]
    pub fn replace_button_metrics(
        &mut self,
        next: Rc<ButtonMetrics>,
    ) -> Result<(), crate::CoreVerdict> {
        let old = self.layout_links.text.buttons.replace(next);
        if let Err(fault) = self.remeasure_text() {
            self.layout_links.text.buttons = old;
            return Err(fault);
        }
        Ok(())
    }

    /// A backing scale change can alter intrinsic widths at a fixed viewport.
    #[cfg(any(exact_host_appkit, exact_button_metrics))]
    pub fn remeasure_text(&mut self) -> Result<(), crate::CoreVerdict> {
        self.turn(|turn| {
            let session = &mut *turn.session;
            if let Some(driver) = session.layout_links.driver.as_deref_mut() {
                driver.remeasure_text();
                session.layout.needs_flush = true;
            }
            Ok(())
        })
    }

    /// Exact shrink-wrap width (in 1/64 px) for a Tier-2 text slot (`LLP 1186.004` D4).
    pub fn tight_text_width(&mut self, id: SlotId, max_width: i32, precision: i32) -> Option<i32> {
        self.layout_links
            .driver
            .as_deref_mut()?
            .tight_text_width(id, max_width, precision)
    }

    #[cfg(any(
        not(exact_core_product),
        exact_native,
        exact_button_metrics,
        exact_canvas_images
    ))]
    pub(crate) fn project_control_content(
        &mut self,
        id: SlotId,
        field: crate::scene_delta::StringProperty,
        value: Option<&Text>,
    ) -> Result<(), CoreFault> {
        if field == crate::scene_delta::StringProperty::ImageSource {
            if let Some(driver) = self.layout_links.driver.as_mut() {
                self.layout.needs_flush |= match value {
                    Some(text) => text.with_str(|s| driver.set_button_symbol(id, s))?,
                    None => driver.set_button_symbol(id, "")?,
                };
            }
            return Ok(());
        }
        #[cfg(exact_native)]
        {
            use crate::scene_delta::StringProperty::{Placeholder, Value};
            if !matches!(field, Value | Placeholder)
                || !self.layout.rows.get(id).is_some_and(|row| {
                    matches!(row.kind, LayoutKind::Field | LayoutKind::TextArea)
                        && row.style.get().content_sized_field()
                })
            {
                return Ok(());
            }
            if field == Value {
                let text = match value {
                    Some(value) => value.clone(),
                    None => self.text("")?,
                };
                self.layout.set_text(
                    id,
                    &text,
                    &mut self.scratch.journal,
                    &mut self.layout_links.driver,
                )?;
            } else if let Some(driver) = self.layout_links.driver.as_mut() {
                match value {
                    Some(text) => text.with_str(|s| driver.set_text_reservation(id, Some(s)))?,
                    None => driver.set_text_reservation(id, None)?,
                }
                self.layout.needs_flush = true;
            }
        }
        #[cfg(not(exact_native))]
        let _ = (id, value);
        Ok(())
    }

    /// UIKit can show a raw value. AppKit always presents a menu item.
    #[cfg(all(exact_select_control, not(exact_host_appkit)))]
    pub(crate) fn reserve_select_value(
        &mut self,
        id: SlotId,
        value: Option<&Text>,
    ) -> Result<(), CoreFault> {
        if !self.layout_links.native_button_sizing {
            return Ok(());
        }
        let Some(row) = self.layout.rows.get(id) else {
            return Ok(());
        };
        let parent = row.parent.and_then(|p| self.layout.rows.get(p));
        if row.kind != LayoutKind::Select && !parent.is_some_and(|p| p.kind == LayoutKind::Select) {
            return Ok(());
        }
        if let Some(driver) = self.layout_links.driver.as_mut() {
            match value {
                Some(text) => text.with_str(|s| driver.set_text_reservation(id, Some(s)))?,
                None => driver.set_text_reservation(id, None)?,
            }
            self.layout.needs_flush = true;
        }
        Ok(())
    }

    pub(crate) fn flush_layout(&mut self) -> Result<(), CoreFault> {
        self.layout
            .flush(&mut self.scratch.journal, &mut self.layout_links)
    }
}
impl Turn<'_> {
    /// Lay out a transient height without changing the cascade. The driver
    /// journals the box like any other style update. Clearing the sample
    /// uses the current application style, including edits during a drag.
    pub fn present_height(&mut self, id: SlotId, height: Option<f32>) -> Result<(), CoreFault> {
        self.stage(|s| {
            if s.layout.native_adaptive_style(id).is_some(){return Err(CoreFault::InvalidPlan);}
            let mut style = s.layout.style(id).ok_or(CoreFault::StaleSlot)?.clone();
            if let Some(h) = height {
                if !h.is_finite() || h < 0. || !style.border_box {
                    return Err(CoreFault::InvalidPlan);
                }
                style.height = StyleValue::Points(h.to_bits());
            }
            s.layout_links
                .driver
                .as_mut()
                .ok_or(CoreFault::InvalidPlan)?
                .set_style(id, &style)?;
            s.layout.needs_flush = true;
            Ok(())
        })
    }

    /// Native semantic minimums alter the actual resolved layout boxes, not
    /// invisible expanded hit regions or paint scale. A host binds each live
    /// occurrence (and verified mirrored toolbar spacer) before this seam.
    /// Clear from the current authored style on retirement or reparent.
    pub fn present_native_minima(&mut self,samples:&[(SlotId,Option<[f32;2]>)])->Result<(),CoreFault>{
        self.stage(|s|{
            if samples.len()>256{return Err(CoreFault::InvalidPlan);}
            let mut seen=alloc::collections::BTreeSet::new();let mut styles=alloc::vec::Vec::with_capacity(samples.len());
            let fixed=|v:StyleValue|match v{StyleValue::Auto=>Some(0.),StyleValue::Length(n)=>Some(n as f32/64.),StyleValue::Points(bits)=>Some(f32::from_bits(bits)),_=>None};
            for &(id,minimum) in samples{
                if !seen.insert((id.slot,id.generation))||s.layout.native_adaptive_style(id).is_some(){return Err(CoreFault::InvalidPlan);}
                let mut style=s.layout.style(id).ok_or(CoreFault::StaleSlot)?.clone();
                if let Some(target)=minimum{
                    // A content-box minimum is conservative: padding/border
                    // can only increase the actual hit box. The native scene
                    // validates its final real geometry and overlap.
                    for (axis,wanted) in target.into_iter().enumerate(){
                        if !point_units(wanted).is_ok_and(|v|v>0){return Err(CoreFault::InvalidPlan);}
                        let authored=fixed(style.limits[0][axis]).ok_or(CoreFault::InvalidPlan)?;
                        if style.limits[1][axis]!=StyleValue::Auto && fixed(style.limits[1][axis]).is_none_or(|max|max<wanted){return Err(CoreFault::InvalidPlan);}
                        style.limits[0][axis]=StyleValue::Points(authored.max(wanted).to_bits());
                    }
                }
                styles.push((id,style));
            }
            if styles.is_empty(){return Ok(());}
            let driver=s.layout_links.driver.as_mut().ok_or(CoreFault::InvalidPlan)?;
            for (id,style) in &styles{driver.set_style(*id,style)?;}
            s.layout.needs_flush=true;Ok(())
        })
    }

    /// Apply or clear a semantic native adaptive-list metric lease. Only
    /// still-mounted slots certified by the core engine reach this method.
    /// Keep it separate from the existing transient width contour lease
    /// until they have a composed style transaction; never use both at once.
    pub fn present_native_adaptive_metrics(
        &mut self,samples:&[(SlotId,Option<NativeAdaptiveMetricPatch>)]
    )->Result<(),CoreFault>{
        self.present_native_adaptive_samples(samples.len(), samples.iter().map(|&(id, patch)| (
            id, patch.map(|metrics| NativeAdaptivePresentationPatch {
                metrics: Some(metrics), ..Default::default()
            })
        )))
    }

    /// Apply complete certified native presentation contributors atomically.
    /// All samples must belong to live generations. A duplicate or invalid
    /// sample refuses the whole turn; the effective solver/scene style is
    /// journaled together and the authored cascade is never modified.
    pub fn present_native_adaptive_presentation(
        &mut self, samples: &[(SlotId, Option<NativeAdaptivePresentationPatch>)]
    ) -> Result<(), CoreFault> {
        self.present_native_adaptive_samples(samples.len(), samples.iter().copied())
    }

    fn present_native_adaptive_samples(
        &mut self, count: usize,
        samples: impl Iterator<Item = (SlotId, Option<NativeAdaptivePresentationPatch>)>,
    ) -> Result<(), CoreFault> {
        self.stage(|s| {
            if count > 256 { return Err(CoreFault::InvalidPlan); }
            let mut seen = alloc::collections::BTreeSet::new();
            let mut styles = alloc::vec::Vec::with_capacity(count);
            let mut span_guards = Vec::new();
            let mut viewport_guards = Vec::new();
            for (id, patch) in samples {
                if !seen.insert((id.slot, id.generation)) { return Err(CoreFault::InvalidPlan); }
                // Apply all contributors against the authored cascade, never
                // compound a host offer onto its previous effective style.
                let row = s.layout.row(id)?;
                let mut style = row.style.get().clone();
                if let Some(patch) = patch {
                    patch.apply(&mut style)?;
                    if let Some(span) = patch.inline_span {
                        let parent = row.parent.ok_or(CoreFault::InvalidPlan)?;
                        // First settle stock metrics in the unshown scene,
                        // then supply actual measured parent/row geometry.
                        // A width change must not alter vertical extent.
                        span_guards.push((id,parent,span,row.rect.height));
                    }
                    if let Some(shell)=patch.viewport_shell{
                        if row.kind!=LayoutKind::Scroll{return Err(CoreFault::InvalidPlan);}
                        let parent=row.parent.ok_or(CoreFault::InvalidPlan)?;
                        viewport_guards.push((id,parent,shell,row.rect.y,row.rect.height));
                    }
                }
                styles.push((id, style, patch.is_some()));
            }
            if styles.is_empty() { return Ok(()); }
            let journal = &mut s.scratch.journal;
            let driver = s.layout_links.driver.as_mut().ok_or(CoreFault::InvalidPlan)?;
            for (id, style, enabled) in styles {
                let retained = driver.set_and_retain_style(id, &style)?;
                let shared = if enabled { Some(s.layout.shared(style, None, retained, journal)?) } else { None };
                s.layout.replace_native_adaptive_style(id, shared, journal)?;
            }
            s.layout.needs_flush = true;
            if !span_guards.is_empty() || !viewport_guards.is_empty() {
                // Prove the actual solver's containing block, position, size,
                // and stable vertical extent before commit or scene publication.
                // A changed parent or text wrap refuses the whole journaled
                // composition instead of emitting an unsafe provisional row.
                s.flush_layout()?;
                let zero = |v| match v {
                    StyleValue::Auto | StyleValue::Length(0) => true,
                    StyleValue::Points(bits) => f32::from_bits(bits) == 0.,
                    _ => false,
                };
                let equal = |a:i32,b:i32| (i64::from(a)-i64::from(b)).abs() <= 1;
                // Passive viewport's parent may retain actual safe-area
                // horizontal padding. Verify the expanded scroll box, its
                // actual inner scroll port, and unchanged y/height in the
                // same solver transaction; a failed expansion rolls back.
                let fixed=|v|->Result<i32,CoreFault>{
                    match v{
                        StyleValue::Auto=>Ok(0),
                        StyleValue::Length(n)if n>=0=>Ok(n),
                        StyleValue::Points(bits)=>point_units(f32::from_bits(bits)),
                        _=>Err(CoreFault::InvalidPlan),
                    }
                };
                for (id,parent,shell,prior_y,prior_height) in viewport_guards{
                    let p=s.layout.output(parent).ok_or(CoreFault::StaleSlot)?;
                    let ps=s.layout.style(parent).ok_or(CoreFault::StaleSlot)?;
                    if !zero(ps.border){return Err(CoreFault::InvalidPlan);}
                    let [_,right,_,left]=ps.painted_border();
                    let left=point_units(left)?.checked_add(fixed(ps.padding[3])?).ok_or(CoreFault::InvalidPlan)?;
                    let right=point_units(right)?.checked_add(fixed(ps.padding[1])?).ok_or(CoreFault::InvalidPlan)?;
                    let inline=p.rect.width.checked_sub(left).and_then(|n|n.checked_sub(right)).ok_or(CoreFault::InvalidPlan)?;
                    let r=s.layout.output(id).ok_or(CoreFault::StaleSlot)?;
                    let expected_width=point_units(shell.parent_inline+shell.left_extension+shell.right_extension)?;
                    let expected_x=left.checked_sub(point_units(shell.left_extension)?).ok_or(CoreFault::InvalidPlan)?;
                    let extended=s.layout.extended(id).ok_or(CoreFault::InvalidPlan)?;
                    if extended.scroll().is_none(){return Err(CoreFault::InvalidPlan);}
                    let port=r.scroll_port(Some(extended));
                    if r.parent!=Some(parent)||!equal(inline,point_units(shell.parent_inline)?)
                        ||!equal(r.rect.x,expected_x)||!equal(r.rect.width,expected_width)
                        ||!equal(r.rect.y,prior_y)||!equal(r.rect.height,prior_height)
                        ||!equal(point_units(port.width)?,expected_width)||port.left!=0.||port.horizontal_maximum>0.
                    {return Err(CoreFault::InvalidPlan);}
                }
                for (id,parent,span,prior_height) in span_guards {
                    let p = s.layout.output(parent).ok_or(CoreFault::StaleSlot)?;
                    let ps = s.layout.style(parent).ok_or(CoreFault::StaleSlot)?;
                    if !zero(ps.border)||!zero(ps.padding[1])||!zero(ps.padding[3]){
                        return Err(CoreFault::InvalidPlan);
                    }
                    let [_,right,_,left] = ps.painted_border();
                    let inner = p.rect.width
                        .checked_sub(point_units(left)?).and_then(|v|v.checked_sub(point_units(right).ok()?))
                        .ok_or(CoreFault::InvalidPlan)?;
                    let r = s.layout.output(id).ok_or(CoreFault::StaleSlot)?;
                    let rs = s.layout.style(id).ok_or(CoreFault::StaleSlot)?;
                    let wanted = rs.width.length(0)?.ok_or(CoreFault::InvalidPlan)?;
                    let l = rs.margin[3].length(0)?.ok_or(CoreFault::InvalidPlan)?;
                    let row_x = point_units(left)?.checked_add(l).ok_or(CoreFault::InvalidPlan)?;
                    let span_left = point_units(left+span.start)?;
                    let span_right = point_units(left+span.start+span.extent)?;
                    if r.parent!=Some(parent)||!equal(inner,point_units(span.parent_inline)?)
                        ||!equal(r.rect.width,wanted)||!equal(r.rect.x,row_x)
                        ||r.rect.width<40*64||r.rect.height<40*64||!equal(r.rect.height,prior_height)
                        ||i64::from(r.rect.x)<i64::from(span_left)-1
                        ||i64::from(r.rect.x)+i64::from(r.rect.width)>i64::from(span_right)+1
                    {return Err(CoreFault::InvalidPlan);}
                }
            }
            Ok(())
        })
    }

    /// Prototype a transient host contour row presentation in the existing
    /// layout driver, without mutating the authored cascade. Each sample is
    /// (mounted row, optional [border-box width, left margin, right margin])
    /// in logical points; clearing restores the current author style.
    ///
    /// A host must first validate the adaptive-list owner/row identity,
    /// display silhouette, safe band and scroll revision. This seam only
    /// applies the bounded, already-admitted geometry to real layout.
    pub fn present_contour_rows(
        &mut self,
        samples: &[(SlotId, Option<[f32; 3]>)],
    ) -> Result<(), CoreFault> {
        self.stage(|s| {
            // Bound the sampled active viewport, not the total catalog size.
            if samples.len() > 256 {
                return Err(CoreFault::InvalidPlan);
            }
            if samples.is_empty() { return Ok(()); }
            let mut seen = alloc::collections::BTreeSet::new();
            let mut styles = alloc::vec::Vec::with_capacity(samples.len());
            for &(id, sample) in samples {
                if !seen.insert((id.slot, id.generation))||s.layout.native_adaptive_style(id).is_some() {
                    return Err(CoreFault::InvalidPlan);
                }
                let mut style = s.layout.style(id).ok_or(CoreFault::StaleSlot)?.clone();
                if let Some([width, left, right]) = sample {
                    if !style.border_box || !point_units(width).is_ok_and(|units|units>0)
                        || left < 0. || right < 0.
                        || [left,right,width+left+right].iter().any(|&v| point_units(v).is_err())
                    {
                        return Err(CoreFault::InvalidPlan);
                    }
                    let authored_margin=|v:StyleValue|match v{
                        StyleValue::Length(n)=>Some(n as f32/64.),
                        StyleValue::Points(n)=>Some(f32::from_bits(n)),
                        StyleValue::Auto=>Some(0.),_=>None};
                    let actual_left=authored_margin(style.margin[3]).ok_or(CoreFault::InvalidPlan)?+left;
                    let actual_right=authored_margin(style.margin[1]).ok_or(CoreFault::InvalidPlan)?+right;
                    if point_units(actual_left).is_err()||point_units(actual_right).is_err(){return Err(CoreFault::InvalidPlan);}
                    style.width = StyleValue::Points(width.to_bits());
                    style.margin[1] = StyleValue::Points(actual_right.to_bits());
                    style.margin[3] = StyleValue::Points(actual_left.to_bits());
                }
                styles.push((id, style));
            }
            let driver = s.layout_links.driver.as_mut().ok_or(CoreFault::InvalidPlan)?;
            for (id, style) in &styles {
                driver.set_style(*id, style)?;
            }
            s.layout.needs_flush |= !styles.is_empty();
            Ok(())
        })
    }

    /// A missing text binding contributes no run. An authored empty run still has metrics.
    pub fn text_present(&mut self, id: SlotId, present: bool) -> Result<(), CoreFault> {
        self.change_kind(id, LayoutKind::AbsentText, LayoutKind::Text, present)
    }
    /// An invalid interval has no value and measures as an activity indicator.
    pub fn progress_present(&mut self, id: SlotId, present: bool) -> Result<(), CoreFault> {
        self.change_kind(id, LayoutKind::Progress, LayoutKind::ProgressBar, present)
    }
    pub(crate) fn field_multiline(&mut self, id: SlotId, multiline: bool) -> Result<(), CoreFault> {
        self.change_kind(id, LayoutKind::Field, LayoutKind::TextArea, multiline)
    }
    pub(crate) fn pressable_link(&mut self, id: SlotId, linked: bool) -> Result<(), CoreFault> {
        self.change_kind(id, LayoutKind::ButtonBox, LayoutKind::Link, linked)
    }
    /// Switch a container between ordinary flow and an out-of-flow modal dialog block.
    pub fn dialog_block(&mut self, id: SlotId, modal: bool) -> Result<(), CoreFault> {
        self.change_kind(id, LayoutKind::Container, LayoutKind::Dialog, modal)
    }
    pub fn set_intrinsic_size(
        &mut self,
        id: SlotId,
        size: Option<(f32, f32)>,
    ) -> Result<(), CoreFault> {
        self.stage(|s| {
            let Some(row) = s.layout.rows.get(id) else {
                return Ok(());
            };
            if !matches!(
                row.kind,
                LayoutKind::Image | LayoutKind::Svg | LayoutKind::WebView | LayoutKind::NativeView
            ) {
                return Err(CoreFault::TypeMismatch);
            }
            if let Some(driver) = s.layout_links.driver.as_mut() {
                driver.set_intrinsic_size(id, size)?;
            }
            s.layout.needs_flush = true;
            Ok(())
        })
    }
    /// Update or clear `\n`-separated measurement reservation candidates on a text node.
    pub fn set_text_reservation(
        &mut self,
        id: SlotId,
        reservation: Option<&str>,
    ) -> Result<(), CoreFault> {
        self.stage(|s| {
            let Some(row) = s.layout.rows.get(id) else {
                return Ok(());
            };
            if !matches!(row.kind, LayoutKind::Text | LayoutKind::AbsentText) {
                return Ok(());
            }
            // A live time owns the run while formatted. Keep its fallback
            // mounted so a later invalid instant can reveal it again.
            if row.formatted_time != reservation.is_some() {
                s.layout.edit(id, &mut s.scratch.journal)?.formatted_time = reservation.is_some();
                s.layout
                    .sync_paragraph_runs(id, None, &mut s.layout_links.driver)?;
            }
            if let Some(driver) = s.layout_links.driver.as_mut() {
                driver.set_text_reservation(id, reservation)?;
            }
            s.layout.needs_flush = true;
            Ok(())
        })
    }
    /// The source stays available for bindings when a label switches markup.
    pub fn set_markdown(&mut self, id: SlotId, enabled: bool) -> Result<(), CoreFault> {
        #[cfg(exact_markdown_runs)]
        if self.session.layout.markdown_runs.is_some() {
            return self.set_markdown_runs(id, enabled);
        }
        self.stage(|s| {
            if let Some(driver) = s.layout_links.driver.as_mut() {
                s.layout.needs_flush |= driver.set_markdown(id, enabled)?;
            }
            Ok(())
        })
    }
    /// Attach or clear multi-run styled spans on a Tier-1 text leaf (LLP 1186.005 D1).
    pub fn set_text_runs(
        &mut self,
        id: SlotId,
        runs: Option<alloc::boxed::Box<[OwnedTextRun]>>,
    ) -> Result<(), CoreFault> {
        self.stage(|s| {
            let Some(row) = s.layout.rows.get(id) else {
                return Ok(());
            };
            if !matches!(row.kind, LayoutKind::Text | LayoutKind::AbsentText) {
                return Err(CoreFault::TypeMismatch);
            }
            if let Some(driver) = s.layout_links.driver.as_mut() {
                driver.set_text_runs(id, runs)?;
            }
            s.layout.needs_flush = true;
            Ok(())
        })
    }
    /// Set an SVG node's viewBox natural ratio when `id` is an `Svg` box; no-op on other kinds.
    pub fn set_svg_view_box(
        &mut self,
        id: SlotId,
        size: Option<(f32, f32)>,
    ) -> Result<(), CoreFault> {
        self.stage(|s| {
            let Some(row) = s.layout.rows.get(id) else {
                return Ok(());
            };
            if row.kind != LayoutKind::Svg {
                return Ok(());
            }
            if let Some(driver) = s.layout_links.driver.as_mut() {
                driver.set_intrinsic_size(id, size)?;
            }
            s.layout.needs_flush = true;
            Ok(())
        })
    }
    /// Set a textarea's preferred row count (stored as `(rows as f32, 0.0)` in intrinsic storage).
    pub fn set_textarea_rows(&mut self, id: SlotId, rows: Option<u32>) -> Result<(), CoreFault> {
        self.stage(|s| {
            let Some(row) = s.layout.rows.get(id) else {
                return Ok(());
            };
            if !matches!(row.kind, LayoutKind::Field | LayoutKind::TextArea) {
                return Ok(());
            }
            if let Some(driver) = s.layout_links.driver.as_mut() {
                driver.set_intrinsic_size(id, rows.map(|n| (n as f32, 1.0)))?;
            }
            s.layout.needs_flush = true;
            Ok(())
        })
    }
    /// Set a table cell's `colspan` (`row == false`) or `rowspan` (`row == true`); no-op on other kinds.
    pub fn set_table_span(
        &mut self,
        id: SlotId,
        row_span: bool,
        span: Option<u32>,
    ) -> Result<(), CoreFault> {
        self.stage(|s| {
            let Some(row) = s.layout.rows.get(id) else {
                return Ok(());
            };
            if row.kind != LayoutKind::TableCell {
                return Ok(());
            }
            if let Some(driver) = s.layout_links.driver.as_mut() {
                driver.set_table_span(id, row_span, span)?;
            }
            s.layout.needs_flush = true;
            Ok(())
        })
    }
    pub fn set_view_regions(
        &mut self,
        id: SlotId,
        report: driver::ViewReport,
    ) -> Result<(), CoreFault> {
        self.stage(|s| {
            if let Some(driver) = s.layout_links.driver.as_mut() {
                driver.set_view_regions(id, report);
                s.layout.needs_flush = true;
            }
            Ok(())
        })
    }

    pub fn set_owner(
        &mut self,
        id: SlotId,
        owner: Option<super::OwnerBlock>,
        container: Option<(i32, Option<i32>)>,
    ) -> Result<(), CoreFault> {
        self.stage(|s| {
            if let Some(driver) = s.layout_links.driver.as_mut() {
                driver.set_owner(id, owner, container);
            }
            s.layout.needs_flush = true;
            Ok(())
        })
    }
    /// Cover (`covered == true`, solver `display: none`) or uncover a box in layout.
    pub fn set_covered(&mut self, id: SlotId, covered: bool) -> Result<(), CoreFault> {
        self.stage(|s| {
            if let Some(driver) = s.layout_links.driver.as_mut() {
                driver.set_covered(id, covered)?;
            }
            s.layout.needs_flush = true;
            Ok(())
        })
    }
    fn change_kind(
        &mut self,
        id: SlotId,
        off: LayoutKind,
        on: LayoutKind,
        enable: bool,
    ) -> Result<(), CoreFault> {
        self.stage(|s| {
            let Some(row) = s.layout.rows.get(id) else {
                return Ok(());
            };
            if (row.kind == off || row.kind == on) && (row.kind == on) != enable {
                let kind = if enable { on } else { off };
                let j = &mut s.scratch.journal;
                s.layout.edit(id, j)?.kind = kind;
                if let Some(driver) = s.layout_links.driver.as_mut() {
                    driver.set_kind(id, kind)?;
                }
                s.layout
                    .sync_paragraph_runs(id, None, &mut s.layout_links.driver)?;
                s.layout.needs_flush = true;
            }
            Ok(())
        })
    }

    pub fn layout_node(
        &mut self,
        text: &str,
        parent: Option<SlotId>,
        kind: LayoutKind,
        space: Constraints,
        site: StyleSite,
    ) -> Result<SlotId, CoreFault> {
        let id = self.layout_node_before(
            text,
            parent,
            kind,
            space,
            site,
            InlineStyle::default(),
            None,
            None,
        )?;
        self.body_paint(id, None)?;
        Ok(id)
    }
    pub(crate) fn layout_node_before(
        &mut self,
        text: &str,
        parent: Option<SlotId>,
        kind: LayoutKind,
        space: Constraints,
        site: StyleSite,
        inline: InlineStyle,
        peer: Option<SlotId>,
        before: Option<&mut crate::keyed::InsertPoint>,
    ) -> Result<SlotId, CoreFault> {
        let id = self.create_text(text)?;
        self.stage(|s| {
            if cfg!(exact_text_root) && parent.is_some() {
                return Err(CoreFault::InvalidPlan);
            }
            let Some(Write::Create(_, text_val)) = s.scratch.writes.last() else {
                return Err(CoreFault::StaleSlot);
            };
            let row = Unstyled {
                kind,
                text: text_val.clone(),
                site,
                inline,
                parent,
                space: space.validate()?,
            };
            s.layout.mount(
                id,
                row,
                text,
                peer,
                &mut s.scratch.journal,
                &mut s.layout_links.driver,
            )?;
            if let Some(p) = parent {
                s.insert_child(p, id, before)?;
            }
            Ok(id)
        })
    }
    pub(crate) fn body_paint(
        &mut self,
        id: SlotId,
        declaration: Option<u32>,
    ) -> Result<(), CoreFault> {
        let layout = &mut self.session.layout;
        let Some(reads) = layout.named.as_deref().and_then(|held| held.paint.as_ref()) else {
            return Ok(());
        };
        let active = reads(id.slot, declaration);
        self.set_body_paint(id, active)
    }
    /// Update a live mount's subscription in the same turn as a design change.
    pub fn set_body_paint(&mut self, id: SlotId, active: bool) -> Result<(), CoreFault> {
        self.stage(|s| {
            let layout = &mut s.layout;
            let row = layout.row(id)?;
            let was = row.reads_body;
            if was != active {
                let journal = &mut s.scratch.journal;
                if !row.style.get().named {
                    layout.depends(id, was, active, journal)?;
                }
                layout.edit(id, journal)?.reads_body = active;
            }
            Ok(())
        })
    }
    pub fn selector_state(&mut self, id: SlotId, change: StateChange) -> Result<(), CoreFault> {
        self.stage(|s| {
            if !s.layout.row(id)?.state.changes(change) {
                return Ok(());
            }
            let row = s.layout.edit(id, &mut s.scratch.journal)?;
            if row.site.event(&mut row.state, change)? {
                s.layout
                    .restyle(id, &mut s.scratch.journal, &mut s.layout_links.driver)?;
            }
            Ok(())
        })
    }
    pub fn inline_style_value(&self, id: SlotId, property: StylePropId) -> Option<StyleOperand> {
        self.session
            .layout
            .row(id)
            .ok()
            .and_then(|row| row.inline.get(property))
    }
    pub fn set_style_value(
        &mut self,
        id: SlotId,
        property: StylePropId,
        value: Option<StyleOperand>,
    ) -> Result<(), CoreFault> {
        let run = self.style_run.filter(|(target, _, _)| *target == id);
        let change = self.stage(|s| {
            let current = s.layout.row(id)?.inline.get(property);
            if value.is_some() && current == value {
                return Ok(InlineChanges::Clean);
            }
            let row = s.layout.edit(id, &mut s.scratch.journal)?;
            let pixel =
                |operand| matches!(operand, Some(StyleOperand::Value(StyleValue::Length(_))));
            let offset = run.is_some()
                && matches!(
                    property,
                    StylePropId::TOP | StylePropId::RIGHT | StylePropId::BOTTOM | StylePropId::LEFT
                )
                && pixel(value)
                && pixel(current);
            let initial = run.map_or(1, |(_, _, n)| n);
            Ok(if !row.inline.set(property, value, initial)? {
                InlineChanges::Clean
            } else if offset {
                InlineChanges::Offsets(1 << (property.0 - StylePropId::TOP.0))
            } else {
                InlineChanges::Cascade
            })
        })?;
        if matches!(change, InlineChanges::Clean) {
            return Ok(());
        }
        if let Some((target, changes, _)) = &mut self.style_run {
            if *target == id {
                *changes = changes.merge(change);
                return Ok(());
            }
        }
        self.restyle_box(id, None)
    }

    fn restyle_box(&mut self, id: SlotId, peer: Option<SlotId>) -> Result<(), CoreFault> {
        self.stage(|s| {
            if let Some(other) = peer {
                s.layout.share_inline_style(id, other);
            }
            let ready = peer.and_then(|other| s.layout.matching_style(id, other));
            s.layout.restyle_from(
                id,
                ready,
                &mut s.scratch.journal,
                &mut s.layout_links.driver,
            )
        })
    }

    pub(crate) fn share_inline_style(&mut self, id: SlotId, peer: Option<SlotId>) {
        if let Some(other) = peer {
            self.session.layout.share_inline_style(id, other);
        }
    }

    /// Bound declarations are validated and journaled in order. Only the
    /// resulting cascade can be observed by the following field or child.
    pub(crate) fn with_style_run(
        &mut self,
        id: SlotId,
        peer: Option<SlotId>,
        declarations: usize,
        publish: impl FnOnce(&mut Self) -> Result<(), CoreFault>,
    ) -> Result<(), CoreFault> {
        // Several bindings may write one property. Bound unused room even on a long run.
        let initial = declarations.clamp(1, 16) as u8;
        let previous = self.style_run.replace((id, InlineChanges::Clean, initial));
        let result = publish(self);
        let changes = self.style_run.map(|(_, changes, _)| changes);
        self.style_run = previous;
        self.guarded(|_| result)?;
        match changes {
            Some(InlineChanges::Offsets(mask)) if previous.is_none() => self.stage(|s| {
                s.layout
                    .shifted(id, mask, &mut s.scratch.journal, &mut s.layout_links.driver)
            }),
            None | Some(InlineChanges::Clean) => Ok(()),
            _ => self.restyle_box(id, peer.filter(|_| previous.is_none())),
        }
    }

    pub fn set_layout_style(&mut self, id: SlotId, site: StyleSite) -> Result<(), CoreFault> {
        self.stage(|s| {
            let r = s.layout.edit(id, &mut s.scratch.journal)?;
            r.site = site;
            let last = r.parent.is_some() && r.next.is_none();
            r.site.last(&mut r.state, last)?;
            s.layout
                .restyle(id, &mut s.scratch.journal, &mut s.layout_links.driver)
        })
    }
    pub fn set_body_font(&mut self, roots: &[SlotId], body: BodyFont) -> Result<(), CoreFault> {
        self.stage(|s| {
            s.layout.set_body(
                roots,
                body,
                &mut s.scratch.journal,
                &mut s.layout_links.driver,
            )
        })
    }
    pub fn layout_parent(&self, id: SlotId) -> Option<SlotId> {
        self.session.layout.row(id).ok().and_then(|r| r.parent)
    }
    pub fn is_rtl(&self, id: SlotId) -> bool {
        self.session
            .layout
            .style(id)
            .is_some_and(|s| s.direction == crate::style_ir::Direction::Rtl)
    }
    pub fn layout_fills_root(&self, id: SlotId) -> bool {
        let Ok(row) = self.session.layout.row(id) else {
            return false;
        };
        let Some(parent) = row.parent else {
            return true;
        };
        if row.prev.is_some() || row.next.is_some() {
            return false;
        }
        self.session
            .layout
            .row(parent)
            .ok()
            .is_some_and(|p| p.parent.is_none())
    }
    /// Flush layout in the current turn and read `id`'s settled bounding box (`LLP 1212.003` D1).
    pub fn layout_rect(&mut self, id: SlotId) -> Result<Rect, CoreFault> {
        self.guarded(|s| {
            s.flush_layout()?;
            s.layout
                .output(id)
                .map(|o| o.rect)
                .ok_or(CoreFault::StaleSlot)
        })
    }
    pub fn constrain_root(&mut self, id: SlotId, space: Constraints) -> Result<(), CoreFault> {
        self.stage(|s| {
            let space = space.validate()?;
            let row = s.layout.row(id)?;
            if row.parent.is_some() {
                return Err(CoreFault::TypeMismatch);
            }
            if row.space != space {
                s.layout.edit(id, &mut s.scratch.journal)?.space = space;
                if let Some(driver) = s.layout_links.driver.as_mut() {
                    driver.constrain_root(id, space)?;
                }
                s.layout.needs_flush = true;
            }
            Ok(())
        })
    }
}
impl ViewQuery<'_, '_> {
    pub fn layout(&mut self, id: SlotId) -> Result<LayoutOutput, CoreFault> {
        self.turn.guarded(|s| {
            s.flush_layout()?;
            s.layout.output(id).ok_or(CoreFault::StaleSlot)
        })
    }
    pub fn computed_style(&mut self, id: SlotId) -> Result<ComputedStyle, CoreFault> {
        self.turn
            .guarded(|s| Ok(s.layout.style(id).ok_or(CoreFault::StaleSlot)?.clone()))
    }
}
