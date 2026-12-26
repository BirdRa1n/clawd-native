//! A pet let go in the air falls to the floor; a fast release throws it, spinning, off the walls
//! and the top of the display. Positions are the window's top left corner in points, y downwards,
//! and times are milliseconds.
//!
//! Follows `src/gravity.js` of clawd-on-desk. Its release rules, `advanceThrow` and the pose
//! against a wall are adapted there from VS Code's chat pet
//! (`src/vs/workbench/contrib/chat/browser/widget/chatPetWidget.ts`), under this license:
//!
//! > MIT License
//! >
//! > Copyright (c) 2015 - present Microsoft Corporation
//! >
//! > Permission is hereby granted, free of charge, to any person obtaining a copy of this software
//! > and associated documentation files (the "Software"), to deal in the Software without
//! > restriction, including without limitation the rights to use, copy, modify, merge, publish,
//! > distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the
//! > Software is furnished to do so, subject to the following conditions:
//! >
//! > The above copyright notice and this permission notice shall be included in all copies or
//! > substantial portions of the Software.
//! >
//! > THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING
//! > BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
//! > NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
//! > DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
//! > OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

use crate::crossing::{Crossing, Room, Slide};
use crate::fence::js_round;
use std::collections::VecDeque;
use std::f64::consts::FRAC_PI_2;

const GRAVITY: f64 = 2800.0;
const MAX_FALL_SPEED: f64 = 2400.0;
/// The original's frame; the turn is planned with it.
const FRAME_MS: f64 = 16.0;
/// A late frame moves the pet by at most this much time.
const MAX_FRAME_MS: f64 = 32.0;
/// Less room than this below the pet is no fall.
const MIN_DROP: f64 = 2.0;

const RELEASE_GRACE_MS: f64 = 80.0;
const MIN_THROW_SPEED: f64 = 650.0;
const THROW_MAX_MS: f64 = 4000.0;
const WALL_RESTITUTION: f64 = 0.2;
const CEILING_RESTITUTION: f64 = 0.2;
const WALL_IMPACT_MS: f64 = 48.0;
/// Degrees per second back to upright after a wall.
const SELF_RIGHTING_SPEED: f64 = 720.0;
const SPIN_UPRIGHT_TURN_MS: f64 = 1100.0;
const SPIN_SIDEWAYS_TURN_MS: f64 = 600.0;
const SPIN_MIN_TURN_MS: f64 = 450.0;
/// The share of the turn done when the pet lands.
const SPIN_DONE_AT_LANDING: f64 = 0.9;
/// Whatever happens in the air, the pet is on the floor by then.
const HARD_STOP_MS: f64 = 2.0 * THROW_MAX_MS;
const PEAK_WINDOW_MS: f64 = 120.0;
const PEAK_SPAN_MS: f64 = 30.0;
const SOFT_MAX_SPEED: f64 = 3200.0;
const SAMPLE_LIMIT: usize = 16;

/// The landing squash, 0 to 1: none up to a drop of about 40 points, full from about 500.
fn landing_intensity(speed: f64) -> f64 {
    let min = (2.0 * GRAVITY * 40.0).sqrt();
    let full = (2.0 * GRAVITY * 500.0).sqrt();
    let k = (speed - min) / (full - min);
    js_round(k.clamp(0.0, 1.0) * 100.0) / 100.0
}

/// Position and speed, in points and points per second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
}

/// Where the window rests against each side of the display, and at the top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walls {
    pub min_x: f64,
    pub max_x: f64,
    pub min_y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wall {
    Left,
    Right,
}

/// Falls for that long: speeds up to the fastest fall, then keeps it. The speed at any height
/// is the one a free fall from rest would have there.
pub(crate) fn advance_fall(y: f64, vy: f64, elapsed_ms: f64) -> (f64, f64) {
    let duration = elapsed_ms.max(0.0) / 1000.0;
    let accelerating = duration.min(((MAX_FALL_SPEED - vy) / GRAVITY).max(0.0));
    let next = (vy + GRAVITY * accelerating).min(MAX_FALL_SPEED);
    let y = y + (vy + next) / 2.0 * accelerating + MAX_FALL_SPEED * (duration - accelerating);
    (y, next)
}

