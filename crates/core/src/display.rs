use crate::{Shown, State};
use std::collections::BTreeMap;

/// Timings and variants that a theme can set. Times in milliseconds.
#[derive(Clone, Debug)]
pub struct Rules {
    /// A state stays at least this long.
    pub min_display: BTreeMap<State, u64>,
    /// One-shot states leave after this long.
    pub auto_return: BTreeMap<State, u64>,
    /// Number of sessions each variant of *working* starts at.
    pub working_tiers: Vec<usize>,
    /// Number of subagents each variant of *juggling* starts at.
    pub juggling_tiers: Vec<usize>,
    /// Falls asleep at once, without yawning, dozing and collapsing.
    pub direct_sleep: bool,
    /// Do-not-disturb starts with the collapse.
    pub skip_yawn: bool,
    /// Idle with a still cursor until it yawns, or sleeps if that is direct.
    pub yawn_after: u64,
    pub yawn: u64,
    /// Still cursor until it goes from dozing to sleeping.
    pub deep_sleep_after: u64,
    /// Zero if the theme's collapse ends in the sleeping pose.
    pub collapse: u64,
    pub open_eyes: u64,
    /// Zero if it has no drawing for waking up.
    pub wake: u64,
    /// Kinds of work that have a drawing.
    pub hints: Vec<String>,
    /// Those of them that also have one for the end of the work.
    pub completion_hints: Vec<String>,
    /// One-shot states the owner switched off: what the sessions do shows instead.
    pub off: Vec<State>,
}

impl Default for Rules {
    /// The original's default theme.
    fn default() -> Self {
        use State::*;
        Self {
            min_display: BTreeMap::from([
                (Error, 5_000),
                (Notification, 5_000),
                (Sweeping, 5_500),
                (Attention, 4_000),
                (Carrying, 3_000),
                (Executing, 1_000),
                (Working, 1_000),
                (Thinking, 1_000),
            ]),
            auto_return: BTreeMap::from([
                (Error, 5_000),
                (Notification, 5_000),
                // Normally ended by the next event.
                (Sweeping, 300_000),
                (Attention, 4_000),
                (Carrying, 3_000),
            ]),
            working_tiers: vec![1, 2, 3],
            juggling_tiers: vec![1, 2],
            direct_sleep: false,
            skip_yawn: false,
            yawn_after: 60_250,
            yawn: 3_000,
            deep_sleep_after: 600_000,
            collapse: 0,
            open_eyes: 350,
            wake: 1_500,
            hints: Vec::new(),
            completion_hints: Vec::new(),
            off: Vec::new(),
        }
    }
}

/// Decides what is on screen and for how long.
pub struct Display {
    rules: Rules,
    shown: Shown,
    changed_at: u64,
    /// What the sessions are doing, shown when nothing else is.
    base: Shown,
    /// Waits for the minimum time of the current state.
    waiting: Option<(Shown, u64)>,
    /// When the current state leaves on its own.
    leaves_at: Option<u64>,
    /// Since when the pet is idle and the cursor still.
    still_since: u64,
    do_not_disturb: bool,
}

impl Display {
    pub fn new(rules: Rules, now_ms: u64) -> Self {
        Self {
            rules,
            shown: State::Idle.into(),
            changed_at: now_ms,
            base: State::Idle.into(),
            waiting: None,
            leaves_at: None,
            still_since: now_ms,
            do_not_disturb: false,
        }
    }

    pub fn rules(&self) -> &Rules {
        &self.rules
    }

    /// What is on screen stays, and so does sleep. The new times count from the next change on.
    pub fn set_rules(&mut self, rules: Rules) {
        // Without a collapse time, the pet sleeps in that state.
        let asleep = self.shown.state == State::Collapsing && self.leaves_at.is_none();
        let falling_asleep = matches!(
            self.shown.state,
            State::Yawning | State::Dozing | State::Collapsing
        );
        if rules.direct_sleep && falling_asleep || asleep && rules.collapse > 0 {
            self.shown = State::Sleeping.into();
            self.leaves_at = None;
        }
        self.rules = rules;
    }

    pub fn shown(&self) -> Shown {
        self.shown
    }

    /// Says what to go back to. Changes nothing on screen by itself.
    pub fn set_base(&mut self, base: Shown) {
        self.base = base;
    }

    /// For new rules. Shows the variant of the base at once, if that state is on screen.
    pub fn refresh_variant(&mut self) {
        if self.shown.state == self.base.state {
            self.shown = self.base;
        } else {
            // Positions in the old rules.
            self.shown.hint = None;
        }
    }

    /// Asks for a state. Like the other methods, returns what changed on screen, if anything.
    pub fn request(&mut self, new: Shown, now_ms: u64) -> Option<Shown> {
        self.change(now_ms, |display| display.ask(new, now_ms))
    }

