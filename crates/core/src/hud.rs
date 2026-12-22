//! The session HUD under the pet and the attention badge beside it: what they say, where they go
//! and when they show.
//!
//! Follows `src/session-hud.js`, `src/session-hud-renderer.js`, `src/session-status-summary.js`
//! and `src/session-status-badge-geometry.js` of clawd-on-desk. Coordinates are top-left, in
//! points; times are the machine's.

use crate::bubble_stack::{Bounds, Edges};
use crate::{Plan, SessionView, State};
use std::collections::{BTreeMap, BTreeSet};

pub const ROW_HEIGHT: f64 = 28.0;
const BORDER: f64 = 2.0;
const PET_GAP: f64 = 4.0;
const EDGE_MARGIN: f64 = 8.0;
/// Room around the HUD for its shadow: top, right, bottom, left.
const SHELL: [f64; 4] = [2.0, 3.0, 8.0, 3.0];
/// How far from the pet and the HUD the cursor still keeps the HUD open.
const HOT_ZONE: f64 = 24.0;
const GRACE_MS: u64 = 500;
/// How often to look at the cursor while a click keeps the HUD open.
pub const LOOK_EVERY_MS: u64 = 200;
const BADGE_SIDE: f64 = 20.0;
const BADGE_GAP: f64 = 2.0;
/// A session first seen after it ended this long ago is old news.
const RECENT_MS: u64 = 60_000;
const TITLE_UNITS: f64 = 15.0;
const LONGEST_TITLE: usize = 80;

/// How a session stands, in a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Badge {
    Running,
    Done,
    Interrupted,
    Idle,
}

/// The sessions the HUD lists, latest first.
pub fn visible(sessions: &[SessionView]) -> Vec<&SessionView> {
    let shown = |s: &&SessionView| !s.headless && !s.detached;
    let mut rows: Vec<&SessionView> = sessions.iter().filter(shown).collect();
    rows.sort_by(|a, b| (b.updated_at.cmp(&a.updated_at)).then_with(|| a.id.cmp(&b.id)));
    rows
}

/// Which Codex chats without a saved record the owner keeps out of the HUD, as the original's
/// `sessionHudHide…CodexEphemeral`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Temporary {
    pub done: bool,
    pub active: bool,
}

/// Thinking or working, and its last event asks or tells the owner nothing.
pub(crate) fn is_only_working(state: State, event: &str) -> bool {
    matches!(state, State::Thinking | State::Working)
        && !matches!(
            event,
            "PermissionRequest"
                | crate::machine::CODEX_QUESTION
                | "Elicitation"
                | "Notification"
                | "StopFailure"
                | "PostToolUseFailure"
                | "ApiError"
                | "Interrupt"
        )
}

