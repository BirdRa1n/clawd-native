//! Clawd Alive loses its temper: teased too much, with clicks or against the sides of the display,
//! it swears and runs around with the owner's cursor for some seconds. Ours: the original has
//! nothing like it.
//!
//! The cursor is only put where the pet is, time after time. Nothing holds it, so if the app ends
//! or stops the mouse is the owner's again at once.

use super::App;
use super::settings_window::{Target, say};
use crate::report;
use crate::themes::{PREFERRED, effect};
use clawd_core::{Annoyance, Hold, Patience, Temper};
use platform::Rect;
use platform::native::{
    Change, Fade, Input, PageRow, PageSection, PetPanel, Timer, mouse_is_pressed, move_cursor,
    reduce_motion,
};
use std::cell::{Cell, RefCell};
use std::f64::consts::{PI, TAU};
use std::time::{Duration, Instant};
use ui::Lang;

const LASTS: Duration = Duration::from_millis(4_000);
/// How long it waits for its chance: to land, or for the owner to let go of the mouse.
const WAITS: Duration = Duration::from_secs(5);
const FRAME: Duration = Duration::from_millis(16);
const LOOK_EVERY: Duration = Duration::from_millis(100);
/// Times it runs to both sides and back.
const RUNS: f64 = 6.0;
/// Of the bubble, in the units of its drawing.
const BUBBLE: [f64; 2] = [40.0, 20.0];

/// The choices of the Pet tab.
const PATIENCE: [(Option<Patience>, &str); 4] = [
    (None, "ownPatienceNone"),
    (Some(Patience::Long), "ownPatienceLong"),
    (Some(Patience::Usual), "ownPatienceUsual"),
    (Some(Patience::Short), "ownPatienceShort"),
];

#[derive(Clone, Copy, Debug)]
enum Mood {
    Calm,
    Boiling(Instant),
    Raging(Rage),
}

#[derive(Clone, Copy, Debug)]
struct Rage {
    since: Instant,
    from: [f64; 2],
    /// Where it was put last: elsewhere, something else moved it.
    at: [f64; 2],
    room: Room,
}

/// How far it may go from where it is, in points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Room {
    left: f64,
    right: f64,
    up: f64,
}

/// How far it is from where it began, at this part of the tantrum, 0 to 1. Both ends are 0.
fn dash(part: f64, room: Room) -> [f64; 2] {
    let part = part.clamp(0.0, 1.0);
    let strength = (part * 6.0).min((1.0 - part) * 6.0).min(1.0);
    let side = (TAU * RUNS * part).sin() * strength;
    let reach = if side < 0.0 { room.left } else { room.right };
    let hop = (PI * RUNS * 4.0 * part).sin().abs() * strength;
    [side * reach, -hop * room.up]
}

/// Over the head, or beside the pet where there is no room.
fn bubble_place(body: Rect, side: f64, work: Rect) -> Rect {
    let w = side * 0.75;
    let h = w * BUBBLE[1] / BUBBLE[0];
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
    }
    place
}

pub(super) struct Tantrum {
    temper: RefCell<Temper>,
    mood: Cell<Mood>,
    timer: Timer,
    bubble: RefCell<Option<PetPanel>>,
}

impl Tantrum {
    pub fn new(timer: Timer) -> Self {
        Self {
            temper: RefCell::default(),
            mood: Cell::new(Mood::Calm),
            timer,
            bubble: RefCell::default(),
        }
    }
}

impl App {
    /// `None` for a pet that puts up with everything.
    fn patience(&self) -> Option<Patience> {
        let patience = self.settings.borrow().patience();
        patience.filter(|_| self.pet.theme() == PREFERRED)
    }

    pub(super) fn patience_section(&self, lang: Lang, targets: &mut Vec<Target>) -> PageSection {
        let now = self.settings.borrow().patience();
        let row = PageRow {
            id: targets.len(),
            label: say(lang, "ownPatience"),
            description: say(lang, "ownPatienceDesc"),
            input: Input::Choice {
                options: PATIENCE.map(|(_, words)| say(lang, words)).into(),
                picked: PATIENCE.iter().position(|(it, _)| *it == now).unwrap_or(0),
            },
            enabled: true,
        };
        targets.push(Target::Patience);
        PageSection {
            title: say(lang, "ownTantrums"),
            rows: vec![row],
        }
    }

    pub(super) fn patience_changed(&self, change: Change) {
        let Change::Pick(at) = change else { return };
        let Some((patience, _)) = PATIENCE.get(at) else {
            return;
        };
        let saved = self.settings.borrow_mut().set_patience(*patience);
        self.explain_unsaved(saved);
    }

    pub(super) fn annoyed(&self, what: Annoyance) {
        let Some(patience) = self.patience() else {
            return;
        };
        if !matches!(self.tantrum.mood.get(), Mood::Calm) {
            return;
        }
        let now = self.now();
        let mut temper = self.tantrum.temper.borrow_mut();
        if temper.annoy(what, patience, now) {
            self.tantrum.mood.set(Mood::Boiling(Instant::now()));
            self.tantrum.timer.set(Some(LOOK_EVERY));
        }
    }

    /// Never over a question of an agent, which may be about to be answered.
    fn may_rage(&self) -> bool {
        self.patience().is_some()
            && !self.asleep.get()
            && !self.mini.borrow().is_on()
            && !self.pet.is_hidden()
            && !self.pet.is_falling()
            && !self.dragging.get()
            && self.permissions.borrow().is_empty()
    }

