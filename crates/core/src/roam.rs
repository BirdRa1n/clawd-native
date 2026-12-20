// Adapted from src/roam.js of clawd-on-desk,
// Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! Free roam: the idle pet walks to a random place now and then. Times in milliseconds,
//! places in points.

/// Before the first walk, once the pet is idle.
pub const FIRST_WAIT: u64 = 8_000;
/// Between walks.
pub const WAIT: u64 = 4_000;
pub const POINTS_PER_S: f64 = 80.0;
/// A walk lasts at least this long.
pub const SHORTEST_WALK_MS: f64 = 1_000.0;
const SHORTEST: f64 = 100.0;
/// Of the work area, kept free on each side.
const MARGIN: f64 = 0.15;
const ATTEMPTS: usize = 8;

/// Whether the pet may walk now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Free,
    /// Dragged or falling: no walk, but the wait is not started over.
    Held,
    /// Anything else, such as work, a reaction or mini mode: the next walk waits the full time.
    Blocked,
}

#[derive(Debug, Default)]
pub struct Roam {
    on: bool,
    first: bool,
    walking: bool,
    next_at: Option<u64>,
}

impl Roam {
    /// Off.
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    pub fn is_walking(&self) -> bool {
        self.walking
    }

    /// Returns whether a walk must stop.
    pub fn set_on(&mut self, on: bool) -> bool {
        if on == self.on {
            return false;
        }
        self.on = on;
        self.first = true;
        let walking = self.walking;
        if !on {
            self.cancel();
        }
        walking
    }

    /// Call whenever things change. Returns whether a walk must stop.
    pub fn allow(&mut self, hold: Hold, now: u64) -> bool {
        if !self.on {
            return false;
        }
        if hold != Hold::Free {
            if hold == Hold::Blocked {
                self.first = true;
            }
            let walking = self.walking;
            self.cancel();
            return walking;
        }
        if !self.walking && self.next_at.is_none() {
            self.wait(now);
        }
        false
    }

    /// Time to pick a place and walk there.
    pub fn is_due(&self, now: u64) -> bool {
        !self.walking && self.next_at.is_some_and(|at| at <= now)
    }

    /// Walks to `to`, or waits again when there is no place to go.
    pub fn start(&mut self, to: Option<[f64; 2]>, now: u64) {
        self.next_at = None;
        match to {
            Some(_) => self.walking = true,
            None => self.wait(now),
        }
    }

    pub fn arrived(&mut self, now: u64) {
        self.walking = false;
        self.wait(now);
    }

    pub fn next_wake(&self) -> Option<u64> {
        self.next_at.filter(|_| !self.walking)
    }

    fn wait(&mut self, now: u64) {
        let wait = if self.first { FIRST_WAIT } else { WAIT };
        self.first = false;
        self.next_at = Some(now + wait);
    }

    fn cancel(&mut self) {
        self.walking = false;
        self.next_at = None;
    }
}

/// A place for the window, `[x, y, width, height]`, inside `work`, or `None` when there is
/// none far enough. `sideways` keeps the height, for gravity. `random` gives numbers from 0 to 1,
/// without 1.
pub fn roam_target(
    window: [f64; 4],
    work: [f64; 4],
    sideways: bool,
    mut random: impl FnMut() -> f64,
) -> Option<[f64; 2]> {
    if !window.iter().chain(&work).all(|n| n.is_finite()) {
        return None;
    }
    let [x, y, w, h] = window;
    let [wx, wy, ww, wh] = work;
    let (margin_x, margin_y) = ((ww * MARGIN).round(), (wh * MARGIN).round());
    let (x_min, x_max) = (wx + margin_x, wx + ww - w - margin_x);
    let (y_min, y_max) = (wy + margin_y, wy + wh - h - margin_y);
    let mut between = |low: f64, high: f64| low + (random() * (high - low)).floor();

    if sideways {
        let range = x_max - x_min;
        if range < 0.0 {
            return None;
        }
        if range > 0.0 {
            for _ in 0..ATTEMPTS {
                let to = between(x_min, x_max);
                if (to - x).abs() >= SHORTEST {
                    return Some([to, y]);
                }
            }
        }
        let far = if (x_min - x).abs() >= (x_max - x).abs() {
            x_min
        } else {
            x_max
        };
        return ((far - x).abs() >= SHORTEST).then_some([far, y]);
    }

    if x_max <= x_min || y_max <= y_min {
        return None;
    }
    let distance = |[tx, ty]: [f64; 2]| (tx - x).hypot(ty - y);
    for _ in 0..ATTEMPTS {
        let to = [between(x_min, x_max), between(y_min, y_max)];
        if distance(to) >= SHORTEST {
            return Some(to);
        }
    }
    let corners = [
        [x_min, y_min],
        [x_max, y_min],
        [x_min, y_max],
        [x_max, y_max],
    ];
    // The first of the farthest.
    let far = corners.into_iter().reduce(|best, corner| {
        if distance(corner) > distance(best) {
            corner
        } else {
            best
        }
    })?;
    (distance(far) >= SHORTEST).then_some(far)
}
