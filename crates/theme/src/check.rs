// Adapted from clawd-on-desk, Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! The checks of the original's `validateTheme`, with its messages.
//!
//! Accessories, easter eggs and other parts that are not supported yet are not checked.

use serde_json::{Map, Value};

const REQUIRED: [&str; 3] = ["idle", "working", "thinking"];
const FULL_SLEEP: [&str; 4] = ["yawning", "dozing", "collapsing", "waking"];
/// States that may borrow the drawing of another one.
pub const MAY_FALL_BACK: [&str; 7] = [
    "error",
    "attention",
    "notification",
    "sweeping",
    "carrying",
    "sleeping",
    "roam",
];
pub const MAX_HOPS: usize = 3;
const MINI_REQUIRED: [&str; 8] = [
    "mini-idle",
    "mini-enter",
    "mini-enter-sleep",
    "mini-crabwalk",
    "mini-peek",
    "mini-alert",
    "mini-happy",
    "mini-sleep",
];
const MINI_OPTIONAL: [&str; 2] = ["mini-peek-hold", "mini-sleep-peek"];

pub fn check(theme: &Map<String, Value>) -> Vec<String> {
    let mut errors = Vec::new();
    let field = |name: &str| theme.get(name).filter(|value| is_truthy(value));

    if theme.get("schemaVersion").and_then(Value::as_f64) != Some(1.0) {
        let got = text(theme.get("schemaVersion"));
        errors.push(format!("schemaVersion must be 1, got {got}"));
    }
    for name in ["name", "version"] {
        if field(name).is_none() {
            errors.push(format!("missing required field: {name}"));
        }
    }
    if !field("viewBox").is_some_and(has_sides) {
        errors.push("missing or incomplete viewBox (need x, y, width, height)".into());
    }
    check_states(theme, field("states"), &mut errors);
    check_eyes(theme, field("eyeTracking"), &mut errors);

    if let Some(sleep) = theme.get("sleepSequence") {
        let mode = sleep.get("mode");
        if !matches!(mode.and_then(Value::as_str), Some("full" | "direct")) {
            let got = text(mode);
            errors.push(format!(
                "sleepSequence.mode must be \"full\" or \"direct\", got {got}"
            ));
        }
    }
    for group in ["workingTiers", "jugglingTiers"] {
        let tiers = theme.get(group).and_then(Value::as_array);
        for (i, tier) in tiers.into_iter().flatten().enumerate() {
            let named = |file: &Value| file.as_str().is_some_and(|file| !file.is_empty());
            let good = match tier.get("files") {
                None => true,
                Some(Value::Array(files)) => !files.is_empty() && files.iter().all(named),
                Some(_) => false,
            };
            if !good {
                errors.push(format!(
                    "{group}[{i}].files must be a non-empty array of file names when present"
                ));
            }
        }
    }
    check_hints(theme, &mut errors);
    if let Some(flip) = theme
        .get("roamFlipAssets")
        .filter(|flip| !flip.is_boolean())
    {
        errors.push(format!("roamFlipAssets must be a boolean, got {flip}"));
    }
    let idle = theme.get("idleAnimations").and_then(Value::as_array);
    for (i, drawing) in idle.into_iter().flatten().enumerate() {
        if let Some(mirror) = drawing.get("mirrorOnRightSide").filter(|m| !m.is_boolean()) {
            errors.push(format!(
                "idleAnimations[{i}].mirrorOnRightSide must be a boolean, got {mirror}"
            ));
        }
    }
    check_mirrored_files(theme.get("mirroredFiles"), &mut errors);
    check_fallbacks(theme, &mut errors);
    check_mini(theme, &mut errors);
    if field("layout").is_some_and(|layout| !layout.get("contentBox").is_some_and(has_sides)) {
        errors.push("layout.contentBox must include x, y, width, height".into());
    }
    errors
}