    pub(super) fn tantrum_due(&self) {
        match self.tantrum.mood.get() {
            Mood::Calm => {}
            // A button held down may be dragging something, which must not go along.
            Mood::Boiling(_) if self.may_rage() && !mouse_is_pressed() => self.rage(),
            Mood::Boiling(since) if since.elapsed() < WAITS => {
                self.tantrum.timer.set(Some(LOOK_EVERY));
            }
            Mood::Boiling(_) => self.tantrum.mood.set(Mood::Calm),
            Mood::Raging(rage) => self.rage_on(rage),
        }
    }

    fn rage(&self) {
        let now = self.now();
        self.end_walk(Hold::Blocked, now);
        self.pet.stop_moving();
        let from = self.pet.window_at();
        let far = self.pet.side();
        let room = match self.pet.fall_room() {
            Some((_, walls)) if !reduce_motion() => Room {
                left: (from[0] - walls.min_x).clamp(0.0, far),
                right: (walls.max_x - from[0]).clamp(0.0, far),
                up: (from[1] - walls.min_y).clamp(0.0, far * 0.06),
            },
            _ => Room::default(),
        };
        self.pet.set_deaf(true);
        self.show_swearing();
        self.rage_on(Rage {
            since: Instant::now(),
            from,
            at: from,
            room,
        });
    }

    fn show_swearing(&self) {
        let place = self.swearing_place();
        let dir = effect("swearing.svg");
        let shown = std::fs::read(dir.join("clip.json"))
            .and_then(|clip| Ok(serde_json::from_slice(&clip)?))
            .and_then(|clip| {
                let panel = PetPanel::new(self.mtm, place);
                let whole = Rect {
                    x: 0.0,
                    y: 0.0,
                    ..place
                };
                panel.load(&clip, &dir, whole, Fade::default())?;
                panel.set_on_top(self.on_top.get());
                panel.show();
                self.tantrum.bubble.replace(Some(panel));
                Ok(())
            });
        report(shown);
    }

    fn swearing_place(&self) -> Rect {
        let body = self.pet.standing_body();
        let work = self.pet.work_area().unwrap_or(body);
        bubble_place(body, self.pet.side(), work)
    }

    fn rage_on(&self, mut rage: Rage) {
        let elapsed = rage.since.elapsed();
        let moved = self.pet.window_at() != rage.at;
        if elapsed >= LASTS || moved || !self.may_rage() {
            return self.calm_down(elapsed >= LASTS && !moved, rage);
        }
        let now = self.now();
        let grumpy = {
            let reactions = self.reactions.borrow();
            let annoyed = reactions.rules().annoyed.as_ref();
            let file = annoyed.and_then(|reaction| reaction.files.first().cloned());
            file.filter(|file| reactions.file() != Some(file))
        };
        if let Some(file) = grumpy {
            // Again, if a change of the state took it away.
            let left = LASTS.saturating_sub(elapsed).as_millis() as u64;
            self.reactions.borrow_mut().preview(file, left, now);
            self.refresh(None, now);
        }
        let [dx, dy] = dash(elapsed.as_secs_f64() / LASTS.as_secs_f64(), rage.room);
        rage.at = [rage.from[0] + dx, rage.from[1] + dy];
        if self.pet.window_at() != rage.at {
            self.pet.place_at(rage.at);
        }
        let body = self.pet.standing_body();
        move_cursor([body.x + body.w / 2.0, body.y + body.h / 2.0]);
        if let Some(bubble) = &*self.tantrum.bubble.borrow() {
            bubble.set_frame(self.swearing_place());
        }
        self.tantrum.mood.set(Mood::Raging(rage));
        self.tantrum.timer.set(Some(FRAME));
    }

    fn calm_down(&self, back: bool, rage: Rage) {
        self.tantrum.mood.set(Mood::Calm);
        if let Some(bubble) = self.tantrum.bubble.take() {
            bubble.hide();
        }
        self.pet.set_deaf(false);
        if back {
            self.pet.place_at(rage.from);
        } else if !self.mini.borrow().is_on() {
            self.pet.keep_on_screen();
        }
        self.pet.save_place();
        self.start_fall(None);
        let now = self.now();
        self.reactions.borrow_mut().end_preview(now);
        self.refresh(None, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Room = Room {
        left: 30.0,
        right: 200.0,
        up: 12.0,
    };

    #[test]
    fn it_runs_within_its_room_and_ends_where_it_began() {
        let places: Vec<[f64; 2]> = (0..=250)
            .map(|n| dash(f64::from(n) / 250.0, ROOM))
            .collect();
        let near = |[x, y]: [f64; 2]| x.abs() < 1e-6 && y.abs() < 1e-6;
        assert!(near(places[0]) && near(places[250]) && near(dash(7.0, ROOM)));
        for [x, y] in &places {
            assert!((-30.0..=200.0).contains(x) && (-12.0..=0.0).contains(y));
        }
        assert!(places.iter().any(|[x, _]| *x < -25.0));
        assert!(places.iter().any(|[x, _]| *x > 180.0));
        // With Reduce Motion it stays.
        assert!((0..=9).all(|n| near(dash(f64::from(n) / 9.0, Room::default()))));
    }

    #[test]
    fn the_bubble_stays_on_the_display() {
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
        let over = bubble_place(body(400.0, 600.0), 240.0, work);
        assert_eq!([over.x, over.y + over.h], [355.0, 600.0]);
        assert_eq!(bubble_place(body(400.0, 30.0), 240.0, work).x, 490.0);
        assert_eq!(bubble_place(body(900.0, 30.0), 240.0, work).x, 720.0);
    }
}
