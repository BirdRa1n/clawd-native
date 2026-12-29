//! The owner's settings, as the original's `prefs.js` keeps them: the same 124 keys, defaults
//! and rules, so a file can go from one app to the other. The only writer of the file.
//!
//! Keys of later stages are kept as the file has them (when they are of the right kind) and
//! written back untouched; their stage adds the original's rules for them. Keys this version
//! does not know at all stay in the file too.

pub mod aliases;
pub mod import;
mod overrides;

use clawd_core::shortcuts::Shortcuts;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::{fs, io};

/// The original's schema version.
pub const VERSION: u64 = 21;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Boolean,
    Number,
    Text,
    Object,
    List,
}

#[derive(Debug)]
pub struct Field {
    pub key: String,
    pub kind: Kind,
    pub default: Value,
    /// The only texts it takes, when it has such a list.
    pub choices: Option<Vec<String>>,
    /// Never read from a file nor written to one.
    pub ephemeral: bool,
}

/// In the original's order.
pub static FIELDS: LazyLock<Vec<Field>> = LazyLock::new(|| {
    let schema: Value = serde_json::from_str(include_str!("schema.json")).expect("schema.json");
    let fields = schema["fields"].as_array().expect("fields");
    (fields.iter())
        .map(|field| Field {
            key: field["key"].as_str().expect("key").to_owned(),
            kind: match field["type"].as_str() {
                Some("boolean") => Kind::Boolean,
                Some("number") => Kind::Number,
                Some("string") => Kind::Text,
                Some("array") => Kind::List,
                _ => Kind::Object,
            },
            default: field["default"].clone(),
            choices: (field["choices"].as_array()).map(|choices| {
                (choices.iter())
                    .filter_map(|c| c.as_str().map(String::from))
                    .collect()
            }),
            ephemeral: field["ephemeral"].as_bool() == Some(true),
        })
        .collect()
});

pub fn field(key: &str) -> Option<&'static Field> {
    FIELDS.iter().find(|field| field.key == key)
}

pub fn defaults() -> Map<String, Value> {
    (FIELDS.iter())
        .map(|field| (field.key.clone(), field.default.clone()))
        .collect()
}

fn integer_in(value: &Value, low: f64, high: f64) -> bool {
    value
        .as_f64()
        .is_some_and(|n| n.fract() == 0.0 && (low..=high).contains(&n))
}

fn number_in(value: &Value, low: f64, high: f64) -> bool {
    value.as_f64().is_some_and(|n| (low..=high).contains(&n))
}

/// The original's `validate` function of a plain key; `true` when it has none.
fn checks(key: &str, value: &Value) -> bool {
    let n = value.as_f64();
    match key {
        "savedPixelWidth" | "savedPixelHeight" => n.is_some_and(|n| n >= 0.0),
        "size" => value.as_str().is_some_and(is_size),
        "sessionStaleMs" => integer_in(value, 0.0, 0.0) || integer_in(value, 60e3, 86_400e3),
        "workingStaleMs" => integer_in(value, 30e3, 86_400e3),
        "codexWorkingStaleMs" => integer_in(value, 0.0, 0.0) || integer_in(value, 30e3, 86_400e3),
        "detachedIdleStaleMs" => integer_in(value, 5e3, 300e3),
        "permissionReviewTimeoutMs" => integer_in(value, 250.0, 60e3),
        "notificationBubbleAutoCloseSeconds"
        | "permissionBubbleAutoCloseSeconds"
        | "updateBubbleAutoCloseSeconds" => integer_in(value, 0.0, 3600.0),
        "soundVolume" => number_in(value, 0.0, 1.0),
        "flashIntervalMs" => integer_in(value, 200.0, 2000.0),
        "flashDurationMs" => integer_in(value, 0.0, 60e3),
        "claudeTurnAskReminderMinutes" => integer_in(value, 1.0, 120.0),
        "textScale" => number_in(value, TEXT_SCALE.0, TEXT_SCALE.1),
        _ => true,
    }
}

/// The smallest and largest text scale, as the original.
pub const TEXT_SCALE: (f64, f64) = (0.8, 1.6);

