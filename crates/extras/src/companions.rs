//! Multiple pets, as upstream `src/companion-pets-store.js`, `src/companion-pet-state.js` and
//! `src/companion-pet-hit.js`: a catalog of extra pets, each with its own theme, size and place,
//! the agents assigned to each, and the state each one shows. The main pet keeps every agent
//! that is not assigned to a visible extra pet.

use crate::js;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

const FILE: &str = "companion-pets.json";
const COMPLETION_MS: f64 = 5000.0;

fn is_agent(id: &str) -> bool {
    let b = id.as_bytes();
    !b.is_empty()
        && b.len() <= 128
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_' || *c == b'-')
        && !matches!(
            id,
            "constructor" | "__proto__" | "hasOwnProperty" | "toString" | "valueOf"
        )
}

fn is_theme_key(key: &Value) -> bool {
    key.as_str().is_some_and(|k| {
        !k.trim().is_empty()
            && k.chars().count() <= 255
            && !k
                .chars()
                .any(|c| matches!(c, '\\' | '/' | ':') || (c as u32) < 0x20)
            && k != "."
            && k != ".."
    })
}

fn is_size(size: &Value) -> bool {
    let Some(size) = size.as_str() else {
        return false;
    };
    if matches!(size, "S" | "M" | "L") {
        return true;
    }
    let Some(number) = size.strip_prefix("P:") else {
        return false;
    };
    let shape = {
        let mut parts = number.splitn(2, '.');
        let whole = parts.next().unwrap_or_default();
        let fraction = parts.next();
        !whole.is_empty()
            && whole.bytes().all(|b| b.is_ascii_digit())
            && fraction.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
    };
    shape
        && number
            .parse::<f64>()
            .is_ok_and(|r| (0.3..=30.0).contains(&r))
}

fn pet_name(name: &Value) -> Result<String, String> {
    let name = name.as_str().unwrap_or_default();
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > 64
        || name.chars().any(|c| matches!(c as u32, 0..=0x1f | 0x7f))
    {
        return Err("Invalid pet name".into());
    }
    Ok(trimmed.to_owned())
}

fn display_ok(value: &Value) -> bool {
    let b = &value["bounds"];
    value.is_object()
        && js::finite(b.get("x")).is_some()
        && js::finite(b.get("y")).is_some()
        && js::finite(b.get("width")).is_some_and(|w| w > 0.0)
        && js::finite(b.get("height")).is_some_and(|h| h > 0.0)
}

/// Checks a catalog and drops assignments to pets that are gone, as `validate`.
pub fn validate(mut data: Value) -> Result<Value, String> {
    let invalid = || "Invalid pet catalog".to_string();
    if data["version"] != 1
        || !data["enabled"].is_boolean()
        || !data["pets"].is_array()
        || !data["assignments"].is_object()
    {
        return Err(invalid());
    }
    let mut ids: Vec<String> = Vec::new();
    for pet in data["pets"].as_array_mut().ok_or_else(invalid)? {
        let id = pet["id"].as_str().unwrap_or_default().to_owned();
        let good = id.len() == 8
            && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            && !ids.contains(&id)
            && pet["visible"].is_boolean()
            && is_theme_key(&pet["theme"])
            && is_theme_key(&pet["variant"])
            && is_size(&pet["size"])
            && js::finite(pet.get("x")).is_some()
            && js::finite(pet.get("y")).is_some()
            && pet["positionSaved"].is_boolean()
            && (pet["positionDisplay"].is_null() || display_ok(&pet["positionDisplay"]));
        if !good {
            return Err("Invalid pet".into());
        }
        pet["name"] = pet_name(&pet["name"])?.into();
        ids.push(id);
    }
    let assignments = data["assignments"].as_object_mut().ok_or_else(invalid)?;
    if assignments.keys().any(|agent| !is_agent(agent)) {
        return Err("Invalid tool".into());
    }
    assignments.retain(|_, id| id.as_str().is_some_and(|id| ids.iter().any(|i| i == id)));
    Ok(data)
}

fn empty() -> Value {
    json!({ "version": 1, "enabled": false, "pets": [], "assignments": {} })
}

/// A change to the catalog, as the Settings screen asks for it.
#[derive(Clone, Debug)]
pub enum Op {
    Enable(bool),
    Create(String),
    /// `None` gives the agent back to the main pet.
    Assign {
        agent: String,
        pet: Option<String>,
    },
    Delete(String),
    Visibility(String, bool),
    Rename(String, String),
    Theme(String, String),
    Size(String, String),
    Position {
        pet: String,
        x: f64,
        y: f64,
        display: Value,
    },
}

/// The catalog file, with a backup of the previous version.
pub struct Catalog {
    file: PathBuf,
    data: Value,
    /// A broken file, or one from a newer version, is never overwritten.
    locked: bool,
}