fn check_mirrored_files(files: Option<&Value>, errors: &mut Vec<String>) {
    let Some(files) = files else { return };
    let Some(files) = files.as_object() else {
        errors.push(format!(
            "mirroredFiles must be an object mapping a file to its mirrored-display variant, got {files}"
        ));
        return;
    };
    let base = |name: &str| {
        name.rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_string()
    };
    for (from, to) in files {
        match to.as_str().map(base).filter(|to| !to.is_empty()) {
            None => errors.push(format!(
                "mirroredFiles[\"{from}\"] must be a file name, got {to}"
            )),
            Some(to) if to == base(from) => {
                errors.push(format!(
                    "mirroredFiles[\"{from}\"] must name a different file"
                ));
            }
            Some(_) => {}
        }
    }
}

fn check_states(theme: &Map<String, Value>, states: Option<&Value>, errors: &mut Vec<String>) {
    let Some(states) = states else {
        errors.push("missing required field: states".into());
        return;
    };
    let is_drawn = |name: &str| {
        states
            .get(name)
            .is_some_and(|state| !files(state).is_empty())
    };
    for name in REQUIRED.into_iter().filter(|name| !is_drawn(name)) {
        errors.push(format!("states.{name} must be a non-empty array"));
    }
    if !is_drawn("sleeping") && states.get("sleeping").and_then(fallback).is_none() {
        errors.push("states.sleeping must define files or fallbackTo".into());
    }
    if !sleeps_directly(theme) {
        for name in FULL_SLEEP.into_iter().filter(|name| !is_drawn(name)) {
            errors.push(format!(
                "sleepSequence.mode=full requires states.{name} to be a non-empty array"
            ));
        }
    }
}

fn check_eyes(theme: &Map<String, Value>, eyes: Option<&Value>, errors: &mut Vec<String>) {
    let Some(eyes) = eyes.filter(|eyes| eyes.get("enabled").is_some_and(is_truthy)) else {
        return;
    };
    let states = eyes.get("states").and_then(Value::as_array);
    let Some(states) = states.filter(|states| !states.is_empty()) else {
        errors.push(
            "eyeTracking.states must be a non-empty array when eyeTracking.enabled=true".into(),
        );
        return;
    };
    for state in states.iter().filter_map(Value::as_str) {
        let normal = theme.get("states").and_then(|states| states.get(state));
        let mini = || theme.get("miniMode")?.get("states")?.get(state);
        let drawn = normal.filter(|state| !files(state).is_empty());
        for file in drawn.or_else(mini).map_or(&[][..], files) {
            if !file.as_str().is_some_and(|file| file.ends_with(".svg")) {
                let file = text(Some(file));
                errors.push(format!(
                    "eyeTracking state \"{state}\" file \"{file}\" must be .svg"
                ));
            }
        }
    }
}

/// Mini mode is on unless the theme turns it off.
pub fn has_mini(theme: &Map<String, Value>) -> bool {
    let mini = theme.get("miniMode").filter(|mini| mini.is_object());
    mini.is_some_and(|mini| mini.get("supported") != Some(&Value::Bool(false)))
}

fn check_mini(theme: &Map<String, Value>, errors: &mut Vec<String>) {
    if !has_mini(theme) {
        return;
    }
    let states = theme["miniMode"].get("states");
    let state = |name: &str| states.and_then(|states| states.get(name));
    for name in MINI_REQUIRED {
        if !state(name)
            .and_then(Value::as_array)
            .is_some_and(|files| !files.is_empty())
        {
            errors.push(format!(
                "miniMode.supported=true requires miniMode.states.{name} to be a non-empty array"
            ));
        }
    }
    for name in MINI_OPTIONAL {
        let Some(files) = state(name) else { continue };
        let named = |file: &Value| file.as_str().is_some_and(|file| !file.is_empty());
        if !files
            .as_array()
            .is_some_and(|files| !files.is_empty() && files.iter().all(named))
        {
            errors.push(format!(
                "miniMode.states.{name} must be a non-empty array of files when declared"
            ));
        }
    }
}

