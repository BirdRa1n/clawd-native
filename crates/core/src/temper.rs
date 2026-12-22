//! How much teasing a pet with a temper puts up with. Ours: the original has nothing like it.

use std::collections::VecDeque;

/// What the owner did to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Annoyance {
    Click,
    /// Thrown against the side of the display.
    Wall,
}

impl Annoyance {
    fn weight(self) -> u32 {
        match self {
            Self::Click => 1,
            Self::Wall => 3,
        }
    }
}

const LIMIT: u32 = 12;
const MEMORY_MS: u64 = 15_000;
/// It does not lose it again before this.
const REST_MS: u64 = 60_000;

#[derive(Debug, Default)]
pub struct Temper {
    remembered: VecDeque<(u64, u32)>,
    rests_until: u64,
}

impl Temper {
    /// Whether this was one too many.
    pub fn annoy(&mut self, what: Annoyance, now_ms: u64) -> bool {
        if now_ms < self.rests_until {
            return false;
        }
        while (self.remembered.front()).is_some_and(|(at, _)| at + MEMORY_MS <= now_ms) {
            self.remembered.pop_front();
        }
        self.remembered.push_back((now_ms, what.weight()));
        let total: u32 = self.remembered.iter().map(|(_, weight)| weight).sum();
        if total < LIMIT {
            return false;
        }
        self.remembered.clear();
        self.rests_until = now_ms + REST_MS;
        true
    }
}
