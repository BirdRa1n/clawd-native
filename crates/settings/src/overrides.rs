// Adapted from src/prefs.js of clawd-on-desk,
// Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! What is kept of `themeOverrides`: the owner's changes to each theme's drawings, times and
//! sounds.

use serde_json::{Map, Value, json};

type Object = Map<String, Value>;

const GROUPS: [&str; 7] = [
    "states",
    "tiers",
    "timings",
    "idleAnimations",
    "reactions",
    "hitbox",
    "sounds",
];
const REACTIONS: [&str; 5] = ["drag", "clickLeft", "clickRight", "annoyed", "double"];

pub fn normalize(value: &Value) -> Value {
    let themes = entries(Some(value));
    let clean = themes.filter_map(|(id, theme)| {
        let theme = one_theme(theme.as_object()?);
        (!theme.is_empty()).then(|| (id.clone(), Value::Object(theme)))
    });
    Value::Object(clean.collect())
}

fn one_theme(theme: &Object) -> Object {
    // Older files have the states directly under the theme.
    let mut states: Object = (theme.iter())
        .filter(|(key, _)| !GROUPS.contains(&key.as_str()))
        .filter_map(|(key, entry)| Some((key.clone(), slot(entry, true)?)))
        .collect();
    states.extend(slots(theme.get("states"), true));

    let of = |group: &str, key: &str| theme.get(group).and_then(|group| group.get(key));
    let mut tiers = Object::new();
    for group in ["workingTiers", "jugglingTiers"] {
        put(&mut tiers, group, slots(of("tiers", group), false));
    }
    let mut timings = Object::new();
    let times = entries(of("timings", "autoReturn"))
        .filter(|(state, time)| !state.is_empty() && time.is_number())
        .map(|(state, time)| (state.clone(), time.clone()));
    put(&mut timings, "autoReturn", times.collect());
    let mut hitbox = Object::new();
    let wide = entries(of("hitbox", "wide"))
        .filter(|(file, on)| !file.is_empty() && on.is_boolean())
        .map(|(file, on)| (file.clone(), on.clone()));
    put(&mut hitbox, "wide", wide.collect());

    let mut reactions = slots(theme.get("reactions"), false);
    reactions.retain(|key, _| REACTIONS.contains(&key.as_str()));
    // It plays for as long as the pet is held.
    if let Some(Value::Object(drag)) = reactions.get_mut("drag") {
        drag.remove("durationMs");
        if drag.is_empty() {
            reactions.remove("drag");
        }
    }

    let mut clean = Object::new();
    put(&mut clean, "states", states);
    put(&mut clean, "tiers", tiers);
    put(&mut clean, "timings", timings);
    put(
        &mut clean,
        "idleAnimations",
        slots(theme.get("idleAnimations"), false),
    );
    put(&mut clean, "reactions", reactions);
    put(&mut clean, "hitbox", hitbox);
    let sounds = entries(theme.get("sounds"))
        .filter(|(name, _)| is_sound_name(name))
        .filter_map(|(name, entry)| Some((name.clone(), sound(entry)?)));
    put(&mut clean, "sounds", sounds.collect());
    clean
}

fn entries(value: Option<&Value>) -> impl Iterator<Item = (&String, &Value)> {
    value.and_then(Value::as_object).into_iter().flatten()
}

fn put(into: &mut Object, key: &str, group: Object) {
    if !group.is_empty() {
        into.insert(key.into(), Value::Object(group));
    }
}

fn slots(group: Option<&Value>, may_be_off: bool) -> Object {
    entries(group)
        .filter(|(key, _)| !key.is_empty())
        .filter_map(|(key, entry)| Some((key.clone(), slot(entry, may_be_off)?)))
        .collect()
}

fn slot(entry: &Value, may_be_off: bool) -> Option<Value> {
    let entry = entry.as_object()?;
    let mut clean = Object::new();
    if may_be_off && entry.get("disabled") == Some(&Value::Bool(true)) {
        clean.insert("disabled".into(), json!(true));
    }
    for key in ["file", "sourceThemeId"] {
        if let Some(text) = entry
            .get(key)
            .filter(|v| v.as_str().is_some_and(|t| !t.is_empty()))
        {
            clean.insert(key.into(), text.clone());
        }
    }
    if let Some(time) = entry.get("durationMs").filter(|time| time.is_number()) {
        clean.insert("durationMs".into(), time.clone());
    }
    let fade = entries(entry.get("transition"))
        .filter(|(side, time)| matches!(side.as_str(), "in" | "out") && time.is_number())
        .map(|(side, time)| (side.clone(), time.clone()));
    put(&mut clean, "transition", fade.collect());
    (!clean.is_empty()).then_some(Value::Object(clean))
}

/// It names the file the sound is copied to.
fn is_sound_name(name: &str) -> bool {
    let safe = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-');
    !name.is_empty() && name.bytes().all(safe)
}

fn sound(entry: &Value) -> Option<Value> {
    let name = |key: &str| {
        let name = entry.get(key)?.as_str()?.rsplit(['/', '\\']).next()?;
        (!matches!(name, "" | "." | "..")).then_some(name)
    };
    let mut clean = json!({"file": name("file")?});
    if let Some(original) = name("originalName") {
        clean["originalName"] = original.chars().take(256).collect::<String>().into();
    }
    Some(clean)
}