/// How far up this speed goes, when it goes up.
pub(crate) fn rise(vy: f64) -> f64 {
    let up = (-vy).max(0.0);
    up * up / (2.0 * GRAVITY)
}

/// One step in the air: steady sideways, falling down. A side wall ends the step there and is
/// reported; the top sends the pet down at a fifth of its speed.
pub fn advance_throw(motion: Motion, elapsed_ms: f64, walls: Walls) -> (Motion, Option<Wall>) {
    let has_range = walls.max_x > walls.min_x;
    let start_x = motion.x.min(walls.min_x.max(walls.max_x)).max(walls.min_x);
    let projected = start_x + motion.vx * elapsed_ms.max(0.0) / 1000.0;
    let mut wall = None;
    let mut motion_ms = elapsed_ms.max(0.0);
    let mut x = if has_range { projected } else { walls.min_x };
    if has_range && projected < walls.min_x {
        wall = Some(Wall::Left);
        motion_ms *= (walls.min_x - start_x) / (projected - start_x);
        x = walls.min_x;
    } else if has_range && projected > walls.max_x {
        wall = Some(Wall::Right);
        motion_ms *= (walls.max_x - start_x) / (projected - start_x);
        x = walls.max_x;
    }
    let (mut y, mut vy) = advance_fall(motion.y, motion.vy, motion_ms);
    if y < walls.min_y {
        y = walls.min_y;
        vy = vy.abs() * CEILING_RESTITUTION;
    }
    let vx = if has_range { motion.vx } else { 0.0 };
    (Motion { x, y, vx, vy }, wall)
}

/// The cursor's speed at the release, from `[x, y, time]` samples: the fastest stretch of at
/// least 30 ms in the last 120 ms. `None` when the cursor rested for more than 80 ms first.
pub fn measure_release_velocity(samples: &[[f64; 3]], release_ms: f64) -> Option<[f64; 2]> {
    let [.., latest] = samples else { return None };
    if samples.len() < 2 || release_ms - latest[2] > RELEASE_GRACE_MS {
        return None;
    }
    let mut best: Option<([f64; 2], f64)> = None;
    for i in (1..samples.len()).rev() {
        let end = samples[i];
        if latest[2] - end[2] > PEAK_WINDOW_MS {
            break;
        }
        let mut j = i - 1;
        while j > 0 && end[2] - samples[j][2] < PEAK_SPAN_MS {
            j -= 1;
        }
        let begin = samples[j];
        let elapsed = (end[2] - begin[2]).max(16.0);
        let x = (end[0] - begin[0]) / elapsed * 1000.0;
        let y = (end[1] - begin[1]) / elapsed * 1000.0;
        let speed = x.hypot(y);
        if best.is_none_or(|(_, fastest)| speed > fastest) {
            best = Some(([x, y], speed));
        }
    }
    best.map(|(velocity, _)| velocity)
}

/// The throw, in the direction of the gesture: none under 650 points per second; faster ones
/// are squeezed under 3200.
pub fn throw_velocity(samples: &[[f64; 3]], release_ms: f64) -> Option<[f64; 2]> {
    let [x, y] = measure_release_velocity(samples, release_ms)?;
    let measured = x.hypot(y);
    if measured < MIN_THROW_SPEED {
        return None;
    }
    let scale = SOFT_MAX_SPEED * (measured / SOFT_MAX_SPEED).tanh() / measured;
    Some([x * scale, y * scale])
}

/// How long the one turn takes: 1.1 s straight up or down, 0.6 s sideways.
pub fn spin_turn_ms([x, y]: [f64; 2]) -> f64 {
    let speed = x.hypot(y);
    let sideways = if speed > 0.0 { x.abs() / speed } else { 0.0 };
    SPIN_UPRIGHT_TURN_MS - (SPIN_UPRIGHT_TURN_MS - SPIN_SIDEWAYS_TURN_MS) * sideways
}

/// The turn in degrees at progress 0 to 1, fastest at the start. `direction` is 1 for
/// clockwise, -1 for the other way.
pub fn spin_rotation(direction: f64, progress: f64) -> f64 {
    direction * 360.0 * (progress.clamp(0.0, 1.0) * FRAC_PI_2).sin()
}

