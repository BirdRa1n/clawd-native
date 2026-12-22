//! Stage 10 in the app: Footprints (Recap), the session history, Claude's quota and its
//! reminders, and the Codex Pets made into themes. The rules are in the `extras` crate; this
//! module only gives them folders, the clock and the events.
//!
//! Events are recorded on the server's threads, before the app's main thread sees them, so
//! files are never written on the main thread.

use clawd_core::Event;
use extras::recap::{self, Identity, Input, Recap};
use extras::recap_time::Zone;
use extras::{alerts, codex_pet, history, quota};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// The system's time zone, as `localtime_r` gives it.
pub struct SystemZone;

impl Zone for SystemZone {
    fn id(&self) -> &str {
        "system"
    }

    fn offset_minutes(&self, epoch_ms: i64) -> i32 {
        let seconds = epoch_ms.div_euclid(1000) as libc::time_t;
        // SAFETY: `localtime_r` only writes the `tm` it is given.
        unsafe {
            let mut tm: libc::tm = std::mem::zeroed();
            if libc::localtime_r(&seconds, &mut tm).is_null() {
                return 0;
            }
            (tm.tm_gmtoff / 60) as i32
        }
    }
}

/// What the settings say.
#[derive(Clone, Debug)]
pub struct Choices {
    pub recap: bool,
    pub claude_quota: bool,
    pub alerts: alerts::Config,
    pub portuguese: bool,
}

struct Extras {
    own: PathBuf,
    choices: Choices,
    recap: Option<Recap>,
    /// When the daily sums were last saved: saving waits for the end of a turn or 30 seconds,
    /// as each save waits for the disk.
    recap_saved_at: f64,
    /// Claude sessions that said `startup` or `clear`, counted once something else happens in
    /// them, as upstream `pendingClaudeRecapStarts`.
    pending_starts: HashMap<String, (i64, String)>,
    history: PathBuf,
    boot: Option<f64>,
    quota: quota::Store,
    alerts: alerts::Alerts,
}

static EXTRAS: Mutex<Option<Extras>> = Mutex::new(None);
const MAX_PENDING_STARTS: usize = 256;
const RECAP_SAVE_MS: f64 = 30_000.0;

pub fn now_ms() -> f64 {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    since.as_millis() as f64
}

