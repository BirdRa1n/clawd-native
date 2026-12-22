//! The Dashboard's list and its keyboard mode, *quick select*: the digits 1 to 9 jump to a
//! session.
//!
//! Follows `src/dashboard.js`, `src/dashboard-quick-mode.js`, the keys of
//! `src/dashboard-renderer.js` and the order of `src/state-session-snapshot.js` of
//! clawd-on-desk.

use crate::bubble_stack::Bounds;
use crate::hud::title;
use crate::{SessionView, State};
use std::collections::BTreeSet;

const SIZE: [f64; 2] = [480.0, 600.0];
const MIN_SIZE: [f64; 2] = [320.0, 400.0];
/// How long after the last digit goes up the jump waits: the terminal must not get the key.
const QUIET_MS: u64 = 120;
const DIGITS: usize = 9;

/// Every session, latest first.
pub fn order(sessions: &[SessionView]) -> Vec<&SessionView> {
    let mut all: Vec<_> = sessions.iter().collect();
    all.sort_by(|a, b| (b.updated_at.cmp(&a.updated_at)).then_with(|| a.id.cmp(&b.id)));
    all
}

/// Whether its terminal can be brought forward.
pub fn can_focus(session: &SessionView) -> bool {
    !session.headless
        && !session.detached
        && session.state != State::Sleeping
        && session.focus.is_some()
}

/// The smallest window, for a text scale.
pub fn min_size(scale: f64) -> [f64; 2] {
    MIN_SIZE.map(|side| (side * scale).round())
}

/// Where the window opens: where it was, or in the middle, always whole on this work area.
pub fn place(saved: Option<Bounds>, work: Bounds, scale: f64) -> Bounds {
    let [min_width, min_height] = min_size(scale);
    let [width, height] = SIZE.map(|side| (side * scale).round());
    let wanted = saved.unwrap_or(Bounds {
        x: work.x + (work.width - width) / 2.0,
        y: work.y + (work.height - height) / 2.0,
        width,
        height,
    });
    let width = wanted.width.max(min_width).min(work.width);
    let height = wanted.height.max(min_height).min(work.height);
    Bounds {
        x: (wanted.x.min(work.x + work.width - width).max(work.x)).round(),
        y: (wanted.y.min(work.y + work.height - height).max(work.y)).round(),
        width: width.round(),
        height: height.round(),
    }
}

/// A digit's key. The two keys of a digit are held and let go apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DigitKey {
    /// 1 to 9.
    pub digit: u8,
    pub keypad: bool,
}

/// What the line over the list says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Notice {
    /// Which keys there are.
    #[default]
    Keys,
    /// No session can be jumped to.
    Empty,
    Unavailable,
    Submitted,
    AlreadyRequested,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    id: String,
    title: String,
    can_focus: bool,
}

/// A place in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Slot<'a> {
    Live {
        session: &'a SessionView,
        digit: Option<u8>,
    },
    /// It had a digit and ended: its place and its digit are nobody else's.
    Gone {
        digit: u8,
        id: String,
        title: String,
    },
}

/// The list as it is outside quick select.
pub fn slots(sessions: &[SessionView]) -> Vec<Slot<'_>> {
    let live = |session| Slot::Live {
        session,
        digit: None,
    };
    order(sessions).into_iter().map(live).collect()
}

/// One time in quick select. The digits and the places are the ones it started with.
#[derive(Clone, Debug, Default)]
pub struct QuickSelect {
    entries: Vec<Entry>,
    places: Vec<String>,
    held: BTreeSet<DigitKey>,
    pending: Option<String>,
    due: Option<u64>,
    submitted: bool,
    notice: Notice,
}

impl QuickSelect {
    pub fn new(sessions: &[SessionView]) -> Self {
        let ordered = order(sessions);
        let entries: Vec<_> = (ordered.iter())
            .filter(|session| can_focus(session))
            .take(DIGITS)
            .map(|session| Entry {
                id: session.id.clone(),
                title: title(session),
                can_focus: true,
            })
            .collect();
        let notice = if entries.is_empty() {
            Notice::Empty
        } else {
            Notice::Keys
        };
        Self {
            entries,
            places: ordered.iter().map(|session| session.id.clone()).collect(),
            notice,
            ..Self::default()
        }
    }

    pub fn notice(&self) -> Notice {
        self.notice
    }

    /// Whether the digits do anything: with no session to jump to, they are the window's.
    pub fn takes_digits(&self) -> bool {
        !self.entries.is_empty()
    }

    pub fn update(&mut self, sessions: &[SessionView]) {
        for entry in &mut self.entries {
            let live = sessions.iter().find(|session| session.id == entry.id);
            entry.can_focus = live.is_some_and(can_focus);
            if let Some(session) = live {
                entry.title = title(session);
            }
        }
    }

    /// The list, with everything where it was; what is new comes last.
    pub fn slots<'a>(&self, sessions: &'a [SessionView]) -> Vec<Slot<'a>> {
        let digit = |id: &str| {
            let at = self.entries.iter().position(|entry| entry.id == id)?;
            u8::try_from(at + 1).ok()
        };
        let mut slots: Vec<_> = (self.places.iter())
            .filter_map(|id| {
                if let Some(session) = sessions.iter().find(|session| session.id == *id) {
                    let digit = digit(id);
                    return Some(Slot::Live { session, digit });
                }
                let digit = digit(id)?;
                let entry = &self.entries[usize::from(digit) - 1];
                Some(Slot::Gone {
                    digit,
                    id: id.clone(),
                    title: entry.title.clone(),
                })
            })
            .collect();
        let new = order(sessions).into_iter();
        slots.extend(
            new.filter(|session| !self.places.contains(&session.id))
                .map(|session| Slot::Live {
                    session,
                    digit: None,
                }),
        );
        slots
    }

    /// The first digit counts until every digit is up.
    pub fn key_down(&mut self, key: DigitKey, repeat: bool) {
        if !self.takes_digits() {
            return;
        }
        self.held.insert(key);
        self.due = None;
        if self.pending.is_some() || repeat {
            return;
        }
        let Some(entry) = self.entries.get(usize::from(key.digit).wrapping_sub(1)) else {
            return;
        };
        if entry.can_focus {
            self.pending = Some(entry.id.clone());
            self.notice = Notice::Keys;
        } else {
            self.notice = Notice::Unavailable;
        }
    }

    pub fn key_up(&mut self, key: DigitKey, now_ms: u64) {
        self.held.remove(&key);
        if self.pending.is_some() && self.held.is_empty() {
            self.due = Some(now_ms + QUIET_MS);
        }
    }

    /// The owner began to type somewhere, or went away: what was not sent is dropped.
    pub fn interrupt(&mut self) {
        self.held.clear();
        self.pending = None;
        self.due = None;
    }

    /// When to call [`QuickSelect::jump`].
    pub fn next_wake(&self) -> Option<u64> {
        self.due
    }

    /// The session to go to now, once in all.
    pub fn jump(&mut self, now_ms: u64) -> Option<String> {
        self.due.filter(|due| *due <= now_ms)?;
        self.due = None;
        let id = self.pending.take()?;
        if self.submitted {
            self.notice = Notice::AlreadyRequested;
            return None;
        }
        if !(self.entries.iter()).any(|entry| entry.id == id && entry.can_focus) {
            self.notice = Notice::Unavailable;
            return None;
        }
        self.submitted = true;
        self.notice = Notice::Submitted;
        Some(id)
    }
}