/// The rows without the temporary chats to hide. One that waits for an answer always stays.
pub fn without_temporary(
    mut rows: Vec<&SessionView>,
    hide: Temporary,
    waits: impl Fn(&str) -> bool,
) -> Vec<&SessionView> {
    rows.retain(|row| {
        let done = hide.done && row.state == State::Idle && row.badge == Badge::Done;
        let active = hide.active && row.helpers == 0 && is_only_working(row.state, &row.event);
        !row.temporary || !(done || active) || waits(&row.id)
    });
    rows
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LabelStyle {
    /// A dot, and a label only while something goes on.
    #[default]
    Classic,
    Text,
    DotText,
}

impl LabelStyle {
    /// As the original's `sessionHudStateLabelStyle`; anything else is its default.
    pub fn from_setting(value: &str) -> Self {
        match value {
            "text" => Self::Text,
            "dot-text" => Self::DotText,
            _ => Self::Classic,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub labels: bool,
    pub style: LabelStyle,
    pub elapsed: bool,
    pub context: bool,
    pub portuguese: bool,
}

/// The colour of a label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Thinking,
    Working,
    Juggling,
    Sweeping,
    Waiting,
    Worktree,
    Interrupted,
    Done,
    Idle,
    Neutral,
    Warm,
    Hot,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    pub text: String,
    pub tone: Tone,
    /// For when the pointer rests on it; may be empty.
    pub tooltip: String,
}

/// One line of the HUD.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// `None` for the line that counts the others.
    pub session: Option<String>,
    pub dot: Option<Badge>,
    pub title: String,
    /// The whole title, when `title` is cut.
    pub tooltip: String,
    /// It ended and the owner has not looked yet.
    pub bell: bool,
    pub state: Option<Label>,
    pub context: Option<Label>,
    pub elapsed: Option<String>,
    /// How much of the agent's plan is done, in percent.
    pub plan: Option<u32>,
}

/// The lines of the HUD. `sessions` come from [`visible`].
pub fn rows(
    sessions: &[&SessionView],
    unread: &Unread,
    options: &Options,
    now_ms: u64,
) -> Vec<Row> {
    let shown = expanded(sessions.len(), options.labels);
    let mut rows: Vec<Row> = (sessions[..shown].iter())
        .map(|session| {
            let full = title(session);
            let title = short_title(&full);
            Row {
                session: Some(session.id.clone()),
                dot: dot(session.badge, options),
                tooltip: tooltip(session, full, &title, options),
                plan: session.plan.map(Plan::percent),
                title,
                bell: session.badge == Badge::Done && unread.contains(&session.id),
                state: state_label(session, options),
                context: context_label(session, options),
                elapsed: (options.elapsed).then(|| {
                    elapsed(
                        now_ms.saturating_sub(session.updated_at),
                        options.portuguese,
                    )
                }),
            }
        })
        .collect();
    let others = sessions.len() - shown;
    if others > 0 {
        rows.push(Row {
            session: None,
            dot: dot(Badge::Idle, options),
            title: if options.portuguese {
                format!("mais {others} em atividade")
            } else {
                format!("{others} other active")
            },
            tooltip: String::new(),
            bell: false,
            state: None,
            context: None,
            elapsed: None,
            plan: None,
        });
    }
    rows
}

/// The whole title when it is cut, and the plan.
fn tooltip(session: &SessionView, full: String, shown: &str, options: &Options) -> String {
    let title = (full != shown).then_some(full);
    let plan = session.plan.map(|plan| {
        let name = if options.portuguese { "Plano" } else { "Plan" };
        format!("{name} {}/{} · {}%", plan.done, plan.steps, plan.percent())
    });
    let parts: Vec<String> = title.into_iter().chain(plan).collect();
    parts.join(" · ")
}

/// How many of these sessions get a line of their own.
pub fn expanded(sessions: usize, labels: bool) -> usize {
    sessions.min(if labels { 5 } else { 3 })
}

fn dot(badge: Badge, options: &Options) -> Option<Badge> {
    (!options.labels || options.style != LabelStyle::Text).then_some(badge)
}

/// As upstream `sessionDisplayTitle`: its title, its folder or the start of its id.
pub fn title(session: &SessionView) -> String {
    let own = session.title.as_deref().and_then(clean);
    let folder = || session.folder.clone().filter(|folder| !folder.is_empty());
    own.or_else(folder).unwrap_or_else(|| {
        let mut start: String = session.id.chars().take(6).collect();
        if start.len() < session.id.len() {
            start.push_str("..");
        }
        start
    })
}

/// On one line, without control characters or marks that turn the text around.
fn clean(title: &str) -> Option<String> {
    let turns = |c: char| matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let text: String = (title.chars())
        .map(|c| if c.is_control() || turns(c) { ' ' } else { c })
        .collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > LONGEST_TITLE {
        let start: String = text.chars().take(LONGEST_TITLE - 1).collect();
        return Some(format!("{start}…"));
    }
    (!text.is_empty()).then_some(text)
}

/// As upstream `shortenHudTitle`: about 15 letters, whole words if that leaves enough.
pub fn short_title(title: &str) -> String {
    let units = |c: char| match c {
        c if c.is_whitespace() => 0.5,
        c if c.is_ascii() => 1.0,
        _ => 2.0,
    };
    let width = |text: &str| text.chars().map(units).sum::<f64>();
    let full = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if width(&full) <= TITLE_UNITS {
        return full;
    }
    let mut used = 0.0;
    let fits = |c: &char| {
        used += units(*c);
        used <= TITLE_UNITS
    };
    let start: String = full.chars().take_while(fits).collect();
    let mut cut = start.trim_end();
    let next = full[cut.len()..].chars().next();
    let last = cut.chars().next_back();
    if [last, next]
        .iter()
        .all(|c| c.is_some_and(|c| c.is_ascii_alphanumeric()))
        && let Some((words, _)) = cut.rsplit_once(' ')
        && width(words) >= TITLE_UNITS * 0.55
    {
        cut = words;
    }
    format!("{cut}…")
}

/// As upstream `formatElapsed`.
pub fn elapsed(ms: u64, portuguese: bool) -> String {
    let seconds = ms / 1000;
    let (minutes, hours) = (seconds / 60, seconds / 3600);
    let ago = |time: String| {
        if portuguese {
            format!("há {time}")
        } else {
            format!("{time} ago")
        }
    };
    let min = if portuguese { "min" } else { "m" };
    match (seconds, minutes) {
        (0..5, _) if portuguese => "agora mesmo".into(),
        (0..5, _) => "just now".into(),
        (_, 0) => ago(format!("{seconds}s")),
        (_, 1..5) => ago(format!("{minutes}{min} {}s", seconds % 60)),
        (_, 5..60) => ago(format!("{minutes}{min}")),
        _ => ago(format!("{hours}h")),
    }
}

/// As upstream `stateChipInfo`.
pub fn state_label(session: &SessionView, options: &Options) -> Option<Label> {
    if !options.labels {
        return None;
    }
    let ended = matches!(session.badge, Badge::Done | Badge::Interrupted);
    let event = match session.event.as_str() {
        "PreCompact" => Some(("Compacting", "Compactando", Tone::Sweeping)),
        "PermissionRequest" | "Elicitation" | "Notification" => {
            Some(("Waiting", "Aguardando", Tone::Waiting))
        }
        "WorktreeCreate" => Some(("Worktree", "Worktree", Tone::Worktree)),
        _ => None,
    };
    let (english, other, tone) = match (session.badge, event) {
        (Badge::Interrupted, _) => ("Interrupted", "Interrompida", Tone::Interrupted),
        (_, Some(event)) if !ended => event,
        (Badge::Running, _) => match session.state {
            State::Thinking => ("Thinking", "Pensando", Tone::Thinking),
            State::Working => ("Working", "Trabalhando", Tone::Working),
            State::Executing => ("Handling tools", "Processando ferramentas", Tone::Working),
            State::Juggling => ("Juggling", "Fazendo malabarismo", Tone::Juggling),
            _ => ("Running", "Em execução", Tone::Working),
        },
        _ if options.style == LabelStyle::Classic => return None,
        (Badge::Done, _) => ("Done", "Concluída", Tone::Done),
        (Badge::Idle, _) => ("Idle", "Ociosa", Tone::Idle),
    };
    Some(Label {
        text: if options.portuguese { other } else { english }.into(),
        tone,
        tooltip: String::new(),
    })
}

/// As upstream `usageChipInfo`: how full the context is, or how much is in it.
pub fn context_label(session: &SessionView, options: &Options) -> Option<Label> {
    let usage = session.context.filter(|_| options.context)?;
    let name = if options.portuguese {
        "Contexto"
    } else {
        "Context"
    };
    let used = usage.used.map(tokens);
    let Some(percent) = usage.percent else {
        let used = used?;
        return Some(Label {
            tooltip: format!("{name}: {used} tokens"),
            text: used,
            tone: Tone::Neutral,
        });
    };
    Some(Label {
        text: format!("{percent}%"),
        tone: match percent {
            90.. => Tone::Hot,
            75.. => Tone::Warm,
            _ => Tone::Neutral,
        },
        tooltip: match (used, usage.limit) {
            (Some(used), Some(limit)) => {
                format!("{name}: {used} / {} tokens ({percent}%)", tokens(limit))
            }
            (Some(used), None) => format!("{name}: {used} tokens"),
            (None, _) => format!("{percent}%"),
        },
    })
}

fn tokens(count: u64) -> String {
    let (unit, name) = match count {
        0..1_000 => return count.to_string(),
        1_000..1_000_000 => (1e3, "k"),
        _ => (1e6, "m"),
    };
    let value = count as f64 / unit;
    let text = if value >= 10.0 {
        format!("{:.0}", value.round())
    } else {
        format!("{value:.1}")
    };
    format!("{}{name}", text.strip_suffix(".0").unwrap_or(&text))
}

/// As upstream `getHudWidth`.
pub fn width(options: &Options) -> f64 {
    let base = match (options.labels, options.elapsed) {
        (false, false) => 190.0,
        (false, true) => 240.0,
        (true, false) => 260.0,
        (true, true) => 320.0,
    };
    match (options.labels, options.context) {
        (_, true) => base + 36.0,
        (true, false) => base - 36.0,
        (false, false) => base,
    }
}

pub fn height(rows: usize) -> f64 {
    rows as f64 * ROW_HEIGHT + BORDER
}

/// The HUD for a text scale. As upstream, larger text widens it by less than its height.
pub fn scaled([width, height]: [f64; 2], scale: f64) -> [f64; 2] {
    let across = if scale > 1.0 {
        1.0 + (scale - 1.0) * 0.4
    } else {
        scale
    };
    [round(width * across), (height * scale).ceil()]
}

/// Where something goes. Other windows keep clear of `outer`, which has room for the shadow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub content: Bounds,
    pub outer: Bounds,
}