/// When the Mac last started, from `kern.boottime`.
fn boot_ms() -> Option<f64> {
    let mut time = libc::timeval {
        tv_sec: 0,
        tv_usec: 0,
    };
    let mut size = std::mem::size_of::<libc::timeval>();
    let mut name = [libc::CTL_KERN, libc::KERN_BOOTTIME];
    // SAFETY: the buffer is a `timeval` of the size given.
    let done = unsafe {
        libc::sysctl(
            name.as_mut_ptr(),
            2,
            (&raw mut time).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    (done == 0 && time.tv_sec > 0)
        .then(|| time.tv_sec as f64 * 1000.0 + f64::from(time.tv_usec) / 1000.0)
}

fn open_recap(own: &Path, choices: &Choices) -> Option<Recap> {
    if !choices.recap {
        return None;
    }
    match Recap::open(&own.join("recap"), now_ms() as i64, &SystemZone) {
        Ok(recap) => Some(recap),
        Err(error) => {
            eprintln!("clawd-native: footprints are off: {error}");
            None
        }
    }
}

/// The settings changed.
pub fn set_choices(choices: Choices) {
    let mut guard = EXTRAS.lock().unwrap_or_else(|poison| poison.into_inner());
    let Some(extras) = guard.as_mut() else { return };
    if choices.recap != extras.recap.is_some() {
        if let Some(mut recap) = extras.recap.take()
            && let Err(error) = recap.flush()
        {
            eprintln!("clawd-native: footprints not saved: {error}");
        }
        extras.pending_starts.clear();
        extras.recap = open_recap(&extras.own, &choices);
    }
    // Turned off, what was collected goes too, as in the original.
    if extras.choices.claude_quota
        && !choices.claude_quota
        && extras.quota.clear_provider("claudeQuota") > 0
        && let Err(error) = extras.quota.flush()
    {
        eprintln!("clawd-native: quota not cleared: {error}");
    }
    extras.choices = choices;
}

/// What each agent did in a period, the most active first. `None` when Footprints is off.
pub fn recap_rows(period: &str) -> Option<Vec<extras::recap::Row>> {
    let guard = EXTRAS.lock().unwrap_or_else(|poison| poison.into_inner());
    let recap = guard.as_ref()?.recap.as_ref()?;
    let mut rows = recap.summary(period, now_ms() as i64, &SystemZone)?.agents;
    rows.sort_by(|a, b| (b.activity.cmp(&a.activity)).then_with(|| a.agent.cmp(&b.agent)));
    Some(rows)
}

/// The squares of a period, and since when Footprints records.
pub fn recap_grid(period: &str) -> Option<(extras::recap::Grid, String)> {
    let guard = EXTRAS.lock().unwrap_or_else(|poison| poison.into_inner());
    let recap = guard.as_ref()?.recap.as_ref()?;
    let since = extras::recap_time::local(recap.created_at, &SystemZone).date;
    let grid = recap.grid(period, now_ms() as i64, &SystemZone)?;
    Some((grid, since))
}

/// Deletes what Footprints recorded; it goes on recording if it was.
pub fn clear_recap() -> std::io::Result<()> {
    let mut guard = EXTRAS.lock().unwrap_or_else(|poison| poison.into_inner());
    let Some(extras) = guard.as_mut() else {
        return Ok(());
    };
    extras.recap = None;
    extras.pending_starts.clear();
    let cleared = Recap::clear(&extras.own.join("recap"));
    extras.recap = open_recap(&extras.own, &extras.choices);
    cleared
}

/// Opens the files under `own` (`~/.clawd-native`).
pub fn start(own: &Path, choices: Choices) {
    let now = now_ms();
    let recap = open_recap(own, &choices);
    let extras = Extras {
        own: own.to_owned(),
        recap,
        recap_saved_at: now,
        pending_starts: HashMap::new(),
        history: own.join(history::DIR_NAME),
        boot: boot_ms(),
        quota: quota::Store::open(Some(&own.join("quota-accounts.json")), now),
        alerts: alerts::Alerts::open(Some(&own.join("quota-alerts.json")), now),
        choices,
    };
    *EXTRAS.lock().unwrap_or_else(|poison| poison.into_inner()) = Some(extras);
}

/// A Claude session that may be taken up again.
#[derive(Clone, Debug)]
pub struct Recent {
    pub row: history::Row,
    /// Whether Claude still has its transcript; `None` when that is not known.
    pub transcript: Option<bool>,
    /// Taking it up again should work: the transcript and the folder are there.
    pub certain: bool,
}

/// The most certain rows the Dashboard lists, as the original's.
const MAX_RECENT: usize = 25;

fn history_place() -> Option<(PathBuf, Option<f64>)> {
    let guard = EXTRAS.lock().unwrap_or_else(|poison| poison.into_inner());
    guard.as_ref().map(|it| (it.history.clone(), it.boot))
}

/// Reads the history and looks for the transcripts: never on the main thread.
pub fn recent(home: &Path) -> Vec<Recent> {
    let Some((dir, boot)) = history_place() else {
        return vec![];
    };
    let mut certain = 0;
    let rows = history::load(&dir, now_ms(), boot).into_iter().map(|row| {
        let claude = match &row.profile {
            history::Profile::Default => home.join(".claude"),
            history::Profile::Custom(dir) => PathBuf::from(dir),
        };
        let transcript = history::transcript_present(&claude.join("projects"), &row);
        let folder = Path::new(&row.cwd);
        let there = folder.is_absolute() && folder.is_dir();
        Recent {
            certain: transcript == Some(true) && there,
            row,
            transcript,
        }
    });
    rows.filter(|recent| {
        certain += usize::from(recent.certain);
        !recent.certain || certain <= MAX_RECENT
    })
    .collect()
}

/// Opens Terminal on `claude --resume` for this row. Waits for it, so never on the main thread.
pub fn resume(home: &Path, key: &str) -> bool {
    let words = || {
        let (dir, boot) = history_place()?;
        let row = history::resume_target(&dir, key, now_ms(), boot)?;
        let claude = agents::cli_plugins::find_program("claude", home)?;
        history::resume_command(claude.to_str()?, &row)
    };
    words().is_some_and(run_script)
}

/// Opens Terminal on a program with these arguments. Waits for it, too.
pub fn open_terminal(words: &[String]) -> bool {
    run_script(history::terminal_script(words))
}

fn run_script(words: Vec<String>) -> bool {
    let mut command = Command::new("/usr/bin/osascript");
    command
        .args(words)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command.status().is_ok_and(|status| status.success())
}

/// Footprints and the session history of one event. Called on a server thread.
pub fn record(event: &Event) {
    let mut guard = EXTRAS.lock().unwrap_or_else(|poison| poison.into_inner());
    let Some(extras) = guard.as_mut() else { return };
    let now = now_ms();
    if let Some(recap) = extras.recap.as_mut() {
        record_recap(recap, &mut extras.pending_starts, event, now as i64);
        let turn_ended = matches!(event.name.as_str(), "Stop" | "StopFailure" | "SessionEnd");
        if turn_ended || now - extras.recap_saved_at >= RECAP_SAVE_MS {
            extras.recap_saved_at = now;
            if let Err(error) = recap.flush() {
                eprintln!("clawd-native: footprints not saved: {error}");
            }
        }
    }
    let body = history::Body {
        agent: &event.agent,
        session: &event.session,
        event: &event.name,
        state: event.state.name(),
        cwd: event.cwd.as_deref(),
        title: event.title.as_deref(),
        headless: event.headless,
        background_tasks: event.background_tasks,
        background_subagents: event.background_subagents,
        crons: event.session_crons,
        stop_hook_active: event.stop_hook_active,
        final_text: event.final_text,
        ..history::Body::default()
    };
    let profile = match std::env::var("CLAUDE_CONFIG_DIR") {
        Ok(dir) if !dir.is_empty() => history::Profile::Custom(dir),
        _ => history::Profile::Default,
    };
    history::record(&extras.history, &body, &profile, now, extras.boot);
}

fn record_recap(
    recap: &mut Recap,
    pending: &mut HashMap<String, (i64, String)>,
    event: &Event,
    now: i64,
) {
    let subagent = event.subagent.is_some();
    let fresh = event.name == "SessionStart"
        && matches!(event.start_source.as_deref(), Some("startup" | "clear"))
        && !subagent;
    let write = |recap: &mut Recap, metrics: Vec<&str>, dedupe: Option<String>, session: &str| {
        let canonical = json!({
            "occurredAt": now,
            "agentId": event.agent,
            "scope": "local",
            "metrics": metrics,
        });
        let identity = Identity {
            scope_id: None,
            session_id: Some(session.to_string()),
            dedupe_id: dedupe,
            session_start_partial: false,
        };
        if let Err(error) = recap.record(&canonical, &identity, now, &SystemZone) {
            eprintln!("clawd-native: footprint not recorded: {error}");
        }
    };
    if fresh {
        if pending.len() < MAX_PENDING_STARTS {
            pending.insert(event.session.clone(), (now, event.session.clone()));
        }
        return;
    }
    if event.name == "SessionEnd" {
        pending.remove(&event.session);
    } else if event.name != "SessionStart"
        && let Some((_, session)) = pending.remove(&event.session)
    {
        let dedupe = Some(format!("session-start:{session}"));
        write(recap, vec!["activity", "session-start"], dedupe, &session);
    }
    let input = Input {
        agent: &event.agent,
        event: &event.name,
        session_start_source: event.start_source.as_deref(),
        // Upstream asks the session list whether the stop finished a turn; a stop that no stop
        // hook held back is taken as one.
        completion_accepted: event.name == "Stop" && !event.stop_hook_active && !subagent,
        subagent,
        boundary: None,
        raw_session_id: Some(&event.session),
    };
    let Some(metrics) = recap::map_metrics(&input) else {
        return;
    };
    let dedupe = if metrics.contains(&"tool-call") {
        event.tool_use.as_ref().map(|id| format!("tool-call:{id}"))
    } else {
        None
    };
    write(recap, metrics, dedupe, &event.session);
}

/// An agent's limits from its status line: kept, and the reminders that are due shown.
/// Says whether the ring has something new to show.
/// `computer` is the other one it was read on.
pub fn line_quota(agent: &str, group: &Value, computer: Option<&str>) -> bool {
    let (provider, fields): (_, &[&str]) = if agent == "antigravity-cli" {
        quota::PROVIDERS[0]
    } else {
        ("claudeQuota", &quota::CLAUDE_FIELDS)
    };
    let mut guard = EXTRAS.lock().unwrap_or_else(|poison| poison.into_inner());
    let Some(extras) = guard.as_mut() else {
        return false;
    };
    // Antigravity's come with its hooks, which the owner asked for.
    if provider == "claudeQuota" && !extras.choices.claude_quota {
        return false;
    }
    let Some(group) = quota::normalize_group(group, fields) else {
        return false;
    };
    let quotas = json!({ provider: quota::group_value(&group) });
    account(extras, computer, &quotas)
}

/// Codex's limits, from its session log. Says whether the ring has something new to show.
pub fn codex_limits(limits: &Value, spark: bool, at_ms: i64, computer: Option<&str>) -> bool {
    let read = quota::codex_rate_limits(limits, spark, at_ms as f64, now_ms());
    let Some((provider, group)) = read else {
        return false;
    };
    let mut guard = EXTRAS.lock().unwrap_or_else(|poison| poison.into_inner());
    let quotas = json!({ provider: quota::group_value(&group) });
    guard
        .as_mut()
        .is_some_and(|extras| account(extras, computer, &quotas))
}

/// What a provider said of the owner's account.
pub fn account_quota(quotas: &Value) -> bool {
    let mut guard = EXTRAS.lock().unwrap_or_else(|poison| poison.into_inner());
    guard
        .as_mut()
        .is_some_and(|extras| account(extras, None, quotas))
}

/// Forgets what a provider said.
pub fn clear_quota(provider: &str) {
    let mut guard = EXTRAS.lock().unwrap_or_else(|poison| poison.into_inner());
    let Some(extras) = guard.as_mut() else { return };
    if extras.quota.clear_provider(provider) > 0
        && let Err(error) = extras.quota.flush()
    {
        eprintln!("clawd-native: quota not cleared: {error}");
    }
}

fn account(extras: &mut Extras, computer: Option<&str>, quotas: &Value) -> bool {
    let now = now_ms();
    let outcome = extras.quota.update(computer, quotas, now);
    if !outcome.accepted {
        return false;
    }
    if outcome.changed
        && let Err(error) = extras.quota.flush()
    {
        eprintln!("clawd-native: quota not saved: {error}");
    }
    let snapshot = extras.quota.snapshot(now, false);
    let portuguese = extras.choices.portuguese;
    let config = extras.choices.alerts.clone();
    extras
        .alerts
        .observe(&snapshot, &config, now, &mut |alert| {
            notify(alert, portuguese)
        });
    true
}

/// What each machine reported. `None` while another thread writes it: what was there before
/// is good enough, and the window never waits for the disk.
pub fn quota_sources(merge: bool) -> Option<Vec<Value>> {
    let mut guard = EXTRAS.try_lock().ok()?;
    let extras = guard.as_mut()?;
    Some(extras.quota.snapshot(now_ms(), merge))
}

/// The original's words for a reminder.
fn notify(alert: &Value, portuguese: bool) -> bool {
    let remaining = alert["remainingPercent"].as_f64().unwrap_or(0.0).round();
    let minutes = &alert["windowMinutes"];
    let window = match minutes.as_f64() {
        Some(m) if m >= 1440.0 && (m / 1440.0).fract() == 0.0 => {
            let n = m / 1440.0;
            if portuguese {
                format!("Janela de {n} dias")
            } else {
                format!("{n}-day window")
            }
        }
        Some(m) if m >= 60.0 && (m / 60.0).fract() == 0.0 => {
            let n = m / 60.0;
            if portuguese {
                format!("Janela de {n} horas")
            } else {
                format!("{n}-hour window")
            }
        }
        _ => extras::ring::window_label(minutes, alert["windowKey"].as_str().unwrap_or("")),
    };
    let (title, body) = match (alert["type"].as_str(), portuguese) {
        (Some("low"), false) => (
            "Quota running low".to_string(),
            format!("Claude · {window}: {remaining}% remaining."),
        ),
        (Some("low"), true) => (
            "Cota quase esgotada".to_string(),
            format!("Claude · {window}: {remaining}% restante."),
        ),
        (_, false) => (
            "Quota recovered".to_string(),
            format!("Claude · {window}: quota recovered to {remaining}% remaining."),
        ),
        (_, true) => (
            "Cota recuperada".to_string(),
            format!("Claude · {window}: cota recuperada, com {remaining}% restante."),
        ),
    };
    show_notification(&title, &body)
}

/// A system notification through AppleScript, until the app is a signed bundle that can ask
/// for its own.
pub fn show_notification(title: &str, body: &str) -> bool {
    let quoted = |text: &str| {
        let clean: String = text.chars().filter(|c| !c.is_control()).collect();
        format!("\"{}\"", clean.replace('\\', "\\\\").replace('"', "\\\""))
    };
    let script = format!(
        "display notification {} with title {}",
        quoted(body),
        quoted(title)
    );
    Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Makes themes of the packages in `~/.codex/pets`, on a thread of its own.
pub fn sync_codex_pets(home: &Path, themes: PathBuf, active: Option<String>) {
    let pets = home.join(".codex").join("pets");
    if !pets.is_dir() && !themes.is_dir() {
        return;
    }
    std::thread::spawn(move || {
        let summary = codex_pet::sync(&pets, &themes, active.as_deref());
        for (folder, problems) in &summary.problems {
            eprintln!(
                "clawd-native: Codex Pet {}: {}",
                folder.display(),
                problems.join("; ")
            );
        }
    });
}
