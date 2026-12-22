// Adapted from src/hit-renderer.js and src/tick.js of clawd-on-desk,
// Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! Drawings over the state: clicks, dragging and small things when idle. A change of the state
//! always ends them.

use crate::State;
use std::f64::consts::PI;

const CLICKS_TOGETHER: u64 = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// One of `files`, for this long.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reaction {
    pub files: Vec<String>,
    pub duration: u64,
}

/// By the direction of the drag. `any` stands in for a missing one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Drag {
    pub any: Option<String>,
    pub left: Option<String>,
    pub right: Option<String>,
}

/// What the theme offers. Times in milliseconds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReactionRules {
    /// Four clicks or more.
    pub double: Option<Reaction>,
    pub annoyed: Option<Reaction>,
    pub click_left: Option<Reaction>,
    pub click_right: Option<Reaction>,
    pub drag: Drag,
    /// One of them plays once after `idle_after` with a still cursor.
    pub idle: Vec<Reaction>,
    pub idle_after: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Click,
    Drag,
    Idle,
}

struct Playing {
    file: String,
    kind: Kind,
    /// A drag ends when the button is released.
    ends_at: Option<u64>,
}

struct Clicks {
    count: usize,
    first: Side,
    until: u64,
}

/// Every method that takes the time first runs what was due.
pub struct Reactions {
    rules: ReactionRules,
    /// From 0 to 1, without 1.
    random: Box<dyn Fn() -> f64>,
    state: State,
    do_not_disturb: bool,
    playing: Option<Playing>,
    clicks: Option<Clicks>,
    still_since: u64,
    idle_played: bool,
    /// The pet walks: nothing plays over the walk.
    held: bool,
}

impl Reactions {
    pub fn new(rules: ReactionRules, now_ms: u64, random: impl Fn() -> f64 + 'static) -> Self {
        Self {
            rules,
            random: Box::new(random),
            state: State::Idle,
            do_not_disturb: false,
            playing: None,
            clicks: None,
            still_since: now_ms,
            idle_played: false,
            held: false,
        }
    }

    pub fn rules(&self) -> &ReactionRules {
        &self.rules
    }

    /// What to draw instead of the state.
    pub fn file(&self) -> Option<&str> {
        self.playing.as_ref().map(|playing| playing.file.as_str())
    }

    /// For another theme.
    pub fn set_rules(&mut self, rules: ReactionRules, now_ms: u64) {
        self.rules = rules;
        self.start_over(now_ms);
    }

    /// While the pet walks on its own. Ends what plays, and the wait for an idle drawing starts
    /// again after.
    pub fn hold(&mut self, on: bool, now_ms: u64) {
        if self.held != on {
            self.held = on;
            self.start_over(now_ms);
        }
    }

    pub fn set_do_not_disturb(&mut self, on: bool, now_ms: u64) {
        self.do_not_disturb = on;
        self.start_over(now_ms);
    }

    /// The screen shows another state, or another drawing for it.
    pub fn state_changed(&mut self, state: State, now_ms: u64) {
        self.state = state;
        self.start_over(now_ms);
    }

    fn start_over(&mut self, now_ms: u64) {
        self.playing = None;
        self.clicks = None;
        self.still_since = now_ms;
        self.idle_played = false;
    }

    pub fn click(&mut self, side: Side, now_ms: u64) {
        self.tick(now_ms);
        let (count, first) = match &self.clicks {
            Some(clicks) => (clicks.count + 1, clicks.first),
            None => (1, side),
        };
        if count >= 4
            && let Some(double) = self.rules.double.clone()
        {
            self.clicks = None;
            self.play(&double, Kind::Click, now_ms);
            return;
        }
        self.clicks = Some(Clicks {
            count,
            first,
            until: now_ms + CLICKS_TOGETHER,
        });
    }

    pub fn forget_clicks(&mut self) {
        self.clicks = None;
    }

    /// The drag started or goes on, to this side if it moved sideways.
    pub fn drag(&mut self, side: Option<Side>, now_ms: u64) {
        self.tick(now_ms);
        self.clicks = None;
        let Drag { any, left, right } = &self.rules.drag;
        let own = match side {
            Some(Side::Left) => left,
            Some(Side::Right) => right,
            None => &None,
        };
        if let Some(file) = own
            .as_ref()
            .or(any.as_ref())
            .filter(|_| !self.do_not_disturb)
        {
            self.playing = Some(Playing {
                file: file.clone(),
                kind: Kind::Drag,
                ends_at: None,
            });
        }
    }

    /// The owner wants to see this drawing, whatever the pet is doing.
    pub fn preview(&mut self, file: String, duration: u64, now_ms: u64) {
        self.tick(now_ms);
        self.clicks = None;
        if !self.do_not_disturb {
            self.playing = Some(Playing {
                file,
                kind: Kind::Click,
                ends_at: Some(now_ms + duration),
            });
        }
    }

