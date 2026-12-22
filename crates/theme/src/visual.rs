// Adapted from clawd-on-desk, Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! Which drawings a state can show, and for how long.

use crate::check::{MAX_HOPS, MAY_FALL_BACK};
use crate::{Theme, Tier};
use clawd_core::{
    Drag, Edge, MiniRules, MiniState, Peek, Reaction, ReactionRules, Rules, Shown, State,
};
use std::collections::BTreeMap;

/// How long reactions play if the theme does not say.
const JUMP: u64 = 3_500;
const POKE: u64 = 2_500;
/// How long the entry drawing of mini mode plays when its own length is not known.
const MINI_ENTER: u64 = 3_200;
/// The original lets the eyes go back to the middle before the yawn.
const EYES_TO_CENTER: u64 = 250;

/// Resting itself, what warns of something, and an answer to the owner: never played on their own.
const NOT_ACTIVITIES: [&str; 10] = [
    "idle",
    "roam",
    "sleeping",
    "waking",
    "yawning",
    "dozing",
    "collapsing",
    "error",
    "notification",
    "dizzy",
];
const ACTIVITY: u64 = 3_000;

impl Theme {
    /// The states whose drawings may play now and then while idle, as the original's
    /// `src/idle-activity.js`.
    fn activities(&self) -> Vec<Reaction> {
        let states = self.states.iter().filter(|(name, state)| {
            let resting = NOT_ACTIVITIES.contains(&name.as_str()) || name.starts_with("mini-");
            !resting && !state.files.is_empty()
        });
        let length = |name: &str| {
            self.timings
                .auto_return
                .get(name)
                .filter(|time| **time > 0.0)
        };
        let activity = |(name, state): (&String, &crate::Binding)| Reaction {
            files: state.files.clone(),
            duration: length(name).map_or(ACTIVITY, |time| ms(*time)),
        };
        states.map(activity).collect()
    }