/// `S`, `M`, `L` (from the first versions) or `P:<percent>`.
fn is_size(text: &str) -> bool {
    if matches!(text, "S" | "M" | "L") {
        return true;
    }
    let Some(number) = text.strip_prefix("P:") else {
        return false;
    };
    let (whole, part) = number.split_once('.').unwrap_or((number, "1"));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    digits(whole) && digits(part)
}

fn theme_id(id: &str) -> bool {
    let mut bytes = id.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_alphanumeric())
        && id.len() <= 128
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// The entries of themes whose value passes.
fn per_theme(value: &Value, good: &dyn Fn(&Value) -> bool) -> Value {
    let entries = value.as_object().into_iter().flatten();
    let kept = entries.filter(|(theme, value)| theme_id(theme) && good(value));
    Value::Object(kept.map(|(t, v)| (t.clone(), v.clone())).collect())
}

const HATS: [&str; 8] = [
    "cowboy-hat",
    "western-cowboy-hat",
    "party-hat",
    "wizard-hat",
    "top-hat",
    "santa-hat",
    "pumpkin-hat",
    "halo",
];
const TINTS: [&str; 6] = ["none", "midnight", "gold", "vaporwave", "matcha", "mono"];

/// JavaScript's `Math.round`: halves go up.
fn round(n: f64) -> f64 {
    (n + 0.5).floor()
}

fn window_bounds(value: &Value) -> Value {
    let number = |name: &str| value.get(name).and_then(Value::as_f64);
    let (Some(x), Some(y), Some(width), Some(height)) =
        (number("x"), number("y"), number("width"), number("height"))
    else {
        return Value::Null;
    };
    let [x, y, width, height] = [x, y, width, height].map(round);
    if width <= 0.0 || height <= 0.0 {
        return Value::Null;
    }
    // Whole numbers, written as the original writes them.
    let whole = |n: f64| json!(n as i64);
    json!({"x": whole(x), "y": whole(y), "width": whole(width), "height": whole(height)})
}

/// The original's normalizer of an object or list key, for the keys this version uses;
/// `None` keeps the value as it is.
fn normalize(key: &str, value: &Value) -> Option<Value> {
    let entries = || value.as_object().into_iter().flatten();
    Some(match key {
        "shortcuts" => {
            let shortcuts = Shortcuts::from_saved(value);
            let map = (clawd_core::shortcuts::Action::ALL.into_iter())
                .map(|action| {
                    let written = shortcuts.get(action).map(ToString::to_string);
                    (
                        action.id().to_owned(),
                        written.map_or(Value::Null, Value::from),
                    )
                })
                .collect();
            Value::Object(map)
        }
        "petTint" => match value {
            Value::String(tint) if TINTS.contains(&tint.as_str()) && tint != "none" => {
                json!({"clawd": tint, "cloudling": tint})
            }
            _ => Value::Object(
                entries()
                    .filter(|(theme, tint)| {
                        theme_id(theme)
                            && tint
                                .as_str()
                                .is_some_and(|t| TINTS.contains(&t) && t != "none")
                    })
                    .map(|(theme, tint)| (theme.clone(), tint.clone()))
                    .collect(),
            ),
        },
        "petAccessory" => per_theme(value, &|id| {
            id.as_str().is_some_and(|id| HATS.contains(&id))
        }),
        "petMouthAccessory" => per_theme(value, &|id| id == "cigarette"),
        "holidayAccessoryEnabled" => per_theme(value, &|on| on == &Value::Bool(true)),
        "themeAppearance" => Value::Object(
            entries()
                .filter(|(theme, look)| {
                    theme_id(theme) && matches!(look.as_str(), Some("light" | "dark"))
                })
                .map(|(theme, look)| (theme.clone(), look.clone()))
                .collect(),
        ),
        "themeVariant" => Value::Object(
            entries()
                .filter(|(theme, variant)| {
                    !theme.is_empty() && variant.as_str().is_some_and(|v| !v.is_empty())
                })
                .map(|(theme, variant)| (theme.clone(), variant.clone()))
                .collect(),
        ),
        "themeOverrides" => overrides::normalize(value),
        "sessionAliases" => {
            let since = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
            aliases::normalize(value, since.as_millis() as u64)
        }
        "textScaleByDisplay" => Value::Object(
            entries()
                .filter(|(display, scale)| {
                    !display.trim().is_empty() && number_in(scale, TEXT_SCALE.0, TEXT_SCALE.1)
                })
                .take(16)
                .map(|(display, scale)| (display.clone(), scale.clone()))
                .collect(),
        ),
        "settingsWindowBounds" | "dashboardWindowBounds" => window_bounds(value),
        _ => return None,
    })
}