    pub fn drag_end(&mut self, now_ms: u64) {
        self.tick(now_ms);
        self.playing.take_if(|playing| playing.kind == Kind::Drag);
        self.still_since = now_ms;
    }

    pub fn cursor_moved(&mut self, now_ms: u64) {
        self.tick(now_ms);
        self.playing.take_if(|playing| playing.kind == Kind::Idle);
        self.still_since = now_ms;
        self.idle_played = false;
    }

    pub fn tick(&mut self, now_ms: u64) {
        while let Some(due) = self.next_wake().filter(|at| *at <= now_ms) {
            self.run_due(due);
        }
    }

    /// When to call `tick`, if nothing else happens before.
    pub fn next_wake(&self) -> Option<u64> {
        let ends = self.playing.as_ref().and_then(|playing| playing.ends_at);
        let decides = self.clicks.as_ref().map(|clicks| clicks.until);
        [ends, decides, self.idle_at()].into_iter().flatten().min()
    }

    fn idle_at(&self) -> Option<u64> {
        let waits = !self.idle_played && !self.rules.idle.is_empty() && self.can_play();
        waits.then(|| self.still_since + self.rules.idle_after)
    }

    fn can_play(&self) -> bool {
        self.state == State::Idle && !self.do_not_disturb && !self.held && self.playing.is_none()
    }

    fn run_due(&mut self, due: u64) {
        let over = |playing: &mut Playing| playing.ends_at.is_some_and(|at| at <= due);
        if let Some(ended) = self.playing.take_if(over) {
            if ended.kind == Kind::Click {
                // As if it had just become idle.
                self.still_since = due;
                self.idle_played = false;
            }
            return;
        }
        if let Some(clicks) = self.clicks.take_if(|clicks| clicks.until <= due) {
            if clicks.count >= 2 {
                self.poke(clicks.first, due);
            }
            return;
        }
        let idle = self.rules.idle[self.pick(self.rules.idle.len())].clone();
        self.play(&idle, Kind::Idle, due);
        self.idle_played = true;
    }

    fn poke(&mut self, first: Side, now_ms: u64) {
        let rules = &self.rules;
        let annoyed = rules.annoyed.as_ref().filter(|_| (self.random)() < 0.5);
        let reaction = match (annoyed, &rules.click_left, &rules.click_right) {
            (Some(annoyed), _, _) => annoyed,
            (None, Some(left), Some(right)) => match first {
                Side::Left => left,
                Side::Right => right,
            },
            _ => return,
        };
        self.play(&reaction.clone(), Kind::Click, now_ms);
    }

    fn play(&mut self, reaction: &Reaction, kind: Kind, now_ms: u64) {
        let idle_drawing = |playing: &mut Playing| playing.kind == Kind::Idle;
        if kind == Kind::Click {
            self.playing.take_if(idle_drawing);
        }
        if self.can_play() {
            self.playing = Some(Playing {
                file: reaction.files[self.pick(reaction.files.len())].clone(),
                kind,
                ends_at: Some(now_ms + reaction.duration),
            });
        }
    }

    fn pick(&self, count: usize) -> usize {
        (((self.random)() * count as f64) as usize).min(count - 1)
    }
}

/// Notices when the cursor goes around the pet twice.
#[derive(Debug, Default)]
pub struct Spin {
    /// Angle and time of the last move.
    last: Option<(f64, u64)>,
    /// In radians. Going back takes away from it.
    turned: f64,
    rests_until: u64,
}

impl Spin {
    const ENOUGH: f64 = 4.0 * PI;
    const PAUSE: u64 = 500;
    /// Closer, in points, the angle jumps about.
    const MIN_RADIUS: f64 = 24.0;
    const REST: u64 = 12_000;

    /// `cursor` from the middle of the pet. True if this makes it dizzy.
    pub fn moved(&mut self, cursor: [f64; 2], now_ms: u64) -> bool {
        let [x, y] = cursor;
        if x.hypot(y) < Self::MIN_RADIUS {
            self.start_over();
            return false;
        }
        let angle = y.atan2(x);
        match self.last {
            Some((before, at)) if now_ms.saturating_sub(at) <= Self::PAUSE => {
                let step = angle - before;
                self.turned += if step > PI {
                    step - 2.0 * PI
                } else if step < -PI {
                    step + 2.0 * PI
                } else {
                    step
                };
            }
            _ => self.turned = 0.0,
        }
        self.last = Some((angle, now_ms));
        // Two turns must not depend on the last digit of a sum.
        if self.turned.abs() < Self::ENOUGH - 1e-9
            || now_ms <= self.rests_until && self.rests_until > 0
        {
            return false;
        }
        self.start_over();
        self.rests_until = now_ms + Self::REST;
        true
    }

    pub fn start_over(&mut self) {
        self.last = None;
        self.turned = 0.0;
    }
}
