//! Which finished sessions a channel tells about, as the original's `slack-notify-client` and
//! `telegram-companion` read the session snapshot: once per completion event, never for a
//! headless session, and never for what had already happened when the channel started.

use crate::telegram::format::Completion;
use std::collections::{HashMap, HashSet};

/// The events that end a turn.
pub const EVENTS: [&str; 4] = ["Stop", "StopFailure", "ApiError", "event_msg:task_complete"];

/// A session as the snapshot shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub completion: Completion,
    /// The badge reads done or interrupted.
    pub finished: bool,
    pub headless: bool,
    /// The last event and when it happened.
    pub event: String,
    pub at: String,
}

impl Seen {
    pub fn id(&self) -> &str {
        &self.completion.session
    }

    pub fn is_completion(&self) -> bool {
        !self.headless && self.finished && EVENTS.contains(&self.event.as_str())
    }

    /// The original's `dedupeKey`.
    pub fn key(&self) -> String {
        format!("{}:{}:{}", self.id(), self.event, self.at)
    }
}

/// What has been told (or given up on), and what is on its way.
#[derive(Default)]
pub struct Tracker {
    last: HashMap<String, String>,
    in_flight: HashSet<String>,
    primed: bool,
}

impl Tracker {
    /// Records what is already history without sending it.
    pub fn prime(&mut self, sessions: &[Seen]) {
        for seen in sessions.iter().filter(|s| s.is_completion()) {
            self.last.insert(seen.id().into(), seen.key());
        }
        self.primed = true;
    }

    /// The new completions `wanted` accepts, now in flight. The first look only primes; a
    /// completion that is not wanted is settled at once so it is not sent later.
    pub fn scan(&mut self, sessions: &[Seen], wanted: impl Fn(&Seen) -> bool) -> Vec<Seen> {
        let priming = !self.primed;
        let mut ids = HashSet::new();
        let mut send = Vec::new();
        for seen in sessions {
            if seen.id().is_empty() {
                continue;
            }
            ids.insert(seen.id().to_owned());
            if !seen.is_completion() {
                continue;
            }
            let key = seen.key();
            if self.last.get(seen.id()) == Some(&key) || self.in_flight.contains(&key) {
                continue;
            }
            if priming || !wanted(seen) {
                self.last.insert(seen.id().into(), key);
                continue;
            }
            self.in_flight.insert(key);
            send.push(seen.clone());
        }
        let in_flight = &self.in_flight;
        self.last.retain(|id, _| {
            ids.contains(id)
                || in_flight
                    .iter()
                    .any(|key| key.starts_with(&format!("{id}:")))
        });
        self.primed = true;
        send
    }

    /// Delivered, or given up on.
    pub fn settle(&mut self, id: &str, key: &str) {
        self.in_flight.remove(key);
        self.last.insert(id.into(), key.into());
    }
}