impl Catalog {
    pub fn open(folder: &Path) -> Self {
        let file = folder.join(FILE);
        let mut catalog = Self {
            file: file.clone(),
            data: empty(),
            locked: false,
        };
        for target in [file.clone(), backup(&file)] {
            let text = match std::fs::read_to_string(&target) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) => {
                    catalog.locked = true;
                    break;
                }
            };
            let parsed: Option<Value> = serde_json::from_str(&text).ok();
            if parsed
                .as_ref()
                .and_then(|p| p["version"].as_f64())
                .is_some_and(|v| v > 1.0)
            {
                catalog.locked = true;
                break;
            }
            match parsed.ok_or(()).and_then(|p| validate(p).map_err(drop)) {
                Ok(data) => {
                    if target != file {
                        let _ = js::write_private(&file, data.to_string().as_bytes());
                    }
                    catalog.data = data;
                    catalog.locked = false;
                    break;
                }
                Err(()) => catalog.locked = true,
            }
        }
        catalog
    }

    pub fn snapshot(&self) -> &Value {
        &self.data
    }

    pub fn locked(&self) -> bool {
        self.locked
    }

    /// Applies `op` and saves; the catalog is unchanged when it fails.
    pub fn update(&mut self, op: Op) -> Result<&Value, String> {
        if self.locked {
            return Err("Pet catalog is read-only".into());
        }
        let mut next = self.data.clone();
        let index = |next: &Value, id: &str| {
            next["pets"]
                .as_array()
                .and_then(|pets| pets.iter().position(|p| p["id"] == id))
        };
        match op {
            Op::Enable(on) => next["enabled"] = on.into(),
            _ if next["enabled"] != true => return Err("Multiple Pets is turned off".into()),
            Op::Create(name) => {
                let mut id = js::random_hex(4);
                while index(&next, &id).is_some() {
                    id = js::random_hex(4);
                }
                let pet = json!({
                    "id": id, "name": pet_name(&name.into())?, "visible": true, "theme": "clawd",
                    "variant": "default", "size": "P:9", "x": 0, "y": 0, "positionSaved": false,
                    "positionDisplay": null,
                });
                next["pets"]
                    .as_array_mut()
                    .ok_or("Invalid pet catalog")?
                    .push(pet);
            }
            Op::Assign { agent, pet } => {
                let known = pet.as_ref().is_none_or(|id| index(&next, id).is_some());
                if !is_agent(&agent) || !known {
                    return Err("Invalid assignment".into());
                }
                let assignments = next["assignments"]
                    .as_object_mut()
                    .ok_or("Invalid pet catalog")?;
                match pet {
                    None => {
                        assignments.remove(&agent);
                    }
                    Some(id) => {
                        assignments.insert(agent, id.into());
                    }
                }
            }
            Op::Delete(id)
            | Op::Visibility(id, _)
            | Op::Rename(id, _)
            | Op::Theme(id, _)
            | Op::Size(id, _)
            | Op::Position { pet: id, .. }
                if index(&next, &id).is_none() =>
            {
                return Err("Unknown pet".into());
            }
            Op::Delete(id) => {
                let at = index(&next, &id).unwrap_or_default();
                next["pets"]
                    .as_array_mut()
                    .ok_or("Invalid pet catalog")?
                    .remove(at);
            }
            Op::Visibility(id, visible) => {
                let at = index(&next, &id).unwrap_or_default();
                next["pets"][at]["visible"] = visible.into();
            }
            Op::Rename(id, name) => {
                let at = index(&next, &id).unwrap_or_default();
                next["pets"][at]["name"] = pet_name(&name.into())?.into();
            }
            Op::Theme(id, theme) => {
                let at = index(&next, &id).unwrap_or_default();
                next["pets"][at]["theme"] = theme.into();
                next["pets"][at]["variant"] = "default".into();
            }
            Op::Size(id, size) => {
                let at = index(&next, &id).unwrap_or_default();
                next["pets"][at]["size"] = size.into();
            }
            Op::Position { pet, x, y, display } => {
                let at = index(&next, &pet).unwrap_or_default();
                let p = &mut next["pets"][at];
                p["x"] = js::whole(x);
                p["y"] = js::whole(y);
                p["positionDisplay"] = display;
                p["positionSaved"] = true.into();
            }
        }
        let next = validate(next)?;
        js::write_private(&backup(&self.file), self.data.to_string().as_bytes())
            .map_err(|e| e.to_string())?;
        js::write_private(&self.file, next.to_string().as_bytes()).map_err(|e| e.to_string())?;
        self.data = next;
        Ok(&self.data)
    }
}

fn backup(file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".bak");
    PathBuf::from(name)
}

/// The extra pet that shows `agent`, or `None` for the main pet.
pub fn displayed_on(catalog: &Value, agent: &str) -> Option<String> {
    if catalog["enabled"] != true {
        return None;
    }
    let owner = catalog["assignments"][agent].as_str()?;
    let visible = (catalog["pets"].as_array().into_iter().flatten())
        .any(|p| p["id"] == owner && p["visible"] == true);
    visible.then(|| owner.to_owned())
}