/// As JavaScript rounds: halves go up.
fn round(n: f64) -> f64 {
    (n + 0.5).floor()
}

/// The lowest limit wins when there is no room.
fn clamp(n: f64, min: f64, max: f64) -> f64 {
    n.min(max).max(min)
}

/// Below the pet, or above it when there is no room.
/// `size` is already `scaled`; the gaps grow with the text too.
pub fn place(pet: Edges, work: Bounds, [width, height]: [f64; 2], scale: f64) -> Placed {
    let gap = round(PET_GAP * scale);
    let margin = round(EDGE_MARGIN * scale);
    let middle = round((pet.left + pet.right) / 2.0);
    let x = clamp(
        middle - round(width / 2.0),
        round(work.x),
        round(work.x + work.width - width),
    );
    let floor = work.y + work.height - margin;
    let below = round(pet.bottom) + gap;
    let y = if below + height <= floor {
        below
    } else {
        let above = round(pet.top) - height - gap;
        clamp(above, round(work.y + margin), round(floor - height))
    };
    let [top, right, bottom, left] = SHELL.map(|side| round(side * scale));
    Placed {
        content: Bounds {
            x,
            y,
            width,
            height,
        },
        outer: Bounds {
            x: x - left,
            y: y - top,
            width: width + left + right,
            height: height + top + bottom,
        },
    }
}

