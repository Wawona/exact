//! WatchKit presentation admission: the applied Exact scene owns semantics,
//! target identities, row grouping and chrome. The WatchKit bridge creates
//! stock controls from this bounded projection; it cannot invent app actions.
use crate::snapshot::Held;
use core::ffi::c_void;
use exact_scene::{
    flag, state, Authored, Chrome, ChromeItem, Dialog, DialogPart, FieldHints, ImageSource,
    ImageStyle, Kind, Label, Node, Role, Snapshot, Target, Text,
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
    action: &'static str,
    enabled: bool,
    checked: Option<bool>,
    selected: bool,
    options: Vec<Value>,
    icon_only: bool,
    back: bool,
    y: f32,
    width: f32,
}
impl Row {
    fn wire(&self) -> Value {
        json!({"id":self.id,"generation":self.generation,"title":self.title,
            "name":self.name,"icon":self.icon,"iconTint":self.tint,"iconRole":self.ink,
            "action":self.action,"enabled":self.enabled,"toggle":self.checked,
            "selected":self.selected,"options":self.options,"navigationBack":self.back})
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
            action,
            enabled: self.scene.accepts_target(&target),
            checked: None,
            selected: self.state(id) & state::SELECTED != 0,
            options: Vec::new(),
            back: false,
            y: node.y,
            width: node.width,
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
                    self.append(
                        id,
                        Content {
                            body: "Unsupported input on this watch".into(),
                            ..Content::default()
                        },
                        "label",
                    )?;
                } else {
                    self.append(
                        id,
                        Content {
                            body: self.text(id).into(),
                            icon: "magnifyingglass".into(),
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
    fn finish(mut self) -> Result<Value, String> {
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
                        !known.contains(&r.node)
                            && r.node != chrome.back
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
                        self.append(
                            r.node,
                            Content {
                                body: title,
                                icon: fields[1]
                                    .strip_prefix("symbol:")
                                    .unwrap_or(fields[1])
                                    .into(),
                                ..Content::default()
                            },
                            "press",
                        )?;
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
        let mut rows: Vec<Vec<&Row>> = Vec::new();
        for r in &self.rows {
            if let Some(last) = rows.last_mut() {
                if last.len() == 1
                    && last[0].icon_only
                    && r.icon_only
                    && last[0].action == "press"
                    && r.action == "press"
                    && last[0].parent == r.parent
                    && last[0].width <= 48.0
                    && r.width <= 48.0
                    && (last[0].y - r.y).abs() < 1.0
                {
                    last.push(r);
                    continue;
                }
            }
            rows.push(vec![r]);
        }
        if rows.len() > MAX_ROWS {
            return Err("Watch row limit".into());
        }
        let title = chrome_title
            .or(self.heading)
            .or(self.list_title)
            .or_else(|| self.scene.document_title(|| &self.ids).map(str::to_owned));
        Ok(
            json!({"title":title,"visit":route.map(|(e,_)|e.visit).unwrap_or(0),"route":route.map(|(e,_)|e.route).unwrap_or(0),"rows":rows.iter().map(|group| group.iter().map(|r|r.wire()).collect::<Vec<_>>()).collect::<Vec<_>>() }),
        )
    }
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
/// Read once per accepted revision; borrowed until next projection or consumer free.
/// No state or app identifiers enter this adapter, only the applied Exact scene.
/// # Safety
/// Consumer is live/exclusive; count is writable. Host copies before next mutation.
#[no_mangle]
pub unsafe extern "C" fn exact_watch_projection(raw: *mut c_void, count: *mut usize) -> *const u8 {
    let held = &mut *raw.cast::<Held>();
    let p = Projection {
        scene: &held.scene,
        rows: Vec::new(),
        heading: None,
        list_title: None,
        ids: Vec::new(),
    };
    let value = p.finish().unwrap_or_else(|e| json!({"error":e}));
    held.watch_projection = serde_json::to_vec(&value).unwrap_or_default();
    if held.watch_projection.len() > MAX_BYTES {
        held.watch_projection = b"{\"error\":\"Watch projection byte limit\"}".to_vec();
    }
    *count = held.watch_projection.len();
    held.watch_projection.as_ptr()
}
