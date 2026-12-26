//! A native list is a projection of authored scene options, never an owner of selection state.
use super::{Button, ButtonId, Kind, Rect};
use exact_scene::{flag, state, Authored, Role, Snapshot};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavigationIcon {
    Computer,
    NetworkComputer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavigationRow {
    pub id: ButtonId,
    pub caption: String,
    pub selected: bool,
    pub icon: Option<NavigationIcon>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavigationList {
    pub id: ButtonId,
    pub index: usize,
    pub area: Rect,
    pub label: String,
    pub rows: Vec<NavigationRow>,
}

impl NavigationList {
    pub fn owns(&self, id: ButtonId) -> bool {
        self.rows.iter().any(|row| row.id == id)
    }
}

pub(super) fn project(
    scene: &Snapshot,
    buttons: &[Button],
    window: Rect,
    keyed_navigation: bool,
    image_source: impl Fn(u32) -> Option<NavigationIcon>,
) -> Result<Vec<NavigationList>, String> {
    let mut lists = Vec::new();
    let mut index = 0;
    let mut owned = BTreeSet::new();
    for node in scene.reading_order() {
        let item = scene.item(node).ok_or("listbox scene item")?;
        match scene.role(node) {
            Some(Role::Listbox) => {
                let label = scene
                    .name(node)
                    .filter(|s| !s.trim().is_empty())
                    .ok_or("native listbox requires an accessible label")?;
                let (x, y, w, h) = scene.window_frame(node).ok_or("native listbox geometry")?;
                let area = Rect::snap(x, y, w, h);
                if area.w <= 32 || area.h <= 20 || area.intersect(window) != area {
                    return Err("native listbox requires a visible, non-clipped rectangle".into());
                }
                let mut rows = Vec::new();
                let mut captions = BTreeSet::new();
                for &child in &item.children {
                    let row = scene.item(child).ok_or("listbox option missing")?;
                    if scene.role(child) != Some(Role::Option)
                        || !matches!(
                            Kind::of(row.node.kind),
                            Some(Kind::Button | Kind::Pressable)
                        )
                        || row.node.flags & flag::DISABLED != 0
                    {
                        return Err("native listbox requires enabled direct option buttons".into());
                    }
                    let button = buttons
                        .iter()
                        .find(|b| b.id.node == child)
                        .ok_or("listbox option has no live press target")?;
                    if !owned.insert(child) || button.area.intersect(area) != button.area {
                        return Err("native listbox option is clipped or duplicated".into());
                    }
                    // Keyed scalar options have the same key and caption.
                    // Do not project ambiguous duplicates or unsafe native UTF-16 names.
                    if keyed_navigation
                        && (!captions.insert(button.caption.as_str())
                            || button.caption.trim().is_empty()
                            || button.caption.contains(['\0', '\r', '\n'])
                            || button.caption.encode_utf16().count() > 256)
                    {
                        return Err(
                            "native keyed options require unique nonempty bounded string keys"
                                .into(),
                        );
                    }
                    let selected = scene
                        .row::<Authored>(child)
                        .is_some_and(|(a, _)| a.state & state::SELECTED != 0);
                    rows.push(NavigationRow {
                        id: button.id,
                        caption: button.caption.clone(),
                        selected,
                        icon: row.children.iter().find_map(|&id| image_source(id)),
                    });
                }
                if rows.iter().filter(|row| row.selected).count() > 1 {
                    return Err("native listbox supports only one selected option".into());
                }
                lists.push(NavigationList {
                    id: ButtonId {
                        session: scene.header.session,
                        generation: item.node.generation,
                        node,
                    },
                    index,
                    area,
                    label,
                    rows,
                });
            }
            Some(Role::Option) if !owned.contains(&node) => {
                return Err("native listbox option has no projected owner".into());
            }
            _ => (),
        }
        if matches!(Kind::of(item.node.kind), Some(Kind::Button | Kind::Field))
            || (Kind::of(item.node.kind) == Some(Kind::Pressable)
                && scene.role(node) == Some(Role::Option))
        {
            index += 1;
        }
    }
    // Do not overlay unrelated controls or another list; no hidden duplicate press targets.
    for (i, list) in lists.iter().enumerate() {
        if buttons
            .iter()
            .any(|b| !list.owns(b.id) && !b.area.intersect(list.area).is_empty())
            || lists[..i]
                .iter()
                .any(|other| !other.area.intersect(list.area).is_empty())
        {
            return Err("native listboxes must not overlap other controls".into());
        }
    }
    Ok(lists)
}
