//! How the screens move: things that slide in, grow and hop. Each is a place for a moment, so
//! whoever draws only asks where things are now. Nothing moves when the system or the owner turned
//! it off.

use super::main_loop::{FRAME, FrameClock};
use super::panel::reduce_motion;
use super::picture::Affine;
use crate::{Pace, motion};
use anim::Easing;
use std::cell::{Cell, OnceCell};
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

/// Fast at first, then a long, soft stop.
const SETTLE: Easing = Easing::CubicBezier([0.16, 1.0, 0.3, 1.0]);
const SWAY: Easing = Easing::CubicBezier([0.45, 0.0, 0.55, 1.0]);

/// In milliseconds, on the clock of everything here.
pub(super) fn now() -> f64 {
    thread_local! {
        static BEGUN: Instant = Instant::now();
    }
    BEGUN.with(|begun| begun.elapsed().as_secs_f64() * 1000.0)
}

/// Whether things come in as they open.
pub(super) fn enters() -> bool {
    !reduce_motion() && motion().entrances
}

/// Between two pictures of something that moves on a screen, as often as the owner wants.
pub(super) fn frame_time() -> Duration {
    match motion().screens {
        Pace::PerSecond(times) => Duration::from_secs_f64(1.0 / f64::from(times.max(1))).max(FRAME),
        _ => FRAME,
    }
}

/// The part still to go, from 1 to 0, of what begins at `start` and takes `lasts`.
pub(super) fn to_go(now: f64, start: f64, lasts: f64) -> f64 {
    let at = (now - start) / lasts;
    if at >= 1.0 {
        0.0
    } else {
        1.0 - SETTLE.apply(at.max(0.0))
    }
}

/// How long [`grown`] takes to come to rest.
pub(super) const SPRING_MS: f64 = 700.0;

/// From 0 to 1, past it and back, as a spring.
pub(super) fn grown(now: f64, start: f64) -> f64 {
    const FADES: f64 = 8.5;
    const TURNS: f64 = 13.7;
    let t = (now - start) / 1000.0;
    if t <= 0.0 {
        return 0.0;
    }
    if t * 1000.0 >= SPRING_MS {
        return 1.0;
    }
    1.0 - (-FADES * t).exp() * ((TURNS * t).cos() + FADES / TURNS * (TURNS * t).sin())
}

/// Something small that goes from one place to another once, as a switch's knob does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Slide {
    from: f64,
    pub to: f64,
    /// When its first picture was due. Until then it waits, so that what the change set off
    /// takes nothing from it.
    since: Option<f64>,
}

impl Slide {
    /// How long and how Core Animation moves what says nothing else.
    const LASTS: f64 = 250.0;
    const EASE: Easing = Easing::CubicBezier([0.25, 0.1, 0.25, 1.0]);

    pub fn new(from: f64, to: f64) -> Self {
        Self {
            from,
            to,
            since: None,
        }
    }

    pub fn at(self, now: f64) -> f64 {
        let gone = self.since.map_or(0.0, |since| (now - since) / Self::LASTS);
        if gone >= 1.0 {
            return self.to;
        }
        self.from + (self.to - self.from) * Self::EASE.apply(gone.max(0.0))
    }

    /// The same one a picture later; `None` once it is there.
    pub fn next(self, now: f64) -> Option<Self> {
        let since = self.since.unwrap_or(now);
        (now - since < Self::LASTS).then_some(Self {
            since: Some(since),
            ..self
        })
    }
}

/// There and back, on and on, each way in this many seconds.
pub(super) fn sway(now: f64, [from, to]: [f64; 2], seconds: f64) -> f64 {
    let at = (now / 1000.0 / seconds).rem_euclid(2.0);
    let share = SWAY.apply(if at > 1.0 { 2.0 - at } else { at });
    from + (to - from) * share
}

/// How a pet comes onto a screen, once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Arrival {
    /// Grows out of the ground at its feet.
    Pop,
    /// Falls from this high onto its feet and gives a little.
    Fall(f64),
    /// The same from the ground, up to this high first.
    Jump(f64),
}

