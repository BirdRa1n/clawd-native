// Adapted from clawd-on-desk, Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! `theme.json` with the original's defaults filled in, as `mergeDefaults` does.

use crate::check::{check, fallback, files, is_truthy, sleeps_directly};
use clawd_core::State;
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub const MAX_JSON_BYTES: usize = 512 * 1024;

/// x, y, width, height, in units of the drawing.
type Box4 = [f64; 4];

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Theme {
    #[serde(skip)]
    pub id: String,
    pub name: String,
    pub view_box: Box4,
    pub states: BTreeMap<String, Binding>,
    /// Highest first.
    pub working_tiers: Vec<Tier>,
    pub juggling_tiers: Vec<Tier>,
    pub direct_sleep: bool,
    pub timings: Timings,
    pub layout: Option<Layout>,
    pub object_scale: ObjectScale,
    pub hit_boxes: BTreeMap<String, Box4>,
    pub file_hit_boxes: BTreeMap<String, Box4>,
    pub file_view_boxes: BTreeMap<String, Box4>,
    pub wide_hitbox_files: Vec<String>,
    pub sleeping_hitbox_files: Vec<String>,
    pub eye_tracking: Eyes,
    /// Drawings the original shows as documents, which changes their place without a layout.
    #[serde(skip)]
    pub document_files: Vec<String>,
    #[serde(skip)]
    pub all_documents: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Binding {
    pub files: Vec<String>,
    pub fallback_to: Option<String>,
}

/// Drawings from this many sessions or subagents on.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Tier {
    pub from: f64,
    pub files: Vec<String>,
}

/// In milliseconds.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timings {
    pub min_display: BTreeMap<String, f64>,
    pub auto_return: BTreeMap<String, f64>,
    pub yawn_duration: f64,
    pub wake_duration: f64,
    pub deep_sleep_timeout: f64,
    pub mouse_sleep_timeout: f64,
    pub collapse_duration: f64,
    pub dnd_skip_yawn: bool,
}

/// Places the body, whatever the size of the canvas around it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    pub content_box: Box4,
    pub center_x: f64,
    pub baseline_y: f64,
    pub center_x_ratio: f64,
    pub visible_height_ratio: f64,
    pub baseline_bottom_ratio: f64,
}

/// The older way to place a drawing: the canvas relative to the window.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectScale {
    pub width_ratio: f64,
    pub height_ratio: f64,
    pub offset_x: f64,
    pub obj_bottom: f64,
    pub img_width_ratio: f64,
    pub img_offset_x: f64,
    pub img_bottom: f64,
    pub file_scales: BTreeMap<String, f64>,
    /// In points, upwards.
    pub file_offsets: BTreeMap<String, [f64; 2]>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Eyes {
    pub enabled: bool,
    pub states: Vec<String>,
    pub eye_ratio_x: f64,
    pub eye_ratio_y: f64,
    pub max_offset: f64,
    pub body_scale: f64,
}

/// Reads and checks a theme. The error lists everything that is wrong.
pub fn parse(id: &str, json: &str) -> Result<Theme, Vec<String>> {
    if json.len() > MAX_JSON_BYTES {
        return Err(vec![format!("theme.json exceeds {MAX_JSON_BYTES} bytes")]);
    }
    let raw: Value = serde_json::from_str(json)
        .map_err(|error| vec![format!("theme.json is not valid JSON: {error}")])?;
    let Value::Object(raw) = raw else {
        return Err(vec!["theme.json must be an object".into()]);
    };
    let errors = check(&raw);
    if !errors.is_empty() {
        return Err(errors);
    }
    let theme = fill(id, &raw)?;
    let hidden = theme.out_of_sight();
    if !hidden.is_empty() {
        let hidden = hidden.join(", ");
        return Err(vec![format!("the layout puts {hidden} out of sight")]);
    }
    Ok(theme)
}

impl Theme {
    /// The drawings that the states use, sorted.
    pub fn files(&self) -> Vec<&str> {
        // States that are not supported yet need no drawing.
        let states = self.states.iter();
        let states = states.filter(|(name, _)| State::from_name(name).is_some());
        let states = states.map(|(_, state)| &state.files);
        let tiers = self.working_tiers.iter().chain(&self.juggling_tiers);
        let mut files: Vec<&str> = states
            .chain(tiers.map(|tier| &tier.files))
            .flatten()
            .map(String::as_str)
            .collect();
        files.sort_unstable();
        files.dedup();
        files
    }
}

