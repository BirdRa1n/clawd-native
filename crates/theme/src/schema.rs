// Adapted from clawd-on-desk, Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! `theme.json` with the original's defaults filled in, as `mergeDefaults` does.

use crate::check::{check, fallback, files, has_mini, is_truthy, sleeps_directly};
use crate::wear::{Attachments, attachments};
use clawd_core::{Reaction, State, Surprise};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub const MAX_JSON_BYTES: usize = 512 * 1024;

/// For an idle drawing that does not say how long it plays.
const IDLE_DRAWING_MS: f64 = 3_500.0;
const MAX_FADE_MS: f64 = 5_000.0;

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
    /// By the original's names: `double`, `annoyed`, `clickLeft`, `clickRight` and `drag`.
    pub reactions: BTreeMap<String, Reacting>,
    pub idle_animations: Vec<IdleDrawing>,
    /// More drawings the owner may choose to rest in.
    #[serde(skip)]
    pub idle_visual_options: Vec<String>,
    /// The one the owner chose, when it is not the theme's own.
    #[serde(skip)]
    pub resting: Option<String>,
    /// A drawing to show instead while mirrored, with its text already turned around.
    pub mirrored_files: BTreeMap<String, String>,
    /// The roam drawing faces left, not right.
    pub roam_flip_assets: bool,
    /// How long a drawing fades in and out, in milliseconds.
    pub transitions: BTreeMap<String, [f64; 2]>,
    /// Drawings for what an agent says it does.
    pub display_hint_map: BTreeMap<String, String>,
    /// Drawings for the end of such work, with the same names.
    pub completion_visual_map: BTreeMap<String, String>,
    /// `None` is silent.
    pub sounds: BTreeMap<String, Option<String>>,
    /// `None` when the theme has no mini mode or turns it off.
    pub mini_mode: Option<MiniMode>,
    /// The variants `theme.json` offers, the default first; empty without any.
    #[serde(skip)]
    pub variants: Vec<crate::Variant>,
    /// The one shown.
    #[serde(skip)]
    pub variant: String,
    /// The art suits the colour filters: `customization.petTint` is true. Not in the recorded
    /// output the comparison uses.
    #[serde(skip)]
    pub tints: bool,
    /// Where its drawings hold a hat. `None` when it offers none.
    #[serde(skip)]
    pub accessories: Option<Attachments>,
    /// Where they hold something in the mouth.
    #[serde(skip)]
    pub mouth_accessories: Option<Attachments>,
    /// What the pet does now and then with these on its head and in its mouth.
    #[serde(skip)]
    pub idle_surprises: Vec<([String; 2], Surprise)>,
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
    /// The file the owner's changes know it by.
    #[serde(skip)]
    pub key: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Reacting {
    pub files: Vec<String>,
    pub left: Option<String>,
    pub right: Option<String>,
    pub duration: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdleDrawing {
    pub file: String,
    pub duration: f64,
    /// Turned around while the pet is on the right half of its display.
    pub mirror_on_right_side: bool,
}

/// The pet hidden at the side of a display.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MiniMode {
    /// How much of the window is outside the display at rest.
    pub offset_ratio: f64,
    /// By the original's names, such as `mini-idle`.
    pub states: BTreeMap<String, Vec<String>>,
    pub peek: PeekMotion,
    /// While asleep. What it does not say comes from `peek`.
    pub sleep_peek: PeekMotion,
    /// The drawings face the other way, so they are mirrored at the right edge.
    pub flip_assets: bool,
    /// Layers turned back while mirrored, so their text reads, with the width they turn in.
    pub glyph_flips: BTreeMap<String, f64>,
}

/// In milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeekMotion {
    /// Of the window's width. `None` is 25 points.
    pub offset_ratio: Option<f64>,
    pub delay_ms: f64,
    pub duration_ms: f64,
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
    pub mouse_idle_timeout: f64,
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
    /// How much wider the shadow gets per unit that the body leans.
    pub shadow_stretch: f64,
    /// How far it follows the body, from 0 to 1.
    pub shadow_shift: f64,
}

/// Reads and checks a theme. The error lists everything that is wrong.
pub fn parse(id: &str, json: &str) -> Result<Theme, Vec<String>> {
    parse_variant(id, json, None)
}

/// As `parse`, with one of the theme's variants applied: `None` or an unknown one is the default.
pub fn parse_variant(id: &str, json: &str, variant: Option<&str>) -> Result<Theme, Vec<String>> {
    parse_look(id, json, variant, None)
}

