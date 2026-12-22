//! What Kimi's and DeepSeek's own servers say of an account whose key the owner gave: Kimi's
//! 5-hour and weekly limits and DeepSeek's prepaid balance (`src/kimi-quota-{client,normalizer}.js`
//! and `src/deepseek-balance-{client,normalizer}.js` upstream). The app makes the requests and
//! keeps the keys; this has the rules and what the next balance is compared with.

use crate::js;
use crate::quota::normalize_bucket;
use crate::recap_time::{days_from_civil, parse_date};
use serde_json::{Map, Value, json};
use std::path::PathBuf;

const FIVE_HOURS: f64 = 300.0;
const WEEK: f64 = 7.0 * 24.0 * 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Account {
    Kimi,
    DeepSeek,
}

impl Account {
    pub const ALL: [Self; 2] = [Self::Kimi, Self::DeepSeek];

    pub fn url(self) -> &'static str {
        match self {
            Self::Kimi => "https://api.kimi.com/coding/v1/usages",
            Self::DeepSeek => "https://api.deepseek.com/user/balance",
        }
    }

    /// Its name in the quota store.
    pub fn provider(self) -> &'static str {
        match self {
            Self::Kimi => "kimiQuota",
            Self::DeepSeek => "deepseekQuota",
        }
    }

    /// The setting that turns it on.
    pub fn key(self) -> &'static str {
        match self {
            Self::Kimi => "kimiQuotaCollectionEnabled",
            Self::DeepSeek => "deepseekBalanceCollectionEnabled",
        }
    }

    pub fn agent(self) -> &'static str {
        match self {
            Self::Kimi => "kimi-cli",
            Self::DeepSeek => "deepseek-harness",
        }
    }

    /// The answer's body, or the original's name for what went wrong. `body` is `Null` when it
    /// is not JSON.
    pub fn answer(self, status: u16, body: &Value) -> Result<&Value, &'static str> {
        let fine = match self {
            Self::Kimi => (200..300).contains(&status),
            Self::DeepSeek => status == 200,
        };
        if fine {
            return if body.is_object() {
                Ok(body)
            } else {
                Err("malformed-response")
            };
        }
        let ended =
            body["code"] == "access_terminated" || body["error"]["code"] == "access_terminated";
        Err(match (self, status) {
            (_, 429) => "rate-limited",
            (_, 500..) => "server-error",
            (Self::Kimi, 400) => "incompatible-response",
            (Self::Kimi, 401) => "usage-credential-rejected",
            (Self::Kimi, 402) => "membership-unavailable",
            (Self::Kimi, 403) if ended => "access-terminated",
            (Self::Kimi, 403) => "forbidden",
            (Self::Kimi, 404) => "unsupported-or-moved",
            (Self::DeepSeek, 401) => "credential-rejected",
            (Self::DeepSeek, 402) => "payment-required",
            _ => "http-error",
        })
    }
}

/// Whether it can be sent as a key at all.
pub fn is_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 2048 && key.bytes().all(|byte| byte.is_ascii_graphic())
}

/// A number, or a string that is one written plainly.
fn decimal(value: &Value) -> Option<f64> {
    if let Some(number) = value.as_f64() {
        return Some(number);
    }
    let text = value.as_str().filter(|text| text.len() <= 64)?;
    let (whole, fraction) = text.split_once('.').unwrap_or((text, "0"));
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let plain = digits(whole) && digits(fraction) && (whole == "0" || !whole.starts_with('0'));
    plain.then(|| text.parse().ok()).flatten()
}

