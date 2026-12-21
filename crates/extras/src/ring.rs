//! The quota ring beside the pet, as upstream `src/quota-ring-geometry.js`: which coins it
//! shows (three at most, one per source and provider), their labels and colours, and where the
//! cluster sits (left of the pet unless only the right has room).

use crate::js;
use crate::quota::drawable_balance;
use serde_json::{Value, json};

pub struct RingProvider {
    pub key: &'static str,
    pub label: &'static str,
    pub balance: bool,
    pub outer: &'static [&'static str],
    pub inner: &'static [&'static str],
}

pub const RING_PROVIDERS: [RingProvider; 5] = [
    RingProvider {
        key: "antigravityQuota",
        label: "Antigravity",
        balance: false,
        outer: &["geminiFiveHour", "thirdPartyFiveHour"],
        inner: &["geminiWeekly", "thirdPartyWeekly"],
    },
    RingProvider {
        key: "claudeQuota",
        label: "Claude",
        balance: false,
        outer: &["claudeFiveHour"],
        inner: &["claudeWeekly"],
    },
    RingProvider {
        key: "codexQuota",
        label: "Codex",
        balance: false,
        outer: &["codexFiveHour"],
        inner: &["codexWeekly"],
    },
    RingProvider {
        key: "kimiQuota",
        label: "Kimi",
        balance: false,
        outer: &["kimiFiveHour"],
        inner: &["kimiWeekly"],
    },
    RingProvider {
        key: "deepseekQuota",
        label: "DeepSeek",
        balance: true,
        outer: &["deepseekBalance"],
        inner: &[],
    },
];

pub const COIN_SIZE: f64 = 26.0;
pub const COIN_GAP: f64 = 10.0;
pub const READOUT_W: f64 = 44.0;
pub const COIN_READOUT_GAP: f64 = 6.0;
pub const CLUSTER_PAD: f64 = 6.0;
pub const PET_GAP: f64 = 8.0;
pub const EDGE_MARGIN: f64 = 8.0;
pub const MAX_COINS: usize = 3;
/// Top, right, bottom, left.
pub const SHELL: [f64; 4] = [6.0, 6.0, 8.0, 6.0];

fn has_drawable(source: &Value, provider: &RingProvider) -> bool {
    let Some(group) = source
        .get(provider.key)
        .and_then(|e| e.get("group"))
        .filter(|g| g.is_object() || g.is_array())
    else {
        return false;
    };
    if provider.balance {
        return provider
            .outer
            .iter()
            .any(|f| group.get(*f).is_some_and(drawable_balance));
    }
    (provider.outer.iter().chain(provider.inner))
        .any(|f| group.get(*f).is_some_and(|b| b.is_object() || b.is_array()))
}

fn keys(list: Option<&Value>) -> Option<Vec<String>> {
    list?.as_array().map(|items| {
        (items.iter())
            .filter_map(|k| k.as_str().map(str::to_owned))
            .collect()
    })
}

/// The coins drawn, as (source, provider), in provider order then source order.
pub fn coins<'a>(
    sources: &'a [Value],
    hidden: Option<&Value>,
    shown: Option<&Value>,
) -> Vec<(&'a Value, &'static RingProvider)> {
    let shown = keys(shown);
    let hidden = keys(hidden).unwrap_or_default();
    let mut out = Vec::new();
    for provider in &RING_PROVIDERS {
        let skip = match &shown {
            Some(shown) => !shown.iter().any(|k| k == provider.key),
            None => hidden.iter().any(|k| k == provider.key),
        };
        if skip {
            continue;
        }
        for source in sources {
            if !has_drawable(source, provider) {
                continue;
            }
            out.push((source, provider));
            if out.len() == MAX_COINS {
                return out;
            }
        }
    }
    out
}

