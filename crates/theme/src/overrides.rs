// Adapted from src/theme-variants.js, src/settings-actions-theme-overrides.js and
// src/settings-animation-overrides-main.js of clawd-on-desk,
// Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! The owner's changes to a theme (`themeOverrides`): how they patch `theme.json`, how each one
//! is saved, and the animations there are to change.

use crate::check::{MAX_HOPS, MAY_FALL_BACK};
use crate::variants::deep_merge;
use crate::{Theme, Tier};
use clawd_core::State;
use serde_json::{Map, Value, json};

type Object = Map<String, Value>;

/// Shortest and longest time the owner can give a drawing, in milliseconds.
pub const TIMES: (u64, u64) = (500, 60_000);
const TIERS: [&str; 2] = ["workingTiers", "jugglingTiers"];
const REACTIONS: [&str; 5] = ["drag", "clickLeft", "clickRight", "annoyed", "double"];
/// The drawings that can be switched off, in the order the window lists them.
pub const CAN_BE_OFF: [State; 5] = [
    State::Error,
    State::Notification,
    State::Sweeping,
    State::Attention,
    State::Carrying,
];

/// `theme.json`, after its variant, as the owner wants it. `overrides` is one theme's part.
pub fn apply_overrides(raw: &Object, overrides: &Value) -> Object {
    let mut patched = raw.clone();
    let mut fades = Vec::new();
    states(&mut patched, overrides, &mut fades);
    for group in TIERS {
        tiers(&mut patched, group, overrides, &mut fades);
    }
    let times = &overrides["timings"]["autoReturn"];
    if times.is_object() {
        let numbers = entries(times).filter(|(_, time)| time.is_number());
        let times: Object = numbers.map(|(k, v)| (k.clone(), v.clone())).collect();
        let timings = object(&mut patched, "timings");
        let merged = json!({ "autoReturn": times });
        *timings = deep_merge(timings, merged.as_object().expect("it is one"));
    }
    wide_files(&mut patched, &overrides["hitbox"]["wide"]);
    reactions(&mut patched, overrides, &mut fades);
    idle_drawings(&mut patched, overrides, &mut fades);
    for (file, fade) in fades {
        let sides = entries(&fade).filter(|(side, time)| is_side(side) && time.is_number());
        let sides: Object = sides.map(|(k, v)| (k.clone(), v.clone())).collect();
        let name = base_name(&file);
        if !name.is_empty() && !sides.is_empty() {
            object(object(&mut patched, "transitions"), name).extend(sides);
        }
    }
    patched
}

/// A drawing and how it now fades.
type Fades = Vec<(String, Value)>;

fn entries(value: &Value) -> impl Iterator<Item = (&String, &Value)> {
    value.as_object().into_iter().flatten()
}

/// The object under `key`, made if there is none.
fn object<'a>(of: &'a mut Object, key: &str) -> &'a mut Object {
    let value = of.entry(key).or_insert_with(|| json!({}));
    if !value.is_object() {
        *value = json!({});
    }
    value.as_object_mut().expect("just made")
}

fn is_side(side: &str) -> bool {
    matches!(side, "in" | "out")
}

fn base_name(file: &str) -> &str {
    file.rsplit(['/', '\\']).next().unwrap_or_default()
}

fn text<'a>(of: &'a Value, key: &str) -> Option<&'a str> {
    of.get(key)?.as_str().filter(|text| !text.is_empty())
}

fn states(patched: &mut Object, overrides: &Value, fades: &mut Fades) {
    for (name, entry) in entries(&overrides["states"]) {
        if !entry.is_object() {
            continue;
        }
        let file = text(entry, "file");
        let has = |of: Option<&Value>| of.is_some_and(|states| states.get(name).is_some());
        let mini = patched.get("miniMode").and_then(|mini| mini.get("states"));
        let states = if has(patched.get("states")) {
            object(patched, "states")
        } else if has(mini) {
            object(object(patched, "miniMode"), "states")
        } else if MAY_FALL_BACK.contains(&name.as_str()) {
            object(patched, "states")
        } else {
            continue;
        };
        let state = states.get(name).cloned().unwrap_or_else(|| json!([]));
        let own = state.as_array().or_else(|| state["files"].as_array());
        let mut files = own.cloned().unwrap_or_default();
        if let Some(file) = file {
            match files.first_mut() {
                Some(first) => *first = file.into(),
                None => files.push(file.into()),
            }
        }
        let Some(first) = files.first() else { continue };
        fades.extend(fade_of(entry, first.as_str().unwrap_or_default()));
        let next = match state {
            Value::Object(mut state) => {
                state.insert("files".into(), files.into());
                Value::Object(state)
            }
            _ => files.into(),
        };
        states.insert(name.clone(), next);
    }
}