/// Milliseconds since 1970 of `2026-01-02T03:04:05.678Z`, or with an offset such as `+02:00`.
fn instant(text: &str) -> Option<f64> {
    let (date, time) = text.split_once('T')?;
    let (year, month, day) = parse_date(date)?;
    let at = time.find(['Z', '+', '-'])?;
    let (time, zone) = time.split_at(at);
    let two = |text: Option<&str>| {
        let text = text.filter(|text| text.len() == 2)?;
        text.parse::<i64>().ok()
    };
    let offset = if zone == "Z" {
        0
    } else {
        let mut parts = zone[1..].splitn(2, ':');
        let minutes = two(parts.next())? * 60 + two(parts.next())?;
        if zone.starts_with('-') {
            -minutes
        } else {
            minutes
        }
    };
    let (time, fraction) = time.split_once('.').unwrap_or((time, "0"));
    if fraction.is_empty() || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let millis: i64 = format!("{fraction:0<3}")[..3].parse().ok()?;
    let mut parts = time.splitn(3, ':');
    let (hour, minute, second) = (two(parts.next())?, two(parts.next())?, two(parts.next())?);
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let minutes = days_from_civil(year, month, day) * 1440 + hour * 60 + minute - offset;
    Some((minutes * 60_000 + second * 1000 + millis) as f64)
}

/// A window's bucket and its exact share. Numbers that contradict each other are not shown.
fn window(value: &Value, now_ms: f64, minutes: f64) -> Option<(Value, f64)> {
    let limit = decimal(value.get("limit")?).filter(|limit| *limit > 0.0)?;
    let read = |key: &str| match value.get(key) {
        None => Some(None),
        Some(value) => decimal(value).filter(|n| *n >= 0.0).map(Some),
    };
    let (used, remaining) = (read("used")?, read("remaining")?);
    if remaining.is_some_and(|remaining| remaining > limit) {
        return None;
    }
    let used = match (used, remaining) {
        (Some(used), Some(remaining)) => {
            let fine = (used + remaining - limit).abs() <= 1e-6 * limit.max(1.0);
            fine.then_some(used)?
        }
        (Some(used), None) => used,
        (None, Some(remaining)) => limit - remaining,
        (None, None) => return None,
    };
    let reset = instant(value["resetTime"].as_str()?)?;
    let share = used / limit * 100.0;
    let bucket = normalize_bucket(&json!({
        "usedPercent": share, "windowMinutes": minutes, "resetAt": reset, "capturedAt": now_ms,
    }))?;
    Some((bucket.to_value(), share))
}

fn is_five_hours(value: &Value) -> bool {
    let unit = value["timeUnit"].as_str().unwrap_or_default();
    let unit = unit.trim().to_uppercase();
    let minutes = decimal(&value["duration"]).map(|duration| match unit.as_str() {
        "HOUR" | "TIME_UNIT_HOUR" => duration * 60.0,
        "MINUTE" | "TIME_UNIT_MINUTE" => duration,
        _ => 0.0,
    });
    minutes.is_some_and(|minutes| (minutes - FIVE_HOURS).abs() <= 1e-9)
}

/// Kimi's windows as the quota store takes them. An answer with anything wrong in what is read
/// is refused whole.
pub fn kimi_quota(value: &Value, now_ms: f64) -> Option<Value> {
    let value = value.as_object()?;
    let mut out = Map::new();
    if let Some(usage) = value.get("usage") {
        out.insert("kimiWeekly".into(), window(usage, now_ms, WEEK)?.0);
    }
    if let Some(limits) = value.get("limits") {
        let mut found: Option<(Value, f64)> = None;
        for item in limits.as_array()? {
            if !is_five_hours(&item["window"]) {
                continue;
            }
            let next = window(item.get("detail")?, now_ms, FIVE_HOURS)?;
            if let Some(before) = &found
                && (before.0["resetAt"] != next.0["resetAt"] || (before.1 - next.1).abs() > 1e-9)
            {
                return None;
            }
            found = Some(next);
        }
        if let Some((bucket, _)) = found {
            out.insert("kimiFiveHour".into(), bucket);
        }
    }
    (!out.is_empty()).then_some(Value::Object(out))
}