/// At the pet's upper right corner, or the left one when there is no room.
pub fn place_badge(pet: Edges, work: Bounds) -> Placed {
    let (left, right) = (round(pet.left), round(pet.right));
    let need = BADGE_SIDE + BADGE_GAP + EDGE_MARGIN;
    let (left_room, right_room) = (left - work.x, work.x + work.width - right);
    let on_right = right_room >= need || (left_room < need && right_room >= left_room);
    let x = if on_right {
        right + BADGE_GAP
    } else {
        left - BADGE_GAP - BADGE_SIDE
    };
    let inside = |n: f64, from: f64, length: f64| {
        let last = round(from + length - EDGE_MARGIN - BADGE_SIDE);
        clamp(n, round(from + EDGE_MARGIN), last)
    };
    let x = inside(x, work.x, work.width);
    let y = inside(round(pet.top) - BADGE_SIDE, work.y, work.height);
    Placed {
        content: Bounds {
            x,
            y,
            width: BADGE_SIDE,
            height: BADGE_SIDE,
        },
        outer: Bounds {
            x: x - 1.0,
            y: y - 1.0,
            width: BADGE_SIDE + 2.0,
            height: BADGE_SIDE + 2.0,
        },
    }
}

/// Whether the cursor is on or near one of these.
pub fn in_hot_zone([x, y]: [f64; 2], areas: &[Bounds]) -> bool {
    areas.iter().any(|area| {
        (area.x - HOT_ZONE..=area.x + area.width + HOT_ZONE).contains(&x)
            && (area.y - HOT_ZONE..=area.y + area.height + HOT_ZONE).contains(&y)
    })
}

/// A click on the pet opens the HUD until the cursor has left for a moment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reveal {
    pub clicked: bool,
    pub until: u64,
}

