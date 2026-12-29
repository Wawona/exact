//! WatchKit presentation admission: the applied Exact scene owns semantics,
//! target identities, row grouping and chrome. The WatchKit bridge creates
//! stock controls from this bounded projection; it cannot invent app actions.
use crate::{snapshot::Held, Measure};
use core::ffi::c_void;
use exact_scene::{
    flag, state, Authored, ButtonFace, Chrome, ChromeItem, ColourRole, ColourRoles, Dialog,
    DialogPart, FieldHints, ImageSource, ImageStyle, Kind, Label, Metrics, Node, Paint, Role,
    Snapshot, Target, Text,
};
use serde_json::{json, Value};

const MAX_ROWS: usize = 128;
const MAX_NODES: usize = 4096;
const MAX_DEPTH: usize = 64;
const MAX_BYTES: usize = 512 * 1024;

#[derive(Default)]
struct Content {
    body: String,
    icon: String,
    tint: Option<u32>,
    ink: u32,
}
struct Row {
    id: u32,
    generation: u32,
    parent: Option<u32>,
    title: String,
    name: String,
    icon: String,
    tint: Option<u32>,
    ink: u32,
    fill: Option<u32>,
    action: &'static str,
    enabled: bool,
    checked: Option<bool>,
    selected: bool,
    options: Vec<Value>,
    icon_only: bool,
    back: bool,
    y: f32,
    width: f32,
    chrome: Option<ChromeLane>,
}
// ChromeItem.flags bit 0 is the shared native leading/trailing role. Never
// infer a toolbar from an ordinary pair of body buttons or a product name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ChromeLane {
    Leading,
    Trailing,
}
impl ChromeLane {
    fn from_flags(flags: u32) -> Self {
        if flags & 1 == 0 {
            Self::Leading
        } else {
            Self::Trailing
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RowFit {
    Full,
    Pair,
    ChromePair,
}
impl RowFit {
    fn paired(self) -> bool {
        self != Self::Full
    }
    fn group_width(self, safe: f32) -> f32 {
        match self {
            Self::Pair => 92.0,
            Self::Full | Self::ChromePair => safe,
        }
    }
    // WatchKit's controller is scrollable as a whole; this is an honest
    // fallback content header, NOT an arbitrary system-status-bar item.
    fn spacer(self, safe: f32) -> f32 {
        if self == Self::ChromePair {
            (safe - 2.0 * 44.0 - 2.0 * 4.0).max(0.0)
        } else {
            0.0
        }
    }
}
// Public WatchKit reports these measurements. Rust's native presentation
// policy computes group/control dimensions once; Swift binds them verbatim.
// Use native text metrics and the shared Exact color-role table, not a
// duplicated platform palette or a second app layout.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct WatchMetrics {
    pub viewport_width: f32,
    pub content_width: f32,
    pub leading_margin: f32,
    pub trailing_margin: f32,
    pub action_font: f32,
    pub caption_font: f32,
}
fn dark_role(role: u32) -> Option<u32> {
    let role = ColourRole::of(role)?;
    if matches!(role, ColourRole::None | ColourRole::Symbol) {
        return None;
    }
    exact_schema::COLOR_ROLES
        .iter()
        .find(|r| r.name.eq_ignore_ascii_case(role.name()))
        .map(|r| r.dark)
}
impl WatchMetrics {
    fn usable_width(self) -> Result<f32, String> {
        let values = [
            self.viewport_width,
            self.content_width,
            self.leading_margin,
            self.trailing_margin,
            self.action_font,
            self.caption_font,
        ];
        if !values.iter().all(|v| v.is_finite() && *v >= 0.0)
            || self.viewport_width < 88.0
            || self.action_font < 8.0
            || self.caption_font < 8.0
        {
            return Err("Invalid native watch metrics".into());
        }
        let width = if self.content_width > 0.0 {
            self.content_width.min(self.viewport_width)
        } else {
            self.viewport_width
        };
        // Adopt stock native Settings row insets when the reported host margins
        // are zero. This is a minimum logical edge inset, never a device size guess.
        let safe = width - self.leading_margin.max(2.0) - self.trailing_margin.max(2.0);
        if safe < 88.0 {
            return Err("Insufficient native watch safe width".into());
        }
        Ok(safe)
    }
    fn measure(self, text: &str, font: f32, width: f32, measure: Measure) -> Result<f32, String> {
        let mut m = Metrics {
            width: f32::NAN,
            height: f32::NAN,
            baseline: f32::NAN,
        };
        // The same host CoreText callback used by Exact layout supplies
        // actual native font metrics; Rust owns sizing and minimum targets.
        unsafe { measure(text.as_ptr(), text.len(), font, width, &mut m) }
        if !m.height.is_finite() || m.height < 0.0 || m.height > 4096.0 {
            return Err("Native watch text metrics refused".into());
        }
        Ok(m.height.ceil())
    }
}
impl Row {
    fn wire(&self, metrics: WatchMetrics, measure: Measure, fit: RowFit) -> Result<Value, String> {
        let safe = metrics.usable_width()?;
        let pair = fit.paired();
        let caption = matches!(self.action, "label" | "toggle");
        let font = if caption {
            metrics.caption_font
        } else {
            metrics.action_font
        };
        let (group_width, text_width, padding, min_height) = if pair {
            (fit.group_width(safe), 44.0, 0.0, 44.0)
        } else if self.action == "toggle" {
            (safe, (safe - 64.0).max(24.0), 12.0, 44.0)
        } else if self.action == "label" {
            (safe, (safe - 18.0).max(24.0), 12.0, 26.0)
        } else {
            (
                safe,
                (safe - if self.icon.is_empty() { 20.0 } else { 42.0 }).max(24.0),
                14.0,
                44.0,
            )
        };
        let height = if pair || self.back {
            44.0
        } else {
            (metrics.measure(&self.title, font, text_width, measure)? + padding).max(min_height)
        };
        let icon_tint = dark_role(self.ink).or(self.tint).or_else(|| {
            self.fill
                .and_then(|_| dark_role(ColourRole::AccentColorText as u32))
        });
        Ok(
            json!({"id":self.id,"generation":self.generation,"title":self.title,
            "name":self.name,"icon":self.icon,"iconTint":icon_tint,"background":self.fill.or_else(||pair.then(||dark_role(ColourRole::Fill as u32)).flatten()),
            "action":self.action,"enabled":self.enabled,"toggle":self.checked,
            "selected":self.selected,"options":self.options,"navigationBack":self.back,
            "layout":{"width":group_width,"height":height,"textWidth":text_width,
              "font":if caption{"footnote"}else{"subheadline"},"buttonSize":44.0,"buttonCornerRadius":22.0,"symbolSize":19.0,"spacerWidth":fit.spacer(safe),"chromeFallback":fit==RowFit::ChromePair}}),
        )
    }
}
struct Projection<'a> {
    scene: &'a Snapshot,
    rows: Vec<Row>,
    heading: Option<String>,
    list_title: Option<String>,
    ids: Vec<u32>,
}
impl<'a> Projection<'a> {
    fn node(&self, id: u32) -> &Node {
        &self.scene.item(id).expect("admitted scene node").node
    }
    fn children(&self, id: u32) -> &[u32] {
        &self.scene.item(id).expect("admitted scene node").children
    }
    fn text(&self, id: u32) -> &str {
        self.scene.row::<Text>(id).map_or("", |(_, s)| s)
    }
    fn name(&self, id: u32) -> String {
        self.scene.name(id).unwrap_or_default()
    }
    fn state(&self, id: u32) -> u32 {
        self.scene.row::<Authored>(id).map_or(0, |(r, _)| r.state)
    }
    fn hidden(&self, id: u32) -> bool {
        self.state(id) & (state::DISPLAYNONE | state::HIDDEN) != 0
            || self.scene.inert(id)
            || self
                .scene
                .row::<Dialog>(id)
                .is_some_and(|(r, _)| r.commanded != 0)
            || self.scene.row::<DialogPart>(id).is_some_and(|(r, _)| {
                self.scene
                    .row::<Dialog>(r.owner)
                    .is_some_and(|(d, _)| d.commanded != 0)
            })
    }
    fn symbol(&self, id: u32) -> Content {
        let icon = self
            .scene
            .row::<ImageSource>(id)
            .filter(|(r, _)| r.kind == 2)
            .map_or("", |(_, s)| s);
        let (tint, ink) = self
            .scene
            .row::<ImageStyle>(id)
            .map_or((None, 0), |(r, _)| {
                ((r.tint == 1).then_some(r.dark), r.symbol_ink)
            });
        Content {
            icon: icon.into(),
            tint,
            ink,
            ..Content::default()
        }
    }
    fn content(&self, id: u32, depth: usize) -> Result<Content, String> {
        if depth > MAX_DEPTH {
            return Err("Watch scene depth limit".into());
        }
        if self.hidden(id) {
            return Ok(Content::default());
        }
        match Kind::of(self.node(id).kind) {
            Some(Kind::Text) => {
                return Ok(Content {
                    body: self.text(id).into(),
                    ..Content::default()
                })
            }
            Some(Kind::Image) => return Ok(self.symbol(id)),
            _ => {}
        }
        let kids = self.children(id);
        let adjacent = kids.len() > 1
            && kids.iter().all(|&n| self.node(n).kind == Kind::Text as u32)
            && kids.windows(2).all(|pair| {
                let a = self.node(pair[0]);
                let b = self.node(pair[1]);
                (a.x + a.width - b.x).abs() <= 1.0 && (a.y - b.y).abs() <= 1.0
            });
        let mut result = Content::default();
        for &child in kids {
            let part = self.content(child, depth + 1)?;
            if !part.body.is_empty() {
                if !result.body.is_empty() && !adjacent {
                    result.body.push('\n')
                }
                result.body.push_str(&part.body);
            }
            if result.icon.is_empty() && !part.icon.is_empty() {
                result.icon = part.icon;
                result.tint = part.tint;
                result.ink = part.ink;
            }
        }
        Ok(result)
    }
    fn append(
        &mut self,
        id: u32,
        content: Content,
        action: &'static str,
    ) -> Result<&mut Row, String> {
        if self.rows.len() >= MAX_ROWS * 2 {
            return Err("Watch row limit".into());
        }
        let node = self.node(id);
        let name = self.name(id);
        let title = if content.body.is_empty() {
            name.clone()
        } else {
            content.body.clone()
        };
        if title.is_empty() {
            return Err("Unlabeled native watch row".into());
        }
        let target = Target::new(self.scene.header.revision, id, node.generation);
        // Scene ButtonFace style 8 is the documented bordered-prominent
        // wire role (same role consumed by Apple/ButtonConfiguration).
        let fill = self
            .scene
            .row::<ButtonFace>(id)
            .filter(|(face, _)| face.style == 8)
            .and_then(|(face, _)| {
                if face.flags & (1 << 6) != 0 && face.tint_dark & 255 != 0 {
                    Some(face.tint_dark)
                } else {
                    dark_role(ColourRole::AccentColor as u32)
                }
            })
            .or_else(|| {
                // An authored native action may deliberately use appearance=none
                // with an explicit role/fill, e.g. a primary form confirmation.
                // Preserve the scene's actual fill; let ordinary stock rows use
                // native defaults when no opaque paint was authored.
                if action != "press" {
                    return None;
                }
                self.scene
                    .row::<ColourRoles>(id)
                    .and_then(|(r, _)| dark_role(r.background as u32))
                    .or_else(|| self.scene.row::<Paint>(id).map(|(p, _)| p.background_dark))
                    .filter(|c| c & 255 != 0)
            });
        let row = Row {
            id,
            generation: node.generation,
            parent: self.scene.parent(id),
            name,
            title,
            icon_only: content.body.is_empty() && !content.icon.is_empty(),
            icon: content.icon,
            tint: content.tint,
            ink: content.ink,
            fill,
            action,
            enabled: self.scene.accepts_target(&target),
            checked: None,
            selected: self.state(id) & state::SELECTED != 0,
            options: Vec::new(),
            back: false,
            y: node.y,
            width: node.width,
            chrome: None,
        };
        self.rows.push(row);
        Ok(self.rows.last_mut().unwrap())
    }
    fn visit(&mut self, id: u32, depth: usize) -> Result<(), String> {
        if depth > MAX_DEPTH || self.ids.len() >= MAX_NODES {
            return Err("Watch scene limit".into());
        }
        self.ids.push(id);
        if self.hidden(id) {
            return Ok(());
        }
        if self
            .scene
            .row::<Dialog>(id)
            .is_some_and(|(d, _)| d.commanded == 0)
        {
            return Err("Native watch dialog is not admitted".into());
        }
        let node = *self.node(id);
        let kind = Kind::of(node.kind).ok_or("Unknown watch scene kind")?;
        if matches!(kind, Kind::Button | Kind::Pressable)
            || kind == Kind::Box && node.flags & flag::PRESSABLE != 0
        {
            let body = self.content(id, depth)?;
            self.append(id, body, "press")?;
            return Ok(());
        }
        match kind {
            Kind::Box | Kind::Scroll | Kind::Head => {
                let name = self.name(id);
                if self.scene.role(id) == Some(Role::List)
                    && !name.is_empty()
                    && self.list_title.is_none()
                {
                    self.list_title = Some(name);
                }
                // Geometry comes from the shared Exact row layout. Preserve an
                // authored, short noninteractive horizontal label group; never
                // coalesce nested interactive controls.
                let kids = self.children(id);
                if kind == Kind::Box
                    && kids.len() > 1
                    && node.height > 0.0
                    && node.height <= 66.0
                    && kids.iter().all(|&n| {
                        matches!(Kind::of(self.node(n).kind), Some(Kind::Text | Kind::Image))
                    })
                    && kids.iter().any(|&n| self.node(n).kind == Kind::Text as u32)
                {
                    let body = self.content(id, depth)?;
                    if !body.body.is_empty() {
                        self.append(id, body, "label")?;
                        return Ok(());
                    }
                }
                for child in kids.to_vec() {
                    self.visit(child, depth + 1)?
                }
            }
            Kind::Text => {
                let label = self.text(id).to_owned();
                if !label.is_empty() && node.height > 0.0 && node.width > 0.0 {
                    if self.heading.is_none() && self.scene.role(id) == Some(Role::Heading) {
                        self.heading = Some(label)
                    } else {
                        self.append(
                            id,
                            Content {
                                body: label,
                                ..Content::default()
                            },
                            "label",
                        )?;
                    }
                }
            }
            Kind::Image => {
                let mut symbol = self.symbol(id);
                symbol.body = self.name(id);
                if !symbol.body.is_empty() && !symbol.icon.is_empty() {
                    self.append(id, symbol, "label")?;
                }
            }
            Kind::Field => {
                let admitted = self.scene.row::<FieldHints>(id).is_some_and(|(h, _)| {
                    h.secure == 0
                        && h.multiple == 0
                        && h.markdown == 0
                        && h.selection_change == 0
                        && h.coloured == 0
                        && h.content_sizing == 0
                }) && node.flags & flag::EDITABLE != 0
                    && node.flags & (flag::FIELDREADONLY | flag::FIELDMULTILINE) == 0;
                if !admitted {
                    let row = self.append(
                        id,
                        Content {
                            body: "Unsupported input on this watch".into(),
                            ..Content::default()
                        },
                        "label",
                    )?;
                    row.name = if row.name.is_empty() {
                        row.title.clone()
                    } else {
                        format!("{}: {}", row.name, row.title)
                    };
                } else {
                    self.append(
                        id,
                        Content {
                            body: self.text(id).into(),
                            icon: if self
                                .scene
                                .row::<FieldHints>(id)
                                .is_some_and(|(h, _)| h.search == 1)
                            {
                                "magnifyingglass".into()
                            } else {
                                String::new()
                            },
                            ..Content::default()
                        },
                        "text",
                    )?;
                }
            }
            Kind::Switch | Kind::Checkbox => {
                let checked = self.state(id) & state::CHECKED != 0;
                let name = self.name(id);
                let title = if name.is_empty() {
                    self.text(id).into()
                } else {
                    name
                };
                self.append(
                    id,
                    Content {
                        body: title,
                        ..Content::default()
                    },
                    "toggle",
                )?
                .checked = Some(checked);
            }
            Kind::Select => {
                let options=self.children(id).iter().map(|&child|{
                    let label=self.text(child);let value=if self.scene.row::<Label>(child).is_some(){self.name(child)}else{label.into()};
                    json!({"label":if label.is_empty(){value.clone()}else{label.into()},"value":value,
                      "enabled":self.node(child).flags&flag::DISABLED==0})
                }).collect::<Vec<_>>();
                let current = self.text(id);
                let title = options
                    .iter()
                    .find(|o| o["value"] == current)
                    .and_then(|o| o["label"].as_str())
                    .unwrap_or(current)
                    .to_owned();
                self.append(
                    id,
                    Content {
                        body: title,
                        icon: "chevron.up.chevron.down".into(),
                        ..Content::default()
                    },
                    "select",
                )?
                .options = options;
            }
            Kind::NativeView | Kind::Canvas | Kind::WebView | Kind::Video => {
                return Err("Native watch presentation unavailable".into())
            }
            Kind::Radio
            | Kind::Range
            | Kind::File
            | Kind::Date
            | Kind::Time
            | Kind::DateTimeLocal
            | Kind::Progress => {
                let name = self.name(id);
                let label = if name.is_empty() {
                    self.text(id)
                } else {
                    &name
                };
                self.append(
                    id,
                    Content {
                        body: format!("{label} (unavailable on this watch)"),
                        ..Content::default()
                    },
                    "label",
                )?;
            }
            _ => return Err("Unsupported native watch scene kind".into()),
        }
        Ok(())
    }
    fn finish(mut self, metrics: WatchMetrics, measure: Measure,
        mut adaptive_list: impl FnMut(u32) -> bool) -> Result<Value, String> {
        for &root in self.scene.roots() {
            self.visit(root, 0)?;
        }
        // Suppress only exact duplicates of accessible labeled controls.
        let mut body = std::mem::take(&mut self.rows);
        let labels = body
            .iter()
            .filter(|r| matches!(r.action, "toggle" | "select" | "text"))
            .map(|r| (r.parent, r.name.clone()))
            .collect::<Vec<_>>();
        body.retain(|r| {
            r.action != "label"
                || !labels.iter().any(|(parent, name)| {
                    *parent == r.parent && !name.is_empty() && name == &r.title
                })
        });
        for r in &mut body {
            if matches!(r.action, "select" | "text")
                && !r.name.is_empty()
                && !r.title.is_empty()
                && r.title != r.name
            {
                r.title = format!("{}\n{}", r.name, r.title);
            }
        }
        let entries = self.scene.entries();
        let route = entries
            .iter()
            .rev()
            .find(|(e, _)| e.node != 0 && e.presented_stack != 0)
            .or_else(|| entries.iter().rev().find(|(e, _)| e.node != 0));
        let mut chrome_title = None;
        if let Some((route, _)) = route {
            if let Some((chrome, title)) = self
                .scene
                .row::<Chrome>(route.node)
                .filter(|(r, _)| r.bar != 2)
            {
                if !title.is_empty() {
                    chrome_title = Some(title.clone());
                }
                let known = body
                    .iter()
                    .map(|r| r.id)
                    .collect::<std::collections::BTreeSet<_>>();
                if chrome.back != 0
                    && !known.contains(&chrome.back)
                    && self.scene.item(chrome.back).is_some_and(|item| {
                        self.scene.accepts_target(&Target::new(
                            self.scene.header.revision,
                            chrome.back,
                            item.node.generation,
                        ))
                    })
                {
                    let name = self.name(chrome.back);
                    let row = self.append(
                        chrome.back,
                        Content {
                            body: if name.is_empty() { "Back".into() } else { name },
                            icon: "chevron.backward".into(),
                            ..Content::default()
                        },
                        "press",
                    )?;
                    row.title = "Back".into();
                    row.back = true;
                }
                let mut controls = self
                    .scene
                    .rows::<ChromeItem>()
                    .iter()
                    .map(|(_, value)| value)
                    .filter(|(r, _)| {
                        r.node != chrome.back
                            && self.scene.native_chrome_control_exposed(r.node)
                            && r.route == route.node
                            && r.header == chrome.header
                            && self.node(r.node).kind != Kind::Field as u32
                    })
                    .collect::<Vec<_>>();
                controls.sort_by_key(|(r, _)| r.ordinal);
                for (r, spec) in controls {
                    let fields = parse_chrome(spec)?;
                    let title = if fields[0].is_empty() {
                        if fields[2].is_empty() {
                            self.name(r.node)
                        } else {
                            fields[2].into()
                        }
                    } else {
                        fields[0].into()
                    };
                    if !title.is_empty() {
                        let icon = fields[1]
                            .strip_prefix("symbol:")
                            .unwrap_or(fields[1])
                            .to_owned();
                        // Exactly one rendering for every admitted target. A
                        // covered header may be absent from body traversal.
                        // When visible, retain its native paint measurements.
                        if let Some(index) = body.iter().position(|row| row.id == r.node) {
                            let mut row = body.remove(index);
                            row.chrome = Some(ChromeLane::from_flags(r.flags));
                            if row.icon.is_empty() {
                                row.icon = icon;
                            }
                            self.rows.push(row);
                        } else {
                            let row = self.append(
                                r.node,
                                Content {
                                    body: title,
                                    icon,
                                    ..Content::default()
                                },
                                "press",
                            )?;
                            row.chrome = Some(ChromeLane::from_flags(r.flags));
                        }
                    }
                }
            }
        }
        if let Some((route, _)) = route {
            if let Some((chrome, _)) = self.scene.row::<Chrome>(route.node) {
                if chrome.back != 0 {
                    for row in &mut body {
                        if row.id == chrome.back && row.action == "press" && row.enabled {
                            row.back = true;
                            row.title = "Back".into();
                        }
                    }
                }
            }
        }
        self.rows.extend(body);
        let mut unique = std::collections::BTreeSet::new();
        if !self.rows.iter().all(|row| unique.insert(row.id)) {
            return Err("Duplicate native watch target".into());
        }
        let safe = metrics.usable_width()?;
        let chrome_pair = compact_chrome_pair(&self.rows, safe);
        // Actual route chrome is a distinct native controller content group,
        // not a row in the document's table. The same scene targets remain
        // authoritative; the table must never own a toolbar target as well.
        let toolbar = chrome_pair
            .map(|pair| {
                pair.iter()
                    .map(|r| r.wire(metrics, measure, RowFit::ChromePair))
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?
            .unwrap_or_default();
        // Retain the actual Scene owner and semantic role in the bounded
        // wire. A declared role=toolbar is distinct from an ordinary native
        // navigation header with ChromeItem children.
        let active_header = route
            .and_then(|(entry, _)| self.scene.row::<Chrome>(entry.node))
            .filter(|(chrome, _)| chrome.bar != 2)
            .map(|(chrome, _)| chrome.header);
        let toolbar_owner = active_header.filter(|_| !toolbar.is_empty());
        // The narrow watch-only role admission is provisional until this
        // applied scene proves a live owner. No toolbar role can silently
        // flatten into a table row, including a native-covered header with
        // ambiguous/missing ChromeItem controls.
        for (authored, _) in self.scene.rows::<Authored>().values() {
            if authored.role != Role::Toolbar as u32 {
                continue;
            }
            let node = authored.node;
            let live =
                active_header == Some(node) || (self.ids.contains(&node) && !self.hidden(node));
            if live && toolbar_owner != Some(node) {
                return Err(format!(
                    "WatchKit toolbar {node} has no admitted native controller group"
                ));
            }
        }
        let toolbar_role = toolbar_owner.map(|owner| {
            if self.scene.role(owner) == Some(Role::Toolbar) {
                "toolbar"
            } else {
                "navigation-header"
            }
        });
        let mut rows: Vec<(RowFit, Vec<&Row>)> = Vec::new();
        for r in &self.rows {
            if chrome_pair.is_some_and(|pair| pair.iter().any(|item| item.id == r.id)) {
                continue;
            }
            if let Some((fit, last)) = rows.last_mut() {
                if *fit == RowFit::Full
                    && safe >= 92.0
                    && last.len() == 1
                    && last[0].chrome.is_none()
                    && r.chrome.is_none()
                    && last[0].icon_only
                    && r.icon_only
                    && last[0].action == "press"
                    && r.action == "press"
                    && !last[0].back
                    && !r.back
                    && last[0].parent == r.parent
                    && last[0].width <= 48.0
                    && r.width <= 48.0
                    && (last[0].y - r.y).abs() < 1.0
                {
                    *fit = RowFit::Pair;
                    last.push(r);
                    continue;
                }
            }
            rows.push((RowFit::Full, vec![r]));
        }
        if rows.len() > MAX_ROWS {
            return Err("Watch row limit".into());
        }
        // WKInterfaceTable owns one stock contour policy for the complete
        // table. Admit it only when every emitted table item has the same
        // nearest authored list owner; never morph unrelated mixed controls.
        let contour_owner = common_list_owner(rows.iter().flat_map(|(_, group)| group.iter().map(|r| r.id)), |id| {
            let mut ancestor = self.scene.parent(id);
            for _ in 0..MAX_DEPTH {
                let owner = ancestor?;
                if self.hidden(owner) { return None; }
                if self.scene.role(owner) == Some(Role::List) {
                    return Some(owner);
                }
                ancestor = self.scene.parent(owner);
            }
            None
        }).filter(|owner| adaptive_list(*owner));
        let title = chrome_title
            .or(self.heading)
            .or(self.list_title)
            .or_else(|| self.scene.document_title(|| &self.ids).map(str::to_owned));
        let native_rows = rows
            .iter()
            .map(|(fit, group)| {
                group
                    .iter()
                    .map(|r| r.wire(metrics, measure, *fit))
                    .collect::<Result<Vec<_>, _>>()
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(
            json!({"title":title,"visit":route.map(|(e,_)|e.visit).unwrap_or(0),"route":route.map(|(e,_)|e.route).unwrap_or(0),"toolbar":toolbar,"toolbarOwner":toolbar_owner,"toolbarRole":toolbar_role,"rows":native_rows,"contourOwner":contour_owner,
            "metrics":{"viewportWidth":metrics.viewport_width,"contentWidth":metrics.content_width,"leadingMargin":metrics.leading_margin,"trailingMargin":metrics.trailing_margin,"safeWidth":metrics.usable_width()?,"actionFont":metrics.action_font,"captionFont":metrics.caption_font}}),
        )
    }
}
// Only an unambiguous pair of actual chrome symbol commands fits a compact
// native content header. Other chrome remains as accessible full-width rows;
// never drop a command, truncate a title, or synthesize a system toolbar.
fn compact_chrome_pair(rows: &[Row], safe: f32) -> Option<[&Row; 2]> {
    // 44pt targets and the 4pt gaps around a native spacer.
    if safe < 96.0 {
        return None;
    }
    let mut leading = None;
    let mut trailing = None;
    for row in rows.iter().filter(|row| row.chrome.is_some()) {
        if row.back || row.action != "press" || row.icon.is_empty() {
            return None;
        }
        let slot = match row.chrome? {
            ChromeLane::Leading => &mut leading,
            ChromeLane::Trailing => &mut trailing,
        };
        if slot.replace(row).is_some() {
            return None;
        }
    }
    Some([leading?, trailing?])
}
fn parse_chrome(mut bytes: &str) -> Result<[&str; 3], String> {
    let mut fields = [""; 3];
    for out in &mut fields {
        let (n, rest) = bytes
            .split_once(':')
            .ok_or("Malformed native chrome side record")?;
        let n: usize = n.parse().map_err(|_| "Malformed native chrome length")?;
        *out = rest.get(..n).ok_or("Malformed native chrome text")?;
        bytes = rest.get(n..).ok_or("Malformed native chrome text")?;
    }
    Ok(fields)
}
/// Stock table contour is an all-or-nothing native capability. Empty,
/// unrelated, mixed-list, or non-adaptive rows must retain ordinary paint.
fn common_list_owner(rows: impl IntoIterator<Item = u32>, mut nearest: impl FnMut(u32) -> Option<u32>) -> Option<u32> {
    let mut selected = None;
    for row in rows {
        let owner = nearest(row)?;
        if selected.is_some_and(|previous| previous != owner) {
            return None;
        }
        selected = Some(owner);
    }
    selected
}

/// Read once per accepted revision; borrowed until next projection or consumer free.
/// No state or app identifiers enter this adapter, only the applied Exact scene.
/// # Safety
/// Consumer and session are live/exclusive and belong to the same turn;
/// count is writable. Host copies before next mutation.
#[no_mangle]
pub unsafe extern "C" fn exact_watch_projection(
    raw: *mut c_void,
    session: *mut c_void,
    metrics: WatchMetrics,
    measure: Measure,
    count: *mut usize,
) -> *const u8 {
    let held = &mut *raw.cast::<Held>();
    let p = Projection {
        scene: &held.scene,
        rows: Vec::new(),
        heading: None,
        list_title: None,
        ids: Vec::new(),
    };
    let header = held.scene.header;
    let mut live = session.cast::<crate::Session>().as_mut();
    let value = p
        .finish(metrics, measure, |id| live.as_deref_mut().and_then(|s| s.engine().ok())
            .is_some_and(|e| e.engine.mounted_adaptive_list(header, id)))
        .unwrap_or_else(|e| json!({"error":e}));
    held.watch_projection = serde_json::to_vec(&value).unwrap_or_default();
    if held.watch_projection.len() > MAX_BYTES {
        held.watch_projection = b"{\"error\":\"Watch projection byte limit\"}".to_vec();
    }
    *count = held.watch_projection.len();
    held.watch_projection.as_ptr()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_contour_requires_one_actual_owner() {
        assert_eq!(common_list_owner([1, 2], |_| Some(8)), Some(8));
        assert_eq!(common_list_owner([1, 2], |id| Some(id)), None);
        assert_eq!(common_list_owner([1, 2], |id| (id == 1).then_some(8)), None);
        assert_eq!(common_list_owner([], |_| Some(8)), None);
    }

    fn command(id: u32, chrome: Option<ChromeLane>, icon: &str) -> Row {
        Row {
            id,
            generation: 1,
            parent: Some(1),
            title: "Command".into(),
            name: "Command".into(),
            icon: icon.into(),
            tint: None,
            ink: 0,
            fill: None,
            action: "press",
            enabled: true,
            checked: None,
            selected: false,
            options: Vec::new(),
            icon_only: !icon.is_empty(),
            back: false,
            y: 0.0,
            width: 34.0,
            chrome,
        }
    }

    #[test]
    fn native_chrome_lanes_are_explicit_and_ordered() {
        assert_eq!(ChromeLane::from_flags(0b10), ChromeLane::Leading);
        assert_eq!(ChromeLane::from_flags(0b11), ChromeLane::Trailing);
        let rows = [
            command(2, Some(ChromeLane::Trailing), "ellipsis"),
            command(3, None, "star"),
            command(1, Some(ChromeLane::Leading), "plus"),
        ];
        let [leading, trailing] = compact_chrome_pair(&rows, 158.0).unwrap();
        assert_eq!([leading.id, trailing.id], [1, 2]);
    }

    #[test]
    fn native_pair_refuses_ambiguous_or_unsafe_chrome() {
        let body = [command(1, None, "plus"), command(2, None, "ellipsis")];
        assert!(compact_chrome_pair(&body, 158.0).is_none());
        let duplicate = [
            command(1, Some(ChromeLane::Trailing), "plus"),
            command(2, Some(ChromeLane::Trailing), "ellipsis"),
        ];
        assert!(compact_chrome_pair(&duplicate, 158.0).is_none());
        let mut valid = [
            command(1, Some(ChromeLane::Leading), "plus"),
            command(2, Some(ChromeLane::Trailing), "ellipsis"),
        ];
        assert!(compact_chrome_pair(&valid, 95.0).is_none());
        valid[0].back = true;
        assert!(compact_chrome_pair(&valid, 158.0).is_none());
        valid[0].back = false;
        valid[1].action = "text";
        assert!(compact_chrome_pair(&valid, 158.0).is_none());
        valid[1].action = "press";
        valid[1].icon.clear();
        assert!(compact_chrome_pair(&valid, 158.0).is_none());
    }

    #[test]
    fn native_chrome_geometry_keeps_44pt_targets_and_uses_safe_width() {
        for safe in [96.0, 158.0, 204.0] {
            let fit = RowFit::ChromePair;
            assert_eq!(fit.group_width(safe), safe);
            assert_eq!(fit.spacer(safe) + 2.0 * 44.0 + 2.0 * 4.0, safe);
        }
        assert_eq!(RowFit::Pair.group_width(158.0), 92.0);
        assert_eq!(RowFit::Pair.spacer(158.0), 0.0);
        assert_eq!(RowFit::Full.group_width(158.0), 158.0);
    }
}