/// The amount, in yuan if there are any, and its currency.
pub fn deepseek_balance(value: &Value) -> Option<(f64, String)> {
    value["is_available"].as_bool()?;
    let read = |entry: &Value| {
        let currency = entry["currency"].as_str()?;
        let total = entry["total_balance"].as_str()?;
        let (whole, fraction) = total.split_once('.').unwrap_or((total, "0"));
        let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        if !matches!(currency, "CNY" | "USD") || !digits(whole) || !digits(fraction) {
            return None;
        }
        let total: f64 = total.parse().ok().filter(|total: &f64| total.is_finite())?;
        Some((format!("{total:.2}").parse().ok()?, currency.to_owned()))
    };
    let found: Vec<(f64, String)> = (value["balance_infos"].as_array()?.iter())
        .filter_map(read)
        .collect();
    let yuan = found.iter().find(|(_, currency)| currency == "CNY");
    yuan.or(found.first()).cloned()
}

/// The balance as the store takes it, and what is kept to compare the next one with. The share
/// used is of the amount there was after the last top-up. Another key begins without `before`.
pub fn balance_quota(
    (amount, currency): &(f64, String),
    before: Option<&Value>,
    now_ms: f64,
) -> (Value, Value) {
    let before = before.filter(|before| before["currency"] == **currency);
    let number = |key: &str| before.and_then(|before| before[key].as_f64());
    let cents = |amount: f64| (amount * 100.0).round();
    let baseline = match (number("lastAmount"), number("baseline")) {
        (Some(last), Some(baseline)) if cents(*amount) - cents(last) < 1.0 => baseline,
        _ => *amount,
    };
    let used = if *amount <= 0.0 || baseline <= 0.0 {
        100.0
    } else {
        ((1.0 - amount / baseline) * 100.0)
            .round()
            .clamp(0.0, 100.0)
    };
    (
        json!({"deepseekBalance": {
            "amount": amount, "baseline": baseline, "currency": currency,
            "usedPercent": used, "capturedAt": now_ms,
        }}),
        json!({
            "version": 1, "currency": currency, "baseline": baseline, "lastAmount": amount,
        }),
    )
}

/// What is kept of DeepSeek between two runs: the amount after the last top-up, and that the
/// key was refused. It belongs to the key saved now and goes with it.
pub struct Ledger(pub PathBuf);

impl Ledger {
    fn load(&self) -> Option<Value> {
        let text = std::fs::read_to_string(&self.0).ok()?;
        serde_json::from_str::<Value>(&text)
            .ok()
            .filter(|saved| saved["version"] == 1)
    }

    fn save(&self, value: &Value) -> bool {
        let saved = js::write_private(&self.0, value.to_string().as_bytes());
        if let Err(error) = &saved {
            eprintln!("clawd-native: DeepSeek's balance not kept: {error}");
        }
        saved.is_ok()
    }

    pub fn is_rejected(&self) -> bool {
        self.load().is_some_and(|saved| saved["rejected"] == true)
    }

    pub fn reject(&self) {
        let mut saved = self.load().unwrap_or_else(|| json!({ "version": 1 }));
        saved["rejected"] = true.into();
        self.save(&saved);
    }

    /// The owner wants the same key tried again.
    pub fn retry(&self) {
        if let Some(Value::Object(mut saved)) = self.load()
            && saved.remove("rejected").is_some()
        {
            self.save(&saved.into());
        }
    }

    /// Another key: nothing of the last one stays.
    pub fn forget(&self) {
        if let Err(error) = std::fs::remove_file(&self.0)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            eprintln!("clawd-native: DeepSeek's balance not forgotten: {error}");
        }
    }

    /// The balance as the ring takes it; `None` when what it is compared with cannot be kept.
    pub fn quota(&self, balance: &(f64, String), now_ms: f64) -> Option<Value> {
        let (quota, next) = balance_quota(balance, self.load().as_ref(), now_ms);
        self.save(&next).then_some(quota)
    }
}
