// Adapted from clawd-on-desk, Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! Mini mode: the pet hides at the side of a display and peeks out when the cursor is over it.
//! Positions are the top left corner of the window in points, y growing downwards; areas are
//! x, y, width, height.
//!
//! Follows `src/mini.js`, `src/display-edge.js`, the mini states of `src/state.js` and the hover of
//! `src/tick.js`.

use crate::State;

/// How far a peek goes without a theme value, in points.
const PEEK_POINTS: f64 = 25.0;
/// A drop this close to the place where a quarter of the window is over the edge enters.
const SNAP_POINTS: f64 = 30.0;
/// How far from the edge it lands when it leaves from there, in points.
const AWAY_POINTS: f64 = 100.0;
/// Walking to the edge from the menu, in points per millisecond.
const CRABWALK_SPEED: f64 = 0.12;
/// Displays whose edges are this close touch.
const SEAM_POINTS: f64 = 4.0;
/// The drop slides the window into place first.
const DROP_SLIDE_MS: f64 = 100.0;

type Area = [f64; 4];

/// A display, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub bounds: Area,
    /// Without the menu bar and the Dock.
    pub work: Area,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
}

/// The drawings of mini mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MiniState {
    Enter,
    EnterSleep,
    Crabwalk,
    Idle,
    Peek,
    Working,
    Alert,
    Happy,
    Sleep,
    SleepPeek,
}

impl MiniState {
    pub const ALL: [Self; 10] = [
        Self::Enter,
        Self::EnterSleep,
        Self::Crabwalk,
        Self::Idle,
        Self::Peek,
        Self::Working,
        Self::Alert,
        Self::Happy,
        Self::Sleep,
        Self::SleepPeek,
    ];

    /// As the original writes it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Enter => "mini-enter",
            Self::EnterSleep => "mini-enter-sleep",
            Self::Crabwalk => "mini-crabwalk",
            Self::Idle => "mini-idle",
            Self::Peek => "mini-peek",
            Self::Working => "mini-working",
            Self::Alert => "mini-alert",
            Self::Happy => "mini-happy",
            Self::Sleep => "mini-sleep",
            Self::SleepPeek => "mini-sleep-peek",
        }
    }

    /// The state of the machine with the same meaning, for sounds and the click area.
    pub fn as_state(self) -> State {
        match self {
            Self::Working => State::Working,
            Self::Alert => State::Notification,
            Self::Happy => State::Attention,
            Self::Sleep | Self::SleepPeek | Self::EnterSleep => State::Sleeping,
            _ => State::Idle,
        }
    }
}

/// How a peek moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peek {
    /// Of the window's width. `None` is 25 points.
    pub offset_ratio: Option<f64>,
    pub delay_ms: f64,
    pub duration_ms: f64,
}

/// What a theme says about mini mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MiniRules {
    /// How much of the window is outside the display at rest.
    pub offset_ratio: f64,
    pub peek: Peek,
    pub sleep_peek: Peek,
    /// A drawing for work. Without it, work is not shown.
    pub has_working: bool,
    /// A drawing for peeking while asleep. Without it, the sleeping drawing peeks.
    pub has_sleep_peek: bool,
    /// How long the entry drawings play.
    pub enter_ms: u64,
    pub enter_sleep_ms: u64,
}

/// A drop that enters: slide to `rest`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub rest: [f64; 2],
    pub slide_ms: f64,
}

/// Entering from the menu: walk to `walk_to`, jump to `jump_to`, then appear at `rest`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walk {
    pub walk_to: [f64; 2],
    pub walk_ms: f64,
    pub jump_to: [f64; 2],
    pub rest: [f64; 2],
}

/// Slide the window there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PeekMove {
    pub to: [f64; 2],
    pub ms: f64,
}

/// What is kept between runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Saved {
    pub edge: Edge,
    /// Where the window was before.
    pub before: [f64; 2],
    /// The window at rest.
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Off,
    /// Slides after a drop, with its usual drawing.
    Sliding,
    /// Walks and jumps from the menu.
    Walking,
    Entering {
        until: u64,
    },
    Resting,
    Leaving,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Peeking {
    In,
    /// The drawing peeks; the window follows when the delay ends.
    Waiting {
        at: u64,
        sleep: bool,
    },
    Out {
        sleep: bool,
    },
}

/// Mini mode of one pet.
#[derive(Clone, Debug)]
pub struct Mini {
    rules: MiniRules,
    phase: Phase,
    edge: Edge,
    before: [f64; 2],
    rest: [f64; 2],
    size: [f64; 2],
    work: Area,
    seam: Option<f64>,
    peeking: Peeking,
    hovered: bool,
    machine: State,
    dnd: bool,
}

