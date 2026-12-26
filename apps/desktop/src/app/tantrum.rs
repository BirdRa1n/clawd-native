//! Clawd Alive loses its temper: teased too much, with clicks or against the sides of the display,
//! it warns, stamps its feet, crashes a car with the owner's cursor in its boot, runs off with it
//! and at last explodes, each time worse, and then sulks. Ours: the original has nothing like it.
//!
//! The cursor is only put where the pet is, time after time. Nothing holds it, so if the app ends
//! or stops the mouse is the owner's again at once.

mod car;
mod moves;

use self::car::{Shot, Stage};
use self::moves::{Effect, Face, Part, Room, effect_place};
use super::App;
use super::settings_window::{Target, say};
use crate::report;
use crate::themes::{PREFERRED, effect};
use clawd_core::{Annoyance, Hold, Outburst, Patience, State, Temper};
use platform::Rect;
use platform::native::{
    Change, Fade, Input, PageRow, PageSection, PetPanel, Timer, mouse_is_pressed, move_cursor,
    reduce_motion,
};
use std::cell::{Cell, RefCell};
use std::io;
use std::time::{Duration, Instant};
use ui::Lang;

/// How long it waits for its chance: to land, or for the owner to let go of the mouse.
const WAITS: Duration = Duration::from_secs(5);
const FRAME: Duration = Duration::from_millis(16);
const LOOK_EVERY: Duration = Duration::from_millis(100);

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
    Boiling(Instant, Part),
    Acting(Act),
}

#[derive(Clone, Copy, Debug)]
struct Act {
    part: Part,
    since: Instant,
    from: [f64; 2],
    /// Where it was put last: elsewhere, something else moved it.
    at: [f64; 2],
    room: Room,
    stage: Stage,
    /// Its body as it began.
    body: Rect,
    stomps: u32,
}

pub(super) struct Tantrum {
    temper: RefCell<Temper>,
    mood: Cell<Mood>,
    timer: Timer,
    /// The drawings that go with the pet now.
    effects: RefCell<Vec<(Effect, PetPanel)>>,
    /// The theme's drawings: grumpy, and dizzy.
    faces: RefCell<[Option<String>; 2]>,
}

impl Tantrum {
    pub fn new(timer: Timer) -> Self {
        Self {
            temper: RefCell::default(),
            mood: Cell::new(Mood::Calm),
            timer,
            effects: RefCell::default(),
            faces: RefCell::default(),
        }
    }
}

