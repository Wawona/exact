//! File persistence for the Exact Machines catalog.
//!
//! Windows writes `%LOCALAPPDATA%\Wawona\exact-machines-v1.json`, or
//! `WAWONA_MACHINES_STORE` when that variable is set. Other hosts keep the
//! in-memory seed unless a store file already exists. Import of
//! `machine-profiles-v1.json` maps the shared Wawona profile schema.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::profiles::ChromeMachine;

/// One colored tag, matching Linux/Apple `MachineTag`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MachineTag {
    pub id: String,
    pub name: String,
    pub color_hex: String,
}

/// On-disk catalog.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CatalogFile {
    pub schema: String,
    pub machines: Vec<StoredMachine>,
    #[serde(default)]
    pub tags: Vec<MachineTag>,
    #[serde(default)]
    pub assignments: HashMap<String, Vec<String>>,
}

/// Stored machine row. Extra fields stay optional so older files still load.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StoredMachine {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub thumbnail: String,
    #[serde(default)]
    pub running: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub port: String,
    #[serde(default = "default_decorations")]
    pub decorations: String,
    #[serde(default)]
    pub open_in: String,
    #[serde(default)]
    pub machine_type: String,
}

fn default_decorations() -> String {
    "default".into()
}

impl From<&ChromeMachine> for StoredMachine {
    fn from(m: &ChromeMachine) -> Self {
        Self {
            id: m.id.clone(),
            name: m.name.clone(),
            subtitle: m.subtitle.clone(),
            kind: m.kind.clone(),
            scope: m.scope.clone(),
            summary: m.summary.clone(),
            icon: m.icon.clone(),
            thumbnail: m.thumbnail.clone(),
            running: m.running,
            pinned: m.pinned,
            tag: m.tag.clone(),
            notes: m.notes.clone(),
            host: m.host.clone(),
            user: m.user.clone(),
            port: m.port.clone(),
            decorations: m.decorations.clone(),
            open_in: m.open_in.clone(),
            machine_type: m.machine_type.clone(),
        }
    }
}

impl From<StoredMachine> for ChromeMachine {
    fn from(m: StoredMachine) -> Self {
        ChromeMachine {
            id: m.id,
            name: m.name,
            subtitle: m.subtitle,
            kind: m.kind,
            scope: m.scope,
            summary: m.summary,
            icon: m.icon,
            thumbnail: m.thumbnail,
            running: false,
            pinned: m.pinned,
            tag: m.tag,
            notes: m.notes,
            host: m.host,
            user: m.user,
            port: if m.port.is_empty() {
                "22".into()
            } else {
                m.port
            },
            decorations: if m.decorations.is_empty() {
                "default".into()
            } else {
                m.decorations
            },
            open_in: m.open_in,
            machine_type: m.machine_type,
        }
    }
}

/// Product default tags (Linux `tag_store` / Apple palette).
pub(crate) fn default_tags() -> Vec<MachineTag> {
    vec![
        MachineTag {
            id: "tag-work".into(),
            name: "Work".into(),
            color_hex: "007AFF".into(),
        },
        MachineTag {
            id: "tag-personal".into(),
            name: "Personal".into(),
            color_hex: "34C759".into(),
        },
        MachineTag {
            id: "tag-production".into(),
            name: "Production".into(),
            color_hex: "FF3B30".into(),
        },
    ]
}

