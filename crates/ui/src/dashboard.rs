//! The words of the Dashboard's cards, as `src/dashboard-renderer.js` writes them.

use crate::{Lang, text};

/// Words of this version: (key, English, Portuguese).
pub(crate) const OWN: &[(&str, &str, &str)] = &[
    ("ownRename", "Rename", "Renomear"),
    ("ownRenameField", "Session name", "Nome da sessão"),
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

/// What the original calls an event of an agent; its own name when it has no word for it.
pub fn plan(lang: Lang, done: u32, steps: u32, percent: u32) -> String {
    say(lang, "codexPlanProgress")
        .replace("{completed}", &done.to_string())
        .replace("{total}", &steps.to_string())
        .replace("{percent}", &percent.to_string())
}

pub fn event(lang: Lang, name: &str) -> String {
    let key = match name {
        "event_msg:task_complete" => "eventLabelStop".into(),
        "UserPromptExpansion" => "eventLabelUserPromptSubmit".into(),
        name => format!("eventLabel{name}"),
    };
    text(lang, &key).unwrap_or(name).to_owned()
}
