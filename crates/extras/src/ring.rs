//! The quota ring beside the pet, as upstream `src/quota-ring-geometry.js`: which coins it
//! shows (three at most, one per source and provider), their labels and colours, and where the
//! cluster sits (left of the pet unless only the right has room).

use crate::js;
use crate::quota::drawable_balance;
use serde_json::{Value, json};
use std::collections::HashMap;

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

/// One ring of a coin: a window of time and how much of it is used.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    /// The longer, weekly window. Drawn inside, unless it is the coin's only one.
    pub weekly: bool,
    /// From 0 to 100.
    pub used: f64,
    pub label: String,
    /// It ended, and nothing was reported since.
    pub reset: bool,
    /// Its last report is old.
    pub stale: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Coin {
    pub key: &'static str,
    pub label: &'static str,
    /// The outer ring first; one or two.
    pub windows: Vec<Window>,
    /// The window the number speaks of.
    pub headline: usize,
    /// The window it speaks of while nothing is close to its end.
    pub resting: usize,
    /// Which source it came from, as the store names it.
    pub source: String,
    /// Money left, for the providers that sell it instead of windows.
    pub amount: Option<String>,
    pub host: Option<String>,
    /// More than one machine reports, so each coin says which is its own.
    pub names_host: bool,
}

/// Red, green, blue and opacity.
pub type Paint = ([u8; 3], f64);

/// How a ring is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    pub bed: Paint,
    pub dashed: bool,
    /// The share of the circle, from 0 to 1.
    pub fill: Option<(f64, Paint)>,
}

pub(crate) fn stale_after_ms(provider: &str) -> f64 {
    let minutes = match provider {
        "kimiQuota" => 7.0,
        "deepseekQuota" => 12.0,
        _ => 5.0,
    };
    minutes * 60_000.0
}

/// The window a ring shows among those of its length: one still running before one that
/// ended, a recent report before an old one, then the most used.
fn window(source: &Value, provider: &RingProvider, weekly: bool, now_ms: f64) -> Option<Window> {
    let entry = &source[provider.key];
    let entry_seen = js::finite(entry.get("lastSeenAt")).or(js::finite(entry.get("updatedAt")));
    let fields = if weekly {
        provider.inner
    } else {
        provider.outer
    };
    let mut best: Option<Window> = None;
    for (index, field) in fields.iter().enumerate() {
        let bucket = &entry["group"][*field];
        if !bucket.is_object() {
            continue;
        }
        let ended = js::finite(bucket.get("resetAt")).is_some_and(|at| at <= now_ms);
        let reset = ended || bucket["expired"] == true;
        let used = js::finite(bucket.get("usedPercent")).unwrap_or(0.0);
        let seen = js::finite(bucket.get("lastSeenAt")).or(entry_seen);
        let mut label = window_label(
            &bucket["windowMinutes"],
            match (provider.balance, weekly) {
                (true, _) => "",
                (_, true) => "7d",
                (_, false) => "5h",
            },
        );
        if fields.len() > 1 {
            label = format!("{}·{label}", ["G", "C/G"][index.min(1)]);
        }
        let found = Window {
            weekly,
            used: if reset { 0.0 } else { used.clamp(0.0, 100.0) },
            label,
            reset,
            stale: seen.is_some_and(|at| now_ms - at > stale_after_ms(provider.key)),
        };
        let rank = |it: &Window| (!it.reset, !it.stale);
        let better = best.as_ref().is_none_or(|best| {
            rank(&found) > rank(best) || (rank(&found) == rank(best) && found.used > best.used)
        });
        if better {
            best = Some(found);
        }
    }
    best
}

pub(crate) fn money(bucket: &Value) -> Option<String> {
    let amount = js::finite(bucket.get("amount"))?;
    let sign = if bucket["currency"] == "USD" {
        "$"
    } else {
        "¥"
    };
    Some(if amount >= 100.0 {
        format!("{sign}{}", js::round(amount))
    } else {
        format!("{sign}{amount:.2}")
    })
}

