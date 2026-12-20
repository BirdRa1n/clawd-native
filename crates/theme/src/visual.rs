// Adapted from clawd-on-desk, Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! Which drawings a state can show, and for how long.

use crate::check::{MAX_HOPS, MAY_FALL_BACK};
use crate::{Theme, Tier};
use clawd_core::{Rules, Shown, State};
use std::collections::BTreeMap;

/// The original lets the eyes go back to the middle before the yawn.
const EYES_TO_CENTER: u64 = 250;

impl Theme {
    /// The drawings to choose from, never empty.
    pub fn files_for(&self, shown: Shown) -> &[String] {
        let state = shown.state;
        let working_art = matches!(state, State::Working)
            || state == State::Executing && self.own_files("executing").is_empty();
        let (name, tiers) = match state {
            // The others in the list are for *idle drawings*, which come later.
            State::Idle => return &self.own_files("idle")[..1],
            _ if working_art => ("working", &self.working_tiers[..]),
            State::Juggling => ("juggling", &self.juggling_tiers[..]),
            _ => (state.name(), &[][..]),
        };
        // Highest first.
        match tiers.iter().find(|tier| count(tier) <= shown.tier) {
            Some(tier) => &tier.files,
            None => self.borrowed_files(name),
        }
    }

    fn own_files(&self, state: &str) -> &[String] {
        self.states.get(state).map_or(&[], |state| &state.files)
    }

    /// The drawings of the state, or of the one it falls back to, or of *idle*.
    fn borrowed_files(&self, state: &str) -> &[String] {
        let mut name = state;
        for _ in 0..=MAX_HOPS {
            let files = self.own_files(name);
            if !files.is_empty() {
                return files;
            }
            let target = self.states.get(name).and_then(|s| s.fallback_to.as_deref());
            match target.filter(|_| MAY_FALL_BACK.contains(&name)) {
                Some(target) => name = target,
                None => break,
            }
        }
        self.own_files("idle")
    }

    pub fn rules(&self) -> Rules {
        let timings = &self.timings;
        let times = |times: &BTreeMap<String, f64>| -> BTreeMap<State, u64> {
            let known = times.iter();
            known
                .filter_map(|(name, time)| Some((State::from_name(name)?, ms(*time))))
                .collect()
        };
        let mut min_display = times(&timings.min_display);
        if let Some(working) = min_display.get(&State::Working).copied() {
            min_display.entry(State::Executing).or_insert(working);
        }
        let mut auto_return = times(&timings.auto_return);
        // Any other state would come back at once, and leave again, without end.
        auto_return.retain(|state, time| state.is_one_shot() && *time > 0);

        let still = ms(timings.mouse_sleep_timeout);
        let wakes_at_once = self.direct_sleep && self.own_files("waking").is_empty();
        Rules {
            min_display,
            auto_return,
            working_tiers: self.working_tiers.iter().map(count).collect(),
            juggling_tiers: self.juggling_tiers.iter().map(count).collect(),
            direct_sleep: self.direct_sleep,
            skip_yawn: timings.dnd_skip_yawn,
            yawn_after: still + if self.direct_sleep { 0 } else { EYES_TO_CENTER },
            yawn: ms(timings.yawn_duration),
            deep_sleep_after: ms(timings.deep_sleep_timeout),
            collapse: ms(timings.collapse_duration),
            wake: if wakes_at_once {
                0
            } else {
                ms(timings.wake_duration)
            },
            ..Rules::default()
        }
    }
}

/// The smallest count that reaches the tier.
fn count(tier: &Tier) -> usize {
    tier.from.ceil().max(0.0) as usize
}

fn ms(time: f64) -> u64 {
    time.round() as u64
}