fn fade_of(entry: &Value, file: &str) -> Option<(String, Value)> {
    let fade = entry.get("transition").filter(|fade| fade.is_object())?;
    Some((file.into(), fade.clone()))
}

fn tier_files(tier: &Value) -> Vec<&str> {
    let many = tier["files"].as_array().into_iter().flatten();
    let many: Vec<&str> = many
        .filter_map(Value::as_str)
        .filter(|file| !file.is_empty())
        .collect();
    if many.is_empty() {
        text(tier, "file").into_iter().collect()
    } else {
        many
    }
}

/// The name of the file a tier is known by in the owner's changes.
pub(crate) fn tier_key(tier: &Value) -> &str {
    let key = text(tier, "file").or_else(|| tier_files(tier).first().copied());
    base_name(key.unwrap_or_default())
}

fn tiers(patched: &mut Object, group: &str, overrides: &Value, fades: &mut Fades) {
    let Some(Value::Array(tiers)) = patched.get_mut(group) else {
        return;
    };
    for (original, entry) in entries(&overrides["tiers"][group]) {
        let known = |tier: &&mut Value| tier.is_object() && tier_key(tier) == base_name(original);
        let Some(tier) = tiers.iter_mut().find(known).filter(|_| entry.is_object()) else {
            continue;
        };
        if let Some(file) = text(entry, "file") {
            if tier["files"].as_array().is_some_and(|all| !all.is_empty()) {
                let rest = tier_files(tier).into_iter().skip(1);
                tier["files"] = std::iter::once(file).chain(rest).collect();
            }
            tier["file"] = file.into();
        }
        let first = text(entry, "file").or_else(|| tier_files(tier).first().copied());
        fades.extend(fade_of(entry, first.unwrap_or_default()));
    }
}

fn wide_files(patched: &mut Object, wide: &Value) {
    if entries(wide).next().is_none() {
        return;
    }
    let own = patched.get("wideHitboxFiles").and_then(Value::as_array);
    let own = own.into_iter().flatten().filter_map(Value::as_str);
    let mut files: Vec<String> = Vec::new();
    for file in own.map(base_name) {
        if !files.iter().any(|known| known == file) {
            files.push(file.into());
        }
    }
    for (file, on) in entries(wide) {
        let file = base_name(file);
        let known = files.iter().any(|known| known == file);
        if on == true && !known && !file.is_empty() {
            files.push(file.into());
        } else if on != true {
            files.retain(|known| known != file);
        }
    }
    patched.insert("wideHitboxFiles".into(), files.into());
}

fn set_duration(of: &mut Value, entry: &Value) {
    if let Some(time) = entry.get("durationMs").filter(|time| time.is_number()) {
        of["duration"] = time.clone();
    }
}

fn reactions(patched: &mut Object, overrides: &Value, fades: &mut Fades) {
    let Some(Value::Object(reactions)) = patched.get_mut("reactions") else {
        return;
    };
    for (key, entry) in entries(&overrides["reactions"]) {
        let reaction = reactions.get_mut(key).filter(|own| own.is_object());
        let Some(reaction) = reaction.filter(|_| entry.is_object()) else {
            continue;
        };
        if let Some(file) = text(entry, "file") {
            match reaction.get_mut("files").and_then(Value::as_array_mut) {
                Some(files) if !files.is_empty() => files[0] = file.into(),
                _ => reaction["file"] = file.into(),
            }
        }
        set_duration(reaction, entry);
        let first = text(entry, "file")
            .or_else(|| text(reaction, "file"))
            .or_else(|| reaction.get("files")?.get(0)?.as_str());
        fades.extend(first.and_then(|first| fade_of(entry, first)));
    }
}