/// What each coin shows, as upstream `buildCoinModel`. The number is the short window's,
/// until another one is close to its end.
pub fn read(
    sources: &[Value],
    hidden: Option<&Value>,
    shown: Option<&Value>,
    now_ms: f64,
) -> Vec<Coin> {
    let drawn = coins(sources, hidden, shown);
    let many = drawn
        .windows(2)
        .any(|two| !std::ptr::eq(two[0].0, two[1].0));
    let coin = |(source, provider): (&Value, &'static RingProvider)| {
        let windows: Vec<Window> = [false, true]
            .into_iter()
            .filter_map(|weekly| window(source, provider, weekly, now_ms))
            .collect();
        let fresh = windows.iter().position(|it| !it.stale);
        let resting = fresh.unwrap_or(0);
        let live = |it: &Window| !it.reset;
        let any_fresh = windows.iter().any(|it| live(it) && !it.stale);
        let mut binding: Option<usize> = None;
        for (index, it) in windows.iter().enumerate() {
            let counts = live(it) && (!it.stale || !any_fresh);
            if counts && binding.is_none_or(|best| it.used > windows[best].used) {
                binding = Some(index);
            }
        }
        let headline = binding
            .filter(|index| windows[*index].used >= 60.0)
            .unwrap_or(resting);
        let of_profile =
            (source["sourceKey"].as_str()).is_some_and(|key| key.starts_with("codex-profile:"));
        (!windows.is_empty()).then(|| Coin {
            key: provider.key,
            label: provider.label,
            headline,
            resting,
            source: source["sourceKey"].as_str().unwrap_or_default().to_owned(),
            amount: (provider.balance)
                .then(|| money(&source[provider.key]["group"][provider.outer[0]]))
                .flatten(),
            host: source["host"].as_str().map(str::to_owned),
            names_host: many || of_profile,
            windows,
        })
    };
    drawn.into_iter().filter_map(coin).collect()
}

/// A healthy ring's own colour, so that the two windows are told apart.
fn hue(provider: &str, weekly: bool) -> [u8; 3] {
    match (provider, weekly) {
        ("codexQuota", false) => [0xa7, 0x8b, 0xfa],
        ("codexQuota", true) => [0x22, 0xd3, 0xee],
        ("antigravityQuota", false) => [0x38, 0xbd, 0xf8],
        ("antigravityQuota", true) => [0x63, 0x66, 0xf1],
        ("kimiQuota", false) => [0x3b, 0x93, 0xf7],
        ("kimiQuota", true) => [0xe2, 0x7a, 0xeb],
        ("deepseekQuota", _) => [0x7a, 0xa0, 0xe8],
        (_, false) => [0x2d, 0xd4, 0xbf],
        (_, true) => [0x64, 0x89, 0xf7],
    }
}

/// How long a coin goes back to its usual window.
const FLASH_MS: f64 = 1600.0;

#[derive(Default)]
struct Flash {
    last: Option<f64>,
    /// It moved, and the owner was not shown yet.
    owed: bool,
    until: f64,
}

