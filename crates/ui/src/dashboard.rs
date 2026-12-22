//! The words of the Dashboard's cards, as `src/dashboard-renderer.js` writes them.

use crate::{Lang, text};

/// Words of this version: (key, English, Portuguese).
pub(crate) const OWN: &[(&str, &str, &str)] = &[
    ("ownRename", "Rename", "Renomear"),
    ("ownRenameField", "Session name", "Nome da sessão"),
    ("ownQuotaTitle", "Quotas", "Cotas"),
];

/// Original words the app names for the Dashboard, which the recorder looks for here.
pub const DASHBOARD_WORDS: &[&str] = &[
    "sessionHudStatusAttention",
    "sessionStatusBadgeDoneTooltip",
    "dashboardWindowTitle",
    "dashboardCount",
    "dashboardEmpty",
    "dashboardEmptyHint",
    "dashboardHeadless",
    "dashboardNoPath",
    "dashboardUnknownAgent",
    "dashboardLastEventPrefix",
    "dashboardJumpTerminal",
    "dashboardOpenFolder",
    "dashboardHideSessionTitle",
    "dashboardQuickSelectHint",
    "dashboardQuickSelectSubmitted",
    "dashboardQuickSelectEmpty",
    "dashboardQuickSelectUnavailable",
    "dashboardQuickSelectAlreadyRequested",
    "dashboardQuickSelectBusy",
    "sessionLocal",
    "sessionBadgeRunning",
    "sessionBadgeDone",
    "sessionBadgeInterrupted",
    "sessionBadgeIdle",
    "sessionOpenFolderUnavailable",
    "sessionJustNow",
    "sessionHudElapsedSec",
    "sessionMinAgo",
    "sessionHrAgo",
    "dashboardContextUsage",
    "dashboardContextUsageUnknownLimit",
    "eventLabelPostToolBatch",
    "eventLabelSessionStart",
    "eventLabelSessionEnd",
    "eventLabelUserPromptSubmit",
    "eventLabelPreToolUse",
    "eventLabelPostToolUse",
    "eventLabelPostToolUseFailure",
    "eventLabelAfterAgent",
    "eventLabelStop",
    "eventLabelStopFailure",
    "eventLabelApiError",
    "eventLabelSubagentStart",
    "eventLabelSubagentStop",
    "eventLabelPreCompress",
    "eventLabelPreCompact",
    "eventLabelPostCompact",
    "eventLabelNotification",
    "eventLabelElicitation",
    "eventLabelWorktreeCreate",
    "dashboardModel",
    "dashboardMarkRead",
    "dashboardMarkReadTitle",
    "dashboardHistoryTitle",
    "dashboardHistoryHint",
    "dashboardHistoryShowOther",
    "dashboardHistoryHideOther",
    "dashboardHistoryInterrupted",
    "dashboardHistoryResume",
    "dashboardHistoryResuming",
    "dashboardHistoryResumeFailed",
    "dashboardHistoryNotConfirmed",
    "dashboardHistoryTranscriptMissing",
    "dashboardQuotaSectionAntigravity",
    "dashboardQuotaGroupGemini",
    "dashboardQuotaGroupThirdParty",
    "dashboardQuotaSectionClaudeCode",
    "dashboardQuotaSectionCodex",
    "dashboardQuotaSectionCodexSpark",
    "dashboardQuotaSectionKimiCode",
    "dashboardQuotaSectionDeepseek",
    "dashboardQuotaSourceLocal",
    "dashboardQuotaAsOf",
    "dashboardQuotaFiveHour",
    "dashboardQuotaWeekly",
    "dashboardQuotaResetIn",
    "dashboardQuotaResetOn",
    "dashboardQuotaResetHoursMinutes",
    "dashboardQuotaResetMinutes",
    "dashboardDeepseekBalanceBaseline",
    "dashboardKimiQuotaRefreshShort",
    "dashboardKimiQuotaRefreshing",
    "dashboardKimiQuotaEmpty",
    "sessionAutomationLabel",
    "sessionAutomationFollowGlobal",
    "sessionAutomationAsk",
    "sessionAutomationAutoTools",
    "sessionAutomationLimitReached",
    "sessionAutomationConfirmTitle",
    "sessionAutomationConfirmMessage",
    "sessionAutomationConfirmDetail",
    "sessionAutomationConfirmEnable",
];

fn say(lang: Lang, key: &'static str) -> &'static str {
    text(lang, key).unwrap_or(key)
}

/// How long ago, such as `4m ago`.
pub fn elapsed(lang: Lang, ms: u64) -> String {
    let seconds = ms / 1_000;
    let (key, n) = match seconds {
        0..5 => return say(lang, "sessionJustNow").into(),
        5..60 => ("sessionHudElapsedSec", seconds),
        60..3_600 => ("sessionMinAgo", seconds / 60),
        _ => ("sessionHrAgo", seconds / 3_600),
    };
    say(lang, key).replace("{n}", &n.to_string())
}

/// `1,234,567`, or with dots in Portuguese.
fn grouped(lang: Lang, count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(if lang == Lang::Portuguese { '.' } else { ',' });
        }
        out.push(digit);
    }
    out
}