/// The cursor during a drag, to measure a throw.
#[derive(Clone, Debug, Default)]
pub struct DragSamples(VecDeque<[f64; 3]>);

impl DragSamples {
    /// Keeps the last 16.
    pub fn record(&mut self, [x, y]: [f64; 2], now_ms: f64) {
        self.0.push_back([x, y, now_ms]);
        if self.0.len() > SAMPLE_LIMIT {
            self.0.pop_front();
        }
    }

    /// The throw, if the button was let go of fast enough. `cursor` is where the button was let
    /// go of; it counts while the hand was still moving.
    pub fn release(self, [x, y]: [f64; 2], now_ms: f64) -> Option<[f64; 2]> {
        let mut samples = Vec::from(self.0);
        if samples
            .last()
            .is_some_and(|last| now_ms - last[2] <= RELEASE_GRACE_MS)
        {
            samples.push([x, y, now_ms]);
        }
        throw_velocity(&samples, now_ms)
    }
}

/// What a frame of the fall does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FallStep {
    /// Against a wall; nothing moves.
    Hold,
    /// The window goes there, in whole points. The drawing turns to `rotation` degrees when it
    /// changed, to a tenth of a degree.
    Move { at: [f64; 2], rotation: Option<f64> },
    /// On the floor, with the strength of the squash, 0 to 1. The fall is over.
    Landed {
        at: [f64; 2],
        rotation: Option<f64>,
        intensity: f64,
    },
}

#[derive(Clone, Copy, Debug)]
struct Turn {
    direction: f64,
    turn_ms: f64,
}

/// One fall or throw, moved frame by frame.
#[derive(Clone, Debug)]
pub struct Fall {
    motion: Motion,
    /// Only for a throw.
    walls: Option<Walls>,
    floor_y: f64,
    started_ms: f64,
    last_ms: f64,
    wall_until: Option<f64>,
    spin: Option<Turn>,
    righting: bool,
    rotation: f64,
    shown: f64,
    over: bool,
    wall_hits: u32,
    /// For a throw that may go on into other displays. `walls` and `floor_y` are then those of
    /// the display it is on.
    crossing: Option<Crossing>,
    /// It landed between two displays, with this strength, and goes on along the floor.
    sliding: Option<f64>,
}

impl Fall {
    /// Straight down to `floor_y`; `None` with less than 2 points to fall.
    pub fn drop(at: [f64; 2], floor_y: f64, now_ms: f64) -> Option<Self> {
        Self::new(at, [0.0; 2], floor_y, None, Default::default(), now_ms)
    }

    /// With the speed of the release. Without `walls`, or without speed, it is a drop.
    pub fn throw(
        at: [f64; 2],
        velocity: [f64; 2],
        floor_y: f64,
        walls: Option<Walls>,
        now_ms: f64,
    ) -> Option<Self> {
        let wants = velocity != [0.0; 2];
        let walls = walls.filter(|_| wants);
        Self::new(at, velocity, floor_y, walls, Default::default(), now_ms)
    }

    /// A throw that goes on into the displays beside, above and below, where they touch. `body`
    /// is `[x, y, width, height]` in the window. With one display it is a plain throw.
    pub fn throw_across(
        at: [f64; 2],
        velocity: [f64; 2],
        rooms: Vec<Room>,
        body: [f64; 4],
        now_ms: f64,
    ) -> Option<Self> {
        // The one it is on replaces the first, when there are more.
        let Room { walls, floor_y, .. } = *rooms.first()?;
        let walls = (velocity != [0.0; 2]).then_some(walls);
        Self::new(at, velocity, floor_y, walls, (rooms, body), now_ms)
    }

    fn enter_room(&mut self) {
        if let Some(crossing) = &self.crossing {
            let room = crossing.room();
            self.walls = Some(room.walls);
            self.floor_y = room.floor_y;
        }
    }