impl Mini {
    pub fn new(rules: MiniRules) -> Self {
        Self {
            rules,
            phase: Phase::Off,
            edge: Edge::Right,
            before: [0.0; 2],
            rest: [0.0; 2],
            size: [0.0; 2],
            work: [0.0; 4],
            seam: None,
            peeking: Peeking::In,
            hovered: false,
            machine: State::Idle,
            dnd: false,
        }
    }

    pub fn is_on(&self) -> bool {
        self.phase != Phase::Off
    }

    /// On the way back to the place before.
    pub fn is_leaving(&self) -> bool {
        self.phase == Phase::Leaving
    }

    pub fn is_resting(&self) -> bool {
        self.phase == Phase::Resting
    }

    pub fn edge(&self) -> Edge {
        self.edge
    }

    /// Where the window rests.
    pub fn rest(&self) -> [f64; 2] {
        self.rest
    }

    /// The x of the edge between this display and a neighbour, where the window must be cut.
    pub fn seam(&self) -> Option<f64> {
        self.seam.filter(|_| self.is_on())
    }

    /// The part of the window, from 0 to 1, on this side of the seam.
    pub fn visible_part(at: [f64; 2], width: f64, edge: Edge, seam: f64) -> f64 {
        let left_of_seam = ((seam - at[0]) / width).clamp(0.0, 1.0);
        match edge {
            Edge::Right => left_of_seam,
            Edge::Left => 1.0 - left_of_seam,
        }
    }

    pub fn set_rules(&mut self, rules: MiniRules) {
        self.rules = rules;
    }

    /// Enters if the window was dropped at the side of a display.
    pub fn drop_at(&mut self, window: Area, screens: &[Screen]) -> Option<Entry> {
        if self.is_on() {
            return None;
        }
        let [x, y, w, h] = window;
        let quarter = (w * 0.25).round();
        let center = [x + w / 2.0, y + h / 2.0];
        let edge = screens.iter().find_map(|screen| {
            let [ax, ay, aw, ah] = screen.work;
            let inside = (ax..=ax + aw).contains(&center[0]) && (ay..=ay + ah).contains(&center[1]);
            if !inside {
                None
            } else if x >= ax + aw - w + quarter - SNAP_POINTS {
                Some((Edge::Right, screen.work))
            } else if x <= ax - quarter + SNAP_POINTS {
                Some((Edge::Left, screen.work))
            } else {
                None
            }
        });
        let (edge, work) = edge?;
        self.before = [x, y];
        self.begin(edge, work, y, [w, h], screens);
        self.phase = Phase::Sliding;
        Some(Entry {
            rest: self.rest,
            slide_ms: DROP_SLIDE_MS,
        })
    }

    /// Enters from the menu, at the nearer side of the display.
    pub fn walk_from(&mut self, window: Area, screens: &[Screen]) -> Walk {
        let [x, y, w, h] = window;
        let work = nearest(screens, [x + w / 2.0, y + h / 2.0]).map_or(window, |s| s.work);
        let edge = if x + w / 2.0 <= work[0] + work[2] / 2.0 {
            Edge::Left
        } else {
            Edge::Right
        };
        self.before = [x, y];
        self.begin(edge, work, y, [w, h], screens);
        self.phase = Phase::Walking;
        let quarter = (w * 0.25).round();
        let walk_x = match (edge, self.seam.is_some()) {
            (Edge::Right, true) => work[0] + work[2] - w,
            (Edge::Right, false) => work[0] + work[2] - w + quarter,
            (Edge::Left, true) => work[0],
            (Edge::Left, false) => work[0] - quarter,
        };
        let jump_x = match (edge, self.seam.is_some()) {
            (_, true) => self.rest[0],
            // Out of sight, but for one point.
            (Edge::Right, false) => {
                let right = screens.iter().map(|s| s.bounds[0] + s.bounds[2]);
                right.fold(work[0] + work[2], f64::max) - 1.0
            }
            (Edge::Left, false) => {
                let left = screens.iter().map(|s| s.bounds[0]);
                left.fold(work[0], f64::min) - w + 1.0
            }
        };
        Walk {
            walk_to: [walk_x, y],
            walk_ms: (x - walk_x).abs() / CRABWALK_SPEED,
            jump_to: [jump_x, y],
            rest: self.rest,
        }
    }

    /// The window is at its place: the entry drawing plays.
    pub fn arrived(&mut self, now: u64) {
        if matches!(self.phase, Phase::Sliding | Phase::Walking) {
            let length = if self.dnd {
                self.rules.enter_sleep_ms
            } else {
                self.rules.enter_ms
            };
            self.phase = Phase::Entering {
                until: now.saturating_add(length),
            };
        }
    }