/// The providers the Settings list offers: those with numbers, and those chosen.
pub fn providers(sources: &[Value], hidden: Option<&Value>, shown: Option<&Value>) -> Vec<Value> {
    let drawn = coins(sources, hidden, shown);
    let selected = keys(shown).unwrap_or_default();
    let mut list = Vec::new();
    let mut entry = |key: &str, label: &str, count: usize| {
        let chosen = selected.iter().any(|k| k == key);
        if count == 0 && !chosen {
            return;
        }
        let shown_count = drawn.iter().filter(|(_, p)| p.key == key).count();
        list.push(json!({
            "key": key, "label": label, "selected": chosen, "shown": shown_count > 0,
            "coinCount": count, "shownCoinCount": shown_count,
        }));
    };
    for provider in &RING_PROVIDERS {
        let count = sources.iter().filter(|s| has_drawable(s, provider)).count();
        entry(provider.key, provider.label, count);
    }
    let mut seen: Vec<&str> = Vec::new();
    for key in &selected {
        if RING_PROVIDERS.iter().any(|p| p.key == key) || seen.contains(&key.as_str()) {
            continue;
        }
        seen.push(key);
        entry(key, key, 0);
    }
    list
}

/// `5h`, `7d` or `90m`; `fallback` without a window.
pub fn window_label(minutes: &Value, fallback: &str) -> String {
    let minutes = js::number(Some(minutes));
    if !minutes.is_finite() || minutes <= 0.0 {
        return fallback.to_owned();
    }
    let day = 24.0 * 60.0;
    if minutes % day == 0.0 {
        return format!("{}d", minutes / day);
    }
    if minutes % 60.0 == 0.0 {
        return format!("{}h", minutes / 60.0);
    }
    format!("{}m", js::round(minutes))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Ok,
    Warn,
    Hot,
}

impl Severity {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Warn => "warn",
            Self::Hot => "hot",
        }
    }
}

/// Above 85% used is hot, from 60% a warning.
pub fn severity(used: &Value) -> Severity {
    let used = js::number(Some(used));
    if !used.is_finite() {
        Severity::Ok
    } else if used > 85.0 {
        Severity::Hot
    } else if used >= 60.0 {
        Severity::Warn
    } else {
        Severity::Ok
    }
}

