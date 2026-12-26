//! The second tantrum, scene by scene: it takes the cursor in its hand, conjures a car with a
//! wand, shuts the cursor in the boot, gets in and drives into the side of the display. The car
//! goes to pieces and the pet flies out dizzy. Numbers only.

use super::moves::{Effect, Face};
use platform::Rect;
use std::f64::consts::{PI, TAU};
use std::time::Duration;

/// When each scene begins, in milliseconds.
const GRABS: f64 = 200.0;
const WAND: f64 = 700.0;
/// `poof.svg` plays once from here.
const POOF: f64 = 1_600.0;
const STOWS: f64 = 2_200.0;
const SHUTS: f64 = 2_950.0;
const BOARDS: f64 = 3_150.0;
const REVS: f64 = 3_750.0;
const DRIVES: f64 = 4_450.0;
/// `crash.svg` plays once from here.
const CRASHES: f64 = 5_550.0;
const LANDS: f64 = 6_350.0;
const RESTS: f64 = 6_700.0;
const ENDS: f64 = 8_500.0;
/// One round of `bang.svg`.
const BANG: f64 = 600.0;

pub(super) const LASTS: Duration = Duration::from_millis(ENDS as u64);

/// One unit of the drawings, as a share of the pet's side.
const UNIT: f64 = 0.015;
/// Places in `car.svg`, which looks to the right, in its units.
const CAR: [f64; 2] = [80.0, 36.0];
const TAIL: f64 = 16.0;
const NOSE: f64 = 76.0;
const SEAT: f64 = 47.0;
/// How far over the floor the feet are on the seat, and the cursor in the boot.
const SEAT_UP: f64 = 14.0;
const BOOT: [f64; 2] = [23.0, 25.0];
const WAND_SIZE: [f64; 2] = [24.0, 24.0];
const POOF_SIZE: [f64; 2] = [90.0, 50.0];
/// The side of the display is its right edge.
const CRASH_SIZE: [f64; 2] = [120.0, 70.0];

/// Where it happens, as it was when it began.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stage {
    body: Rect,
    unit: f64,
    side: f64,
    work: Rect,
    /// 1 to the right, -1 to the left.
    way: f64,
}

/// A moment of it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Shot {
    /// The pet, from where it began.
    pub offset: [f64; 2],
    /// Clockwise, in degrees.
    pub turn: f64,
    pub face: Face,
    pub cursor: Option<[f64; 2]>,
    /// From the back to the front.
    pub effects: Vec<(Effect, Rect)>,
}

/// From 0 to 1 between these two moments.
fn share(now: f64, from: f64, to: f64) -> f64 {
    ((now - from) / (to - from)).clamp(0.0, 1.0)
}

fn between(from: f64, to: f64, share: f64) -> f64 {
    from + (to - from) * share
}

/// Up and down again, 0 to 1 and back.
fn arc(share: f64) -> f64 {
    4.0 * share * (1.0 - share)
}

impl Stage {
    /// `side` is the pet's. It drives to the side of the display that is farther.
    pub fn new(body: Rect, side: f64, work: Rect) -> Self {
        let middle = body.x + body.w / 2.0;
        let to_right = work.x + work.w - middle >= middle - work.x;
        Self {
            body,
            unit: side * UNIT,
            side,
            work,
            way: if to_right { 1.0 } else { -1.0 },
        }
    }

    pub fn is_mirrored(&self) -> bool {
        self.way < 0.0
    }

    /// Distances ahead are from the middle of the pet as it began, towards the crash.
    fn wall(&self) -> f64 {
        let middle = self.body.x + self.body.w / 2.0;
        if self.way > 0.0 {
            self.work.x + self.work.w - middle
        } else {
            middle - self.work.x
        }
    }

    /// Where the left edge of the car's drawing is, before the mirror, when it is parked.
    fn parked(&self) -> f64 {
        self.body.w / 2.0 + (4.0 - TAIL) * self.unit
    }

    fn crashed(&self) -> f64 {
        (self.wall() - NOSE * self.unit).max(self.parked())
    }

    fn car(&self, now: f64) -> f64 {
        between(
            self.parked(),
            self.crashed(),
            share(now, DRIVES, CRASHES).powf(2.2),
        )
    }

    /// On screen, for a place this far ahead and this far over the floor.
    fn point(&self, ahead: f64, up: f64) -> [f64; 2] {
        let middle = self.body.x + self.body.w / 2.0;
        [middle + self.way * ahead, self.body.y + self.body.h - up]
    }

    /// A drawing of this many units whose rear edge is this far ahead, `up` over the floor.
    fn drawing(&self, size: [f64; 2], ahead: f64, up: f64) -> Rect {
        let [w, h] = size.map(|n| n * self.unit);
        let [x, bottom] = self.point(ahead, up);
        Rect {
            x: if self.way > 0.0 { x } else { x - w },
            y: bottom - h,
            w,
            h,
        }
    }