impl Reveal {
    /// The pet was clicked, or the HUD on screen was unpinned.
    pub fn open(&mut self, now_ms: u64) {
        *self = Self {
            clicked: true,
            until: now_ms + GRACE_MS,
        };
    }

    /// Whether the HUD shows. `eligible` is whether there is anything in it and the pet is there.
    pub fn look(&mut self, eligible: bool, pinned: bool, near: bool, now_ms: u64) -> bool {
        if !eligible || pinned || !self.clicked {
            *self = Self::default();
            return eligible && pinned;
        }
        if near {
            self.until = now_ms + GRACE_MS;
        }
        self.clicked = near || now_ms < self.until;
        self.clicked
    }
}

/// Which completions the owner has not looked at, for the bell. As upstream `updateUnread`.
#[derive(Clone, Debug, Default)]
pub struct Unread {
    badges: BTreeMap<String, Badge>,
    unread: BTreeSet<String>,
}

impl Unread {
    pub fn update(&mut self, sessions: &[&SessionView], now_ms: u64) {
        let known = |id: &String| sessions.iter().any(|session| session.id == *id);
        self.unread.retain(known);
        self.badges.retain(|id, _| known(id));
        for session in sessions {
            let before = self.badges.insert(session.id.clone(), session.badge);
            let recent = now_ms.saturating_sub(session.updated_at) <= RECENT_MS;
            match before {
                _ if session.badge != Badge::Done => {
                    self.unread.remove(&session.id);
                }
                Some(Badge::Done) => {}
                None if !recent => {}
                _ => {
                    self.unread.insert(session.id.clone());
                }
            }
        }
    }

    pub fn read(&mut self, id: &str) {
        self.unread.remove(id);
    }

    pub fn contains(&self, id: &str) -> bool {
        self.unread.contains(id)
    }
}

/// What the badge beside the pet says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attention {
    Waiting,
    Done,
}

/// What the reminder is about: a new one shows again after the owner saw the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum About {
    Event(u64),
    Request(u64),
}

#[derive(Clone, Copy, Debug)]
struct Entry {
    kind: Option<Attention>,
    about: About,
    seen: bool,
}

/// What the owner has not seen yet. As upstream `createAttentionTracker`.
#[derive(Clone, Debug, Default)]
pub struct Reminders(BTreeMap<String, Entry>);

impl Reminders {
    /// `waiting` gives the newest unanswered request of a session.
    pub fn update(
        &mut self,
        sessions: &[&SessionView],
        waiting: impl Fn(&str) -> Option<u64>,
        now_ms: u64,
    ) {
        let next = sessions.iter().map(|session| {
            let before = self.0.get(&session.id);
            let request = waiting(&session.id);
            let mut kind = kind(session, request.is_some());
            let mut at = session.event_at;
            // A notification after the end is not new work: the end was still not seen.
            if kind.is_none()
                && session.badge == Badge::Idle
                && let Some(Entry {
                    kind: Some(Attention::Done),
                    about: About::Event(ended),
                    seen: false,
                }) = before
            {
                (kind, at) = (Some(Attention::Done), *ended);
            }
            let about = request.map_or(About::Event(at), About::Request);
            let seen = match before {
                Some(before) => before.kind == kind && before.about == about && before.seen,
                None => kind == Some(Attention::Done) && now_ms.saturating_sub(at) > RECENT_MS,
            };
            (session.id.clone(), Entry { kind, about, seen })
        });
        self.0 = next.collect();
    }

    pub fn seen(&mut self, id: &str) {
        if let Some(entry) = self.0.get_mut(id) {
            entry.seen = true;
        }
    }

    pub fn current(&self) -> Option<Attention> {
        let kinds = || self.0.values().filter(|e| !e.seen).filter_map(|e| e.kind);
        kinds()
            .find(|kind| *kind == Attention::Waiting)
            .or_else(|| kinds().next())
    }
}

fn kind(session: &SessionView, waiting: bool) -> Option<Attention> {
    let asks = waiting
        || session.event == "Elicitation"
        || (session.badge == Badge::Running && session.event == "PermissionRequest");
    match session.badge {
        Badge::Interrupted => None,
        _ if asks => Some(Attention::Waiting),
        Badge::Done => Some(Attention::Done),
        _ => None,
    }
}