/// What a ring shows for a window: its share, or `—` when nothing was measured.
pub fn readout(bucket: Option<&Value>, remaining: bool) -> String {
    match bucket.and_then(|b| js::finite(b.get("usedPercent"))) {
        Some(used) => format!(
            "{}%",
            js::round(if remaining { 100.0 - used } else { used })
        ),
        None => "—".to_owned(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

fn screen_rect(value: &Value) -> Option<[f64; 4]> {
    let get = |k| js::finite(value.get(k));
    Some([get("left")?, get("top")?, get("right")?, get("bottom")?])
}

fn avoid_rect(value: &Value) -> Option<Rect> {
    let get = |k| js::finite(value.get(k));
    if let (Some(x), Some(y), Some(width), Some(height)) =
        (get("x"), get("y"), get("width"), get("height"))
        && width > 0.0
        && height > 0.0
    {
        return Some(Rect {
            x,
            y,
            width,
            height,
        });
    }
    let [left, top, right, bottom] = screen_rect(value)?;
    (right > left && bottom > top).then_some(Rect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    })
}

fn clamp(value: f64, min: f64, max: f64) -> f64 {
    if max < min {
        min
    } else {
        value.max(min).min(max)
    }
}

fn overlap(a: Rect, b: Rect, gap: f64) -> f64 {
    let left = a.x.max(b.x - gap);
    let top = a.y.max(b.y - gap);
    let right = (a.x + a.width).min(b.x + b.width + gap);
    let bottom = (a.y + a.height).min(b.y + b.height + gap);
    (right - left).max(0.0) * (bottom - top).max(0.0)
}

/// Where the cluster goes, from the pet's rectangles and its work area, as the original's
/// `computeQuotaRingBounds`, in its JSON shape.
pub fn bounds(input: &Value) -> Value {
    let follow = screen_rect(&input["hitRect"]).or_else(|| screen_rect(&input["anchorRect"]));
    let area = &input["workArea"];
    let (Some([left, top, right, bottom]), true) = (follow, area.is_object()) else {
        return Value::Null;
    };
    let area = Rect {
        x: js::number(area.get("x")),
        y: js::number(area.get("y")),
        width: js::number(area.get("width")),
        height: js::number(area.get("height")),
    };
    let total = js::number(input.get("coinCount"));
    let total = if total.is_finite() {
        total.floor().max(0.0)
    } else {
        0.0
    };
    if total <= 0.0 {
        return Value::Null;
    }
    let scale = js::finite(input.get("scale"))
        .filter(|s| *s > 0.0)
        .unwrap_or(1.0);
    let visible = total.min(MAX_COINS as f64);
    let rows = visible.max(1.0);
    let width = CLUSTER_PAD * 2.0 + READOUT_W + COIN_READOUT_GAP + COIN_SIZE;
    let height = CLUSTER_PAD * 2.0 + rows * COIN_SIZE + (rows - 1.0).max(0.0) * COIN_GAP;
    let content_w = js::round(width * scale);
    let content_h = js::round(height * scale);
    let gap = js::round(PET_GAP * scale);
    let margin = js::round(EDGE_MARGIN * scale);
    let shell = SHELL.map(|side| js::round(side * scale));
    let pet_left = js::round(left);
    let pet_right = js::round(right);
    let pet_cy = js::round((top + bottom) / 2.0);
    let side = match input["sidePreference"].as_str() {
        Some(side @ ("left" | "right")) => side,
        _ => {
            let need = content_w + gap + margin;
            let left_room = pet_left - area.x;
            let right_room = area.x + area.width - pet_right;
            if left_room >= need {
                "left"
            } else if right_room >= need || left_room < right_room {
                "right"
            } else {
                "left"
            }
        }
    };
    let min_x = js::round(area.x + margin);
    let max_x = js::round(area.x + area.width - margin - content_w);
    let x = clamp(
        if side == "left" {
            pet_left - gap - content_w
        } else {
            pet_right + gap
        },
        min_x,
        max_x,
    );
    let min_y = js::round(area.y + margin);
    let max_y = js::round(area.y + area.height - margin - content_h);
    let initial_y = clamp(pet_cy - js::round(content_h / 2.0), min_y, max_y);
    let avoid_gap =
        js::finite(input.get("avoidGap")).map_or(js::round(6.0 * scale), |g| g.max(0.0));
    let avoids: Vec<Rect> = (input["avoidRects"].as_array().into_iter().flatten())
        .filter_map(avoid_rect)
        .collect();
    let y = if avoids.is_empty() {
        initial_y
    } else {
        let mut candidates = vec![initial_y, min_y, max_y];
        for rect in &avoids {
            candidates.push(clamp(
                js::round(rect.y - avoid_gap - content_h),
                min_y,
                max_y,
            ));
            candidates.push(clamp(
                js::round(rect.y + rect.height + avoid_gap),
                min_y,
                max_y,
            ));
        }
        candidates.dedup();
        let mut scored: Vec<(f64, f64, f64)> = Vec::new();
        for y in candidates {
            if scored.iter().any(|(c, ..)| *c == y) {
                continue;
            }
            let candidate = Rect {
                x,
                y,
                width: content_w,
                height: content_h,
            };
            let overlap: f64 = avoids
                .iter()
                .map(|r| overlap(candidate, *r, avoid_gap))
                .sum();
            scored.push((y, overlap, (y - initial_y).abs()));
        }
        scored.sort_by(|a, b| {
            (a.1.total_cmp(&b.1))
                .then(a.2.total_cmp(&b.2))
                .then(a.0.total_cmp(&b.0))
        });
        scored[0].0
    };
    json!({
        "side": side,
        "visibleCoins": visible,
        "contentBounds": { "x": x, "y": y, "width": content_w, "height": content_h },
        "bounds": {
            "x": x - shell[3], "y": y - shell[0],
            "width": content_w + shell[3] + shell[1], "height": content_h + shell[0] + shell[2],
        },
    })
}
