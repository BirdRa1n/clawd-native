// Adapted from src/dashboard-renderer.js of clawd-on-desk,
// Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! What the Dashboard says of each account's limits, as numbers: the words are the caller's.

use crate::js;
use crate::quota::{PROVIDERS, drawable_balance};
use crate::ring::{money, stale_after_ms, window_label};
use serde_json::Value;

/// One provider, with the lines of every computer that told its limits.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub provider: &'static str,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// The computer; `None` for this one.
    pub host: Option<String>,
    /// More than one source tells limits, so this computer is named too.
    pub named: bool,
    /// Antigravity's two kinds of model: 0 for Gemini, 1 for the others.
    pub group: Option<u8>,
    /// How old the numbers are, when they are old.
    pub old_ms: Option<f64>,
    pub windows: Vec<Window>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    /// Such as `5h`; `None` for the usual one of its kind.
    pub label: Option<String>,
    pub weekly: bool,
    pub used: f64,
    pub reset_at: Option<f64>,
    /// The day of the reset says more than the time until it.
    pub by_date: bool,
    /// What is left, and what it was at its fullest, for an account with money in it.
    pub balance: Option<[String; 2]>,
}

fn window(bucket: &Value, weekly: bool, now_ms: f64) -> Option<Window> {
    if !bucket.is_object() {
        return None;
    }
    let reset_at = js::finite(bucket.get("resetAt"));
    let ended = bucket["expired"] == true || reset_at.is_some_and(|at| at <= now_ms);
    let label = window_label(&bucket["windowMinutes"], "");
    let minutes = js::number(bucket.get("windowMinutes"));
    let known = minutes.is_finite() && minutes > 0.0;
    Some(Window {
        label: Some(label).filter(|label| !label.is_empty()),
        weekly,
        // The window began again: nothing was told since.
        used: if ended {
            0.0
        } else {
            js::finite(bucket.get("usedPercent")).unwrap_or(0.0)
        },
        reset_at: reset_at.filter(|_| !ended),
        by_date: if known { minutes >= 1_440.0 } else { weekly },
        balance: None,
    })
}

pub fn sections(sources: &[Value], now_ms: f64) -> Vec<Section> {
    let named = sources.len() > 1;
    let of = |(provider, fields): &(&'static str, &'static [&'static str])| {
        let mut lines = vec![];
        for source in sources {
            let entry = &source[*provider];
            let group = &entry["group"];
            let seen = js::finite(entry.get("lastSeenAt")).or(js::finite(entry.get("updatedAt")));
            for (kind, pair) in fields.chunks(2).enumerate() {
                let mut windows: Vec<Window> = (pair.iter().enumerate())
                    .filter_map(|(at, field)| window(&group[*field], at == 1, now_ms))
                    .collect();
                if *provider == "deepseekQuota" {
                    let bucket = &group[pair[0]];
                    if !drawable_balance(bucket) {
                        continue;
                    }
                    let full = serde_json::json!({
                        "amount": bucket["baseline"], "currency": bucket["currency"],
                    });
                    if let (Some(window), Some(left), Some(full)) =
                        (windows.first_mut(), money(bucket), money(&full))
                    {
                        window.balance = Some([left, full]);
                    }
                }
                if windows.is_empty() {
                    continue;
                }
                lines.push(Line {
                    host: source["host"].as_str().map(str::to_owned),
                    named,
                    group: (fields.len() > 2).then_some(kind as u8),
                    old_ms: (seen.map(|at| now_ms - at))
                        .filter(|age| *age > stale_after_ms(provider)),
                    windows,
                });
            }
        }
        (!lines.is_empty()).then_some(Section { provider, lines })
    };
    PROVIDERS.iter().filter_map(of).collect()
}
