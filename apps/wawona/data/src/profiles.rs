//! Exact Machines chrome store (M3).
//!
//! Owns the Contract `Machine` list for product Exact hosts. Seed matches the
//! Contract Machines grid (host-Wayland remotes) on non-Windows hosts.
//! Windows loads a persisted catalog and starts empty when none exists.

use exact_plan::Value;
use exact_runner::DataError;

/// One Machines catalog row (Contract `shape Machine` field order).
#[derive(Debug, Clone)]
pub(crate) struct ChromeMachine {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub kind: String,
    pub scope: String,
    pub summary: String,
    pub icon: String,
    pub thumbnail: String,
    pub running: bool,
    pub pinned: bool,
    pub tag: String,
    pub notes: String,
    pub host: String,
    pub user: String,
    pub port: String,
    pub decorations: String,
    pub open_in: String,
    pub machine_type: String,
}

impl ChromeMachine {
    fn to_value(&self) -> Value {
        Value::record(vec![
            Value::str(&self.id),
            Value::str(&self.name),
            Value::str(&self.subtitle),
            Value::str(&self.kind),
            Value::str(&self.scope),
            Value::str(&self.summary),
            Value::str(&self.icon),
            Value::str(&self.thumbnail),
            Value::Bool(self.running),
            Value::Bool(self.pinned),
            Value::str(&self.tag),
            Value::str(&self.notes),
            Value::str(&self.host),
            Value::str(&self.user),
            Value::str(&self.port),
            Value::str(&self.decorations),
            Value::str(&self.open_in),
            Value::str(&self.machine_type),
        ])
    }
}

fn seeded(
    id: &str,
    name: &str,
    subtitle: &str,
    kind: &str,
    scope: &str,
    summary: &str,
    icon: &str,
    thumbnail: &str,
    pinned: bool,
    tag: &str,
    machine_type: &str,
) -> ChromeMachine {
    ChromeMachine {
        id: id.into(),
        name: name.into(),
        subtitle: subtitle.into(),
        kind: kind.into(),
        scope: scope.into(),
        summary: summary.into(),
        icon: icon.into(),
        thumbnail: thumbnail.into(),
        running: false,
        pinned,
        tag: tag.into(),
        notes: summary.into(),
        host: String::new(),
        user: String::new(),
        port: "22".into(),
        decorations: "default".into(),
        open_in: String::new(),
        machine_type: machine_type.into(),
    }
}

/// Default catalog rows (paired remotes for host-Wayland).
pub(crate) fn seed() -> Vec<ChromeMachine> {
    vec![
        seeded(
            "apple-container",
            "Apple Container",
            "Apple Container · bridge",
            "REMOTE",
            "CONTAINER",
            "Linux Wayland apps in Apple Container. Guest agent publishes the bridge socket; host presents toplevels.",
            "symbol:shippingbox",
            "assets/thumbs/vm.png",
            true,
            "Local",
            "container",
        ),
        seeded(
            "desk",
            "Desktop Linux",
            "pairing helper · bridge",
            "REMOTE",
            "HELPER",
            "Trusted Linux desktop runs the pairing helper. Wayland guests stream over Wawona bridge.",
            "symbol:desktopcomputer",
            "assets/thumbs/native.png",
            true,
            "Home",
            "native",
        ),
        seeded(
            "laptop",
            "Travel laptop",
            "wawona-bridge · socket",
            "REMOTE",
            "BRIDGE",
            "Direct bridge control socket on a remote host you already paired.",
            "symbol:laptopcomputer",
            "assets/thumbs/vm.png",
            false,
            "Work",
            "ssh_waypipe",
        ),
        seeded(
            "lab",
            "Lab box",
            "ssh · bridge advanced",
            "REMOTE",
            "SSH",
            "Advanced: SSH reachability then bridge tunnel. Power users only.",
            "symbol:link",
            "assets/thumbs/term.png",
            false,
            "Remote",
            "ssh_terminal",
        ),
    ]
}

pub(crate) fn list_value(profiles: &[ChromeMachine]) -> Value {
    Value::list(profiles.iter().map(ChromeMachine::to_value).collect())
}

