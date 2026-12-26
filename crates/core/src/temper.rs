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

/// What comes of it, each worse than the one before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outburst {
    /// Half way there: it can still be left alone.
    Warning,
    Stomp,
    /// Conjures a car, shuts the cursor in its boot and crashes it.
    Drive,
    /// Runs off with the cursor.
    Steal,
    Explode,
}

/// Left alone this long, the next tantrum is the first again.
const FORGIVES_MS: u64 = 120_000;

#[derive(Debug, Default)]
pub struct Temper {
    remembered: VecDeque<(u64, u32)>,
    warned: bool,
    /// Tantrums since it was last at peace.
    lost: usize,
    teased_at: u64,
}

impl Temper {
    /// What this one does to it, if anything. After a tantrum it takes as much again, for a worse
    /// one; after the worst it starts over.
    pub fn annoy(&mut self, what: Annoyance, patience: Patience, now_ms: u64) -> Option<Outburst> {
        const WORSE: [Outburst; 4] = [
            Outburst::Stomp,
            Outburst::Drive,
            Outburst::Steal,
            Outburst::Explode,
        ];
        if now_ms.saturating_sub(self.teased_at) >= FORGIVES_MS {
            self.lost = 0;
        }
        self.teased_at = now_ms;
        let (limit, memory_ms) = patience.limit();
        while (self.remembered.front()).is_some_and(|(at, _)| at + memory_ms <= now_ms) {
            self.remembered.pop_front();
        }
        self.remembered.push_back((now_ms, what.weight()));
        let total: u32 = self.remembered.iter().map(|(_, weight)| weight).sum();
        if total >= limit {
            self.remembered.clear();
            self.warned = false;
            let outburst = WORSE[self.lost];
            self.lost = (self.lost + 1) % WORSE.len();
            return Some(outburst);
        }
        let warned = std::mem::replace(&mut self.warned, total >= limit / 2);
        (self.warned && !warned).then_some(Outburst::Warning)
    }
}
