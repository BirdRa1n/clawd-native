//! A throw that goes on into the next display, as the system arranges them. Ours: the original
//! bounces off every side of the display the throw began on.
//!
//! A side is open where another display touches it and the body would arrive between that
//! display's top and floor. The top is open when the throw is fast enough to clear the floor
//! above. A floor is open only to a throw aimed down, once: everything else lands on it.

use crate::gravity::{Motion, Wall, Walls, advance_fall, rise};

/// Displays that touch may be this far apart, in points: their scales leave fractions.
const TOUCHING: f64 = 1.0;
/// The slowest a pet that landed between two displays goes on, in points per second.
const SLIDE_SPEED: f64 = 200.0;
/// How fast it gets up to a floor that is higher, or down from a top that is lower.
const CLIMB_SPEED: f64 = 1200.0;

/// A display for a throw: all of it, `[x, y, width, height]`, and where the window rests in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub bounds: [f64; 4],
    pub walls: Walls,
    pub floor_y: f64,
}

#[derive(Clone, Copy, Debug)]
enum Passing {
    /// Through the side, until the whole body is there.
    Side { to: usize, wall: Wall },
    /// Up or down, between these sides, which both displays have.
    Level { min_x: f64, max_x: f64, up: bool },
}

#[derive(Clone, Debug)]
pub(crate) struct Crossing {
    rooms: Vec<Room>,
    at: usize,
    /// From the window's corner to the middle of the body.
    middle: [f64; 2],
    passing: Option<Passing>,
    /// Aimed down: the next floor may be open.
    dives: bool,
}

impl Crossing {
    /// `None` when there is only one display. `body` is `[x, y, width, height]` in the window.
    pub fn new(at: [f64; 2], [vx, vy]: [f64; 2], rooms: Vec<Room>, body: [f64; 4]) -> Option<Self> {
        if rooms.len() < 2 {
            return None;
        }
        let middle = [body[0] + body[2] / 2.0, body[1] + body[3] / 2.0];
        let away = |room: &Room| {
            let [x, y, w, h] = room.bounds;
            let out = |at: f64, start: f64, size: f64| at - at.clamp(start, start + size);
            out(at[0] + middle[0], x, w).hypot(out(at[1] + middle[1], y, h))
        };
        let nearest =
            (0..rooms.len()).min_by(|&a, &b| away(&rooms[a]).total_cmp(&away(&rooms[b])))?;
        Some(Self {
            rooms,
            at: nearest,
            middle,
            passing: None,
            dives: vy > vx.abs(),
        })
    }

    pub fn room(&self) -> Room {
        self.rooms[self.at]
    }

    /// Partly on two displays.
    pub fn is_passing(&self) -> bool {
        self.passing.is_some()
    }

    /// Between two displays, one over the other, there is no floor.
    pub fn has_floor(&self) -> bool {
        !matches!(self.passing, Some(Passing::Level { .. }))
    }

    /// One step in the air, as `advance_throw`, but through the sides that are open.
    pub fn advance(&mut self, motion: Motion, elapsed_ms: f64) -> (Motion, Option<Wall>) {
        if self.passing.is_none() {
            let walls = self.room().walls;
            let (next, wall) = crate::gravity::advance_throw(motion, elapsed_ms, walls);
            let free_y = advance_fall(motion.y, motion.vy, elapsed_ms).0;
            self.passing = match wall {
                Some(wall) => self.side_opening(motion, wall),
                None if motion.vy < 0.0 && free_y < walls.min_y => self.top_opening(motion),
                None if self.dives && next.vy >= 0.0 && next.y >= self.room().floor_y => {
                    self.floor_opening(next.x)
                }
                None => None,
            };
            if self.passing.is_none() {
                return (next, wall);
            }
        }
        match self.passing {
            Some(Passing::Level { min_x, max_x, up }) => {
                let shaft = Walls {
                    min_x,
                    max_x,
                    min_y: f64::NEG_INFINITY,
                };
                let (next, wall) = crate::gravity::advance_throw(motion, elapsed_ms, shaft);
                let room = self.room();
                let there = if up {
                    next.y <= room.floor_y
                } else {
                    next.y >= room.walls.min_y
                };
                if there {
                    self.passing = None;
                }
                (next, wall)
            }
            _ => {
                let (mut y, mut vy) = advance_fall(motion.y, motion.vy, elapsed_ms);
                let x = self.pass_side(motion.x, motion.vx, elapsed_ms);
                let top = self.room().walls.min_y;
                if y < top {
                    // The top there may be lower than the pet: no jump down to it.
                    y = top.min(motion.y.min(top) + CLIMB_SPEED * elapsed_ms / 1000.0);
                    vy = vy.max(0.0);
                }
                (Motion { x, y, vy, ..motion }, None)
            }
        }
    }