fn idle_drawings(patched: &mut Object, overrides: &Value, fades: &mut Fades) {
    let Some(Value::Array(drawings)) = patched.get_mut("idleAnimations") else {
        return;
    };
    for (original, entry) in entries(&overrides["idleAnimations"]) {
        let known = |own: &&mut Value| {
            text(own, "file").is_some_and(|file| base_name(file) == base_name(original))
        };
        let drawing = drawings.iter_mut().find(known);
        let Some(drawing) = drawing.filter(|_| entry.is_object()) else {
            continue;
        };
        if let Some(file) = text(entry, "file") {
            drawing["file"] = file.into();
        }
        set_duration(drawing, entry);
        fades.extend(fade_of(entry, text(drawing, "file").unwrap_or_default()));
    }
}

/// One animation of a theme, by where its change is saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Slot {
    State(String),
    /// `workingTiers` or `jugglingTiers`, and the theme's own file.
    Tier(String, String),
    /// One of the drawings of an idle pet, by the theme's own file.
    Idle(String),
    Reaction(String),
}

/// `None` goes back to the theme's own.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    File(Option<String>),
    /// In and out, in milliseconds; the theme's own is not saved.
    Fade {
        to: Option<[f64; 2]>,
        default: Option<[f64; 2]>,
    },
    /// How long a one-shot state stays.
    AutoReturn(Option<u64>),
    /// How long an idle drawing or a reaction plays.
    Duration(Option<u64>),
}

/// The changes of every theme after one more. The error is for the log: the window does not
/// offer what is refused.
pub fn edit(all: &Value, theme: &str, slot: &Slot, change: Change) -> Result<Value, String> {
    let refused = |why: &str| Err(format!("{slot:?}: {why}"));
    let in_range = |time: &Option<u64>| time.is_none_or(|t| (TIMES.0..=TIMES.1).contains(&t));
    let path: [&str; 3] = match slot {
        Slot::State(state) if !state.is_empty() => ["states", "", state],
        Slot::Tier(group, file) if TIERS.contains(&group.as_str()) && !file.is_empty() => {
            ["tiers", group, file]
        }
        Slot::Idle(file) if !file.is_empty() => ["idleAnimations", "", file],
        Slot::Reaction(key) if REACTIONS.contains(&key.as_str()) => ["reactions", "", key],
        _ => return refused("no such animation"),
    };
    match &change {
        Change::File(Some(file)) if file.is_empty() => return refused("no file"),
        Change::Fade { to: Some(fade), .. } if fade.iter().any(|t| !t.is_finite() || *t < 0.0) => {
            return refused("a fade cannot take less than nothing");
        }
        Change::AutoReturn(_) if !matches!(slot, Slot::State(_)) => {
            return refused("only states leave on their own");
        }
        Change::Duration(_)
            if !matches!(slot, Slot::Idle(_) | Slot::Reaction(_))
                || *slot == Slot::Reaction("drag".into()) =>
        {
            return refused("it has no duration");
        }
        Change::AutoReturn(time) | Change::Duration(time) if !in_range(time) => {
            return refused("the time is out of range");
        }
        _ => {}
    }
    Ok(with_theme(all, theme, |own| {
        let at = |own: &mut Object, key: &str, value: Option<Value>| {
            let group = object(own, path[0]);
            let group = if path[1].is_empty() {
                group
            } else {
                object(group, path[1])
            };
            set(object(group, path[2]), key, value);
        };
        match change {
            Change::File(file) => {
                if file.is_none() {
                    at(own, "sourceThemeId", None);
                }
                at(own, "file", file.map(Value::from));
            }
            Change::Fade { to, default } => {
                let to = to.filter(|to| default.as_ref() != Some(to));
                let fade = to.map(|[i, o]| json!({"in": number(i), "out": number(o)}));
                at(own, "transition", fade);
            }
            Change::Duration(time) => at(own, "durationMs", time.map(Value::from)),
            Change::AutoReturn(time) => {
                let times = object(object(own, "timings"), "autoReturn");
                set(times, path[2], time.map(Value::from));
            }
        }
    }))
}