/// The value as the original would keep it, or `None` when it would use the default.
pub fn validate_value(key: &str, value: &Value) -> Option<Value> {
    let field = field(key)?;
    if field.ephemeral {
        return None;
    }
    let value = match field.kind {
        Kind::Object | Kind::List => normalize(key, value).unwrap_or_else(|| value.clone()),
        _ => value.clone(),
    };
    let right_kind = matches!(
        (field.kind, &value),
        (Kind::Boolean, Value::Bool(_))
            | (Kind::Number, Value::Number(_))
            | (Kind::Text, Value::String(_))
            | (Kind::Object, Value::Object(_))
            | (Kind::List, Value::Array(_))
    );
    let chosen = |choices: &Vec<String>| {
        value
            .as_str()
            .is_some_and(|v| choices.iter().any(|c| c == v))
    };
    (right_kind && field.choices.as_ref().is_none_or(chosen) && checks(key, &value))
        .then_some(value)
}

/// The rules between keys, after each key was checked alone.
fn between(out: &mut Map<String, Value>) {
    // *Auto-approve* lasts one run.
    if out["permissionAutomationMode"] == "unattended" {
        out["permissionAutomationMode"] = json!("auto-tools");
    }
    let session = out["sessionStaleMs"].as_f64().unwrap_or(0.0);
    if session > 0.0 && out["workingStaleMs"].as_f64().is_some_and(|w| w > session) {
        out["workingStaleMs"] = out["sessionStaleMs"].clone();
    }
    if out["freeRoam"] == true && out["idleActivities"] == true {
        out["idleActivities"] = json!(false);
    }
}

/// Any value made a whole set of settings, as the original's `validate`.
pub fn validate(raw: &Value) -> Map<String, Value> {
    let mut out = defaults();
    if let Some(raw) = raw.as_object() {
        for (key, value) in raw {
            if let Some(value) = validate_value(key, value) {
                out.insert(key.clone(), value);
            }
        }
    }
    between(&mut out);
    out
}

/// Why a change was not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Not one of the 124 keys.
    Unknown,
    /// Not a value this key takes.
    Invalid,
    /// The file is from a newer version, or could not be read: it is never overwritten.
    Locked,
    /// Writing failed; nothing changed.
    Write(String),
}

/// The settings file.
pub struct Store {
    path: PathBuf,
    values: Map<String, Value>,
    /// Keys the schema does not have, written back as they were.
    extra: Map<String, Value>,
    locked: bool,
    fresh: bool,
    /// Schema keys the file holds, or that were set since.
    saved: std::collections::HashSet<String>,
}

/// Names that builds of this app used before it followed the original's schema.
const RENAMED: [(&str, &str); 5] = [
    ("roam", "freeRoam"),
    ("muted", "soundMuted"),
    ("alwaysOnTop", "petAlwaysOnTop"),
    ("hideInFullscreen", "fullscreenAutoHide"),
    ("keepSize", "keepSizeAcrossDisplays"),
];

/// A file of an earlier build has no version; it is renamed to the original's keys.
fn rename_earlier(raw: &mut Map<String, Value>) {
    if raw.contains_key("version") {
        return;
    }
    for (old, new) in RENAMED {
        if let Some(value) = raw.remove(old) {
            raw.entry(new).or_insert(value);
        }
    }
    if let Some(share) = raw.get("size").and_then(Value::as_f64) {
        raw.insert("size".into(), json!(format!("P:{share}")));
    }
    raw.insert("version".into(), json!(VERSION));
}