/// As `parse_variant`, with the owner's changes to this theme.
pub fn parse_look(
    id: &str,
    json: &str,
    variant: Option<&str>,
    overrides: Option<&Value>,
) -> Result<Theme, Vec<String>> {
    if json.len() > MAX_JSON_BYTES {
        return Err(vec![format!("theme.json exceeds {MAX_JSON_BYTES} bytes")]);
    }
    let raw: Value = serde_json::from_str(json)
        .map_err(|error| vec![format!("theme.json is not valid JSON: {error}")])?;
    let Value::Object(raw) = raw else {
        return Err(vec!["theme.json must be an object".into()]);
    };
    let variants = crate::list_variants(&raw);
    let (variant, mut raw) = crate::apply_variant(&raw, variant);
    if let Some(overrides) = overrides {
        raw = crate::apply_overrides(&raw, overrides);
    }
    let errors = check(&raw);
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut theme = fill(id, &raw)?;
    theme.variants = variants;
    theme.variant = variant;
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
        let states = states.filter(|(name, _)| State::from_name(name).is_some() || *name == "roam");
        let states = states.map(|(_, state)| &state.files);
        let tiers = self.working_tiers.iter().chain(&self.juggling_tiers);
        let files = states.chain(tiers.map(|tier| &tier.files)).flatten();
        let mini = self
            .mini_mode
            .iter()
            .flat_map(|mini| mini.states.values().flatten());
        let mut files: Vec<&str> = files
            .chain(mini)
            .chain(self.mirrored_files.values())
            .chain(self.extra_files())
            .chain(&self.resting)
            .map(String::as_str)
            .collect();
        files.sort_unstable();
        files.dedup();
        files
    }

    /// Drawings over a state, or instead of its own.
    pub(crate) fn extra_files(&self) -> impl Iterator<Item = &String> {
        let reactions = self.reactions.values();
        let reactions = reactions.flat_map(|r| r.files.iter().chain(&r.left).chain(&r.right));
        let idle = self.idle_animations.iter().map(|drawing| &drawing.file);
        let surprises = self.idle_surprises.iter();
        let idle = idle.chain(surprises.flat_map(|(_, surprise)| &surprise.drawing.files));
        let hints = self.display_hint_map.values();
        (reactions.chain(idle)).chain(hints.chain(self.completion_visual_map.values()))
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
        timings: fill_timings(raw.get("timings"), raw.get("miniMode")),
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
        reactions: entries(raw.get("reactions"), fill_reaction),
        idle_animations: (raw.get("idleAnimations").and_then(Value::as_array))
            .into_iter()
            .flatten()
            .filter_map(|drawing| {
                let duration = drawing.get("duration").and_then(time);
                Some(IdleDrawing {
                    file: file_name(drawing.get("file")?)?,
                    duration: duration
                        .filter(|time| *time > 0.0)
                        .unwrap_or(IDLE_DRAWING_MS),
                    mirror_on_right_side: drawing.get("mirrorOnRightSide")
                        == Some(&Value::Bool(true)),
                })
            })
            .collect(),
        idle_visual_options: (raw.get("idleVisualOptions").and_then(Value::as_array))
            .into_iter()
            .flatten()
            .filter_map(|option| {
                // One with a folder is refused here, not shortened.
                let file = option.get("file")?;
                file_name(file).filter(|name| file == name.as_str())
            })
            .collect(),
        resting: None,
        mirrored_files: entries(raw.get("mirroredFiles"), file_name)
            .into_iter()
            .filter_map(|(from, to)| {
                let from = file_name(&Value::String(from))?;
                (from != to).then_some((from, to))
            })
            .collect(),
        roam_flip_assets: raw.get("roamFlipAssets").is_some_and(is_truthy),
        transitions: by_file(raw.get("transitions"), |fade| {
            let side = |name| fade.get(name).and_then(finite).unwrap_or(0.0);
            fade.is_object()
                .then(|| [side("in"), side("out")].map(|time| time.clamp(0.0, MAX_FADE_MS)))
        }),
        display_hint_map: entries(raw.get("displayHintMap"), file_name),
        completion_visual_map: entries(raw.get("completionVisualMap"), file_name),
        sounds: {
            let default = |name: &str| (name.to_string(), Some(format!("{name}.mp3")));
            let mut sounds = BTreeMap::from(["complete", "confirm"].map(default));
            sounds.extend(entries(raw.get("sounds"), |file| Some(file_name(file))));
            sounds
        },
        mini_mode: has_mini(raw).then(|| fill_mini(&raw["miniMode"])),
        tints: raw.get("customization").and_then(|c| c.get("petTint")) == Some(&Value::Bool(true)),
        accessories: attachments(raw.get("customization").and_then(|c| c.get("accessories"))),
        mouth_accessories: attachments(
            raw.get("customization")
                .and_then(|c| c.get("mouthAccessories")),
        ),
        idle_surprises: (raw.get("idleEasterEggs").and_then(Value::as_array))
            .into_iter()
            .flatten()
            .filter_map(fill_surprise)
            .collect(),
        variants: Vec::new(),
        variant: "default".into(),
        document_files: names(rendering.and_then(|r| r.get("objectChannelFiles"))),
        all_documents: rendering.and_then(|r| r.get("svgChannel")?.as_str()) == Some("object"),
    })
}