    /// One step along the floor, for a pet that landed between two displays or under the floor of
    /// the next one. Returns whether it is where it can stay; without a floor under it, it falls.
    pub fn slide(&mut self, motion: Motion, elapsed_ms: f64) -> (Motion, Slide) {
        let mut next = Motion { vy: 0.0, ..motion };
        if let Some(Passing::Side { wall, .. }) = self.passing {
            let speed = motion.vx.abs().max(SLIDE_SPEED);
            next.vx = if wall == Wall::Left { -speed } else { speed };
            next.x = self.pass_side(motion.x, next.vx, elapsed_ms);
        }
        let floor = self.room().floor_y;
        next.y = floor.max(motion.y - CLIMB_SPEED * elapsed_ms / 1000.0);
        let state = if motion.y < floor {
            next.y = motion.y;
            Slide::Falls
        } else if self.passing.is_none() && next.y == floor {
            Slide::Done
        } else {
            Slide::Goes
        };
        (next, state)
    }

    /// Sideways while passing: into the next room with the middle of the body, and done when all
    /// of it is there.
    fn pass_side(&mut self, x: f64, vx: f64, elapsed_ms: f64) -> f64 {
        let x = x + vx * elapsed_ms.max(0.0) / 1000.0;
        let Some(Passing::Side { to, wall }) = self.passing else {
            return x;
        };
        let [left, _, width, _] = self.rooms[to].bounds;
        let middle = x + self.middle[0];
        let Walls { min_x, max_x, .. } = self.rooms[to].walls;
        let (entered, whole) = match wall {
            Wall::Right => (middle >= left, x >= min_x),
            Wall::Left => (middle <= left + width, x <= max_x),
        };
        if entered || whole {
            self.at = to;
        }
        if whole {
            self.passing = None;
        }
        x
    }

    /// The display beyond this wall, if the body arrives between its top and its floor.
    fn side_opening(&self, motion: Motion, wall: Wall) -> Option<Passing> {
        let here = self.room();
        let [x, _, w, _] = here.bounds;
        let seam = if wall == Wall::Right { x + w } else { x };
        let far = (seam - self.middle[0] - motion.x).abs();
        let (y, _) = advance_fall(motion.y, motion.vy, far / motion.vx.abs() * 1000.0);
        let middle = y.min(here.floor_y).max(here.walls.min_y) + self.middle[1];
        let open = |room: &Room| {
            let [x, y, w, _] = room.bounds;
            let side = if wall == Wall::Right { x } else { x + w };
            let floor = room.floor_y + self.middle[1];
            (side - seam).abs() <= TOUCHING && (y..=floor.max(y)).contains(&middle)
        };
        let to = (0..self.rooms.len()).find(|&to| to != self.at && open(&self.rooms[to]))?;
        Some(Passing::Side { to, wall })
    }

    fn top_opening(&mut self, motion: Motion) -> Option<Passing> {
        let highest = motion.y - rise(motion.vy);
        let top = self.room().bounds[1];
        self.level(motion.x, true, |room| {
            (room.bounds[1] + room.bounds[3] - top).abs() <= TOUCHING && highest <= room.floor_y
        })
    }

    fn floor_opening(&mut self, x: f64) -> Option<Passing> {
        // Once: the floor below is where it was aimed.
        self.dives = false;
        let [_, y, _, h] = self.room().bounds;
        self.level(x, false, |room| {
            (room.bounds[1] - (y + h)).abs() <= TOUCHING
        })
    }

    /// Into the display above or below, where the body fits between the sides of both.
    fn level(&mut self, x: f64, up: bool, open: impl Fn(&Room) -> bool) -> Option<Passing> {
        let here = self.room().walls;
        let fits = |room: &Room| (room.walls.min_x..=room.walls.max_x).contains(&x);
        let to = (0..self.rooms.len())
            .find(|&to| to != self.at && open(&self.rooms[to]) && fits(&self.rooms[to]))?;
        self.at = to;
        let there = self.room().walls;
        Some(Passing::Level {
            min_x: here.min_x.max(there.min_x),
            max_x: here.max_x.min(there.max_x),
            up,
        })
    }
}

/// How a step along the floor went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slide {
    Goes,
    /// The floor of the next display is lower.
    Falls,
    Done,
}