    /// Ends the entry and a peek's delay. Returns a peek that starts now.
    pub fn tick(&mut self, now: u64) -> Option<PeekMove> {
        if let Phase::Entering { until } = self.phase
            && now >= until
        {
            self.phase = Phase::Resting;
        }
        match self.peeking {
            Peeking::Waiting { at, sleep } if now >= at => {
                if self.hovered && self.may_peek() && sleep == self.dnd {
                    self.peeking = Peeking::Out { sleep };
                    Some(self.peek_move(sleep, true))
                } else {
                    self.peeking = Peeking::In;
                    None
                }
            }
            _ => None,
        }
    }

    /// When the next `tick` is needed.
    pub fn next_wake(&self) -> Option<u64> {
        let entering = match self.phase {
            Phase::Entering { until } => Some(until),
            _ => None,
        };
        let waiting = match self.peeking {
            Peeking::Waiting { at, .. } => Some(at),
            _ => None,
        };
        entering.into_iter().chain(waiting).min()
    }

    /// The cursor is over the pet's click area, or not.
    pub fn hover(&mut self, over: bool, now: u64) -> Option<PeekMove> {
        self.hovered = over;
        if !self.is_resting() {
            return None;
        }
        match (over, self.peeking) {
            (true, Peeking::In) if self.may_peek() => {
                let sleep = self.dnd;
                let motion = self.motion(sleep);
                if motion.delay_ms > 0.0 {
                    let at = now.saturating_add(motion.delay_ms.round() as u64);
                    self.peeking = Peeking::Waiting { at, sleep };
                    None
                } else {
                    self.peeking = Peeking::Out { sleep };
                    Some(self.peek_move(sleep, true))
                }
            }
            (false, Peeking::Waiting { .. }) => {
                self.peeking = Peeking::In;
                None
            }
            (false, Peeking::Out { sleep }) => {
                self.peeking = Peeking::In;
                Some(self.peek_move(sleep, false))
            }
            _ => None,
        }
    }

    pub fn set_machine(&mut self, state: State) {
        self.machine = state;
    }

    /// Do Not Disturb. Ends a peek; returns the way back if the window was out.
    pub fn set_dnd(&mut self, dnd: bool) -> Option<PeekMove> {
        if self.dnd == dnd {
            return None;
        }
        self.dnd = dnd;
        self.end_peek()
    }

    /// The drawing to show, or `None` for the usual one. `_now` is for drawings that change with
    /// time, which the original only has with theme timings this project does not use yet.
    pub fn shown(&self, _now: u64) -> Option<MiniState> {
        let peeking = self.peeking != Peeking::In;
        Some(match self.phase {
            Phase::Off | Phase::Sliding => return None,
            Phase::Walking => MiniState::Crabwalk,
            Phase::Entering { .. } if self.dnd => MiniState::EnterSleep,
            Phase::Entering { .. } => MiniState::Enter,
            Phase::Resting | Phase::Leaving if self.dnd => {
                if peeking && self.rules.has_sleep_peek {
                    MiniState::SleepPeek
                } else {
                    MiniState::Sleep
                }
            }
            Phase::Resting | Phase::Leaving => match self.machine {
                State::Notification => MiniState::Alert,
                State::Attention => MiniState::Happy,
                busy if busy.is_busy() && self.rules.has_working => MiniState::Working,
                _ if peeking => MiniState::Peek,
                _ => MiniState::Idle,
            },
        })
    }

    /// Starts to leave: where the window goes. `keep_on_screen` keeps the body on a display.
    pub fn leave(
        &mut self,
        screens: &[Screen],
        keep_on_screen: impl Fn([f64; 2]) -> [f64; 2],
    ) -> [f64; 2] {
        self.end_peek();
        self.phase = Phase::Leaving;
        let [mut x, y] = keep_on_screen(self.before);
        let [w, h] = self.size;
        let work = if screens.iter().any(|s| s.work == self.work) {
            self.work
        } else {
            nearest(screens, [x + w / 2.0, y + h / 2.0]).map_or(self.work, |s| s.work)
        };
        let quarter = (w * 0.25).round();
        // So that it does not enter again where it lands.
        if x >= work[0] + work[2] - w + quarter - SNAP_POINTS {
            x = work[0] + work[2] - w + quarter - AWAY_POINTS;
        }
        if x <= work[0] - quarter + SNAP_POINTS {
            x = work[0] - quarter + SNAP_POINTS + AWAY_POINTS;
        }
        [x, y]
    }

    /// The window landed after leaving, or mini mode ends at once.
    pub fn left(&mut self) {
        self.phase = Phase::Off;
        self.peeking = Peeking::In;
        self.seam = None;
    }

