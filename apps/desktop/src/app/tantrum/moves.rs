//! What each part of a tantrum shows, and where the pet is meanwhile. Numbers only.

use clawd_core::Outburst;
use platform::Rect;
use std::f64::consts::{PI, TAU};
use std::time::Duration;

const STEAL: Duration = Duration::from_millis(4_000);
/// Times it runs to both sides and back with the cursor.
const RUNS: f64 = 6.0;
/// As long as one round of `dust.svg`.
const HOP: Duration = Duration::from_millis(450);
const HOPS: u32 = 6;
const TREMBLES: Duration = Duration::from_millis(1_000);
/// As long as one round of `bang.svg`.
const BANG: Duration = Duration::from_millis(600);
const BOUNCES: Duration = Duration::from_millis(3_000);
const DIZZY: Duration = Duration::from_millis(1_500);

/// What the pet is doing about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Warning,
    Stomp,
    /// Told in `car.rs`.
    Drive,
    Steal,
    Explode,
    /// After the worst: it wants to be left alone.
    Sulk,
}

impl From<Outburst> for Part {
    fn from(outburst: Outburst) -> Self {
        match outburst {
            Outburst::Warning => Self::Warning,
            Outburst::Stomp => Self::Stomp,
            Outburst::Drive => Self::Drive,
            Outburst::Steal => Self::Steal,
            Outburst::Explode => Self::Explode,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Face {
    Grumpy,
    Dizzy,
}

/// A drawing of `assets/effects` that goes with the pet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Effect {
    Swearing,
    Steam,
    Dust,
    Bang,
    Cloud,
    Wand,
    Poof,
    CarOpen,
    CarShut,
    CarRuns,
    Crash,
}

impl Effect {
    /// The name of its drawing.
    pub fn file(self) -> &'static str {
        match self {
            Self::Swearing => "swearing.svg",
            Self::Steam => "steam.svg",
            Self::Dust => "dust.svg",
            Self::Bang => "bang.svg",
            Self::Cloud => "cloud.svg",
            Self::Wand => "wand.svg",
            Self::Poof => "poof.svg",
            Self::CarOpen => "car-open.svg",
            Self::CarShut => "car-shut.svg",
            Self::CarRuns => "car-runs.svg",
            Self::Crash => "crash.svg",
        }
    }

    /// It looks to the right, and is turned around to look to the left.
    pub fn has_sides(self) -> bool {
        use Effect::*;
        matches!(self, Wand | CarOpen | CarShut | CarRuns | Crash)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Looks {
    pub face: Face,
    pub effects: &'static [Effect],
    /// The cursor goes where the pet goes.
    pub has_cursor: bool,
}

/// How far it may go from where it is, in points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Room {
    pub left: f64,
    pub right: f64,
    pub up: f64,
}

impl Part {
    pub fn lasts(self) -> Duration {
        match self {
            Self::Warning => Duration::from_millis(1_800),
            Self::Stomp => HOP * HOPS,
            Self::Drive => super::car::LASTS,
            Self::Steal => STEAL,
            Self::Explode => TREMBLES + BOUNCES + DIZZY,
            Self::Sulk => Duration::from_secs(10),
        }
    }

    /// The owner can still drag the pet and use its menu, and it goes nowhere by itself.
    pub fn leaves_it_be(self) -> bool {
        matches!(self, Self::Warning | Self::Sulk)
    }

    pub fn looks(self, elapsed: Duration) -> Looks {
        let looks = |effects, has_cursor| Looks {
            face: Face::Grumpy,
            effects,
            has_cursor,
        };
        match self {
            Self::Warning => looks(&[Effect::Steam], false),
            Self::Stomp => looks(&[Effect::Dust, Effect::Swearing], false),
            Self::Drive => looks(&[], false),
            Self::Steal => looks(&[Effect::Swearing], true),
            Self::Explode if elapsed < TREMBLES => looks(&[Effect::Steam], false),
            Self::Explode if elapsed < TREMBLES + BANG => {
                looks(&[Effect::Bang, Effect::Swearing], true)
            }
            Self::Explode if elapsed < TREMBLES + BOUNCES => looks(&[Effect::Swearing], true),
            Self::Explode => Looks {
                face: Face::Dizzy,
                effects: &[],
                has_cursor: false,
            },
            Self::Sulk => looks(&[Effect::Cloud], false),
        }
    }

    /// The most it may use of each side and of the height, as shares of the pet's side.
    pub fn reach(self) -> [f64; 2] {
        match self {
            Self::Stomp => [0.0, 0.1],
            Self::Steal => [1.0, 0.06],
            Self::Explode => [2.0, 0.5],
            Self::Warning | Self::Drive | Self::Sulk => [0.0; 2],
        }
    }

    /// How far it is from where it began. Both ends are 0.
    pub fn offset(self, elapsed: Duration, room: Room) -> [f64; 2] {
        let share = |of: Duration| elapsed.as_secs_f64() / of.as_secs_f64();
        match self {
            Self::Stomp => [0.0, -hops(share(self.lasts()), HOPS.into()) * room.up],
            Self::Steal => dash(share(STEAL), room),
            Self::Explode if elapsed < TREMBLES => {
                let side = (TAU * 12.0 * share(TREMBLES)).sin() * 0.02;
                [sideways(side, room), 0.0]
            }
            Self::Explode => {
                let part = share(BOUNCES) - TREMBLES.as_secs_f64() / BOUNCES.as_secs_f64();
                bounce(part, room)
            }
            Self::Warning | Self::Drive | Self::Sulk => [0.0; 2],
        }
    }

    /// How many times it has come down on its feet, for those that stamp them.
    pub fn stomps(self, elapsed: Duration) -> u32 {
        match self {
            Self::Stomp => ((elapsed.as_millis() / HOP.as_millis()) as u32).min(HOPS),
            _ => 0,
        }
    }
}

fn sideways(side: f64, room: Room) -> f64 {
    side * if side < 0.0 { room.left } else { room.right }
}

/// This many hops, one after another, 0 to 1 high.
fn hops(part: f64, count: f64) -> f64 {
    (PI * count * part.clamp(0.0, 1.0)).sin().abs()
}

/// Runs to both sides and back, at this part of it, 0 to 1.
fn dash(part: f64, room: Room) -> [f64; 2] {
    let part = part.clamp(0.0, 1.0);
    let strength = (part * 6.0).min((1.0 - part) * 6.0).min(1.0);
    let side = (TAU * RUNS * part).sin() * strength;
    let hop = hops(part, RUNS * 4.0) * strength;
    [sideways(side, room), -hop * room.up]
}

/// Off one side, then the other, at a steady pace, twice, with high hops that get lower.
fn bounce(part: f64, room: Room) -> [f64; 2] {
    let part = part.clamp(0.0, 1.0);
    let side = 1.0 - ((part * 2.0 + 0.25).rem_euclid(1.0) * 4.0 - 2.0).abs();
    let hop = hops(part, 8.0) * (1.0 - part * 0.6);
    [sideways(side, room), -hop * room.up]
}

/// Around the pet's body, for those that are not of `car.rs`. `side` is the pet's, and `floor` where its feet were when it began.
pub(super) fn effect_place(effect: Effect, body: Rect, side: f64, floor: f64, work: Rect) -> Rect {
    match effect {
        Effect::Swearing => over_head(body, side * 0.75, 20.0 / 40.0, work),
        Effect::Steam => {
            // Out of the ears, not over the head.
            let w = side * 0.6;
            Rect {
                x: body.x + (body.w - w) / 2.0,
                y: body.y - w * 0.3,
                w,
                h: w * 20.0 / 40.0,
            }
        }
        Effect::Cloud => over_head(body, side * 0.6, 28.0 / 40.0, work),
        Effect::Dust => {
            let (w, h) = (side * 0.8, side * 0.16);
            Rect {
                x: body.x + (body.w - w) / 2.0,
                y: floor - h,
                w,
                h,
            }
        }
        Effect::Bang => Rect {
            x: body.x + (body.w - side) / 2.0,
            y: body.y + (body.h - side) / 2.0,
            w: side,
            h: side,
        },
        _ => body,
    }
}

/// Over the head, or beside the pet where there is no room.
fn over_head(body: Rect, w: f64, tall: f64, work: Rect) -> Rect {
    let h = w * tall;
    let mut place = Rect {
        x: body.x + body.w / 2.0 - w / 2.0,
        y: body.y - h,
        w,
        h,
    };
    if place.y < work.y {
        place.y = body.y;
        let right = body.x + body.w;
        let fits = right + w <= work.x + work.w;
        place.x = if fits { right } else { body.x - w };
    } else {
        place.x = place.x.min(work.x + work.w - w).max(work.x);
    }
    place
}

#[cfg(test)]
mod tests {
    use super::*;

    /// But the car, which has its own.
    const ALL: [Part; 5] = [
        Part::Warning,
        Part::Stomp,
        Part::Steal,
        Part::Explode,
        Part::Sulk,
    ];
    const ROOM: Room = Room {
        left: 30.0,
        right: 200.0,
        up: 12.0,
    };

    /// Every 4 ms of it, and a moment past the end.
    fn moments(part: Part) -> impl Iterator<Item = Duration> {
        let last = part.lasts().as_millis() as u64 + 40;
        (0..=last).step_by(4).map(Duration::from_millis)
    }

    #[test]
    fn it_moves_within_its_room_and_ends_where_it_began() {
        let near = |[x, y]: [f64; 2]| x.abs() < 1e-6 && y.abs() < 1e-6;
        for part in ALL {
            let at = |elapsed| part.offset(elapsed, ROOM);
            assert!(
                near(at(Duration::ZERO)) && near(at(part.lasts())),
                "{part:?}"
            );
            for [x, y] in moments(part).map(at) {
                assert!((-30.0..=200.0).contains(&x), "{part:?} {x}");
                assert!((-12.0..=0.0).contains(&y), "{part:?} {y}");
            }
            // With Reduce Motion it stays.
            assert!(moments(part).all(|at| near(part.offset(at, Room::default()))));
        }
    }

    #[test]
    fn the_last_two_run_to_both_sides() {
        for part in [Part::Steal, Part::Explode] {
            let sides: Vec<f64> = moments(part).map(|at| part.offset(at, ROOM)[0]).collect();
            assert!(sides.iter().any(|x| *x < -25.0), "{part:?}");
            assert!(sides.iter().any(|x| *x > 180.0), "{part:?}");
        }
    }

    #[test]
    fn it_never_jumps_from_one_place_to_another() {
        for part in ALL {
            let places: Vec<_> = moments(part).map(|at| part.offset(at, ROOM)).collect();
            for two in places.windows(2) {
                let step = (two[1][0] - two[0][0]).hypot(two[1][1] - two[0][1]);
                assert!(step < 12.0, "{part:?}: {step}");
            }
        }
    }

    #[test]
    fn the_cursor_is_the_owners_again_within_four_seconds() {
        for part in ALL {
            let taken = moments(part).filter(|at| part.looks(*at).has_cursor);
            let taken = 4 * taken.count() as u64;
            match part {
                Part::Steal | Part::Explode => assert!((3_000..=4_050).contains(&taken)),
                _ => assert_eq!(taken, 0, "{part:?}"),
            }
        }
        assert!(!Part::Explode.looks(Part::Explode.lasts()).has_cursor);
    }

    #[test]
    fn it_stamps_its_feet_once_per_hop() {
        let stomps: Vec<u32> = moments(Part::Stomp)
            .map(|at| Part::Stomp.stomps(at))
            .collect();
        assert!(stomps.is_sorted() && stomps.first() == Some(&0));
        assert_eq!(stomps.last(), Some(&HOPS));
        // On the floor each time.
        for hop in 0..=HOPS {
            assert!(Part::Stomp.offset(HOP * hop, ROOM)[1].abs() < 1e-6);
        }
    }

    #[test]
    fn what_is_over_the_head_stays_on_the_display() {
        let work = Rect {
            x: 0.0,
            y: 25.0,
            w: 1000.0,
            h: 700.0,
        };
        let body = |x, y| Rect {
            x,
            y,
            w: 90.0,
            h: 64.0,
        };
        let place = |body| effect_place(Effect::Swearing, body, 240.0, 0.0, work);
        let over = place(body(400.0, 600.0));
        assert_eq!([over.x, over.y + over.h], [355.0, 600.0]);
        assert_eq!(place(body(900.0, 600.0)).x, 820.0, "whole at the right");
        assert_eq!(place(body(0.0, 600.0)).x, 0.0, "and at the left");
        assert_eq!(place(body(400.0, 30.0)).x, 490.0);
        assert_eq!(place(body(900.0, 30.0)).x, 720.0);
    }
}