/// When, how high as a part of all, how wide and how tall, and how it goes on.
type Pose = (f64, f64, f64, f64, Easing);

const RISING: Easing = Easing::CubicBezier([0.2, 0.8, 0.4, 1.0]);
const FALLING: Easing = Easing::CubicBezier([0.6, 0.0, 0.8, 0.4]);
const GIVING: Easing = Easing::CubicBezier([0.3, 0.0, 0.3, 1.0]);

const FALL: [Pose; 6] = [
    (0.0, 1.0, 0.96, 1.05, FALLING),
    (0.42, 0.0, 1.0, 1.0, GIVING),
    (0.54, 0.0, 1.16, 0.8, GIVING),
    (0.7, 0.05, 0.95, 1.07, GIVING),
    (0.84, 0.0, 1.03, 0.97, GIVING),
    (1.0, 0.0, 1.0, 1.0, GIVING),
];

const JUMP: [Pose; 7] = [
    (0.0, 0.0, 1.0, 1.0, RISING),
    (0.24, 1.0, 0.97, 1.04, FALLING),
    (0.5, 0.0, 1.0, 1.0, GIVING),
    (0.62, 0.0, 1.16, 0.8, GIVING),
    (0.78, 0.05, 0.95, 1.07, GIVING),
    (0.92, 0.0, 1.03, 0.97, GIVING),
    (1.0, 0.0, 1.0, 1.0, GIVING),
];

fn posed(poses: &[Pose], at: f64) -> [f64; 3] {
    let next = poses.partition_point(|pose| pose.0 <= at);
    let of = |pose: &Pose| [pose.1, pose.2, pose.3];
    let (Some(before), Some(after)) = (poses.get(next.max(1) - 1), poses.get(next)) else {
        return poses.last().map_or([0.0, 1.0, 1.0], of);
    };
    let share = before.4.apply((at - before.0) / (after.0 - before.0));
    let (from, to) = (of(before), of(after));
    [0, 1, 2].map(|part| from[part] + (to[part] - from[part]) * share)
}

impl Arrival {
    fn lasts(self) -> f64 {
        match self {
            Self::Pop => SPRING_MS,
            Self::Fall(_) => 950.0,
            Self::Jump(_) => 620.0,
        }
    }

    /// Where it is around its feet, and how much it shows. `None` once it stands there.
    pub fn at(self, now: f64, start: f64, feet: [f64; 2]) -> Option<(Affine, f64)> {
        let gone = now - start;
        if gone >= self.lasts() {
            return None;
        }
        let gone = gone.max(0.0);
        let (poses, high): (&[Pose], f64) = match self {
            Self::Pop => {
                let size = 0.2 + 0.8 * grown(now, start);
                let shows = 1.0 - to_go(now, start, 120.0);
                return Some((Affine::scale(size, size).about(feet), shows));
            }
            Self::Fall(high) => (&FALL, high),
            Self::Jump(high) => (&JUMP, high),
        };
        let [up, wide, tall] = posed(poses, gone / self.lasts());
        let place = Affine::scale(wide, tall).about(feet);
        Some((place.then(Affine::translate(0.0, -high * up)), 1.0))
    }
}

/// A window that comes up to its place as it appears.
pub(super) struct Rising {
    since: Cell<Option<f64>>,
    clock: OnceCell<FrameClock>,
    /// Takes how much it shows, and how far below its place it is, in points.
    put: Box<dyn Fn(f64, f64)>,
}

impl Rising {
    const FAR: f64 = 14.0;
    const LASTS: f64 = 420.0;
    const APPEARS: f64 = 200.0;

    pub fn new(put: impl Fn(f64, f64) + 'static) -> Rc<Self> {
        let this = Rc::new(Self {
            since: Cell::new(None),
            clock: OnceCell::new(),
            put: Box::new(put),
        });
        let own: Weak<Self> = Rc::downgrade(&this);
        let clock = FrameClock::new(FRAME, move || {
            if let Some(this) = own.upgrade() {
                this.step();
            }
        });
        let _ = this.clock.set(clock);
        this
    }

