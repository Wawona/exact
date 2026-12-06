//! Wawona Exact chrome data source. Machines catalog + fuzzy search for
//! Contract resources (`machineProfiles`, `machineSearchHits`, …).

#![deny(missing_docs)]

mod fuzzy;
mod profiles;

use std::sync::Mutex;

use exact_plan::Value;
use exact_runner::{DataError, DataSource};

use profiles::ChromeMachine;

/// The app's data source (seeded Machines catalog).
#[derive(Default, Clone, Copy)]
pub struct Wawona;

static PROFILES: Mutex<Option<Vec<ChromeMachine>>> = Mutex::new(None);

fn with_profiles<R>(f: impl FnOnce(&mut Vec<ChromeMachine>) -> R) -> R {
    let mut guard = PROFILES.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = Some(profiles::seed());
    }
    f(guard.as_mut().expect("profiles seeded"))
}

impl DataSource for Wawona {
    fn query(&mut self, source: &str, args: &[Value]) -> Result<Value, DataError> {
        match source {
            "machineProfiles" => Ok(with_profiles(|p| profiles::list_value(p))),
            "machineSearchHits" => {
                let query = args.first().and_then(Value::as_str).unwrap_or("");
                Ok(with_profiles(|p| fuzzy::search_hits(p, query)))
            }
            "matchNameHighlights" => {
                let query = args.first().and_then(Value::as_str).unwrap_or("");
                Ok(with_profiles(|p| fuzzy::name_highlights(p, query)))
            }
            "machineProfilePut" => with_profiles(|p| profiles::put(p, args)),
            "machineProfileDelete" => with_profiles(|p| profiles::delete(p, args)),
            "machineProfilePatch" => with_profiles(|p| profiles::patch(p, args)),
            other => Err(DataError::UnknownSource(other.into())),
        }
    }
}
