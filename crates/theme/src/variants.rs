//! Theme variants: named patches in `theme.json` that change some of its fields, as upstream
//! `theme-variants.js` applies them.

use serde_json::{Map, Value};

/// The fields a variant may change. Others are ignored, as upstream.
const ALLOWED: [&str; 13] = [
    "workingTiers",
    "jugglingTiers",
    "idleAnimations",
    "idleVisualOptions",
    "wideHitboxFiles",
    "sleepingHitboxFiles",
    "hitBoxes",
    "fileHitBoxes",
    "timings",
    "transitions",
    "objectScale",
    "displayHintMap",
    "completionVisualMap",
];

/// Replaced whole instead of merged.
const REPLACED: [&str; 8] = [
    "workingTiers",
    "jugglingTiers",
    "idleAnimations",
    "idleVisualOptions",
    "wideHitboxFiles",
    "sleepingHitboxFiles",
    "displayHintMap",
    "completionVisualMap",
];

/// A variant a theme offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variant {
    pub id: String,
    /// Its `name`, or its id without one.
    pub name: String,
}

/// The variant to show and `theme.json` with it applied. An unknown or broken variant falls back
/// to `default`, and a theme without one is left as it is.
pub fn apply_variant(
    raw: &Map<String, Value>,
    requested: Option<&str>,
) -> (String, Map<String, Value>) {
    let variants = raw.get("variants").and_then(Value::as_object);
    let spec = |id: &str| {
        variants
            .and_then(|all| all.get(id))
            .and_then(Value::as_object)
    };
    let target = requested.filter(|id| !id.is_empty()).unwrap_or("default");
    let chosen = (spec(target).map(|spec| (target, spec)))
        .or_else(|| spec("default").map(|spec| ("default", spec)));
    match chosen {
        None => ("default".into(), raw.clone()),
        Some((id, spec)) => (id.into(), patch(raw, spec)),
    }
}

/// The variants in `theme.json`, the default first, then by id.
pub fn list_variants(raw: &Map<String, Value>) -> Vec<Variant> {
    let Some(variants) = raw.get("variants").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut listed: Vec<Variant> = (variants.iter())
        .filter_map(|(id, spec)| {
            let spec = spec.as_object()?;
            let name = spec
                .get("name")
                .and_then(Value::as_str)
                .filter(|name| !name.is_empty());
            Some(Variant {
                id: id.clone(),
                name: name.unwrap_or(id).to_string(),
            })
        })
        .collect();
    listed.sort_by_key(|variant| (variant.id != "default", variant.id.clone()));
    listed
}

fn patch(raw: &Map<String, Value>, spec: &Map<String, Value>) -> Map<String, Value> {
    let mut patched = raw.clone();
    for (key, value) in spec {
        if !ALLOWED.contains(&key.as_str()) {
            continue;
        }
        let merged = if key == "fileHitBoxes" {
            let mut boxes = file_hit_boxes(patched.get(key));
            boxes.extend(file_hit_boxes(Some(value)));
            Value::Object(boxes)
        } else if REPLACED.contains(&key.as_str()) || value.is_array() {
            value.clone()
        } else if let (Some(Value::Object(base)), Value::Object(change)) = (patched.get(key), value)
        {
            Value::Object(deep_merge(base, change))
        } else {
            value.clone()
        };
        patched.insert(key.clone(), merged);
    }
    patched
}

pub(crate) fn deep_merge(
    base: &Map<String, Value>,
    change: &Map<String, Value>,
) -> Map<String, Value> {
    let mut merged = base.clone();
    for (key, value) in change {
        let next = match (merged.get(key), value) {
            (Some(Value::Object(inner)), Value::Object(change)) => {
                Value::Object(deep_merge(inner, change))
            }
            _ => value.clone(),
        };
        merged.insert(key.clone(), next);
    }
    merged
}

/// Keyed by file name only, with whole boxes of positive size; anything else is dropped.
fn file_hit_boxes(value: Option<&Value>) -> Map<String, Value> {
    let mut boxes = Map::new();
    for (key, area) in value.and_then(Value::as_object).into_iter().flatten() {
        let name = key.rsplit(['/', '\\']).next().unwrap_or_default();
        let number = |field: &str| {
            area.get(field)
                .and_then(Value::as_f64)
                .filter(|n| n.is_finite())
        };
        let whole = number("x").is_some() && number("y").is_some();
        let (Some(w), Some(h)) = (number("w"), number("h")) else {
            continue;
        };
        if name.is_empty() || !whole || w <= 0.0 || h <= 0.0 {
            continue;
        }
        let keep = |field: &str| area[field].clone();
        boxes.insert(
            name.to_string(),
            serde_json::json!({"x": keep("x"), "y": keep("y"), "w": keep("w"), "h": keep("h")}),
        );
    }
    boxes
}