    /// The pet: how far ahead, how far over the floor, and how far it has turned.
    fn pet(&self, now: f64) -> (f64, f64, f64) {
        let unit = self.unit;
        let seat = |car: f64| car + SEAT * unit;
        if now < WAND {
            // Snatches it from the air.
            return (0.0, arc(share(now, 0.0, WAND * 0.7)) * 8.0 * unit, 0.0);
        }
        if now < STOWS {
            return (0.0, 0.0, 0.0);
        }
        if now < BOARDS {
            return (0.0, arc(share(now, STOWS, SHUTS)) * 5.0 * unit, 0.0);
        }
        if now < REVS {
            let on = share(now, BOARDS, REVS);
            let up = between(0.0, SEAT_UP, on) + arc(on) * 22.0;
            return (seat(self.parked()) * on, up * unit, 0.0);
        }
        if now < CRASHES {
            return (
                seat(self.car(now)),
                (SEAT_UP + self.shakes(now)) * unit,
                0.0,
            );
        }
        let flight = share(now, CRASHES, LANDS);
        let roll = share(now, LANDS, RESTS);
        let back = 75.0 * flight + 9.0 * roll;
        let up = SEAT_UP * (1.0 - flight) + arc(flight) * 42.0 + arc(roll) * 8.0;
        let turn = if flight < 1.0 { -360.0 * flight } else { 0.0 };
        (
            seat(self.crashed()) - back * unit,
            up * unit,
            turn * self.way,
        )
    }

    /// The engine, in units.
    fn shakes(&self, now: f64) -> f64 {
        0.5 + 0.5 * (TAU * (now - REVS) / 90.0).sin()
    }

    fn cursor(&self, now: f64) -> Option<[f64; 2]> {
        let unit = self.unit;
        if !(GRABS..CRASHES).contains(&now) {
            return None;
        }
        // In the hand behind it: the wand is in the other.
        let (ahead, up, _) = self.pet(now);
        let hand = [ahead - self.body.w / 2.0, up + self.body.h * 0.45];
        let boot = [self.car(now) + BOOT[0] * unit, BOOT[1] * unit];
        let on = share(now, STOWS, SHUTS);
        let on = 0.5 - 0.5 * (PI * on).cos();
        let over_head = arc(on) * 30.0 * unit;
        Some(self.point(
            between(hand[0], boot[0], on),
            between(hand[1], boot[1], on) + over_head,
        ))
    }

    fn effects(&self, now: f64) -> Vec<(Effect, Rect)> {
        let unit = self.unit;
        let car = |which, up: f64| (which, self.drawing(CAR, self.car(now), up * unit));
        let wand = || {
            let hand = self.body.w / 2.0 - 9.0 * unit;
            (Effect::Wand, self.drawing(WAND_SIZE, hand, 5.0 * unit))
        };
        if now < WAND {
            let [dx, dy] = self.offset(now);
            let body = Rect {
                x: self.body.x + dx,
                y: self.body.y + dy,
                ..self.body
            };
            let floor = self.body.y + self.body.h;
            let words =
                super::moves::effect_place(Effect::Swearing, body, self.side, floor, self.work);
            vec![(Effect::Swearing, words)]
        } else if now < POOF {
            vec![wand()]
        } else if now < STOWS {
            let ahead = self.parked() + (CAR[0] - POOF_SIZE[0]) / 2.0 * unit;
            let poof = self.drawing(POOF_SIZE, ahead, 0.0);
            vec![car(Effect::CarOpen, 0.0), wand(), (Effect::Poof, poof)]
        } else if now < SHUTS {
            vec![car(Effect::CarOpen, 0.0)]
        } else if now < REVS {
            vec![car(Effect::CarShut, 0.0)]
        } else if now < CRASHES {
            vec![car(Effect::CarRuns, self.shakes(now))]
        } else {
            let nose = self.crashed() + NOSE * unit;
            let ahead = nose - CRASH_SIZE[0] * unit;
            let mut all = vec![(Effect::Crash, self.drawing(CRASH_SIZE, ahead, 0.0))];
            if now < CRASHES + BANG {
                let size = [60.0; 2];
                all.push((
                    Effect::Bang,
                    self.drawing(size, nose - 45.0 * unit, -12.0 * unit),
                ));
            }
            all
        }
    }

    fn offset(&self, now: f64) -> [f64; 2] {
        let (ahead, up, _) = self.pet(now);
        // Never over the top of the display.
        let top = (self.work.y - self.body.y).min(0.0);
        [self.way * ahead, (-up).max(top)]
    }