fn check_hints(theme: &Map<String, Value>, errors: &mut Vec<String>) {
    let Some(completions) = theme.get("completionVisualMap") else {
        return;
    };
    let Some(completions) = completions.as_object() else {
        errors.push("completionVisualMap must be an object when present".into());
        return;
    };
    for (hint, file) in completions {
        let hints = theme.get("displayHintMap");
        if !hints.is_some_and(|hints| hints.get(hint).is_some_and(Value::is_string)) {
            errors.push(format!(
                "completionVisualMap.{hint} must refer to a displayHintMap key"
            ));
        }
        if !file.as_str().is_some_and(is_plain_name) {
            errors.push(format!(
                "completionVisualMap.{hint} must be a safe asset basename"
            ));
        }
    }
}

fn is_plain_name(name: &str) -> bool {
    let mut letters = name.chars();
    let starts_well = letters.next().is_some_and(|c| c.is_ascii_alphanumeric());
    let fine = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    starts_well && name.len() <= 255 && letters.all(fine)
}

fn check_fallbacks(theme: &Map<String, Value>, errors: &mut Vec<String>) {
    let none = Map::new();
    let states = theme.get("states").and_then(Value::as_object);
    let states = states.unwrap_or(&none);
    let named = || states.iter().filter(|(name, _)| !name.starts_with('_'));
    for (name, state) in named() {
        let Some(target) = fallback(state) else {
            continue;
        };
        if !MAY_FALL_BACK.contains(&name.as_str()) {
            errors.push(format!(
                "states.{name}.fallbackTo is only allowed on {}",
                MAY_FALL_BACK.join("/")
            ));
        } else if target.starts_with('_') || !states.contains_key(target) {
            errors.push(format!(
                "states.{name}.fallbackTo target \"{target}\" does not exist"
            ));
        }
    }
    for (name, _) in named() {
        let mut visited = vec![name.as_str()];
        let mut last = name.as_str();
        while let Some(target) = states.get(last).and_then(fallback) {
            if visited.len() > MAX_HOPS {
                errors.push(format!("states.{name}.fallbackTo exceeds 3 hop limit"));
                break;
            }
            if visited.contains(&target) {
                errors.push(format!("states.{name}.fallbackTo forms a cycle"));
                break;
            }
            visited.push(target);
            if target.starts_with('_') || !states.contains_key(target) {
                break;
            }
            last = target;
        }
        if states.get(last).is_none_or(|state| files(state).is_empty()) {
            errors.push(format!(
                "states.{name}.fallbackTo chain does not terminate in real files"
            ));
        }
    }
    if named().next().is_some() && named().all(|(_, state)| files(state).is_empty()) {
        errors.push("theme must declare at least one state with real files".into());
    }
}

/// The drawings of a state, written as a list or as an object with `files`.
pub fn files(state: &Value) -> &[Value] {
    let list = state.as_array().or_else(|| state.get("files")?.as_array());
    list.map_or(&[], Vec::as_slice)
}

pub fn fallback(state: &Value) -> Option<&str> {
    let target = state.get("fallbackTo")?.as_str()?;
    (!target.is_empty()).then_some(target)
}

pub fn sleeps_directly(theme: &Map<String, Value>) -> bool {
    let mode = theme.get("sleepSequence").and_then(|s| s.get("mode"));
    mode.and_then(Value::as_str) == Some("direct")
}

fn has_sides(value: &Value) -> bool {
    let sides = ["x", "y", "width", "height"];
    (sides.iter()).all(|side| value.get(side).is_some_and(|side| !side.is_null()))
}

/// As JavaScript sees it.
pub fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(on) => *on,
        Value::Number(number) => number.as_f64() != Some(0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// As JavaScript writes it in a message.
fn text(value: Option<&Value>) -> String {
    match value {
        None => "undefined".into(),
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
    }
}