    fn new(
        [x, y]: [f64; 2],
        velocity: [f64; 2],
        floor_y: f64,
        walls: Option<Walls>,
        (rooms, body): (Vec<Room>, [f64; 4]),
        now_ms: f64,
    ) -> Option<Self> {
        if walls.is_none() && floor_y - y < MIN_DROP {
            return None;
        }
        let [vx, vy] = if walls.is_some() { velocity } else { [0.0; 2] };
        let mut fall = Self {
            motion: Motion { x, y, vx, vy },
            walls,
            floor_y,
            started_ms: now_ms,
            last_ms: now_ms,
            wall_until: None,
            spin: None,
            righting: false,
            rotation: 0.0,
            shown: 0.0,
            over: false,
            wall_hits: 0,
            crossing: None,
            sliding: None,
        };
        if walls.is_some() {
            fall.crossing = Crossing::new([x, y], velocity, rooms, body);
            fall.enter_room();
            let turn_ms =
                spin_turn_ms(velocity).min(fall.predict_flight_ms() / SPIN_DONE_AT_LANDING);
            fall.spin = (turn_ms >= SPIN_MIN_TURN_MS).then_some(Turn {
                direction: if vx < 0.0 { -1.0 } else { 1.0 },
                turn_ms,
            });
        }
        Some(fall)
    }

    /// Coming down onto the floor; a throw on its way up passes it.
    fn lands(&self, next: &Motion) -> bool {
        let floor = self.crossing.as_ref().is_none_or(Crossing::has_floor);
        floor && next.vy >= 0.0 && next.y >= self.floor_y
    }

    /// Time in the air, in whole frames, without the stops at the walls.
    fn predict_flight_ms(&self) -> f64 {
        let Some(walls) = self.walls else { return 0.0 };
        if self.crossing.is_some() {
            let mut flight = self.clone();
            let mut ms = FRAME_MS;
            while ms < HARD_STOP_MS {
                flight.step(self.started_ms + ms);
                if flight.over || flight.sliding.is_some() {
                    return ms;
                }
                ms += FRAME_MS;
            }
            return HARD_STOP_MS;
        }
        let mut motion = self.motion;
        let mut ms = FRAME_MS;
        while ms < HARD_STOP_MS {
            let (next, wall) = advance_throw(motion, FRAME_MS, walls);
            if self.lands(&next) {
                return ms;
            }
            motion = next;
            if wall.is_some() {
                motion.vx = -motion.vx * WALL_RESTITUTION;
            }
            ms += FRAME_MS;
        }
        HARD_STOP_MS
    }

    /// The rotation to show, when it changed.
    fn show(&mut self, degrees: f64) -> Option<f64> {
        let rounded = js_round(degrees * 10.0) / 10.0;
        (rounded != self.shown).then(|| {
            self.shown = rounded;
            rounded
        })
    }

    /// How many times it hit the side of the display.
    pub fn wall_hits(&self) -> u32 {
        self.wall_hits
    }

    pub fn is_over(&self) -> bool {
        self.over
    }

    /// Ends it where it is, as when a drag catches the pet. Upright again, if it was turned.
    pub fn stop(&mut self) -> Option<f64> {
        if std::mem::replace(&mut self.over, true) {
            return None;
        }
        self.show(0.0)
    }

