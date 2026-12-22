// Adapted from src/roam.js of clawd-on-desk,
// Copyright (C) the clawd-on-desk authors, AGPL-3.0-only.
//! Free roam: the idle pet walks to a random place now and then. Times in milliseconds,
//! places in points.

use crate::fence::{Area, Limits, js_round, limits};

/// Before the first walk, once the pet is idle.
pub const FIRST_WAIT: u64 = 8_000;
/// Between walks.
pub const WAIT: u64 = 4_000;
pub const POINTS_PER_S: f64 = 80.0;
/// A walk lasts at least this long.
pub const SHORTEST_WALK_MS: f64 = 1_000.0;
const SHORTEST: f64 = 100.0;
/// Of the work area, kept free on each side by the original.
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

/// Which way a walk may go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Anywhere.
    Free,
    /// Across or up and down, one at a time.
    OneAxis,
    /// Across only, for gravity.
    Floor,
}

/// Where the pet's body, `[x, y, width, height]`, walks to: anywhere in `work`, or in the roam
/// area. Unlike the original, which keeps 15% of the display free on each side and measures the
/// window with the empty space around the pet, it reaches every edge.
///
/// On the floor only the sides of the area count: gravity decides the height.
pub fn walk_to(
    body: [f64; 4],
    work: [f64; 4],
    way: Way,
    area: Option<Area>,
    random: impl FnMut() -> f64,
) -> Option<[f64; 2]> {
    if way != Way::Floor {
        return target(body, work, way, area, 0.0, random);
    }
    let flat = [body[0], work[1], body[2], 0.0];
    let sides = area.map(|area| Area {
        top: 0.0,
        bottom: 1.0,
        ..area
    });
    target(flat, work, way, sides, 0.0, random).map(|[x, _]| [x, body[1]])
}

/// A place for the window, `[x, y, width, height]`, inside `work` and the roam area as the
/// original picks it, or `None` when there is none far enough. `random` gives
/// numbers from 0 to 1, without 1. A window outside the area is brought back.
pub fn roam_target(
    window: [f64; 4],
    work: [f64; 4],
    way: Way,
    area: Option<Area>,
    random: impl FnMut() -> f64,
) -> Option<[f64; 2]> {
    target(window, work, way, area, MARGIN, random)
}

fn target(
    window: [f64; 4],
    work: [f64; 4],
    way: Way,
    area: Option<Area>,
    margin: f64,
    mut random: impl FnMut() -> f64,
) -> Option<[f64; 2]> {
    let finite = |n: &f64| n.is_finite();
    if !window.iter().chain(&work).all(finite) {
        return None;
    }
    let [x, y, ..] = window;
    let Limits {
        x: [x_min, x_max],
        y: [y_min, y_max],
        altered,
        inside,
    } = limits(window, work, margin, area);
    let start_inside = inside[0] && inside[1];
    let shortest = if !start_inside {
        1.0
    } else if altered[0] || altered[1] {
        let ranges = (x_max - x_min).max(0.0) + (y_max - y_min).max(0.0);
        SHORTEST.min(js_round(ranges / 4.0).max(24.0))
    } else {
        SHORTEST
    };

    if way != Way::Free {
        // One coordinate stays exactly as it is, so the walk must fix the other.
        let along = |axis: usize, recovers: bool, random: &mut dyn FnMut() -> f64| {
            let (from, [low, high]) = [(x, [x_min, x_max]), (y, [y_min, y_max])][axis];
            let range = high - low;
            if range < 0.0 {
                return None;
            }
            let shortest = if recovers {
                1.0
            } else if altered[axis] {
                SHORTEST.min(js_round(range / 2.0).max(24.0))
            } else {
                SHORTEST
            };
            let place = |to: f64| if axis == 0 { [to, y] } else { [x, to] };
            if range > 0.0 {
                for _ in 0..ATTEMPTS {
                    let to = low + (random() * range).floor();
                    if (to - from).abs() >= shortest {
                        return Some(place(to));
                    }
                }
            }
            let far = if (low - from).abs() >= (high - from).abs() {
                low
            } else {
                high
            };
            ((far - from).abs() >= shortest).then(|| place(far))
        };
        return match (way, inside) {
            // Only x can be brought back into the area.
            (Way::Floor, [_, false]) => None,
            (Way::Floor, [x_inside, _]) => along(0, !x_inside, &mut random),
            // Both outside: x now, y on the next walk.
            (_, [false, _]) => along(0, true, &mut random),
            (_, [_, false]) => along(1, true, &mut random),
            _ => {
                let first = usize::from(random() >= 0.5);
                along(first, false, &mut random).or_else(|| along(1 - first, false, &mut random))
            }
        };
    }
    let mut between = |low: f64, high: f64| low + (random() * (high - low)).floor();

    let empty = if area.is_some() {
        x_max < x_min || y_max < y_min
    } else {
        x_max <= x_min || y_max <= y_min
    };
    if empty {
        return None;
    }
    let distance = |[tx, ty]: [f64; 2]| (tx - x).hypot(ty - y);
    for _ in 0..ATTEMPTS {
        let to = [between(x_min, x_max), between(y_min, y_max)];
        if distance(to) >= shortest {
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
    (distance(far) >= shortest).then_some(far)
}