/// How full the agent's context is. `None` when nothing is known.
pub fn context(
    lang: Lang,
    used: Option<u64>,
    limit: Option<u64>,
    percent: Option<u8>,
) -> Option<String> {
    let name = say(lang, "dashboardContextUsage");
    let Some(used) = used else {
        return percent.map(|percent| format!("{name}: {percent}%"));
    };
    let used = grouped(lang, used);
    let Some(limit) = limit else {
        let words = say(lang, "dashboardContextUsageUnknownLimit");
        return Some(words.replace("{used}", &used));
    };
    let percent = percent.map_or_else(String::new, |percent| format!(" ({percent}%)"));
    Some(format!(
        "{name}: {used} / {}{percent}",
        grouped(lang, limit)
    ))
}

pub fn plan(lang: Lang, done: u32, steps: u32, percent: u32) -> String {
    say(lang, "codexPlanProgress")
        .replace("{completed}", &done.to_string())
        .replace("{total}", &steps.to_string())
        .replace("{percent}", &percent.to_string())
}

/// What the original calls an event of an agent; its own name when it has no word for it.
pub fn event(lang: Lang, name: &str) -> String {
    let key = match name {
        "event_msg:task_complete" => "eventLabelStop".into(),
        "UserPromptExpansion" => "eventLabelUserPromptSubmit".into(),
        name => format!("eventLabel{name}"),
    };
    text(lang, &key).unwrap_or(name).to_owned()
}

/// `3h 5m`, or `5m`.
fn hours_minutes(lang: Lang, ms: f64) -> String {
    let minutes = (ms / 60_000.0).round().max(0.0) as u64;
    let key = match minutes / 60 {
        0 => "dashboardQuotaResetMinutes",
        _ => "dashboardQuotaResetHoursMinutes",
    };
    say(lang, key)
        .replace("{h}", &(minutes / 60).to_string())
        .replace("{m}", &(minutes % 60).to_string())
}

/// `Jul 26`, or `26 de jul.`
pub fn short_date(lang: Lang, month: u32, day: u32) -> String {
    const MONTHS: [[&str; 2]; 12] = [
        ["Jan", "jan"],
        ["Feb", "fev"],
        ["Mar", "mar"],
        ["Apr", "abr"],
        ["May", "mai"],
        ["Jun", "jun"],
        ["Jul", "jul"],
        ["Aug", "ago"],
        ["Sep", "set"],
        ["Oct", "out"],
        ["Nov", "nov"],
        ["Dec", "dez"],
    ];
    let [en, pt] = MONTHS[(month.clamp(1, 12) - 1) as usize];
    match lang {
        Lang::English => format!("{en} {day}"),
        Lang::Portuguese => format!("{day} de {pt}."),
    }
}

/// The start of a line of limits: whose they are, and how old when they are old.
pub fn quota_source(
    lang: Lang,
    host: Option<&str>,
    named: bool,
    group: Option<u8>,
    old_ms: Option<f64>,
) -> Option<String> {
    let mut parts = vec![];
    if named {
        parts.push(
            host.unwrap_or(say(lang, "dashboardQuotaSourceLocal"))
                .into(),
        );
    }
    match group {
        Some(0) => parts.push(say(lang, "dashboardQuotaGroupGemini").to_owned()),
        Some(_) => parts.push(say(lang, "dashboardQuotaGroupThirdParty").to_owned()),
        None => {}
    }
    if let Some(old) = old_ms {
        parts.push(say(lang, "dashboardQuotaAsOf").replace("{time}", &hours_minutes(lang, old)));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// One window of the limits, such as `5h: 25% · Resets in 1h 5m`. `reset` is the time until it,
/// or its month and day.
pub fn quota_window(
    lang: Lang,
    label: Option<&str>,
    weekly: bool,
    used: f64,
    balance: Option<&[String; 2]>,
    reset: Option<Result<f64, (u32, u32)>>,
) -> String {
    let usual = match weekly {
        true => "dashboardQuotaWeekly",
        false => "dashboardQuotaFiveHour",
    };
    let mut line = match balance {
        Some([left, full]) => {
            let full = say(lang, "dashboardDeepseekBalanceBaseline").replace("{amount}", full);
            format!("{left} · {full}")
        }
        None => {
            let label = label.unwrap_or(say(lang, usual));
            format!("{label}: {}%", used.round())
        }
    };
    if let Some(reset) = reset {
        let words = match reset {
            Ok(ms) => {
                say(lang, "dashboardQuotaResetIn").replace("{time}", &hours_minutes(lang, ms))
            }
            Err((month, day)) => {
                say(lang, "dashboardQuotaResetOn").replace("{date}", &short_date(lang, month, day))
            }
        };
        line = format!("{line} · {words}");
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_in_words() {
        let hour = 3_600_000.0;
        let line = quota_window(Lang::English, None, false, 25.4, None, Some(Ok(1.5 * hour)));
        assert_eq!(line, "5h: 25% · Resets in 1h 30m");
        let line = quota_window(
            Lang::Portuguese,
            Some("7d"),
            true,
            3.0,
            None,
            Some(Err((7, 26))),
        );
        assert!(
            line.starts_with("7d: 3% · ") && line.ends_with("26 de jul."),
            "{line}"
        );
        let money = ["$5.00".to_owned(), "$10.00".to_owned()];
        let line = quota_window(Lang::English, None, false, 50.0, Some(&money), None);
        assert!(
            line.starts_with("$5.00 · ") && line.contains("$10.00"),
            "{line}"
        );
        assert_eq!(quota_source(Lang::English, None, false, None, None), None);
        let source = quota_source(Lang::English, None, true, Some(0), Some(300_000.0));
        assert_eq!(source.as_deref(), Some("Local · Gemini · as of 5m ago"));
    }
}