fn fill(id: &str, raw: &Map<String, Value>) -> Result<Theme, Vec<String>> {
    let error = |text: &str| Err(vec![text.to_string()]);
    let Some(view_box) = raw.get("viewBox").and_then(canvas) else {
        return error("viewBox must have numbers and a positive size");
    };
    let mut states = BTreeMap::new();
    for (name, state) in raw
        .get("states")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        if name.starts_with('_') {
            continue;
        }
        let files: Vec<String> = files(state).iter().filter_map(file_name).collect();
        let fallback_to = fallback(state).map(str::to_string);
        states.insert(name.clone(), Binding { files, fallback_to });
    }
    if states.get("idle").is_none_or(|idle| idle.files.is_empty()) {
        return error("states.idle must have file names");
    }
    let layout = match raw.get("layout").filter(|layout| is_truthy(layout)) {
        None => None,
        Some(layout) => match layout.get("contentBox").and_then(canvas) {
            None => return error("layout.contentBox must have numbers and a positive size"),
            Some(content_box) => Some(fill_layout(layout, content_box)),
        },
    };
    let rendering = raw.get("rendering");
    Ok(Theme {
        id: id.to_string(),
        name: (raw.get("name").and_then(Value::as_str))
            .unwrap_or(id)
            .to_string(),
        view_box,
        states,
        working_tiers: tiers(raw.get("workingTiers")),
        juggling_tiers: tiers(raw.get("jugglingTiers")),
        direct_sleep: sleeps_directly(raw),
        timings: fill_timings(raw.get("timings")),
        layout,
        object_scale: fill_object_scale(raw.get("objectScale"), view_box),
        hit_boxes: {
            let mut boxes = BTreeMap::from([
                ("default".to_string(), [-1.0, 5.0, 17.0, 12.0]),
                ("sleeping".to_string(), [-2.0, 9.0, 19.0, 7.0]),
                ("wide".to_string(), [-3.0, 3.0, 21.0, 14.0]),
            ]);
            boxes.extend(entries(raw.get("hitBoxes"), hit_box));
            boxes
        },
        file_hit_boxes: by_file(raw.get("fileHitBoxes"), hit_box),
        file_view_boxes: by_file(raw.get("fileViewBoxes"), canvas),
        wide_hitbox_files: names(raw.get("wideHitboxFiles")),
        sleeping_hitbox_files: names(raw.get("sleepingHitboxFiles")),
        eye_tracking: fill_eyes(raw.get("eyeTracking")),
        document_files: names(rendering.and_then(|r| r.get("objectChannelFiles"))),
        all_documents: rendering.and_then(|r| r.get("svgChannel")?.as_str()) == Some("object"),
    })
}

fn fill_layout(raw: &Value, content_box: Box4) -> Layout {
    let [x, y, width, height] = content_box;
    Layout {
        content_box,
        center_x: number(Some(raw), "centerX", x + width / 2.0),
        baseline_y: number(Some(raw), "baselineY", y + height),
        center_x_ratio: number(Some(raw), "centerXRatio", 0.5),
        visible_height_ratio: number(Some(raw), "visibleHeightRatio", 0.58),
        baseline_bottom_ratio: number(Some(raw), "baselineBottomRatio", 0.05),
    }
}

fn fill_object_scale(raw: Option<&Value>, [_, _, width, height]: Box4) -> ObjectScale {
    let width_ratio = number(raw, "widthRatio", 1.9);
    let height_ratio = number(raw, "heightRatio", 1.3);
    let offset_x = number(raw, "offsetX", -0.45);
    let offset_y = number(raw, "offsetY", -0.25);
    let obj_bottom = number(raw, "objBottom", 1.0 - offset_y - height_ratio);
    let aspect = width / height;
    let img_width_ratio = number(raw, "imgWidthRatio", width_ratio.min(height_ratio * aspect));
    let centered = offset_x + ((width_ratio - img_width_ratio) / 2.0).max(0.0);
    let fitted = img_width_ratio / aspect;
    let raised = obj_bottom + ((height_ratio - fitted) / 2.0).max(0.0);
    let offset = |value: &Value| {
        let value = value.is_object().then_some(value)?;
        Some([number(Some(value), "x", 0.0), number(Some(value), "y", 0.0)])
    };
    ObjectScale {
        width_ratio,
        height_ratio,
        offset_x,
        obj_bottom,
        img_width_ratio,
        img_offset_x: number(raw, "imgOffsetX", centered),
        img_bottom: number(raw, "imgBottom", raised),
        file_scales: entries(raw.and_then(|r| r.get("fileScales")), |v| {
            finite(v).filter(|scale| *scale > 0.0)
        }),
        file_offsets: entries(raw.and_then(|r| r.get("fileOffsets")), offset),
    }
}