    pub fn cursor_moved(&mut self, now_ms: u64) -> Option<Shown> {
        self.change(now_ms, |display| {
            if display.do_not_disturb {
                return;
            }
            match display.shown.state {
                State::Idle => display.still_since = now_ms,
                State::Dozing if display.leaves_at.is_none() => {
                    display.leaves_at = Some(now_ms + display.rules.open_eyes);
                }
                State::Collapsing | State::Sleeping => display.wake_up(now_ms),
                _ => {}
            }
        })
    }

    pub fn set_do_not_disturb(&mut self, on: bool, now_ms: u64) -> Option<Shown> {
        self.change(now_ms, |display| {
            if display.do_not_disturb == on {
                return;
            }
            display.do_not_disturb = on;
            display.waiting = None;
            if !on {
                return display.wake_up(now_ms);
            }
            let state = if display.rules.direct_sleep {
                State::Sleeping
            } else if display.rules.skip_yawn {
                State::Collapsing
            } else {
                State::Yawning
            };
            display.apply(state.into(), now_ms);
        })
    }

    fn wake_up(&mut self, now_ms: u64) {
        let next = if self.rules.wake > 0 {
            State::Waking.into()
        } else {
            self.base
        };
        self.apply(next, now_ms);
    }

    /// When to call `tick`, if nothing else happens before.
    pub fn next_wake(&self) -> Option<u64> {
        let waiting = self.waiting.map(|(_, at)| at);
        let sleeps = match self.shown.state {
            _ if self.do_not_disturb => None,
            State::Idle => Some(self.still_since + self.rules.yawn_after),
            State::Dozing => Some(self.still_since + self.rules.deep_sleep_after),
            _ => None,
        };
        // While it opens its eyes it cannot fall asleep.
        [waiting, self.leaves_at.or(sleeps)]
            .into_iter()
            .flatten()
            .min()
    }

    pub fn tick(&mut self, now_ms: u64) -> Option<Shown> {
        self.change(now_ms, |_| {})
    }

    /// Runs what is due, then `action`.
    fn change(&mut self, now_ms: u64, action: impl FnOnce(&mut Self)) -> Option<Shown> {
        let before = self.shown;
        while let Some(due) = self.next_wake().filter(|at| *at <= now_ms) {
            self.run_due(due);
        }
        action(self);
        (self.shown != before).then_some(self.shown)
    }

    /// Uses the time it was due, so a late call still gives the right sequence.
    fn run_due(&mut self, due: u64) {
        if let Some((new, _)) = self.waiting.take_if(|(_, at)| *at <= due) {
            let new = if new.state.is_one_shot() {
                new
            } else {
                self.base
            };
            return self.apply(new, due);
        }
        let next = match self.shown.state {
            State::Yawning if self.do_not_disturb => State::Collapsing.into(),
            State::Yawning => State::Dozing.into(),
            State::Dozing if self.leaves_at.is_some() => State::Idle.into(),
            State::Dozing => State::Collapsing.into(),
            State::Collapsing => State::Sleeping.into(),
            State::Idle if self.rules.direct_sleep => State::Sleeping.into(),
            State::Idle => State::Yawning.into(),
            _ => self.base,
        };
        // Or it would be due again, if the next one is switched off.
        self.leaves_at = None;
        self.apply(next, due);
    }

    fn ask(&mut self, new: Shown, now_ms: u64) {
        if self.do_not_disturb {
            return;
        }
        if new == self.shown {
            // A change that was waiting may have stopped the return.
            if self.waiting.is_none() && self.leaves_at.is_none() {
                self.leaves_at = self.leave_time(new.state, now_ms);
            }
            return;
        }
        if let Some((waiting, _)) = self.waiting
            && new.state.priority() < waiting.state.priority()
        {
            return;
        }
        self.waiting = None;
        let min = self.rules.min_display.get(&self.shown.state).unwrap_or(&0);
        let free_at = self.changed_at + min;
        if free_at > now_ms {
            self.leaves_at = None;
            self.waiting = Some((new, free_at));
        } else {
            self.apply(new, now_ms);
        }
    }

    fn apply(&mut self, new: Shown, now_ms: u64) {
        if self.rules.off.contains(&new.state) {
            if self.base.state != new.state {
                self.ask(self.base, now_ms);
            }
            return;
        }
        if new.state == State::Idle && self.shown.state != State::Idle {
            self.still_since = now_ms;
        }
        self.shown = new;
        self.changed_at = now_ms;
        self.leaves_at = self.leave_time(new.state, now_ms);
    }

    fn leave_time(&self, state: State, now_ms: u64) -> Option<u64> {
        let after = match state {
            State::Yawning => Some(self.rules.yawn),
            State::Waking => Some(self.rules.wake),
            State::Collapsing => Some(self.rules.collapse).filter(|time| *time > 0),
            _ => self.rules.auto_return.get(&state).copied(),
        };
        after.map(|after| now_ms + after)
    }
}