/// Store path. Windows always has a path. Other hosts persist only when
/// `WAWONA_MACHINES_STORE` is set, so macOS seed stays in memory.
pub(crate) fn store_path() -> Option<PathBuf> {
    if let Ok(custom) = std::env::var("WAWONA_MACHINES_STORE") {
        if !custom.trim().is_empty() {
            return Some(PathBuf::from(custom));
        }
    }
    #[cfg(windows)]
    {
        let base = std::env::var_os("LOCALAPPDATA")?;
        Some(PathBuf::from(base).join("Wawona").join("exact-machines-v1.json"))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

fn profile_import_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(custom) = std::env::var("WAWONA_MACHINE_PROFILES") {
        if !custom.trim().is_empty() {
            paths.push(PathBuf::from(custom));
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        paths.push(PathBuf::from(appdata).join("wawona").join("machine-profiles-v1.json"));
    }
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        paths.push(
            PathBuf::from(home)
                .join(".config")
                .join("wawona")
                .join("machine-profiles-v1.json"),
        );
    }
    paths
}

/// Load catalog from disk, import shared profiles, or fall back.
pub(crate) fn load_or_default() -> (Vec<ChromeMachine>, Vec<MachineTag>, HashMap<String, Vec<String>>) {
    if let Some(path) = store_path() {
        if path.exists() {
            if let Ok(text) = fs::read_to_string(&path) {
                if let Ok(file) = serde_json::from_str::<CatalogFile>(&text) {
                    let tags = if file.tags.is_empty() {
                        default_tags()
                    } else {
                        file.tags
                    };
                    let machines = file.machines.into_iter().map(ChromeMachine::from).collect();
                    return (machines, tags, file.assignments);
                }
            }
        }
        if let Some(imported) = import_shared_profiles() {
            return (imported, default_tags(), HashMap::new());
        }
        #[cfg(windows)]
        {
            return (Vec::new(), default_tags(), HashMap::new());
        }
    }
    (crate::profiles::seed(), default_tags(), HashMap::new())
}

fn import_shared_profiles() -> Option<Vec<ChromeMachine>> {
    for path in profile_import_paths() {
        if !path.exists() {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
            continue;
        };
        let rows = match value {
            serde_json::Value::Array(rows) => rows,
            serde_json::Value::Object(map) => map
                .get("profiles")
                .or_else(|| map.get("machines"))
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default(),
            _ => continue,
        };
        let machines: Vec<ChromeMachine> = rows.iter().filter_map(chrome_from_profile).collect();
        return Some(machines);
    }
    None
}

fn text_field(row: &serde_json::Value, key: &str) -> String {
    row.get(key)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn chrome_from_profile(row: &serde_json::Value) -> Option<ChromeMachine> {
    let id = text_field(row, "id");
    let name = text_field(row, "name");
    if id.is_empty() || name.trim().is_empty() {
        return None;
    }
    let machine_type = {
        let t = text_field(row, "type");
        if t.is_empty() {
            "native".into()
        } else {
            t
        }
    };
    let ssh_host = text_field(row, "sshHost");
    let ssh_user = text_field(row, "sshUser");
    let ssh_port = row
        .get("sshPort")
        .and_then(|v| v.as_i64())
        .map(|n| n.to_string())
        .unwrap_or_else(|| "22".into());
    let favorite = row.get("favorite").and_then(|v| v.as_bool()).unwrap_or(false);
    let force_ssd = row
        .get("runtimeOverrides")
        .and_then(|v| v.get("forceSSD"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let notes = row
        .get("containerSettings")
        .and_then(|v| v.get("notes"))
        .and_then(|v| v.as_str())
        .or_else(|| {
            row.get("vmSettings")
                .and_then(|v| v.get("notes"))
                .and_then(|v| v.as_str())
        })
        .unwrap_or("")
        .to_string();
    let (kind, scope, subtitle, icon) = classify(&machine_type, &ssh_host);
    Some(ChromeMachine {
        id,
        name,
        subtitle,
        kind,
        scope,
        summary: notes.clone(),
        icon,
        thumbnail: String::new(),
        running: false,
        pinned: favorite,
        tag: String::new(),
        notes,
        host: ssh_host,
        user: ssh_user,
        port: ssh_port,
        decorations: if force_ssd { "ssd".into() } else { "default".into() },
        open_in: String::new(),
        machine_type,
    })
}

fn classify(machine_type: &str, ssh_host: &str) -> (String, String, String, String) {
    match machine_type {
        "virtual_machine" => (
            "LOCAL".into(),
            "VM".into(),
            "Virtual Machine".into(),
            "symbol:desktopcomputer".into(),
        ),
        "container" => (
            "LOCAL".into(),
            "CONTAINER".into(),
            "Container".into(),
            "symbol:shippingbox".into(),
        ),
        "ssh_waypipe" | "ssh_terminal" => (
            "REMOTE".into(),
            "SSH".into(),
            if ssh_host.is_empty() {
                "SSH".into()
            } else {
                format!("SSH · {ssh_host}")
            },
            "symbol:link".into(),
        ),
        "wasm" => (
            "LOCAL".into(),
            "WASM".into(),
            "Native Shell · Wasm".into(),
            "symbol:desktopcomputer".into(),
        ),
        _ => (
            "LOCAL".into(),
            "NATIVE".into(),
            "Native Shell".into(),
            "symbol:desktopcomputer".into(),
        ),
    }
}

/// Write the catalog. Running is never persisted as a live session.
pub(crate) fn save(
    machines: &[ChromeMachine],
    tags: &[MachineTag],
    assignments: &HashMap<String, Vec<String>>,
) {
    let Some(path) = store_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let file = CatalogFile {
        schema: "wawona.exact.machines.v1".into(),
        machines: machines.iter().map(StoredMachine::from).collect(),
        tags: tags.to_vec(),
        assignments: assignments.clone(),
    };
    if let Ok(text) = serde_json::to_string_pretty(&file) {
        let tmp = path.with_extension("json.tmp");
        if fs::write(&tmp, text).is_ok() {
            let _ = fs::rename(&tmp, &path).or_else(|_| {
                let _ = fs::remove_file(&path);
                fs::rename(&tmp, &path)
            });
        }
    }
}

/// True when `path` is a readable file.
#[allow(dead_code)]
pub(crate) fn exists(path: &Path) -> bool {
    path.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::ChromeMachine;

    #[test]
    fn stored_machine_round_trip_clears_running() {
        let machine = ChromeMachine {
            id: "n1".into(),
            name: "Local shell".into(),
            subtitle: "Native Shell".into(),
            kind: "LOCAL".into(),
            scope: "NATIVE".into(),
            summary: "lab".into(),
            icon: "symbol:desktopcomputer".into(),
            thumbnail: String::new(),
            running: true,
            pinned: true,
            tag: "Work".into(),
            notes: "keep".into(),
            host: String::new(),
            user: String::new(),
            port: "22".into(),
            decorations: "csd".into(),
            open_in: "window".into(),
            machine_type: "native".into(),
        };
        let stored = StoredMachine::from(&machine);
        let loaded = ChromeMachine::from(stored);
        assert!(!loaded.running);
        assert!(loaded.pinned);
        assert_eq!(loaded.decorations, "csd");
        assert_eq!(loaded.notes, "keep");
    }

    #[test]
    fn import_maps_favorite_and_force_ssd() {
        let row = serde_json::json!({
            "id": "p1",
            "name": "Lab VM",
            "type": "virtual_machine",
            "favorite": true,
            "sshHost": "",
            "runtimeOverrides": { "forceSSD": true },
            "vmSettings": { "notes": "guest" }
        });
        let m = chrome_from_profile(&row).expect("profile");
        assert!(m.pinned);
        assert_eq!(m.machine_type, "virtual_machine");
        assert_eq!(m.decorations, "ssd");
        assert_eq!(m.notes, "guest");
        assert_eq!(m.scope, "VM");
    }
}