pub(crate) fn ack(name: &str) -> Value {
    Value::record(vec![Value::str(name)])
}

fn text<'a>(args: &'a [Value], index: usize) -> Result<&'a str, DataError> {
    args.get(index)
        .and_then(Value::as_str)
        .ok_or_else(|| DataError::BadArguments(format!("argument {index} must be text")))
}

fn flag(args: &[Value], index: usize) -> Result<bool, DataError> {
    match args.get(index) {
        Some(Value::Bool(b)) => Ok(*b),
        Some(v) => match v.as_str() {
            Some("true") => Ok(true),
            Some("false") => Ok(false),
            _ => Err(DataError::BadArguments(format!(
                "argument {index} must be bool"
            ))),
        },
        None => Err(DataError::BadArguments(format!(
            "argument {index} must be bool"
        ))),
    }
}

fn parse_bool_text(raw: &str) -> Result<bool, DataError> {
    match raw {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(DataError::BadArguments(format!(
            "expected true|false, got {raw}"
        ))),
    }
}

fn optional_text(args: &[Value], index: usize) -> String {
    args.get(index)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// `machineProfilePut(id, name, subtitle, kind, scope, summary, icon, thumbnail, running, pinned, tag)`
/// Optional trailing args: notes, host, user, port, decorations, openIn, machineType.
pub(crate) fn put(profiles: &mut Vec<ChromeMachine>, args: &[Value]) -> Result<Value, DataError> {
    let id = text(args, 0)?.to_string();
    let existing = profiles.iter().find(|m| m.id == id).cloned();
    let machine = ChromeMachine {
        id: id.clone(),
        name: text(args, 1)?.to_string(),
        subtitle: text(args, 2)?.to_string(),
        kind: text(args, 3)?.to_string(),
        scope: text(args, 4)?.to_string(),
        summary: text(args, 5)?.to_string(),
        icon: text(args, 6)?.to_string(),
        thumbnail: text(args, 7)?.to_string(),
        running: flag(args, 8)?,
        pinned: flag(args, 9)?,
        tag: text(args, 10)?.to_string(),
        notes: if args.len() > 11 {
            optional_text(args, 11)
        } else {
            existing.as_ref().map(|m| m.notes.clone()).unwrap_or_default()
        },
        host: if args.len() > 12 {
            optional_text(args, 12)
        } else {
            existing.as_ref().map(|m| m.host.clone()).unwrap_or_default()
        },
        user: if args.len() > 13 {
            optional_text(args, 13)
        } else {
            existing.as_ref().map(|m| m.user.clone()).unwrap_or_default()
        },
        port: if args.len() > 14 {
            let port = optional_text(args, 14);
            if port.is_empty() {
                "22".into()
            } else {
                port
            }
        } else {
            existing
                .as_ref()
                .map(|m| m.port.clone())
                .unwrap_or_else(|| "22".into())
        },
        decorations: if args.len() > 15 {
            let value = optional_text(args, 15);
            if value.is_empty() {
                "default".into()
            } else {
                value
            }
        } else {
            existing
                .as_ref()
                .map(|m| m.decorations.clone())
                .unwrap_or_else(|| "default".into())
        },
        open_in: if args.len() > 16 {
            optional_text(args, 16)
        } else {
            existing
                .as_ref()
                .map(|m| m.open_in.clone())
                .unwrap_or_default()
        },
        machine_type: if args.len() > 17 {
            optional_text(args, 17)
        } else {
            existing
                .as_ref()
                .map(|m| m.machine_type.clone())
                .unwrap_or_default()
        },
    };
    if machine.id.is_empty() || machine.name.trim().is_empty() {
        return Err(DataError::BadArguments(
            "machine id and name are required".into(),
        ));
    }
    if let Some(slot) = profiles.iter_mut().find(|m| m.id == id) {
        *slot = machine;
    } else {
        profiles.push(machine);
    }
    Ok(ack(&id))
}

/// `machineProfileDelete(id)`
pub(crate) fn delete(profiles: &mut Vec<ChromeMachine>, args: &[Value]) -> Result<Value, DataError> {
    let id = text(args, 0)?;
    if id.is_empty() {
        return Err(DataError::BadArguments("delete id required".into()));
    }
    profiles.retain(|m| m.id != id);
    Ok(ack(id))
}

/// `machineProfilePatch(id, field, value)`
pub(crate) fn patch(profiles: &mut Vec<ChromeMachine>, args: &[Value]) -> Result<Value, DataError> {
    let id = text(args, 0)?;
    let field = text(args, 1)?;
    let value = text(args, 2)?;
    match field {
        "running" if id == "*" => {
            let on = parse_bool_text(value)?;
            for m in profiles.iter_mut() {
                m.running = on;
            }
            Ok(ack("*"))
        }
        "running" => {
            let on = parse_bool_text(value)?;
            let Some(m) = profiles.iter_mut().find(|m| m.id == id) else {
                return Err(DataError::BadArguments(format!("unknown machine {id}")));
            };
            m.running = on;
            Ok(ack(id))
        }
        "pinned" => {
            let on = parse_bool_text(value)?;
            let Some(m) = profiles.iter_mut().find(|m| m.id == id) else {
                return Err(DataError::BadArguments(format!("unknown machine {id}")));
            };
            m.pinned = on;
            Ok(ack(id))
        }
        "tag" | "notes" | "host" | "user" | "port" | "decorations" | "openIn" | "machineType"
        | "name" | "subtitle" | "summary" | "kind" | "scope" | "icon" => {
            let Some(m) = profiles.iter_mut().find(|m| m.id == id) else {
                return Err(DataError::BadArguments(format!("unknown machine {id}")));
            };
            match field {
                "tag" => m.tag = value.to_string(),
                "notes" => m.notes = value.to_string(),
                "host" => m.host = value.to_string(),
                "user" => m.user = value.to_string(),
                "port" => m.port = value.to_string(),
                "decorations" => m.decorations = value.to_string(),
                "openIn" => m.open_in = value.to_string(),
                "machineType" => m.machine_type = value.to_string(),
                "name" => m.name = value.to_string(),
                "subtitle" => m.subtitle = value.to_string(),
                "summary" => m.summary = value.to_string(),
                "kind" => m.kind = value.to_string(),
                "scope" => m.scope = value.to_string(),
                "icon" => m.icon = value.to_string(),
                _ => {}
            }
            Ok(ack(id))
        }
        other => Err(DataError::BadArguments(format!(
            "unknown patch field {other}"
        ))),
    }
}

pub(crate) fn tags_value(tags: &[crate::store::MachineTag]) -> Value {
    Value::list(
        tags.iter()
            .map(|t| {
                Value::record(vec![
                    Value::str(&t.id),
                    Value::str(&t.name),
                    Value::str(&t.color_hex),
                ])
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use exact_plan::Value;

    fn args(values: &[&str]) -> Vec<Value> {
        values.iter().map(|v| Value::str(*v)).collect()
    }

    #[test]
    fn put_then_patch_pin_and_decorations() {
        let mut profiles = Vec::new();
        let mut put_args = args(&[
            "local-1",
            "Lab shell",
            "Native Shell",
            "LOCAL",
            "NATIVE",
            "notes",
            "symbol:desktopcomputer",
            "",
        ]);
        put_args.push(Value::Bool(false));
        put_args.push(Value::Bool(false));
        put_args.push(Value::str("Work"));
        put(&mut profiles, &put_args).unwrap();
        patch(
            &mut profiles,
            &args(&["local-1", "pinned", "true"]),
        )
        .unwrap();
        patch(
            &mut profiles,
            &args(&["local-1", "decorations", "ssd"]),
        )
        .unwrap();
        assert_eq!(profiles.len(), 1);
        assert!(profiles[0].pinned);
        assert_eq!(profiles[0].decorations, "ssd");
        assert_eq!(profiles[0].name, "Lab shell");
    }

    #[test]
    fn search_text_includes_host_and_notes() {
        let mut m = seed()[3].clone();
        m.host = "lab.example".into();
        m.notes = "gpu box".into();
        let hay = crate::fuzzy::searchable_text_for_test(&m);
        assert!(hay.contains("lab.example"));
        assert!(hay.contains("gpu box"));
    }
}
