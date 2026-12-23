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

/// How much it takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Patience {
    Short,
    #[default]
    Usual,
    Long,
}

impl Patience {
    /// What is one too many, and for how long each is remembered.
    fn limit(self) -> (u32, u64) {
        match self {
            Self::Short => (6, 15_000),
            Self::Usual => (12, 15_000),
            Self::Long => (24, 30_000),
        }
    }
}

#[derive(Debug, Default)]
pub struct Temper {
    remembered: VecDeque<(u64, u32)>,
}

impl Temper {
    /// Whether this was one too many. Then all is forgotten, and it takes as much again.
    pub fn annoy(&mut self, what: Annoyance, patience: Patience, now_ms: u64) -> bool {
        let (limit, memory_ms) = patience.limit();
        while (self.remembered.front()).is_some_and(|(at, _)| at + memory_ms <= now_ms) {
            self.remembered.pop_front();
        }
        self.remembered.push_back((now_ms, what.weight()));
        let total: u32 = self.remembered.iter().map(|(_, weight)| weight).sum();
        if total < limit {
            return false;
        }
        self.remembered.clear();
        true
    }
}