impl Store {
    /// A missing file is the defaults. A file that is not a settings object is copied aside
    /// as `.bak` and replaced on the next change. One from a newer version, or one that
    /// cannot be read, is never written.
    pub fn load(path: PathBuf) -> Self {
        let mut store = Self {
            values: validate(&Value::Null),
            extra: Map::new(),
            locked: false,
            fresh: false,
            saved: Default::default(),
            path,
        };
        let bytes = match fs::read(&store.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                store.fresh = true;
                return store;
            }
            Err(_) => {
                store.locked = true;
                return store;
            }
        };
        let Ok(Value::Object(mut raw)) = serde_json::from_slice(&bytes) else {
            let _ = fs::copy(&store.path, bak(&store.path));
            return store;
        };
        rename_earlier(&mut raw);
        store.locked = raw["version"].as_f64().is_some_and(|v| v > VERSION as f64);
        store.values = validate(&Value::Object(raw.clone()));
        store.saved = (raw.keys())
            .filter(|key| field(key).is_some())
            .cloned()
            .collect();
        store.extra = raw
            .into_iter()
            .filter(|(key, _)| field(key).is_none())
            .collect();
        store
    }

    /// There was no file.
    pub fn is_fresh(&self) -> bool {
        self.fresh
    }

    /// The value of one of the 124 keys.
    pub fn get(&self, key: &str) -> &Value {
        self.values.get(key).unwrap_or(&Value::Null)
    }

    pub fn flag(&self, key: &str) -> bool {
        self.get(key) == &Value::Bool(true)
    }

    pub fn text(&self, key: &str) -> &str {
        self.get(key).as_str().unwrap_or_default()
    }

    pub fn number(&self, key: &str) -> f64 {
        self.get(key).as_f64().unwrap_or_default()
    }

    /// The file holds this key: it was chosen, and is not only the default.
    pub fn is_saved(&self, key: &str) -> bool {
        self.saved.contains(key)
    }

    /// A key the schema does not have.
    pub fn extra(&self, key: &str) -> Option<&Value> {
        self.extra.get(key)
    }

    /// Changes a key and writes the file; on any refusal nothing changes.
    pub fn set(&mut self, key: &str, value: Value) -> Result<(), Refused> {
        if field(key).is_none() {
            return Err(Refused::Unknown);
        }
        let value = validate_value(key, &value).ok_or(Refused::Invalid)?;
        let mut next = self.values.clone();
        next.insert(key.into(), value);
        between(&mut next);
        let mut saved = self.saved.clone();
        saved.insert(key.into());
        // What a rule between keys changed was chosen too.
        let changed = (next.iter()).filter(|(k, v)| self.values.get(*k) != Some(*v));
        saved.extend(changed.map(|(k, _)| k.clone()));
        self.commit(next, self.extra.clone(), saved)
    }

    /// Sets or removes a key of this app's own, outside the schema.
    pub fn set_extra(&mut self, key: &str, value: Option<Value>) -> Result<(), Refused> {
        if field(key).is_some() {
            return Err(Refused::Unknown);
        }
        let mut extra = self.extra.clone();
        match value {
            Some(value) => extra.insert(key.into(), value),
            None => extra.remove(key),
        };
        self.commit(self.values.clone(), extra, self.saved.clone())
    }

    /// Writes the keys that were chosen and nothing that is only a default, so a default stays
    /// one; the original reads a missing key as its default too.
    fn commit(
        &mut self,
        values: Map<String, Value>,
        extra: Map<String, Value>,
        saved: std::collections::HashSet<String>,
    ) -> Result<(), Refused> {
        if self.locked {
            return Err(Refused::Locked);
        }
        let mut file: Map<String, Value> = (values.iter())
            .filter(|(key, _)| saved.contains(*key))
            .filter(|(key, _)| field(key).is_some_and(|field| !field.ephemeral))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        file.insert("version".into(), json!(VERSION));
        file.extend(extra.clone());
        write(&self.path, &Value::Object(file))
            .map_err(|error| Refused::Write(error.to_string()))?;
        self.values = values;
        self.extra = extra;
        self.saved = saved;
        self.fresh = false;
        Ok(())
    }
}

fn bak(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".bak");
    PathBuf::from(name)
}

/// Replaces the file in one step, so a crash never leaves half of it.
fn write(path: &Path, value: &Value) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
    let mut name = path.as_os_str().to_owned();
    name.push(".tmp");
    let temporary = PathBuf::from(name);
    fs::write(&temporary, serde_json::to_vec_pretty(value)?)?;
    fs::rename(&temporary, path)
}
