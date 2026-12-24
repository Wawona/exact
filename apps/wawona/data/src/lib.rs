//! Wawona Exact chrome data source. Machines catalog + fuzzy search for
//! Contract resources (`machineProfiles`, `machineSearchHits`, …).

#![deny(missing_docs)]

mod fuzzy;
mod profiles;
mod store;

use std::collections::HashMap;
use std::sync::Mutex;

use exact_plan::Value;
use exact_runner::{Answer, DataError, DataSource, Store};

use profiles::ChromeMachine;
use store::MachineTag;

/// The app's data source (Machines catalog).
#[derive(Default, Clone, Copy)]
pub struct Wawona;

struct Catalog {
    machines: Vec<ChromeMachine>,
    tags: Vec<MachineTag>,
    assignments: HashMap<String, Vec<String>>,
}

static CATALOG: Mutex<Option<Catalog>> = Mutex::new(None);

fn with_catalog<R>(f: impl FnOnce(&mut Catalog) -> R) -> R {
    let mut guard = CATALOG.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        let (machines, tags, assignments) = store::load_or_default();
        *guard = Some(Catalog {
            machines,
            tags,
            assignments,
        });
    }
    f(guard.as_mut().expect("catalog loaded"))
}

fn persist(catalog: &Catalog) {
    store::save(&catalog.machines, &catalog.tags, &catalog.assignments);
}

fn tag_color(hex: &str) -> String {
    let trimmed = hex.trim().trim_start_matches('#');
    if trimmed.len() == 6 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        trimmed.to_ascii_uppercase()
    } else {
        "8E8E93".into()
    }
}

impl DataSource for Wawona {
    fn app_id(&self) -> &str {
        "com.aspauldingcode.wawona.exact"
    }

    fn query(&mut self, source: &str, args: &[Value]) -> Result<Value, DataError> {
        match source {
            "machineProfiles" => Ok(with_catalog(|c| profiles::list_value(&c.machines))),
            "machineTags" => Ok(with_catalog(|c| profiles::tags_value(&c.tags))),
            "machineSearchHits" => {
                let query = args.first().and_then(Value::as_str).unwrap_or("");
                Ok(with_catalog(|c| fuzzy::search_hits(&c.machines, query)))
            }
            "matchNameHighlights" => {
                let query = args.first().and_then(Value::as_str).unwrap_or("");
                Ok(with_catalog(|c| fuzzy::name_highlights(&c.machines, query)))
            }
            "machineProfilePut" => with_catalog(|c| {
                let result = profiles::put(&mut c.machines, args)?;
                persist(c);
                Ok(result)
            }),
            "machineProfileDelete" => with_catalog(|c| {
                let result = profiles::delete(&mut c.machines, args)?;
                if let Some(id) = args.first().and_then(Value::as_str) {
                    c.assignments.remove(id);
                }
                persist(c);
                Ok(result)
            }),
            "machineProfilePatch" => with_catalog(|c| {
                let result = profiles::patch(&mut c.machines, args)?;
                persist(c);
                Ok(result)
            }),
            "machineTagCreate" => with_catalog(|c| {
                let name = args
                    .first()
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if name.is_empty() {
                    return Err(DataError::BadArguments("tag name required".into()));
                }
                let color = tag_color(args.get(1).and_then(Value::as_str).unwrap_or("007AFF"));
                let id = format!(
                    "tag-{}",
                    name.to_lowercase()
                        .chars()
                        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
                        .collect::<String>()
                );
                if !c.tags.iter().any(|t| t.id == id) {
                    c.tags.push(MachineTag {
                        id: id.clone(),
                        name,
                        color_hex: color,
                    });
                }
                persist(c);
                Ok(profiles::ack(&id))
            }),
            "machineTagAssign" => with_catalog(|c| {
                let machine_id = args
                    .first()
                    .and_then(Value::as_str)
                    .ok_or_else(|| DataError::BadArguments("machine id required".into()))?;
                let tag_id = args
                    .get(1)
                    .and_then(Value::as_str)
                    .ok_or_else(|| DataError::BadArguments("tag id required".into()))?;
                let on = match args.get(2) {
                    Some(Value::Bool(b)) => *b,
                    Some(v) => v.as_str() == Some("true"),
                    None => true,
                };
                let entry = c.assignments.entry(machine_id.to_string()).or_default();
                if on {
                    if !entry.iter().any(|id| id == tag_id) {
                        entry.push(tag_id.to_string());
                    }
                } else {
                    entry.retain(|id| id != tag_id);
                }
                if let Some(machine) = c.machines.iter_mut().find(|m| m.id == machine_id) {
                    machine.tag = c
                        .assignments
                        .get(machine_id)
                        .and_then(|ids| ids.first())
                        .and_then(|id| c.tags.iter().find(|t| t.id == *id))
                        .map(|t| t.name.clone())
                        .unwrap_or_default();
                }
                persist(c);
                Ok(profiles::ack(machine_id))
            }),
            other => Err(DataError::UnknownSource(other.into())),
        }
    }

    fn answer(
        &mut self,
        store: &mut Store,
        source: &str,
        args: &[Value],
    ) -> Result<Answer, DataError> {
        // The catalog lives in a JSON file, not Exact's key store. Mark the
        // read so bake does not freeze this machine's catalog into the plan.
        store.observe_external_read();
        self.query(source, args).map(Answer::Now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_id_matches_the_manifest() {
        assert_eq!(Wawona.app_id(), "com.aspauldingcode.wawona.exact");
    }

    #[test]
    fn windows_empty_catalog_has_default_tags_when_store_missing() {
        let dir = std::env::temp_dir().join(format!(
            "wawona-exact-machines-test-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("store.json");
        let _ = std::fs::remove_file(&path);
        std::env::set_var("WAWONA_MACHINES_STORE", &path);
        let (machines, tags, assignments) = store::load_or_default();
        if cfg!(windows) {
            assert!(machines.is_empty());
        }
        assert_eq!(tags.len(), 3);
        assert!(assignments.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