    /// The drawings to choose from, never empty.
    pub fn files_for(&self, shown: Shown) -> &[String] {
        let state = shown.state;
        if let Some(file) = shown.hint.and_then(|hint| self.hinted_file(state, hint)) {
            return std::slice::from_ref(file);
        }
        let working_art = matches!(state, State::Working)
            || state == State::Executing && self.own_files("executing").is_empty();
        let (name, tiers) = match state {
            // The original only shows the others when the user chooses one.
            State::Idle => {
                let own = || &self.own_files("idle")[..1];
                return (self.resting.as_ref()).map_or_else(own, std::slice::from_ref);
            }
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

    /// What the owner may choose to rest in, the theme's own first, as the original's
    /// `src/idle-visual.js`.
    pub fn idle_choices(&self) -> Vec<&str> {
        let pool = self.idle_animations.iter().map(|drawing| &drawing.file);
        let all = (self.own_files("idle").iter()).chain(pool.chain(&self.idle_visual_options));
        let mut choices: Vec<&str> = Vec::new();
        for file in all {
            if !choices.contains(&file.as_str()) {
                choices.push(file);
            }
        }
        choices
    }

    /// Rests in this drawing, if it is one of the choices and not the theme's own.
    pub fn rest_on(&mut self, file: Option<&str>) {
        let choices = self.idle_choices().into_iter().skip(1);
        self.resting = (choices
            .filter(|choice| Some(*choice) == file)
            .map(String::from))
        .next();
    }

    /// No other drawing was chosen: its eyes follow the cursor and it can get dizzy.
    pub fn rests_as_drawn(&self) -> bool {
        self.resting.is_none()
    }

    /// The drawing for a kind of work, by its position in the rules.
    fn hinted_file(&self, state: State, hint: usize) -> Option<&String> {
        let (name, file) = self.display_hint_map.iter().nth(hint)?;
        match state {
            State::Attention => self.completion_visual_map.get(name),
            State::Executing if !self.own_files("executing").is_empty() => None,
            State::Working | State::Executing | State::Juggling | State::Thinking => Some(file),
            _ => None,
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

    /// `None` when the theme has no mini mode.
    pub fn mini_rules(&self) -> Option<MiniRules> {
        let mini = self.mini_mode.as_ref()?;
        let has = |state: MiniState| mini.states.get(state.name()).is_some_and(|f| !f.is_empty());
        let peek = |motion: crate::PeekMotion| Peek {
            offset_ratio: motion.offset_ratio,
            delay_ms: motion.delay_ms,
            duration_ms: motion.duration_ms,
        };
        Some(MiniRules {
            offset_ratio: mini.offset_ratio,
            peek: peek(mini.peek),
            sleep_peek: peek(mini.sleep_peek),
            has_working: has(MiniState::Working),
            has_sleep_peek: has(MiniState::SleepPeek),
            enter_ms: MINI_ENTER,
            enter_sleep_ms: MINI_ENTER,
        })
    }

    /// The drawings of a mini state, never empty while the theme has mini mode. The checks make
    /// sure the required ones exist; the others borrow.
    pub fn mini_files(&self, state: MiniState) -> &[String] {
        let Some(mini) = &self.mini_mode else {
            return self.own_files("idle");
        };
        let own = |state: MiniState| {
            let files = mini.states.get(state.name()).map(Vec::as_slice);
            files.filter(|files| !files.is_empty())
        };
        let borrowed = match state {
            MiniState::SleepPeek => MiniState::Sleep,
            _ => MiniState::Idle,
        };
        own(state)
            .or_else(|| own(borrowed))
            .unwrap_or_else(|| self.own_files("idle"))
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
        let leaves = |state: State| {
            state.is_one_shot() || state == State::Dizzy && !self.own_files(state.name()).is_empty()
        };
        auto_return.retain(|state, time| leaves(*state) && *time > 0);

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
            hints: self.display_hint_map.keys().cloned().collect(),
            completion_hints: self.completion_visual_map.keys().cloned().collect(),
            ..Rules::default()
        }
    }

    pub fn reaction_rules(&self) -> ReactionRules {
        let reaction = |name: &str, duration| {
            let own = self.reactions.get(name)?;
            (!own.files.is_empty()).then(|| Reaction {
                files: own.files.clone(),
                duration: own.duration.map_or(duration, ms),
            })
        };
        let drag = self.reactions.get("drag");
        let pool = self.idle_animations.iter();
        let pool = pool.filter(|drawing| Some(&drawing.file) != self.resting.as_ref());
        let idle = pool.map(|drawing| Reaction {
            files: vec![drawing.file.clone()],
            duration: ms(drawing.duration),
        });
        ReactionRules {
            double: reaction("double", JUMP),
            annoyed: reaction("annoyed", JUMP),
            click_left: reaction("clickLeft", POKE),
            click_right: reaction("clickRight", POKE),
            drag: drag.map_or_else(Drag::default, |drag| Drag {
                any: drag.files.first().cloned(),
                left: drag.left.clone(),
                right: drag.right.clone(),
            }),
            idle: idle.collect(),
            idle_after: ms(self.timings.mouse_idle_timeout) + EYES_TO_CENTER,
            activities: self.activities(),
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

/// What decides which way a drawing faces, as the original names it.
#[derive(Clone, Copy, Debug)]
pub struct Facing<'a> {
    pub mini_mode: bool,
    pub mini_edge: Edge,
    /// While roaming.
    pub roam_heading_left: bool,
    /// The drawing on screen, before `mirrored_file`.
    pub file: &'a str,
    /// The pet is on the right half of its display.
    pub on_right_half: bool,
}

impl Theme {
    /// Whether the drawing of this state, by the original's name, is shown turned around.
    /// Everything follows it: the eyes, the click area and the shadow.
    pub fn is_mirrored(&self, state: &str, facing: &Facing) -> bool {
        // The walk toward the edge already faces like the edge.
        let walking_in = !facing.mini_mode && state == "mini-crabwalk";
        let at_left = (facing.mini_mode || walking_in) && facing.mini_edge == Edge::Left;
        at_left != self.faces_the_other_way(state, facing, walking_in)
    }

    /// The drawings of a walk of free roam: the theme's own, its fallback's, or the idle one.
    pub fn roam_files(&self) -> &[String] {
        let files = self.borrowed_files("roam");
        // Without one, the drawing that follows the cursor, as the original binds it.
        if std::ptr::eq(files, self.own_files("idle")) {
            self.files_for(State::Idle.into())
        } else {
            files
        }
    }

    /// The drawing to show: a mirrored one may have a variant with its text turned back.
    pub fn mirrored_file<'a>(&'a self, file: &'a str, mirrored: bool) -> &'a str {
        let variant = mirrored.then(|| self.mirrored_files.get(file)).flatten();
        variant.map_or(file, String::as_str)
    }

    /// The layers to turn back while mirrored, with their widths.
    pub fn glyph_flips(&self) -> impl Iterator<Item = (&str, f64)> {
        let flips = self.mini_mode.iter().flat_map(|mini| &mini.glyph_flips);
        flips.map(|(id, width)| (id.as_str(), *width))
    }

    fn faces_the_other_way(&self, state: &str, facing: &Facing, walking_in: bool) -> bool {
        match state {
            "roam" => self.has_own_roam() && (facing.roam_heading_left != self.roam_flip_assets),
            "idle" => {
                facing.on_right_half && self.right_side_mirror_files().any(|f| f == facing.file)
            }
            _ if state.starts_with("mini-") => {
                let flips = self.mini_mode.as_ref().is_some_and(|mini| mini.flip_assets);
                flips && (facing.mini_mode || walking_in)
            }
            _ => false,
        }
    }

    /// Not just the idle drawing standing in for it.
    fn has_own_roam(&self) -> bool {
        let files = |name: &str| self.states.get(name).map(|state| state.files.as_slice());
        let (Some(roam), idle) = (files("roam"), files("idle").unwrap_or_default()) else {
            return false;
        };
        !roam.is_empty() && !(roam.len() == 1 && idle.first() == roam.first())
    }

    /// Idle drawings turned on the right half, and their variants.
    fn right_side_mirror_files(&self) -> impl Iterator<Item = &str> {
        let follows = self.states.get("idle").and_then(|idle| idle.files.first());
        let drawings = self
            .idle_animations
            .iter()
            .filter(|d| d.mirror_on_right_side);
        drawings.flat_map(move |drawing| {
            let variant = self.mirrored_file(&drawing.file, true);
            // The drawing that follows the cursor keeps looking where the cursor is.
            let follow =
                Some(&drawing.file) == follows || Some(variant) == follows.map(String::as_str);
            let both = [
                Some(drawing.file.as_str()),
                (variant != drawing.file).then_some(variant),
            ];
            both.into_iter().flatten().filter(move |_| !follow)
        })
    }
}