    pub fn step(&mut self, now_ms: f64) -> FallStep {
        if self.over {
            return FallStep::Hold;
        }
        let flying = now_ms - self.started_ms;
        if self.walls.is_some() {
            // Against a wall: still for a moment, then back at a fifth of the speed.
            if let Some(until) = self.wall_until {
                if now_ms < until {
                    return FallStep::Hold;
                }
                self.wall_until = None;
                self.last_ms = now_ms;
                self.motion.vx = -self.motion.vx * WALL_RESTITUTION;
            }
            // After 4 s it stops drifting and drops.
            let passing = self.crossing.as_ref().is_some_and(Crossing::is_passing);
            if flying >= THROW_MAX_MS && self.motion.vx != 0.0 && !passing {
                self.motion.vx = 0.0;
                self.motion.vy = self.motion.vy.max(0.0);
            }
        }
        let elapsed = (now_ms - self.last_ms).clamp(0.0, MAX_FRAME_MS);
        self.last_ms = now_ms;
        let previous_y = self.motion.y;
        if let Some(step) = self.slide(flying, elapsed) {
            return step;
        }
        let stepped = (self.crossing.as_mut()).map(|it| it.advance(self.motion, elapsed));
        self.enter_room();
        let (next, wall) = match (stepped, self.walls) {
            (Some(stepped), _) => stepped,
            (None, Some(walls)) => advance_throw(self.motion, elapsed, walls),
            (None, None) => {
                let (y, vy) = advance_fall(self.motion.y, self.motion.vy, elapsed);
                let next = Motion {
                    y,
                    vy,
                    vx: 0.0,
                    ..self.motion
                };
                (next, None)
            }
        };
        if self.lands(&next) || (self.walls.is_some() && flying >= HARD_STOP_MS) {
            // The speed when touching the floor, not at the end of the frame.
            let vy = self.motion.vy;
            let impact = (vy * vy + 2.0 * GRAVITY * (self.floor_y - previous_y))
                .max(0.0)
                .sqrt()
                .min(MAX_FALL_SPEED);
            let intensity = landing_intensity(impact);
            let halfway = self.crossing.as_ref().is_some_and(|crossing| {
                crossing.is_passing() || previous_y >= self.floor_y + MIN_DROP
            });
            if halfway && flying < HARD_STOP_MS {
                // Not fully on a display yet, or below the floor of the next one.
                self.sliding = Some(intensity);
                self.spin = None;
                self.rotation = (self.rotation + 180.0).rem_euclid(360.0) - 180.0;
                self.righting = self.rotation != 0.0;
                self.motion = Motion {
                    y: previous_y.max(self.floor_y),
                    vy: 0.0,
                    ..next
                };
                return self.moved();
            }
            return self.land(next.x, intensity);
        }
        self.motion = next;
        if let Some(wall) = wall {
            // It hits the wall facing it, then turns upright while it falls.
            self.spin = None;
            self.righting = true;
            self.rotation = if wall == Wall::Left { -90.0 } else { 90.0 };
            self.wall_until = Some(now_ms + WALL_IMPACT_MS);
            self.wall_hits += 1;
        } else if let Some(spin) = self.spin {
            let progress = flying / spin.turn_ms;
            self.rotation = if progress >= 1.0 {
                0.0
            } else {
                spin_rotation(spin.direction, progress)
            };
            if progress >= 1.0 {
                self.spin = None;
            }
        } else {
            self.right(elapsed);
        }
        self.moved()
    }

    /// Along the floor, after landing between two displays. `None` when it is in the air.
    fn slide(&mut self, flying: f64, elapsed: f64) -> Option<FallStep> {
        let intensity = self.sliding?;
        let crossing = self.crossing.as_mut()?;
        let (next, state) = crossing.slide(self.motion, elapsed);
        self.motion = next;
        self.enter_room();
        if state == Slide::Done || flying >= HARD_STOP_MS {
            return Some(self.land(next.x, intensity));
        }
        if state == Slide::Falls {
            self.sliding = None;
        }
        self.right(elapsed);
        Some(self.moved())
    }

    /// On the floor of the display it is on, and over.
    fn land(&mut self, x: f64, intensity: f64) -> FallStep {
        self.over = true;
        let x = match (&self.crossing, self.walls) {
            // Fully on it, also when the time ran out between two.
            (Some(_), Some(walls)) => x.min(walls.max_x).max(walls.min_x),
            _ => x,
        };
        FallStep::Landed {
            at: [js_round(x), js_round(self.floor_y)],
            rotation: self.show(0.0),
            intensity,
        }
    }

    /// Back to upright, bit by bit.
    fn right(&mut self, elapsed: f64) {
        if !self.righting {
            return;
        }
        let correction = SELF_RIGHTING_SPEED * elapsed / 1000.0;
        self.rotation = if self.rotation.abs() <= correction {
            0.0
        } else {
            self.rotation - self.rotation.signum() * correction
        };
        self.righting = self.rotation != 0.0;
    }

    fn moved(&mut self) -> FallStep {
        let rotation = self.show(self.rotation);
        FallStep::Move {
            at: [js_round(self.motion.x), js_round(self.motion.y)],
            rotation,
        }
    }
}