/// Whether this state's drawing and sound are skipped. Only the one-shot ones can be.
pub fn switch_off(all: &Value, theme: &str, state: &str, off: bool) -> Result<Value, String> {
    if !CAN_BE_OFF.iter().any(|known| known.name() == state) {
        return Err(format!("{state} cannot be switched off"));
    }
    Ok(with_theme(all, theme, |own| {
        let entry = object(object(own, "states"), state);
        set(entry, "disabled", off.then_some(Value::Bool(true)));
    }))
}

/// Whether the click area is the wide one while this drawing shows.
pub fn set_wide(all: &Value, theme: &str, file: &str, wide: Option<bool>) -> Value {
    with_theme(all, theme, |own| {
        let files = object(object(own, "hitbox"), "wide");
        set(files, file, wide.map(Value::from));
    })
}

/// The file, in this theme's folder of picked sounds, and the name it had where it came from.
pub fn set_sound(
    all: &Value,
    theme: &str,
    name: &str,
    file: Option<(&str, Option<&str>)>,
) -> Value {
    with_theme(all, theme, |own| {
        let sound = file.map(|(file, original)| match original {
            Some(original) => json!({"file": file, "originalName": original}),
            None => json!({"file": file}),
        });
        set(object(own, "sounds"), name, sound);
    })
}

pub fn reset(all: &Value, theme: &str) -> Value {
    with_theme(all, theme, Object::clear)
}

/// The one-shot states switched off in one theme's changes.
pub fn switched_off(overrides: &Value) -> Vec<State> {
    let off = |state: &State| overrides["states"][state.name()]["disabled"] == true;
    CAN_BE_OFF.into_iter().filter(off).collect()
}

fn with_theme(all: &Value, theme: &str, change: impl FnOnce(&mut Object)) -> Value {
    let mut all = all.as_object().cloned().unwrap_or_default();
    let own = object(&mut all, theme);
    change(own);
    drop_empty(own);
    if own.is_empty() {
        all.remove(theme);
    }
    Value::Object(all)
}

fn drop_empty(of: &mut Object) {
    of.retain(|_, value| match value {
        Value::Object(inner) => {
            drop_empty(inner);
            !inner.is_empty()
        }
        _ => true,
    });
}

fn set(of: &mut Object, key: &str, value: Option<Value>) {
    match value {
        Some(value) => of.insert(key.into(), value),
        None => of.remove(key),
    };
}

/// Whole numbers are written as the original writes them.
fn number(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        json!(n as i64)
    } else {
        json!(n)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Work,
    Idle,
    Interrupts,
    Sleep,
    Reactions,
    Mini,
}

impl Section {
    /// The original's name.
    pub fn id(self) -> &'static str {
        match self {
            Self::Work => "work",
            Self::Idle => "idle",
            Self::Interrupts => "interrupts",
            Self::Sleep => "sleep",
            Self::Reactions => "reactions",
            Self::Mini => "mini",
        }
    }
}

/// An animation the owner can change, as it is now. Times in milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub section: Section,
    pub slot: Slot,
    pub file: String,
    /// The theme's own file.
    pub own_file: String,
    pub fade: [f64; 2],
    /// For the same drawing, without the owner's changes.
    pub own_fade: [f64; 2],
    pub auto_return: Option<f64>,
    pub duration: Option<f64>,
    /// `None` for reactions, which have no click area of their own.
    pub wide: Option<bool>,
    /// The state whose drawing it shows, without one of its own.
    pub borrows: Option<String>,
    /// From how many sessions or subagents, and up to how many.
    pub sessions: Option<(u64, Option<u64>)>,
}

const MINI: [&str; 11] = [
    "mini-idle",
    "mini-enter",
    "mini-enter-sleep",
    "mini-crabwalk",
    "mini-peek",
    "mini-peek-hold",
    "mini-working",
    "mini-alert",
    "mini-happy",
    "mini-sleep",
    "mini-sleep-peek",
];