/// While another window is close to its end the number speaks of that one. When the usual window
/// moves, the number goes back to it for a moment, at once or as soon as the ring is on screen.
#[derive(Default)]
pub struct Flashes(HashMap<(&'static str, String), Flash>);

impl Flashes {
    /// Puts the usual window on the coins that go back to it, and says in how many milliseconds
    /// the first of them ends.
    pub fn look(&mut self, coins: &mut [Coin], visible: bool, now_ms: f64) -> Option<f64> {
        let key = |coin: &Coin| (coin.key, coin.source.clone());
        self.0
            .retain(|kept, _| coins.iter().any(|coin| key(coin) == *kept));
        let mut first: Option<f64> = None;
        for coin in coins {
            let window = &coin.windows[coin.resting];
            let used = (!window.reset).then_some(window.used);
            let Some(flash) = self.0.get_mut(&key(coin)) else {
                // What was there from the start did not move.
                let flash = Flash {
                    last: used,
                    ..Flash::default()
                };
                self.0.insert(key(coin), flash);
                continue;
            };
            flash.owed |= flash.last != used;
            flash.last = used;
            let hidden = coin.headline != coin.resting;
            if flash.owed && visible {
                flash.owed = false;
                // One already on is not made longer: the warning has to come back.
                if hidden && flash.until <= now_ms {
                    flash.until = now_ms + FLASH_MS;
                }
            }
            if hidden && flash.until > now_ms {
                coin.headline = coin.resting;
                let left = flash.until - now_ms;
                first = Some(first.map_or(left, |first| first.min(left)));
            }
        }
        first
    }
}

/// What the owner's switch leaves chosen: the ones chosen, or those on screen when nothing was
/// ever chosen, with this one or without it. `None` when it would be too many.
pub fn choose(list: &[Value], shown: Option<&Value>, key: &str, on: bool) -> Option<Vec<String>> {
    let on_screen = || {
        (list.iter())
            .filter(|it| it["shown"] == true)
            .filter_map(|it| it["key"].as_str().map(str::to_owned))
            .collect()
    };
    let mut chosen = keys(shown).unwrap_or_else(on_screen);
    chosen.retain(|it| it != key);
    if on {
        chosen.push(key.to_owned());
    }
    (chosen.len() <= MAX_COINS).then_some(chosen)
}

/// Whether the Settings list has this one on.
pub fn is_chosen(entry: &Value) -> bool {
    entry["shown"] == true || (entry["selected"] == true && entry["coinCount"] == 0)
}

/// Whether there is no room for this one while the others are on.
pub fn is_blocked(list: &[Value], shown: Option<&Value>, entry: &Value) -> bool {
    let count = |entry: &Value, key: &str| entry[key].as_u64().unwrap_or(0) as usize;
    let on_screen: usize = list.iter().map(|it| count(it, "shownCoinCount")).sum();
    let chosen = keys(shown).map_or_else(
        || list.iter().filter(|it| it["selected"] == true).count(),
        |chosen| chosen.len(),
    );
    !is_chosen(entry) && (chosen >= MAX_COINS || on_screen + count(entry, "coinCount") > MAX_COINS)
}

impl Coin {
    /// Whether this window's ring asks to be seen: it is almost used up, and that is news.
    pub fn is_near(&self, window: &Window) -> bool {
        !window.reset && !window.stale && severity(&window.used.into()) == Severity::Hot
    }

    pub fn is_reset(&self) -> bool {
        self.windows.iter().all(|it| it.reset)
    }

    /// Every report is old: the whole coin fades.
    pub fn is_stale(&self) -> bool {
        !self.is_reset() && self.windows.iter().all(|it| it.stale)
    }

    /// The number beside the coin.
    pub fn number(&self, remaining: bool) -> String {
        if let Some(amount) = &self.amount {
            return amount.clone();
        }
        let used = self.windows[self.headline].used;
        let shown = if remaining { 100.0 - used } else { used };
        format!("{}%", js::round(shown))
    }

    pub fn arc(&self, window: &Window, remaining: bool) -> Arc {
        const STALE: [u8; 3] = [0xae, 0xb6, 0xc4];
        let own = hue(self.key, window.weekly);
        let dashed = window.reset && !remaining;
        let bed = if window.stale {
            (STALE, 0.24)
        } else {
            (own, if dashed { 0.2 } else { 0.14 })
        };
        let share = if window.reset {
            1.0
        } else if remaining || self.amount.is_some() {
            1.0 - window.used / 100.0
        } else {
            window.used / 100.0
        };
        let paint = if window.stale {
            (STALE, 0.62)
        } else if window.reset {
            ([0x90, 0x96, 0xa1], 0.56)
        } else {
            match severity(&window.used.into()) {
                Severity::Ok => (own, 1.0),
                Severity::Warn => ([0xfb, 0xbf, 0x24], 1.0),
                Severity::Hot => ([0xf8, 0x71, 0x71], 1.0),
            }
        };
        Arc {
            bed,
            dashed,
            fill: (!dashed).then_some((share, paint)),
        }
    }
}