/// Not with Reduce Motion, nor in a debug build with `CLAWD_HANDS_OFF`, to look at a tantrum while
/// someone works.
fn takes_the_mouse() -> bool {
    let hands_off = cfg!(debug_assertions) && std::env::var_os("CLAWD_HANDS_OFF").is_some();
    !hands_off && !reduce_motion()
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
        // A warning does not stop the owner from going on.
        let warned = match self.tantrum.mood.get() {
            Mood::Calm => false,
            Mood::Boiling(_, Part::Warning) => true,
            Mood::Acting(act) if act.part == Part::Warning => true,
            _ => return,
        };
        let outburst = (self.tantrum.temper.borrow_mut()).annoy(what, patience, self.now());
        let Some(outburst) = outburst else { return };
        if warned && outburst == Outburst::Warning {
            return;
        }
        if let Mood::Acting(act) = self.tantrum.mood.get() {
            self.calm_down(false, act);
        }
        let mood = Mood::Boiling(Instant::now(), outburst.into());
        self.tantrum.mood.set(mood);
        self.tantrum.timer.set(Some(LOOK_EVERY));
    }

    /// To look at one part without teasing it that far. Returns whether there is such a part.
    #[cfg(debug_assertions)]
    pub fn play_tantrum(&self, name: &str) -> bool {
        let part = match name {
            "warning" => Part::Warning,
            "stomp" => Part::Stomp,
            "drive" => Part::Drive,
            "steal" => Part::Steal,
            "explode" => Part::Explode,
            "sulk" => Part::Sulk,
            _ => return false,
        };
        self.tantrum.mood.set(Mood::Boiling(Instant::now(), part));
        self.tantrum.timer.set(Some(LOOK_EVERY));
        true
    }

    /// It wants to be left alone: clicks do nothing.
    pub(super) fn sulks(&self) -> bool {
        matches!(self.tantrum.mood.get(), Mood::Acting(act) if act.part == Part::Sulk)
    }

    /// Never over a question of an agent, which may be about to be answered.
    fn may_act(&self, part: Part) -> bool {
        self.patience().is_some()
            && !self.asleep.get()
            && !self.mini.borrow().is_on()
            && !self.pet.is_hidden()
            && (part.leaves_it_be() || !self.is_carried())
            && self.permissions.borrow().is_empty()
    }

    /// The owner has it, or it flies from their hand.
    fn is_carried(&self) -> bool {
        self.dragging.get() || self.pet.is_falling()
    }

    pub(super) fn tantrum_due(&self) {
        match self.tantrum.mood.get() {
            Mood::Calm => {}
            // A button held down may be dragging something, which must not go along.
            Mood::Boiling(_, part)
                if self.may_act(part) && !self.is_carried() && !mouse_is_pressed() =>
            {
                self.act(part);
            }
            Mood::Boiling(since, _) if since.elapsed() < WAITS => {
                self.tantrum.timer.set(Some(LOOK_EVERY));
            }
            Mood::Boiling(..) => self.tantrum.mood.set(Mood::Calm),
            Mood::Acting(act) => self.act_on(act),
        }
    }

    fn act(&self, part: Part) {
        // A drive that goes nowhere is none.
        let part = if part == Part::Drive && reduce_motion() {
            Part::Steal
        } else {
            part
        };
        let from = self.pet.window_at();
        let mut room = Room::default();
        if !part.leaves_it_be() {
            self.end_walk(Hold::Blocked, self.now());
            self.pet.stop_moving();
            self.pet.set_deaf(true);
            let [across, up] = part.reach().map(|share| share * self.pet.side());
            if let Some((_, walls)) = self.pet.fall_room().filter(|_| !reduce_motion()) {
                room = Room {
                    left: (from[0] - walls.min_x).clamp(0.0, across),
                    right: (walls.max_x - from[0]).clamp(0.0, across),
                    up: (from[1] - walls.min_y).clamp(0.0, up),
                };
            }
        }
        let grumpy = {
            let reactions = self.reactions.borrow();
            let annoyed = reactions.rules().annoyed.as_ref();
            annoyed.and_then(|reaction| reaction.files.first().cloned())
        };
        let skin = self.pet.skin();
        let dizzy = skin.theme.files_for(State::Dizzy.into()).first().cloned();
        self.tantrum.faces.replace([grumpy, dizzy]);
        let body = self.pet.standing_body();
        self.act_on(Act {
            part,
            since: Instant::now(),
            from,
            at: from,
            room,
            stage: Stage::new(body, self.pet.side(), self.pet.work_area().unwrap_or(body)),
            body,
            stomps: 0,
        });
    }

    fn act_on(&self, mut act: Act) {
        let elapsed = act.since.elapsed();
        let over = elapsed >= act.part.lasts();
        let moved = !act.part.leaves_it_be() && self.pet.window_at() != act.at;
        if over || moved || !self.may_act(act.part) {
            self.calm_down(over && !moved, act);
            if over && !moved && act.part == Part::Explode && self.may_act(Part::Sulk) {
                self.act(Part::Sulk);
            }
            return;
        }
        let shot = self.shot(&act, elapsed);
        self.show_face(shot.face, act.part.lasts().saturating_sub(elapsed));
        if !act.part.leaves_it_be() {
            act.at = [act.from[0] + shot.offset[0], act.from[1] + shot.offset[1]];
            if self.pet.window_at() != act.at {
                self.pet.place_at(act.at);
            }
            self.pet.set_turn(shot.turn);
            let stomps = act.part.stomps(elapsed);
            if act.room.up > 0.0 && stomps > act.stomps {
                self.pet.squash(0.5);
            }
            act.stomps = stomps;
        }
        self.show_effects(&shot.effects, act.stage.is_mirrored());
        if let Some(cursor) = shot.cursor.filter(|_| takes_the_mouse()) {
            move_cursor(cursor);
        }
        self.tantrum.mood.set(Mood::Acting(act));
        let still = act.part.leaves_it_be() && !self.is_carried() && !self.pet.is_moving();
        let next = if still { LOOK_EVERY } else { FRAME };
        self.tantrum.timer.set(Some(next));
    }

    /// Where everything is at this moment.
    fn shot(&self, act: &Act, elapsed: Duration) -> Shot {
        if act.part == Part::Drive {
            return act.stage.shot(elapsed);
        }
        let looks = act.part.looks(elapsed);
        let offset = act.part.offset(elapsed, act.room);
        let body = if act.part.leaves_it_be() {
            // The owner may be carrying it.
            self.pet.standing_body()
        } else {
            Rect {
                x: act.body.x + offset[0],
                y: act.body.y + offset[1],
                ..act.body
            }
        };
        let work = self.pet.work_area().unwrap_or(body);
        let floor = act.body.y + act.body.h;
        let place = |which| effect_place(which, body, self.pet.side(), floor, work);
        Shot {
            offset,
            turn: 0.0,
            face: looks.face,
            cursor: (looks.has_cursor).then_some([body.x + body.w / 2.0, body.y + body.h / 2.0]),
            effects: looks.effects.iter().map(|it| (*it, place(*it))).collect(),
        }
    }

    /// Again, if a change of the state took it away. In the owner's hand it has another.
    fn show_face(&self, face: Face, left: Duration) {
        let file = {
            let [grumpy, dizzy] = &*self.tantrum.faces.borrow();
            match face {
                Face::Grumpy => grumpy.clone(),
                Face::Dizzy => dizzy.clone(),
            }
        };
        let shown = |file: &String| self.reactions.borrow().file() == Some(file);
        if let Some(file) = file.filter(|file| !self.is_carried() && !shown(file)) {
            let now = self.now();
            (self.reactions.borrow_mut()).preview(file, left.as_millis() as u64, now);
            self.refresh(None, now);
        }
    }

    /// Those of this moment and no others. A new one goes over the ones there are.
    fn show_effects(&self, wanted: &[(Effect, Rect)], mirrored: bool) {
        let mut shown = self.tantrum.effects.borrow_mut();
        for (which, place) in wanted {
            if let Some((_, panel)) = shown.iter().find(|(it, _)| it == which) {
                panel.set_frame(*place);
                continue;
            }
            match self.effect_panel(*which, *place, mirrored && which.has_sides()) {
                Ok(panel) => shown.push((*which, panel)),
                Err(error) => report(Err(error)),
            }
        }
        // After the new ones are there, so that nothing blinks.
        shown.retain(|(which, panel)| {
            let stays = wanted.iter().any(|(it, _)| it == which);
            if !stays {
                panel.hide();
            }
            stays
        });
    }

    fn effect_panel(&self, which: Effect, place: Rect, mirrored: bool) -> io::Result<PetPanel> {
        let dir = effect(which.file());
        let clip = serde_json::from_slice(&std::fs::read(dir.join("clip.json"))?)?;
        let panel = PetPanel::new(self.mtm, place);
        let whole = Rect {
            x: 0.0,
            y: 0.0,
            ..place
        };
        panel.set_mirrored(mirrored.then(Vec::new));
        panel.load(&clip, &dir, whole, Fade::default())?;
        panel.set_on_top(self.on_top.get());
        panel.show();
        Ok(panel)
    }

    /// `ended` by itself, when nothing else moved it.
    fn calm_down(&self, ended: bool, act: Act) {
        self.tantrum.mood.set(Mood::Calm);
        for (_, panel) in self.tantrum.effects.take() {
            panel.hide();
        }
        if !act.part.leaves_it_be() {
            self.pet.set_deaf(false);
            self.pet.set_turn(0.0);
            if ended {
                let [dx, dy] = self.shot(&act, act.part.lasts()).offset;
                self.pet.place_at([act.from[0] + dx, act.from[1] + dy]);
            } else if !self.mini.borrow().is_on() {
                self.pet.keep_on_screen();
            }
            self.pet.save_place();
            self.start_fall(None);
        }
        let now = self.now();
        self.reactions.borrow_mut().end_preview(now);
        self.refresh(None, now);
    }
}