fn fill_surprise(raw: &Value) -> Option<([String; 2], Surprise)> {
    let asks = |slot| {
        Some(
            raw.get("requiresAccessories")?
                .get(slot)?
                .as_str()?
                .to_string(),
        )
    };
    let ms = |name| Some(raw.get(name).and_then(time)?.round() as u64);
    let surprise = Surprise {
        drawing: Reaction {
            files: vec![file_name(raw.get("file")?)?],
            duration: ms("duration").filter(|time| *time > 0)?,
        },
        chance: finite(raw.get("chance")?)?.clamp(0.0, 1.0),
        rest: ms("cooldownMs")?,
    };
    Some(([asks("head")?, asks("mouth")?], surprise))
}

fn fill_reaction(raw: &Value) -> Option<Reacting> {
    let one = |name| raw.get(name).and_then(file_name);
    let many = names(raw.get("files"));
    raw.is_object().then(|| Reacting {
        files: if many.is_empty() {
            one("file").into_iter().collect()
        } else {
            many
        },
        left: one("fileLeft"),
        right: one("fileRight"),
        duration: raw
            .get("duration")
            .and_then(time)
            .filter(|time| *time > 0.0),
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

fn fill_mini(raw: &Value) -> MiniMode {
    let peek = fill_peek(raw.get("peek"), None);
    MiniMode {
        offset_ratio: number(Some(raw), "offsetRatio", 0.486),
        states: entries(raw.get("states"), |files| {
            files.as_array().map(|_| names(Some(files)))
        }),
        peek,
        sleep_peek: fill_peek(raw.get("sleepPeek"), Some(peek)),
        flip_assets: raw.get("flipAssets").is_some_and(is_truthy),
        glyph_flips: entries(raw.get("glyphFlips"), finite),
    }
}

/// Values out of range are dropped, as the original does.
fn fill_peek(raw: Option<&Value>, under: Option<PeekMotion>) -> PeekMotion {
    let raw = raw.filter(|raw| raw.is_object());
    let field = |name: &str, low: f64, high: f64| {
        let value = raw.and_then(|raw| raw.get(name)).and_then(finite);
        value.filter(|value| (low..=high).contains(value))
    };
    PeekMotion {
        offset_ratio: field("offsetRatio", 0.0, 0.5).or(under.and_then(|u| u.offset_ratio)),
        delay_ms: field("delayMs", 0.0, 5000.0)
            .or(under.map(|u| u.delay_ms))
            .unwrap_or(0.0),
        duration_ms: field("durationMs", 16.0, 5000.0)
            .or(under.map(|u| u.duration_ms))
            .unwrap_or(200.0),
    }
}

/// The mini mode's own times are added to the others.
fn fill_timings(raw: Option<&Value>, mini: Option<&Value>) -> Timings {
    let mini = mini.filter(|mini| is_truthy(mini));
    let mini = mini.and_then(|mini| mini.get("timings"));
    let per_state = |name: &str, defaults: &[(&str, f64)]| {
        let mut times: BTreeMap<String, f64> = (defaults.iter())
            .map(|(state, time)| (state.to_string(), *time))
            .collect();
        times.extend(entries(raw.and_then(|raw| raw.get(name)), time));
        times.extend(entries(mini.and_then(|mini| mini.get(name)), time));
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
        mouse_idle_timeout: one("mouseIdleTimeout", 20_000.0),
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
        shadow_stretch: number(raw, "shadowStretch", 0.15),
        shadow_shift: number(raw, "shadowShift", 0.3),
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
            Some(Tier {
                from,
                files,
                key: crate::overrides::tier_key(tier).to_owned(),
            })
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