    fn step(&self) {
        let Some(since) = self.since.get() else {
            return;
        };
        let now = now();
        if now - since >= Self::LASTS {
            return self.end();
        }
        let shows = 1.0 - to_go(now, since, Self::APPEARS);
        (self.put)(shows, Self::FAR * to_go(now, since, Self::LASTS));
    }

    /// Before the window shows.
    pub fn start(&self) {
        if enters() {
            self.since.set(Some(now()));
            (self.put)(0.0, Self::FAR);
            self.clock.get().inspect(|clock| clock.start());
        }
    }

    /// At its place at once.
    pub fn end(&self) {
        if self.since.take().is_some() {
            self.clock.get().inspect(|clock| clock.stop());
            (self.put)(1.0, 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_slides_starts_away_and_ends_in_its_place() {
        let waiting = to_go(0.0, 100.0, 500.0);
        assert!(
            (waiting - 1.0).abs() < 1e-9,
            "it waits for its turn: {waiting}"
        );
        assert_eq!(to_go(600.0, 100.0, 500.0), 0.0);
        let half = to_go(350.0, 100.0, 500.0);
        assert!(half > 0.0 && half < 0.1, "fast first: {half}");
    }

    #[test]
    fn a_slide_waits_for_its_first_picture_and_ends_in_its_place() {
        let waiting = Slide::new(1.0, 0.0);
        assert!((waiting.at(5000.0) - 1.0).abs() < 1e-9);
        let slide = waiting.next(5000.0).unwrap();
        assert!((slide.at(5000.0) - 1.0).abs() < 1e-9);
        let places: Vec<f64> = (0..=25)
            .map(|at| slide.at(5000.0 + f64::from(at) * 10.0))
            .collect();
        assert!(places.is_sorted_by(|a, b| a > b), "never back: {places:?}");
        assert_eq!(slide.at(5250.0), 0.0);
        assert_eq!(slide.next(5100.0), Some(slide), "the same start");
        assert_eq!(slide.next(5250.0), None);
    }

    #[test]
    fn a_spring_goes_past_its_size_and_rests_on_it() {
        assert_eq!(grown(0.0, 0.0), 0.0);
        assert_eq!(grown(SPRING_MS, 0.0), 1.0);
        let most = (0..70).map(|at| grown(f64::from(at) * 10.0, 0.0));
        let most = most.fold(0.0, f64::max);
        assert!((1.05..1.25).contains(&most), "{most}");
        let last = grown(SPRING_MS - 1.0, 0.0);
        assert!((last - 1.0).abs() < 0.01, "no jump at the end: {last}");
    }

    #[test]
    fn a_pet_falls_onto_its_feet() {
        let feet = [50.0, 80.0];
        let (place, shows) = Arrival::Fall(300.0).at(0.0, 0.0, feet).unwrap();
        assert_eq!((place.point(feet), shows), ([50.0, -220.0], 1.0));
        // While it gives, the feet stay on the ground.
        let (place, _) = Arrival::Fall(300.0).at(950.0 * 0.54, 0.0, feet).unwrap();
        assert!((place.point(feet)[1] - 80.0).abs() < 1e-6);
        assert!(place.point([50.0, 0.0])[1] > 10.0, "squashed");
        assert_eq!(Arrival::Fall(300.0).at(950.0, 0.0, feet), None);
        let (place, _) = Arrival::Jump(30.0).at(0.0, 0.0, feet).unwrap();
        let [x, y] = place.point(feet);
        let off = (x - feet[0]).abs().max((y - feet[1]).abs());
        assert!(off < 1e-6, "a jump starts from the ground: {off}");
        let (_, shows) = Arrival::Pop.at(0.0, 500.0, feet).unwrap();
        assert!(shows < 1e-9, "not there before its turn: {shows}");
    }

    #[test]
    fn what_sways_comes_back() {
        assert_eq!(sway(0.0, [2.0, 6.0], 1.5), 2.0);
        assert!((sway(1500.0, [2.0, 6.0], 1.5) - 6.0).abs() < 1e-9);
        assert!((sway(3000.0, [2.0, 6.0], 1.5) - 2.0).abs() < 1e-9);
    }
}