/// The animations of a theme: `base` without the owner's changes, `shown` with them.
pub fn slots(base: &Theme, shown: &Theme) -> Vec<Card> {
    let mut cards = Vec::new();
    let card = |section, slot, file: &str, own_file: &str| {
        let fade = |theme: &Theme| theme.transitions.get(file).copied().unwrap_or_default();
        Card {
            section,
            slot,
            file: file.into(),
            own_file: own_file.into(),
            fade: fade(shown),
            own_fade: fade(base),
            auto_return: None,
            duration: None,
            wide: Some(shown.wide_hitbox_files.iter().any(|wide| wide == file)),
            borrows: None,
            sessions: None,
        }
    };
    let state = |section, name: &str| {
        let (file, from) = resolve(shown, name)?;
        let own = resolve(base, name).map_or(file, |(own, _)| own);
        Some(Card {
            auto_return: shown.timings.auto_return.get(name).copied(),
            borrows: (from != name).then(|| from.to_owned()),
            ..card(section, Slot::State(name.into()), file, own)
        })
    };
    let has = |name: &str| (shown.states.get(name)).is_some_and(|state| !state.files.is_empty());

    cards.extend(state(Section::Work, "thinking"));
    cards.extend(
        has("executing")
            .then(|| state(Section::Work, "executing"))
            .flatten(),
    );
    let groups = [
        (TIERS[0], &base.working_tiers, &shown.working_tiers),
        (TIERS[1], &base.juggling_tiers, &shown.juggling_tiers),
    ];
    for (group, own, tiers) in groups {
        let mut above: Option<u64> = None;
        for (own, tier) in own.iter().zip(tiers) {
            let from = tier.from as u64;
            let slot = Slot::Tier(group.into(), own.key.clone());
            let first = |tier: &Tier| tier.files.first().cloned().unwrap_or_default();
            cards.push(Card {
                sessions: Some((from, above.map(|above| from.max(above.saturating_sub(1))))),
                ..card(Section::Work, slot, &first(tier), &first(own))
            });
            above = Some(from);
        }
    }

    let eyes = &shown.eye_tracking;
    let follows = eyes.enabled && eyes.states.iter().any(|state| state == "idle");
    if follows || shown.idle_animations.is_empty() {
        cards.extend(state(Section::Idle, "idle"));
    } else {
        for (own, drawing) in base.idle_animations.iter().zip(&shown.idle_animations) {
            let slot = Slot::Idle(own.file.clone());
            cards.push(Card {
                duration: Some(drawing.duration),
                ..card(Section::Idle, slot, &drawing.file, &own.file)
            });
        }
    }
    cards.extend(state(Section::Idle, "roam"));
    for name in ["error", "attention", "notification", "sweeping", "carrying"] {
        cards.extend(state(Section::Interrupts, name));
    }
    let falls_asleep = ["yawning", "dozing", "collapsing"];
    for name in falls_asleep.iter().filter(|_| !shown.direct_sleep) {
        cards.extend(state(Section::Sleep, name));
    }
    cards.extend(state(Section::Sleep, "sleeping"));
    cards.extend(
        has("waking")
            .then(|| state(Section::Sleep, "waking"))
            .flatten(),
    );

    for key in REACTIONS {
        let file = |theme: &Theme| theme.reactions.get(key)?.files.first().cloned();
        let Some(file) = file(shown).zip(file(base)) else {
            continue;
        };
        let duration = shown.reactions[key].duration;
        cards.push(Card {
            duration: duration.filter(|_| key != "drag"),
            wide: None,
            ..card(
                Section::Reactions,
                Slot::Reaction(key.into()),
                &file.0,
                &file.1,
            )
        });
    }
    let mini = |theme: &Theme, name: &str| {
        let mini = theme.mini_mode.as_ref()?;
        mini.states.get(name)?.first().cloned()
    };
    for name in MINI {
        if let Some((file, own)) = mini(shown, name).zip(mini(base, name)) {
            cards.push(card(Section::Mini, Slot::State(name.into()), &file, &own));
        }
    }
    cards
}

/// The drawing of a state, its own or from the one it falls back to, and whose it is.
fn resolve<'a>(theme: &'a Theme, state: &'a str) -> Option<(&'a str, &'a str)> {
    let mut name = state;
    for _ in 0..=MAX_HOPS {
        let binding = theme.states.get(name)?;
        if let Some(file) = binding.files.first() {
            return Some((file, name));
        }
        name = binding.fallback_to.as_deref()?;
    }
    None
}