    /// Displays changed: the place at the same side of the nearest one.
    pub fn display_changed(&mut self, size: [f64; 2], screens: &[Screen]) -> [f64; 2] {
        self.end_peek();
        if matches!(self.phase, Phase::Walking | Phase::Sliding) {
            self.phase = Phase::Entering { until: 0 };
        }
        let center = [self.rest[0] + size[0] / 2.0, self.rest[1] + size[1] / 2.0];
        let work = nearest(screens, center).map_or(self.work, |s| s.work);
        self.begin(self.edge, work, self.rest[1], size, screens);
        self.rest
    }

    pub fn saved(&self) -> Option<Saved> {
        self.is_on().then_some(Saved {
            edge: self.edge,
            before: self.before,
            x: self.rest[0],
            y: self.rest[1],
        })
    }

    /// Back in mini mode after a start, at an edge that exists. Returns where the window goes.
    pub fn restore(
        rules: MiniRules,
        saved: Saved,
        size: [f64; 2],
        screens: &[Screen],
    ) -> (Self, [f64; 2]) {
        let mut mini = Self::new(rules);
        let center = [saved.x + size[0] / 2.0, saved.y + size[1] / 2.0];
        let work =
            nearest(screens, center).map_or([saved.x, saved.y, size[0], size[1]], |s| s.work);
        mini.before = saved.before;
        mini.begin(saved.edge, work, saved.y, size, screens);
        mini.phase = Phase::Resting;
        let rest = mini.rest;
        (mini, rest)
    }

    fn begin(&mut self, edge: Edge, work: Area, y: f64, size: [f64; 2], screens: &[Screen]) {
        let [w, h] = size;
        self.edge = edge;
        self.size = size;
        self.work = work;
        let ratio = self.rules.offset_ratio;
        let x = match edge {
            Edge::Left => work[0] - (w * ratio).round(),
            Edge::Right => work[0] + work[2] - (w * (1.0 - ratio)).round(),
        };
        let y = y.min(work[1] + work[3] - h).max(work[1]);
        self.rest = [x, y];
        self.seam = seam(screens, work, edge, y + h / 2.0);
        self.peeking = Peeking::In;
    }

    fn may_peek(&self) -> bool {
        matches!(
            self.shown(0),
            Some(MiniState::Idle | MiniState::Peek | MiniState::Sleep | MiniState::SleepPeek)
        )
    }

    fn motion(&self, sleep: bool) -> Peek {
        if sleep {
            self.rules.sleep_peek
        } else {
            self.rules.peek
        }
    }

    fn peek_move(&self, sleep: bool, out: bool) -> PeekMove {
        let motion = self.motion(sleep);
        let distance = motion
            .offset_ratio
            .map_or(PEEK_POINTS, |ratio| (self.size[0] * ratio).round());
        let toward = match self.edge {
            Edge::Left => distance,
            Edge::Right => -distance,
        };
        let x = self.rest[0] + if out { toward } else { 0.0 };
        PeekMove {
            to: [x, self.rest[1]],
            ms: motion.duration_ms,
        }
    }

    fn end_peek(&mut self) -> Option<PeekMove> {
        let was = std::mem::replace(&mut self.peeking, Peeking::In);
        match was {
            Peeking::Out { sleep } => Some(self.peek_move(sleep, false)),
            _ => None,
        }
    }
}

/// The display whose work area is closest to the point.
fn nearest(screens: &[Screen], point: [f64; 2]) -> Option<&Screen> {
    let distance = |screen: &&Screen| {
        let [x, y, w, h] = screen.work;
        let outside = |at: f64, start: f64, size: f64| at - at.clamp(start, start + size);
        outside(point[0], x, w).hypot(outside(point[1], y, h))
    };
    screens
        .iter()
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

/// The x where another display touches this one on that side, at the pet's height.
fn seam(screens: &[Screen], work: Area, edge: Edge, y_mid: f64) -> Option<f64> {
    let center = [work[0] + work[2] / 2.0, work[1] + work[3] / 2.0];
    let inside = |area: Area, [x, y]: [f64; 2]| {
        (area[0]..=area[0] + area[2]).contains(&x) && (area[1]..=area[1] + area[3]).contains(&y)
    };
    let local = screens.iter().position(|s| inside(s.work, center))?;
    let bounds = screens[local].bounds;
    let boundary = match edge {
        Edge::Right => bounds[0] + bounds[2],
        Edge::Left => bounds[0],
    };
    let touches = screens.iter().enumerate().any(|(i, other)| {
        let [x, y, w, h] = other.bounds;
        let neighbour_edge = match edge {
            Edge::Right => x,
            Edge::Left => x + w,
        };
        i != local
            && (y..=y + h).contains(&y_mid)
            && (neighbour_edge - boundary).abs() <= SEAM_POINTS
    });
    touches.then_some(boundary)
}