/// One recent event of a session.
#[derive(Clone, Debug)]
pub struct Recent {
    pub event: Option<String>,
    pub state: Option<String>,
    pub at: Option<f64>,
}

/// What a session looks like, as far as an extra pet cares.
#[derive(Clone, Debug)]
pub struct Session {
    pub agent: String,
    pub state: String,
    pub headless: bool,
    pub recent: Vec<Recent>,
    pub awaiting_input_since_stop: bool,
    pub last_stop_at: Option<f64>,
}

/// Everything the projection reads.
pub struct Facts<'a> {
    pub sessions: &'a [Session],
    /// The agents of blocking permission requests still waiting.
    pub waiting_permissions: &'a [String],
    pub quiet: bool,
    pub main_sleeping: bool,
    pub notifications_enabled: &'a dyn Fn(&str) -> bool,
}

fn priority(state: &str) -> f64 {
    match state {
        "error" => 8.0,
        "notification" => 7.0,
        "sweeping" => 6.0,
        "attention" => 5.0,
        "carrying" | "juggling" => 4.0,
        "executing" => 3.5,
        "working" => 3.0,
        "thinking" => 2.0,
        "idle" | "roam" => 1.0,
        _ => 0.0,
    }
}

fn completion(recent: &Recent) -> bool {
    match recent.event.as_deref() {
        Some(e) => matches!(
            e,
            "Stop" | "event_msg:task_complete" | "agentStop" | "stop" | "AfterAgent"
        ),
        None => recent.state.as_deref() == Some("attention"),
    }
}

/// `projectCompanionState`: the state an extra pet shows, and until when for a short one.
pub fn project(pet: &str, catalog: &Value, facts: &Facts, now_ms: f64) -> (String, Option<f64>) {
    let visible = (catalog["pets"].as_array().into_iter().flatten())
        .any(|p| p["id"] == pet && p["visible"] == true);
    if catalog["enabled"] != true || !visible {
        return ("idle".into(), None);
    }
    if facts.quiet {
        return ("sleeping".into(), None);
    }
    let assigned = |agent: &str| catalog["assignments"][agent] == pet;
    if facts
        .waiting_permissions
        .iter()
        .any(|agent| agent != "codex" && assigned(agent))
    {
        return ("notification".into(), None);
    }
    let mut work = "idle".to_owned();
    let mut completed_until: f64 = 0.0;
    for session in facts.sessions {
        if !assigned(&session.agent) || session.headless {
            continue;
        }
        if session.state == "notification" {
            return ("notification".into(), None);
        }
        let working = matches!(
            session.state.as_str(),
            "working" | "executing" | "juggling" | "thinking"
        );
        if working && priority(&session.state) > priority(&work) {
            work.clone_from(&session.state);
        }
        if session.state != "idle" {
            continue;
        }
        let last = (session.recent.iter().rev()).find(|r| {
            r.event.as_deref() != Some("event_msg:token_count")
                && (r.event.is_some() || r.state.as_deref() == Some("attention"))
        });
        if let Some(last) = last
            && matches!(last.event.as_deref(), Some("Notification" | "notification"))
            && (facts.notifications_enabled)(&session.agent)
            && matches!(last.state.as_deref(), Some("attention" | "notification"))
        {
            return ("notification".into(), None);
        }
        if session.awaiting_input_since_stop || last.is_some_and(completion) {
            let stop_at = (session.recent.iter().rev())
                .find(|r| completion(r))
                .map_or(session.last_stop_at, |r| r.at);
            if let Some(stop_at) = stop_at.filter(|s| s.is_finite()) {
                completed_until = completed_until.max(stop_at + COMPLETION_MS);
            }
        }
    }
    if work != "idle" {
        return (work, None);
    }
    if completed_until > now_ms {
        return ("happy".into(), Some(completed_until));
    }
    (
        if facts.main_sleeping {
            "sleeping"
        } else {
            "idle"
        }
        .into(),
        None,
    )
}

/// A pointer counts as on the body 10 points before it reaches it, and leaves 14 points after.
pub const ENTER_MARGIN: f64 = 10.0;
pub const LEAVE_MARGIN: f64 = 14.0;

/// `[left, top, right, bottom]`; `None` is the whole window.
pub fn pointer_on_body(rect: Option<[f64; 4]>, x: f64, y: f64, inside: bool) -> bool {
    let Some([left, top, right, bottom]) = rect else {
        return true;
    };
    let m = if inside { LEAVE_MARGIN } else { ENTER_MARGIN };
    x >= left - m && x <= right + m && y >= top - m && y <= bottom + m
}

/// The catalog's map of agents, for the screens.
pub fn assignments(catalog: &Value) -> Map<String, Value> {
    catalog["assignments"]
        .as_object()
        .cloned()
        .unwrap_or_default()
}