fn fill_timings(raw: Option<&Value>) -> Timings {
    let per_state = |name: &str, defaults: &[(&str, f64)]| {
        let mut times: BTreeMap<String, f64> = (defaults.iter())
            .map(|(state, time)| (state.to_string(), *time))
            .collect();
        times.extend(entries(raw.and_then(|raw| raw.get(name)), time));
        times
    };
    let one = |name, default| {
        let own = raw.and_then(|raw| raw.get(name)).and_then(time);
        own.unwrap_or(default)
    };
    Timings {
        min_display: per_state(
            "minDisplay",
            &[
                ("attention", 4000.0),
                ("error", 5000.0),
                ("sweeping", 5500.0),
                ("notification", 2500.0),
                ("carrying", 3000.0),
                ("working", 1000.0),
                ("thinking", 1000.0),
            ],
        ),
        auto_return: per_state(
            "autoReturn",
            &[
                ("attention", 4000.0),
                ("error", 5000.0),
                ("sweeping", 300_000.0),
                ("notification", 2500.0),
                ("carrying", 3000.0),
            ],
        ),
        yawn_duration: one("yawnDuration", 3000.0),
        wake_duration: one("wakeDuration", 1500.0),
        deep_sleep_timeout: one("deepSleepTimeout", 600_000.0),
        mouse_sleep_timeout: one("mouseSleepTimeout", 60_000.0),
        collapse_duration: one("collapseDuration", 0.0),
        dnd_skip_yawn: (raw.and_then(|raw| raw.get("dndSkipYawn"))).is_some_and(is_truthy),
    }
}

fn fill_eyes(raw: Option<&Value>) -> Eyes {
    Eyes {
        enabled: (raw.and_then(|raw| raw.get("enabled"))).is_some_and(is_truthy),
        states: names(raw.and_then(|raw| raw.get("states"))),
        eye_ratio_x: number(raw, "eyeRatioX", 0.5),
        eye_ratio_y: number(raw, "eyeRatioY", 0.5),
        max_offset: number(raw, "maxOffset", 3.0),
        body_scale: number(raw, "bodyScale", 0.33),
    }
}

/// `files` wins over `file`, which older versions read.
fn tiers(raw: Option<&Value>) -> Vec<Tier> {
    let mut tiers: Vec<Tier> = (raw.and_then(Value::as_array).into_iter().flatten())
        .filter_map(|tier| {
            let many = names(tier.get("files"));
            let files = if many.is_empty() {
                vec![file_name(tier.get("file")?)?]
            } else {
                many
            };
            let from = finite(tier.get("minSessions")?)?;
            Some(Tier { from, files })
        })
        .collect();
    tiers.sort_by(|a, b| b.from.total_cmp(&a.from));
    tiers
}

/// The last part of a path, so that a theme cannot point outside its folder.
fn file_name(value: &Value) -> Option<String> {
    let name = value.as_str()?.rsplit(['/', '\\']).next()?;
    (!name.is_empty()).then(|| name.to_string())
}

fn names(raw: Option<&Value>) -> Vec<String> {
    let list = raw.and_then(Value::as_array).into_iter().flatten();
    list.filter_map(file_name).collect()
}

fn entries<T>(raw: Option<&Value>, read: impl Fn(&Value) -> Option<T>) -> BTreeMap<String, T> {
    let entries = raw.and_then(Value::as_object).into_iter().flatten();
    entries
        .filter_map(|(name, value)| Some((name.clone(), read(value)?)))
        .collect()
}

fn by_file<T>(raw: Option<&Value>, read: impl Fn(&Value) -> Option<T>) -> BTreeMap<String, T> {
    let entries = entries(raw, read).into_iter();
    entries
        .filter_map(|(name, value)| Some((file_name(&Value::String(name))?, value)))
        .collect()
}

fn finite(value: &Value) -> Option<f64> {
    value.as_f64().filter(|number| number.is_finite())
}

/// Milliseconds. More than 30 days is a mistake.
fn time(value: &Value) -> Option<f64> {
    finite(value).filter(|time| (0.0..=30.0 * 86_400_000.0).contains(time))
}

fn number(raw: Option<&Value>, name: &str, default: f64) -> f64 {
    let own = raw.and_then(|raw| raw.get(name)).and_then(finite);
    own.unwrap_or(default)
}

fn canvas(raw: &Value) -> Option<Box4> {
    sides(raw, ["x", "y", "width", "height"])
}

fn hit_box(raw: &Value) -> Option<Box4> {
    sides(raw, ["x", "y", "w", "h"])
}

fn sides(raw: &Value, names: [&str; 4]) -> Option<Box4> {
    let mut sides = [0.0; 4];
    for (side, name) in sides.iter_mut().zip(names) {
        *side = finite(raw.get(name)?)?;
    }
    (sides[2] > 0.0 && sides[3] > 0.0).then_some(sides)
}