    pub fn shot(&self, elapsed: Duration) -> Shot {
        let now = (elapsed.as_secs_f64() * 1000.0).min(ENDS);
        Shot {
            offset: self.offset(now),
            turn: self.pet(now).2,
            face: if now < CRASHES {
                Face::Grumpy
            } else {
                Face::Dizzy
            },
            cursor: self.cursor(now),
            effects: self.effects(now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Rect = Rect {
        x: 0.0,
        y: 25.0,
        w: 1440.0,
        h: 800.0,
    };

    /// At the right, at the left and in the middle of the display, on its floor and at its top.
    fn stages() -> impl Iterator<Item = Stage> {
        let places = [(1350.0, 750.0), (0.0, 750.0), (600.0, 750.0), (600.0, 25.0)];
        places.into_iter().map(|(x, y)| {
            let body = Rect {
                x,
                y,
                w: 85.0,
                h: 73.0,
            };
            Stage::new(body, 259.0, WORK)
        })
    }

    fn moments() -> impl Iterator<Item = Duration> {
        (0..=ENDS as u64 + 40).step_by(4).map(Duration::from_millis)
    }

    #[test]
    fn the_pet_stays_on_the_display_and_never_jumps() {
        for stage in stages() {
            let places: Vec<_> = moments().map(|at| stage.shot(at).offset).collect();
            assert_eq!(places[0], [0.0; 2]);
            for [dx, dy] in &places {
                let [x, y] = [stage.body.x + dx, stage.body.y + dy];
                assert!((0.0..=1440.0 - 85.0).contains(&x), "{x}");
                assert!((25.0..=stage.body.y + 1e-9).contains(&y), "{y}");
            }
            for two in places.windows(2) {
                let step = (two[1][0] - two[0][0]).hypot(two[1][1] - two[0][1]);
                assert!(step < 14.0, "{step}");
            }
            // On its feet, on the floor it left.
            let last = stage.shot(LASTS);
            assert!(last.offset[1].abs() < 1e-9 && last.turn == 0.0);
        }
    }

    #[test]
    fn it_drives_to_the_farther_side_and_hits_it() {
        for stage in stages() {
            let right = stage.body.x < 700.0;
            assert_eq!(stage.is_mirrored(), !right);
            let hit = stage.shot(Duration::from_millis(CRASHES as u64 - 1));
            let (which, car) = hit.effects[0];
            assert_eq!(which, Effect::CarRuns);
            let past_nose = (CAR[0] - NOSE) * stage.unit;
            let nose = if right {
                car.x + car.w - past_nose
            } else {
                car.x + past_nose
            };
            let wall = if right { 1440.0 } else { 0.0 };
            assert!((nose - wall).abs() < 4.0, "{nose}");
            // The pieces begin where the car was.
            let crash = stage.shot(Duration::from_millis(CRASHES as u64));
            assert_eq!(crash.effects[0].0, Effect::Crash);
            assert_eq!(crash.face, Face::Dizzy);
        }
    }

    #[test]
    fn the_cursor_goes_from_the_hand_into_the_boot_and_is_let_go_at_the_crash() {
        for stage in stages() {
            let at = |ms: f64| stage.shot(Duration::from_millis(ms as u64));
            let taken: Vec<_> = moments().filter_map(|at| stage.shot(at).cursor).collect();
            assert!((5_000..=6_000).contains(&(taken.len() * 4)));
            for two in taken.windows(2) {
                let step = (two[1][0] - two[0][0]).hypot(two[1][1] - two[0][1]);
                assert!(step < 14.0, "{step}");
            }
            assert_eq!(at(CRASHES).cursor, None);
            // In the car while it runs: at the same place of it.
            let inside = |ms| {
                let shot = at(ms);
                shot.cursor.unwrap()[0] - shot.effects[0].1.x
            };
            assert!((inside(REVS) - inside(CRASHES - 5.0)).abs() < 0.01);
        }
    }

    #[test]
    fn each_scene_shows_its_drawings() {
        use Effect::*;
        let stage = stages().next().unwrap();
        for (at, want) in [
            (0.0, vec![Swearing]),
            (WAND, vec![Wand]),
            (POOF, vec![CarOpen, Wand, Poof]),
            (STOWS, vec![CarOpen]),
            (SHUTS, vec![CarShut]),
            (BOARDS, vec![CarShut]),
            (REVS, vec![CarRuns]),
            (CRASHES, vec![Crash, Bang]),
            (RESTS, vec![Crash]),
        ] {
            let shot = stage.shot(Duration::from_millis(at as u64));
            let seen: Vec<_> = shot.effects.iter().map(|(which, _)| *which).collect();
            assert_eq!(seen, want, "{at}");
        }
    }
}
