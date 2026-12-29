use crate::report;
use crate::themes::{Skin, accessory};
use anim::{Clip, body_offset, eye_offset, rest_after_of, shadow};
use clawd_core::{
    DragSamples, Edge, Fall, FallStep, Mini, MiniState, Mover, Path, Room, Shown, Side, State,
    Walls,
};
use platform::native::MainThreadMarker;
use platform::native::{
    DisplayMonitor, Fade, FrameClock, HitPanel, PetPanel, cursor_position, reduce_motion, screens,
    work_areas,
};
use platform::{
    MenuItem, PetInput, Rect, Saved, load_saved, pinned_body, place, rest_range, store_saved,
};
use std::cell::{Cell, OnceCell, RefCell};
use std::cmp::Ordering;
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use theme::{Accessory, Facing, Worn};

type Items = Box<dyn Fn() -> Vec<MenuItem>>;
type Choose = Box<dyn Fn(usize)>;
type OnTouch = Box<dyn Fn(Touch)>;
type OnArrive = Box<dyn FnOnce()>;
/// Gets the strength of the landing, or `None` when the fall was stopped.
type OnLand = Box<dyn FnOnce(Option<f64>)>;
type OnDisplays = Box<dyn Fn()>;
type OnMoved = Box<dyn Fn()>;

/// What the window shows.
#[derive(Clone, PartialEq)]
struct OnScreen {
    shown: Shown,
    /// The drawing of the state.
    resting: String,
    /// A reaction over it.
    over: Option<String>,
    /// Mini mode's drawing, instead of the state's.
    mini: Option<MiniState>,
    /// Turned around the middle of the window.
    mirrored: bool,
    /// A walk of free roam, heading left or not, shown instead of *idle*.
    walk: Option<bool>,
}

impl OnScreen {
    fn file(&self) -> &str {
        self.over.as_deref().unwrap_or(&self.resting)
    }

    /// The state whose rules place the drawing.
    fn state(&self) -> State {
        self.mini.map_or(self.shown.state, MiniState::as_state)
    }

    /// The walk's drawing, only over a resting *idle*.
    fn walks(&self) -> bool {
        self.walk.is_some() && self.mini.is_none() && self.shown.state == State::Idle
    }

    /// The drawing loaded: a mirrored one may have a variant with its text turned back.
    fn drawn<'a>(&'a self, skin: &'a Skin) -> &'a str {
        skin.theme.mirrored_file(self.file(), self.mirrored)
    }
}

fn read_clip(folder: &std::path::Path) -> io::Result<Clip> {
    Ok(serde_json::from_slice(&std::fs::read(
        folder.join("clip.json"),
    )?)?)
}

/// The drawings to choose from.
fn files(skin: &Skin, shown: Shown, mini: Option<MiniState>, walk: Option<bool>) -> &[String] {
    match mini {
        Some(mini) => skin.theme.mini_files(mini),
        None if walk.is_some() && shown.state == State::Idle => skin.theme.roam_files(),
        None => skin.theme.files_for(shown),
    }
}

/// What the mouse does to the pet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    /// On this half of the body.
    Click(Side),
    /// Starts or changes direction.
    Drag(Option<Side>),
    /// With the speed of a throw, in points per second, when the button was let go of fast.
    DragEnd(Option<[f64; 2]>),
    /// A throw hit the side of the display.
    Wall,
    RightClick,
}

/// The pet's window: draws a clip, can be dragged, looks at the cursor and opens the menu.
pub struct Pet {
    mtm: MainThreadMarker,
    panel: PetPanel,
    hit: OnceCell<HitPanel>,
    displays: OnceCell<DisplayMonitor>,
    menu: OnceCell<(Items, Choose)>,
    on_touch: OnceCell<OnTouch>,
    skin: RefCell<Skin>,
    on_screen: RefCell<OnScreen>,
    frame: Cell<Rect>,
    drag_from: Cell<Rect>,
    /// The mouse does nothing to it, and what a press did before that is over.
    deaf: Cell<bool>,
    /// A drag began and was not let go of.
    dragged_now: Cell<bool>,
    /// How far the drag went sideways, and the direction of its last step.
    dragged: Cell<(f64, Option<Side>)>,
    looking: Cell<[f64; 2]>,
    drawn: Cell<Instant>,
    worn: Cell<Worn>,
    /// Where the hat on screen is, in the theme's units.
    hat: Cell<Option<[f64; 4]>>,
    /// How long after that the drawing may stand still, and whether it does.
    rest: Cell<(Option<f64>, bool)>,
    saved_at: PathBuf,
    /// Only while the window follows a path.
    clock: OnceCell<FrameClock>,
    mover: RefCell<Mover>,
    on_arrive: RefCell<Option<OnArrive>>,
    started: Instant,
    on_displays: OnceCell<OnDisplays>,
    on_moved: OnceCell<OnMoved>,
    /// In mini mode, the edge. The pet cannot be dragged there.
    mini_edge: Cell<Option<Edge>>,
    /// The x where the window is cut, and the side of the display it is on.
    seam: Cell<Option<(f64, Edge)>>,
    /// While free roam walks, whether it heads left.
    walk: Cell<Option<bool>>,
    /// The cursor during a drag, to measure a throw.
    samples: RefCell<DragSamples>,
    /// Takes the place of the mover while the pet falls.
    fall: RefCell<Option<Fall>>,
    on_land: RefCell<Option<OnLand>>,
    /// The drawing turns while thrown.
    turns: Cell<bool>,
    /// Out of the way of a fullscreen app.
    hidden: Cell<bool>,
    /// May go past the edges of the display, and over the Dock and the menu bar.
    pins: Cell<bool>,
}

impl Pet {
    /// `saved_at` remembers the position. `side` gives the window's side for the work area the
    /// pet starts on. `pins` is as in `set_pins`.
    pub fn new(
        mtm: MainThreadMarker,
        saved_at: PathBuf,
        skin: Skin,
        shown: Shown,
        pins: bool,
        side: impl FnOnce(Rect) -> f64,
    ) -> io::Result<Rc<Self>> {
        let areas = areas(mtm, pins);
        let saved = load_saved(&saved_at);
        // Placed once at its old size, to know which display it starts on.
        let old = saved.map_or(theme::WINDOW, |saved| saved.side);
        let first = place(saved, [old, old], held_body(&skin, old, pins), &areas);
        let side = nearest(first, &work_areas(mtm)).map_or(theme::WINDOW, side);
        let frame = place(saved, [side, side], held_body(&skin, side, pins), &areas);
        let on_screen = OnScreen {
            shown,
            resting: pick(skin.theme.files_for(shown)),
            over: None,
            mini: None,
            mirrored: false,
            walk: None,
        };
        let pet = Rc::new(Self {
            mtm,
            panel: PetPanel::new(mtm, frame),
            hit: OnceCell::new(),
            on_moved: OnceCell::new(),
            displays: OnceCell::new(),
            menu: OnceCell::new(),
            on_touch: OnceCell::new(),
            skin: RefCell::new(skin.clone()),
            on_screen: RefCell::new(on_screen.clone()),
            frame: Cell::new(frame),
            drag_from: Cell::new(frame),
            deaf: Cell::new(false),
            dragged_now: Cell::new(false),
            dragged: Cell::default(),
            looking: Cell::default(),
            drawn: Cell::new(Instant::now()),
            worn: Cell::default(),
            hat: Cell::default(),
            rest: Cell::default(),
            saved_at,
            clock: OnceCell::new(),
            mover: RefCell::new(Mover::new([frame.x, frame.y])),
            on_arrive: RefCell::default(),
            started: Instant::now(),
            on_displays: OnceCell::new(),
            mini_edge: Cell::new(None),
            seam: Cell::new(None),
            walk: Cell::new(None),
            samples: RefCell::default(),
            fall: RefCell::default(),
            on_land: RefCell::default(),
            turns: Cell::new(false),
            hidden: Cell::new(false),
            pins: Cell::new(pins),
        });

        let weak = Rc::downgrade(&pet);
        let hit = HitPanel::new(mtm, pet.click_area(), move |input| {
            if let Some(pet) = weak.upgrade() {
                pet.on_input(input);
            }
        });
        let weak = Rc::downgrade(&pet);
        let displays = DisplayMonitor::new(mtm, move || {
            if let Some(pet) = weak.upgrade() {
                pet.stop_moving();
                match pet.on_displays.get() {
                    Some(react) => react(),
                    None => pet.keep_on_screen(),
                }
            }
        });
        let weak = Rc::downgrade(&pet);
        let clock = pet.panel.frame_clock(move || {
            if let Some(pet) = weak.upgrade() {
                pet.next_frame();
            }
        });
        pet.clock.get_or_init(|| clock);

        pet.draw(&skin, on_screen)?;
        pet.hit.get_or_init(|| hit);
        pet.show_windows();
        pet.displays.get_or_init(|| displays);
        Ok(pet)
    }

    /// For the right click. Only the first call counts.
    pub fn set_menu(
        &self,
        items: impl Fn() -> Vec<MenuItem> + 'static,
        choose: impl Fn(usize) + 'static,
    ) {
        self.menu
            .get_or_init(|| (Box::new(items), Box::new(choose)));
    }

    /// Hears about displays changing, instead of keeping the body on one. Only the first call
    /// counts.
    pub fn on_displays(&self, react: impl Fn() + 'static) {
        self.on_displays.get_or_init(|| Box::new(react));
    }

    /// Hears each time the window moves or changes size. Only the first call counts.
    pub fn on_moved(&self, react: impl Fn() + 'static) {
        self.on_moved.get_or_init(|| Box::new(react));
    }

    /// Where the body is on screen: the part that answers the mouse.
    pub fn body_on_screen(&self) -> Rect {
        self.click_area()
    }

    /// The body as it stands, the same for every drawing: what stays on the display.
    pub fn standing_body(&self) -> Rect {
        let frame = self.frame.get();
        let body = body(&self.skin.borrow(), frame.w);
        Rect {
            x: frame.x + body.x,
            y: frame.y + body.y,
            ..body
        }
    }

    /// What the HUD goes under and what the badge goes beside; the same for every drawing.
    pub fn standing_on_screen(&self) -> (Rect, Rect) {
        let frame = self.frame.get();
        let (shared, body) = self.skin.borrow().theme.standing(frame.w);
        let there = |area| {
            let area = rect(area);
            Rect {
                x: frame.x + area.x,
                y: frame.y + area.y,
                ..area
            }
        };
        let hud = shared.map_or_else(|| self.click_area(), there);
        (hud, there(body))
    }

    /// Hears about the mouse. Only the first call counts.
    pub fn on_touch(&self, react: impl Fn(Touch) + 'static) {
        self.on_touch.get_or_init(|| Box::new(react));
    }

    pub fn shown(&self) -> Shown {
        self.on_screen.borrow().shown
    }

    /// Mini mode's drawing on screen.
    pub fn mini(&self) -> Option<MiniState> {
        self.on_screen.borrow().mini
    }

    /// Whether this is the reaction on screen.
    pub fn is_over(&self, file: Option<&str>) -> bool {
        self.on_screen.borrow().over.as_deref() == file
    }

    /// Shows a state, or the drawing `over` it, or a drawing of mini mode instead. What it draws
    /// starts from its first frame, unless it is already playing.
    pub fn show(
        &self,
        shown: Shown,
        over: Option<String>,
        mini: Option<MiniState>,
    ) -> io::Result<()> {
        let skin = self.skin.borrow().clone();
        let before = self.on_screen.borrow().clone();
        let walk = self.walk.get();
        let files = files(&skin, shown, mini, walk);
        // One of several drawings stays until the state or the choice changes.
        let same_choice = before.shown.state == shown.state
            && before.mini == mini
            && self::files(&skin, before.shown, before.mini, before.walk) == files
            && files.contains(&before.resting);
        let resting = if same_choice {
            before.resting.clone()
        } else {
            pick(files)
        };
        let side = self.side();
        let canvas = |on_screen: &OnScreen| canvas(&skin, on_screen, side);
        let mut after = OnScreen {
            shown,
            resting,
            over,
            mini,
            mirrored: false,
            walk,
        };
        after.mirrored = self.is_mirrored(&skin, &after);
        if after.drawn(&skin) == before.drawn(&skin)
            && after.mirrored == before.mirrored
            && canvas(&after) == canvas(&before)
        {
            self.on_screen.replace(after);
            return Ok(());
        }
        self.draw(&skin, after)
    }

    /// Changes the theme. The state stays, and so does the pet's place. If the theme cannot be
    /// drawn, everything stays.
    pub fn set_skin(&self, skin: Skin) -> io::Result<()> {
        let (shown, mini, walk) = {
            let on_screen = self.on_screen.borrow();
            (on_screen.shown, on_screen.mini, on_screen.walk)
        };
        let mut on_screen = OnScreen {
            shown,
            resting: pick(files(&skin, shown, mini, walk)),
            over: None,
            mini,
            mirrored: false,
            walk,
        };
        on_screen.mirrored = self.is_mirrored(&skin, &on_screen);
        self.stop_moving();
        // First, because drawing also turns the eyes.
        let before = self.skin.replace(skin.clone());
        if let Err(error) = self.draw(&skin, on_screen) {
            self.skin.replace(before);
            return Err(error);
        }
        // The body may have another size.
        if self.mini_edge.get().is_none() {
            self.keep_on_screen();
        }
        Ok(())
    }

    /// Whether it stands still to save power.
    pub fn rests(&self) -> bool {
        self.rest.get().1
    }

    /// Stands still where that saves power, when it is time. Returns how long until then.
    /// `saves` is for the idle drawings, and `sleep_plays` lets the deep sleep go on.
    pub fn rest(&self, saves: bool, sleep_plays: bool) -> Option<Duration> {
        let (after, resting) = self.rest.get();
        let on_screen = self.on_screen.borrow();
        let may_rest = on_screen.over.is_none()
            && match on_screen.state() {
                State::Sleeping | State::Collapsing => !sleep_plays,
                State::Idle | State::Dozing => saves,
                _ => false,
            };
        let Some(after) = after.filter(|_| may_rest) else {
            if resting {
                self.rest.set((after, false));
                self.panel.end_rest();
            }
            return None;
        };
        if resting {
            return None;
        }
        let left =
            Duration::from_secs_f64(after / 1000.0).saturating_sub(self.drawn.get().elapsed());
        if !left.is_zero() {
            return Some(left);
        }
        self.panel.rest(after);
        self.rest.set((Some(after), true));
        None
    }

    /// The mouse moves with its button up.
    pub fn end_press(&self) {
        if let Some(hit) = self.hit.get() {
            hit.end_press();
        }
    }

    /// The theme, and its folder if it is an outside one.
    pub fn skin(&self) -> Skin {
        self.skin.borrow().clone()
    }

    /// ID of the current theme.
    pub fn theme(&self) -> String {
        self.skin.borrow().theme.id.clone()
    }

    /// Whether the drawing faces the other way, here and now.
    fn is_mirrored(&self, skin: &Skin, on_screen: &OnScreen) -> bool {
        let state = match on_screen.mini {
            Some(mini) => mini.name(),
            None if on_screen.walks() => "roam",
            None => on_screen.shown.state.name(),
        };
        let edge = self.mini_edge.get();
        let facing = Facing {
            mini_mode: edge.is_some(),
            mini_edge: edge.unwrap_or(Edge::Right),
            roam_heading_left: on_screen.walk == Some(true),
            file: on_screen.file(),
            on_right_half: self.on_right_half(),
        };
        skin.theme.is_mirrored(state, &facing)
    }

    /// Of the display the middle of the window is on.
    fn on_right_half(&self) -> bool {
        let Rect { x, y, w, h } = self.frame.get();
        let [x, y] = [x + w / 2.0, y + h / 2.0];
        let areas = work_areas(self.mtm);
        let contains = |a: &&Rect| (a.x..a.x + a.w).contains(&x) && (a.y..a.y + a.h).contains(&y);
        let distance = |a: &Rect| (a.x + a.w / 2.0 - x).hypot(a.y + a.h / 2.0 - y);
        let nearest = (areas.iter().find(contains)).or_else(|| {
            areas
                .iter()
                .min_by(|a, b| distance(a).total_cmp(&distance(b)))
        });
        nearest.is_some_and(|area| x > area.x + area.w / 2.0)
    }

    /// After the pet moved to the other half, or in or out of mini mode.
    fn face_again(&self) {
        let skin = self.skin.borrow().clone();
        let mut on_screen = self.on_screen.borrow().clone();
        let mirrored = self.is_mirrored(&skin, &on_screen);
        if mirrored != on_screen.mirrored {
            on_screen.mirrored = mirrored;
            report(self.draw(&skin, on_screen));
        }
    }

    fn dress(&self, clip: &mut Clip, skin: &Skin, file: &str, worn: Accessory) -> io::Result<()> {
        let folder = accessory(worn);
        let its = read_clip(&folder)?;
        let area = skin.theme.dress(clip, file, worn, &its, &folder);
        if worn.is_hat() {
            self.hat.set(area);
        }
        Ok(())
    }

    fn draw(&self, skin: &Skin, on_screen: OnScreen) -> io::Result<()> {
        let file = on_screen.drawn(skin);
        let dir = skin.clips.join(file);
        let mut clip = read_clip(&dir)?;
        self.hat.set(None);
        for worn in self.worn.get().all() {
            report(self.dress(&mut clip, skin, file, worn));
        }
        let fades = |file| {
            skin.theme
                .transitions
                .get(file)
                .copied()
                .unwrap_or_default()
        };
        let fade = Fade {
            before: fades(self.on_screen.borrow().file())[1],
            after: fades(on_screen.file())[0],
        };
        let area = canvas(skin, &on_screen, self.side());
        let turn_back = (skin.theme.glyph_flips()).map(|(id, width)| (id.to_owned(), width));
        self.panel
            .set_mirrored(on_screen.mirrored.then(|| turn_back.collect()));
        self.panel.end_rest();
        self.rest.set((self.rest.get().0, false));
        self.panel.load(&clip, &dir, area, fade)?;
        self.drawn.set(Instant::now());
        self.rest
            .set((rest_after_of(&clip, platform::motion().pet.ticks()), false));
        self.on_screen.replace(on_screen);
        // The new layers look straight ahead.
        self.looking.set([0.0; 2]);
        self.look(cursor_position(self.mtm));
        if let Some(hit) = self.hit.get() {
            hit.set_frame(self.click_area());
        }
        Ok(())
    }

    fn on_input(&self, input: PetInput) {
        let is_drag = matches!(
            input,
            PetInput::DragStart | PetInput::DragMove(_) | PetInput::DragEnd { .. }
        );
        if self.deaf.get() || (is_drag && self.mini_edge.get().is_some()) {
            return;
        }
        // One that began while it was deaf has nowhere to go on from.
        if is_drag && input != PetInput::DragStart && !self.dragged_now.get() {
            return;
        }
        match input {
            PetInput::Click([x, _]) => {
                let body = self.click_area();
                let side = if x < body.x + body.w / 2.0 {
                    Side::Left
                } else {
                    Side::Right
                };
                self.touched(Touch::Click(side));
            }
            PetInput::DragStart => {
                self.dragged_now.set(true);
                // Catches a falling pet, and ends the squash of a landing.
                self.stop_moving();
                self.panel.end_squash();
                self.samples.take();
                self.drag_from.set(self.frame.get());
                self.dragged.set((0.0, None));
                self.touched(Touch::Drag(None));
            }
            PetInput::DragMove([x, y]) => {
                // The cursor, not the window: that one may be stopped at the edge of the display.
                let cursor = cursor_position(self.mtm);
                self.samples.borrow_mut().record(cursor, self.ms());
                let from = self.drag_from.get();
                self.set_frame(Rect {
                    x: from.x + x,
                    y: from.y + y,
                    ..from
                });
                let (before, side) = self.dragged.get();
                let now = match x.total_cmp(&before) {
                    Ordering::Less => Some(Side::Left),
                    Ordering::Equal => side,
                    Ordering::Greater => Some(Side::Right),
                };
                self.dragged.set((x, now));
                if now != side {
                    self.touched(Touch::Drag(now));
                }
            }
            PetInput::DragEnd { let_go } => {
                self.dragged_now.set(false);
                let samples = self.samples.take();
                let throw = let_go
                    .then(|| samples.release(cursor_position(self.mtm), self.ms()))
                    .flatten();
                self.keep_on_screen();
                self.save_place();
                self.face_again();
                // Last: it may start mini mode, or a fall, from the place where the pet is.
                self.touched(Touch::DragEnd(throw));
            }
            PetInput::RightClick => {
                self.touched(Touch::RightClick);
                if let (Some(hit), Some((items, choose))) = (self.hit.get(), self.menu.get())
                    && let Some(index) = hit.popup_menu(items())
                {
                    choose(index);
                }
            }
        }
    }

    fn touched(&self, touch: Touch) {
        if let Some(react) = self.on_touch.get() {
            react(touch);
        }
    }

    /// Free roam walks, heading left or not; the next `show` draws it.
    pub fn set_walk(&self, walk: Option<bool>) {
        self.walk.set(walk);
    }

    /// The walk on screen is not the one set.
    pub fn walk_changed(&self) -> bool {
        self.on_screen.borrow().walk != self.walk.get()
    }

    /// Whether the mouse does nothing to it.
    pub fn set_deaf(&self, deaf: bool) {
        self.deaf.set(deaf);
        self.dragged_now.set(false);
    }

    /// Whether the window follows a path.
    pub fn is_moving(&self) -> bool {
        self.mover.borrow().is_moving()
    }

    pub fn is_falling(&self) -> bool {
        self.fall.borrow().is_some()
    }

    /// Where the pet lands on the display it is closest to, and the walls and the top a throw
    /// bounces off, in whole points.
    pub fn fall_room(&self) -> Option<(f64, Walls)> {
        self.room_in(&self.areas())
    }

    fn room_in(&self, areas: &[Rect]) -> Option<(f64, Walls)> {
        let body = self.held_body(self.side());
        let [min_x, max_x, min_y, max_y] = rest_range(self.window_at(), body, areas)?;
        let round = |n: f64| (n + 0.5).floor();
        let walls = Walls {
            min_x: round(min_x),
            max_x: round(max_x),
            min_y: round(min_y),
        };
        Some((round(max_y), walls))
    }

    /// The same for every display, for a throw that goes from one to another, and the body in
    /// the window.
    pub fn throw_rooms(&self) -> (Vec<Room>, [f64; 4]) {
        let each = screens(self.mtm).into_iter().zip(self.areas());
        let rooms = each.filter_map(|((bounds, _), area)| {
            let (floor_y, walls) = self.room_in(&[area])?;
            let Rect { x, y, w, h } = bounds;
            Some(Room {
                bounds: [x, y, w, h],
                walls,
                floor_y,
            })
        });
        let Rect { x, y, w, h } = self.held_body(self.side());
        (rooms.collect(), [x, y, w, h])
    }

    /// Lets the pet fall from where it is: `fall` gets that place and the time. `turns` lets the
    /// drawing spin. Returns whether it falls; `on_land` runs once when it ends.
    pub fn fall(
        &self,
        fall: impl FnOnce([f64; 2], f64) -> Option<Fall>,
        turns: bool,
        on_land: impl FnOnce(Option<f64>) + 'static,
    ) -> bool {
        self.stop_moving();
        let Some(fall) = fall(self.window_at(), self.ms()) else {
            return false;
        };
        self.fall.replace(Some(fall));
        self.on_land.replace(Some(Box::new(on_land)));
        self.turns.set(turns);
        if let Some(clock) = self.clock.get() {
            clock.start();
        }
        true
    }

    /// Squashes the drawing onto the floor, as hard as `intensity`, 0 to 1.
    pub fn squash(&self, intensity: f64) {
        let body = self.body_in_window();
        self.panel
            .squash(intensity, [self.side() / 2.0, body.y + body.h]);
    }

    /// The part that takes clicks, from the window's top left corner.
    fn body_in_window(&self) -> Rect {
        let (area, frame) = (self.click_area(), self.frame.get());
        Rect {
            x: area.x - frame.x,
            y: area.y - frame.y,
            ..area
        }
    }

    /// Around the middle of the body.
    fn turn(&self, degrees: Option<f64>) {
        let Some(degrees) = degrees.filter(|_| self.turns.get()) else {
            return;
        };
        self.set_turn(degrees);
    }

    /// Clockwise, around the middle of the body.
    pub fn set_turn(&self, degrees: f64) {
        let body = self.body_in_window();
        let middle = [body.x + body.w / 2.0, body.y + body.h / 2.0];
        self.panel.set_turn(degrees, middle);
    }

    /// Ends a fall where the pet is.
    fn stop_falling(&self) {
        let Some(mut fall) = self.fall.take() else {
            return;
        };
        self.turn(fall.stop());
        if let Some(land) = self.on_land.take() {
            land(None);
        }
    }

    fn fall_frame(&self, now: f64) {
        let (step, hit) = {
            let mut fall = self.fall.borrow_mut();
            let before = fall.as_ref().map_or(0, Fall::wall_hits);
            let step = fall.as_mut().map(|fall| fall.step(now));
            (step, fall.as_ref().map_or(0, Fall::wall_hits) > before)
        };
        if hit {
            self.touched(Touch::Wall);
        }
        let (at, rotation, landed) = match step {
            None | Some(FallStep::Hold) => return,
            Some(FallStep::Move { at, rotation }) => (at, rotation, None),
            Some(FallStep::Landed {
                at,
                rotation,
                intensity,
            }) => (at, rotation, Some(intensity)),
        };
        self.set_frame(Rect {
            x: at[0],
            y: at[1],
            ..self.frame.get()
        });
        self.turn(rotation);
        self.look(cursor_position(self.mtm));
        if landed.is_some() {
            self.fall.take();
            if let Some(clock) = self.clock.get() {
                clock.stop();
            }
            if let Some(land) = self.on_land.take() {
                land(landed);
            }
        }
    }

    /// Follows a path from where the window is. `path` gets that place and the time; `on_arrive`
    /// runs at its end, unless something stops it first. With Reduce Motion it goes straight to the end.
    pub fn go(&self, path: impl FnOnce([f64; 2], f64) -> Path, on_arrive: impl FnOnce() + 'static) {
        self.stop_falling();
        let now = self.ms();
        let Rect { x, y, .. } = self.frame.get();
        let mut mover = self.mover.borrow_mut();
        mover.place([x, y]);
        mover.go(path, now);
        if reduce_motion() {
            let end = mover.stop(f64::INFINITY);
            mover.place(end);
        }
        let moving = mover.is_moving();
        let end = mover.position(f64::INFINITY);
        drop(mover);
        if moving {
            self.on_arrive.replace(Some(Box::new(on_arrive)));
            if let Some(clock) = self.clock.get() {
                clock.start();
            }
        } else {
            self.stop_moving();
            self.set_frame(Rect {
                x: end[0],
                y: end[1],
                ..self.frame.get()
            });
            on_arrive();
        }
    }

    /// Ends the path where the window is now, without its `on_arrive`, or the fall.
    pub fn stop_moving(&self) {
        self.stop_falling();
        let now = self.ms();
        self.mover.borrow_mut().stop(now);
        self.on_arrive.take();
        if let Some(clock) = self.clock.get() {
            clock.stop();
        }
    }

    fn next_frame(&self) {
        let now = self.ms();
        if self.is_falling() {
            return self.fall_frame(now);
        }
        let (at, moving) = {
            let mut mover = self.mover.borrow_mut();
            (mover.frame(now), mover.is_moving())
        };
        if let Some([x, y]) = at {
            self.set_frame(Rect {
                x,
                y,
                ..self.frame.get()
            });
            self.look(cursor_position(self.mtm));
        }
        if !moving {
            if let Some(clock) = self.clock.get() {
                clock.stop();
            }
            if let Some(arrive) = self.on_arrive.take() {
                arrive();
            }
        }
    }

    fn ms(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.0
    }

    /// Whether the pet may go past the edges of the display, and over the Dock and the menu bar.
    pub fn set_pins(&self, pins: bool) {
        if self.pins.replace(pins) != pins && self.mini_edge.get().is_none() {
            self.stop_moving();
            self.keep_on_screen();
            self.save_place();
        }
    }

    /// Where the pet may be.
    fn areas(&self) -> Vec<Rect> {
        areas(self.mtm, self.pins.get())
    }

    /// The part of the window that stays there.
    fn held_body(&self, side: f64) -> Rect {
        held_body(&self.skin.borrow(), side, self.pins.get())
    }

    /// The tests the agent ran passed or failed.
    pub fn react_to_tests(&self, passed: bool) {
        if passed {
            self.panel.confetti();
        } else {
            let body = self.body_in_window();
            let middle = [body.x + body.w / 2.0, body.y + body.h / 2.0];
            self.panel.shake(middle);
        }
    }

    /// Moves to the closest place with the body fully on a display.
    pub fn keep_on_screen(&self) {
        let [x, y] = self.on_screen_place(self.window_at());
        self.set_frame(Rect {
            x,
            y,
            ..self.frame.get()
        });
    }

    /// The closest place to this one with the body fully on a display.
    pub fn on_screen_place(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let side = self.side();
        let body = self.held_body(side);
        let areas = self.areas();
        let frame = Rect {
            x,
            y,
            ..self.frame.get()
        };
        let Rect { x, y, .. } = place(Some(saved(frame)), [side, side], body, &areas);
        [x, y]
    }

    /// Side of the window, in points.
    pub fn side(&self) -> f64 {
        self.frame.get().w
    }

    /// The work area of the display the pet is closest to.
    pub fn work_area(&self) -> Option<Rect> {
        nearest(self.frame.get(), &work_areas(self.mtm))
    }

    /// Changes the size of the window. The middle of its lower edge stays, unless that would
    /// put the body off the display. Ends any movement.
    pub fn set_side(&self, side: f64) {
        if side == self.side() || !side.is_finite() || side <= 0.0 {
            return;
        }
        self.stop_moving();
        let frame = place(
            Some(saved(self.frame.get())),
            [side, side],
            self.held_body(side),
            &self.areas(),
        );
        self.set_frame(frame);
        // The drawing's place in the window follows the size.
        let skin = self.skin.borrow().clone();
        let on_screen = self.on_screen.borrow().clone();
        report(self.draw(&skin, on_screen));
    }

    /// Remembers where the pet is, for the next start.
    pub fn save_place(&self) {
        report(store_saved(&self.saved_at, &saved(self.frame.get())));
    }

    /// Puts the window there at once, which ends any path.
    pub fn place_at(&self, [x, y]: [f64; 2]) {
        self.stop_moving();
        self.set_frame(Rect {
            x,
            y,
            ..self.frame.get()
        });
    }

    /// Top left corner of the window.
    pub fn window_at(&self) -> [f64; 2] {
        let Rect { x, y, .. } = self.frame.get();
        [x, y]
    }

    /// The window: x, y, width, height.
    pub fn window(&self) -> [f64; 4] {
        let Rect { x, y, w, h } = self.frame.get();
        [x, y, w, h]
    }

    /// Mini mode at this edge: no dragging, no eyes following the cursor, and drawings facing
    /// the display.
    /// Hides or shows both windows. A hidden pet does not draw.
    pub fn set_hidden(&self, hidden: bool) {
        if self.hidden.replace(hidden) == hidden {
            return;
        }
        if hidden {
            self.stop_moving();
            self.panel.hide();
            if let Some(hit) = self.hit.get() {
                hit.hide();
            }
        } else {
            self.show_windows();
        }
    }

    pub fn is_hidden(&self) -> bool {
        self.hidden.get()
    }

    /// Colours the drawing through these steps; none takes the colour away. The drawing is
    /// loaded again with its new colours.
    pub fn set_tint(&self, steps: &[theme::ColorMatrix]) {
        self.panel.set_tint(steps);
        let skin = self.skin.borrow().clone();
        let on_screen = self.on_screen.borrow().clone();
        report(self.draw(&skin, on_screen));
    }

    /// Puts these on the pet, in place of what it wears.
    pub fn set_worn(&self, worn: Worn) {
        if self.worn.replace(worn) == worn {
            return;
        }
        let skin = self.skin.borrow().clone();
        let on_screen = self.on_screen.borrow().clone();
        report(self.draw(&skin, on_screen));
    }

    /// After the owner chose other motion.
    pub fn follow_motion(&self) {
        self.panel.follow_motion();
        let skin = self.skin.borrow().clone();
        let on_screen = self.on_screen.borrow().clone();
        report(self.draw(&skin, on_screen));
    }

    /// Above every window, or among them. Shown again so the new level takes effect at once.
    pub fn set_on_top(&self, on_top: bool) {
        self.panel.set_on_top(on_top);
        if let Some(hit) = self.hit.get() {
            hit.set_on_top(on_top);
        }
        if !self.hidden.get() {
            self.show_windows();
        }
    }

    /// The clicks' window goes over the drawing's.
    fn show_windows(&self) {
        self.panel.show();
        if let Some(hit) = self.hit.get() {
            hit.show();
        }
    }

    pub fn set_mini(&self, edge: Option<Edge>) {
        if self.mini_edge.replace(edge) == edge {
            return;
        }
        if edge.is_some() {
            self.looking.set([0.0; 2]);
        }
        self.face_again();
    }

    /// Cuts the window at this x of the screen, keeping the side toward `edge`'s display.
    pub fn set_seam(&self, seam: Option<(f64, Edge)>) {
        self.seam.set(seam);
        self.set_frame(self.frame.get());
    }

    /// Whether the cursor is over the part that takes clicks.
    pub fn is_under(&self, [x, y]: [f64; 2]) -> bool {
        let area = self.click_area();
        (area.x..=area.x + area.w).contains(&x) && (area.y..=area.y + area.h).contains(&y)
    }

    /// How long a drawing of the current theme plays, in milliseconds.
    pub fn length_of(&self, file: &str) -> Option<f64> {
        let dir = self.skin.borrow().clips.join(file);
        Some(read_clip(&dir).ok()?.duration_ms).filter(|ms| ms.is_finite() && *ms > 0.0)
    }

    fn set_frame(&self, frame: Rect) {
        self.frame.set(frame);
        self.panel.set_frame(frame);
        self.panel.set_visible_part(self.visible_part());
        if let Some(hit) = self.hit.get() {
            hit.set_frame(self.click_area());
        }
        if let Some(moved) = self.on_moved.get() {
            moved();
        }
    }

    /// From the left edge of the window, while it is cut at a seam.
    fn visible_part(&self) -> Option<[f64; 2]> {
        let (seam, edge) = self.seam.get()?;
        let Rect { x, y, w, .. } = self.frame.get();
        let shown = Mini::visible_part([x, y], w, edge, seam) * w;
        Some(match edge {
            Edge::Right => [0.0, shown],
            Edge::Left => [w - shown, w],
        })
    }

    /// On the display.
    fn click_area(&self) -> Rect {
        let on_screen = self.on_screen.borrow();
        let theme = &self.skin.borrow().theme;
        // From the drawing's own file: a variant only turns its text.
        let frame = self.frame.get();
        let area = {
            let (state, file) = (on_screen.state(), on_screen.file());
            theme.hit_rect_wearing(state, file, frame.w, self.hat.get())
        };
        let mut area = mirrored_rect(rect(area), on_screen.mirrored, frame.w);
        if let Some([left, right]) = self.visible_part() {
            let start = area.x.max(left);
            area.w = (area.x + area.w).min(right) - start;
            area.w = area.w.max(0.0);
            area.x = start;
        }
        Rect {
            x: frame.x + area.x,
            y: frame.y + area.y,
            ..area
        }
    }

    /// From the middle between the eyes, in points.
    pub fn distance(&self, cursor: [f64; 2]) -> [f64; 2] {
        let on_screen = self.on_screen.borrow();
        let theme = &self.skin.borrow().theme;
        let frame = self.frame.get();
        let center = theme.eye_center(on_screen.state(), on_screen.file(), frame.w);
        let [x, y] = mirrored_point(center, on_screen.mirrored, frame.w);
        [cursor[0] - frame.x - x, cursor[1] - frame.y - y]
    }

    /// Turns the eyes, where the theme lets them follow the cursor.
    pub fn look_ahead(&self) {
        if self.looking.replace([0.0; 2]) != [0.0; 2] {
            self.panel.set_layer_offset("eyes-js", 0.0, 0.0);
            self.panel.set_layer_offset("body-js", 0.0, 0.0);
            self.panel.set_layer_stretch("shadow-js", 1.0, 0.0);
        }
    }

    /// No other idle drawing was chosen: the eyes follow the cursor, and it can get dizzy.
    pub fn rests_as_drawn(&self) -> bool {
        self.skin.borrow().theme.rests_as_drawn()
    }

    pub fn look(&self, cursor: [f64; 2]) {
        let on_screen = self.on_screen.borrow();
        let theme = &self.skin.borrow().theme;
        let mini = on_screen.mini.is_some() || self.mini_edge.get().is_some();
        if mini || on_screen.over.is_some() || !theme.follows_cursor(on_screen.state()) {
            return;
        }
        let eyes = &theme.eye_tracking;
        let offset = eye_offset(self.distance(cursor), [0.0; 2], eyes.max_offset);
        let offset = drawn_offset(offset, on_screen.mirrored);
        if self.looking.replace(offset) != offset {
            let [x, y] = body_offset(offset, eyes.body_scale);
            let (width, moves) = shadow(x, eyes.shadow_stretch, eyes.shadow_shift);
            self.panel.set_layer_offset("eyes-js", offset[0], offset[1]);
            self.panel.set_layer_offset("body-js", x, y);
            self.panel.set_layer_stretch("shadow-js", width, moves);
        }
    }
}

/// The part that stays on a display, the same for every state, in a window of this side.
fn held_body(skin: &Skin, side: f64, pins: bool) -> Rect {
    let body = body(skin, side);
    if pins { pinned_body(body, side) } else { body }
}

fn areas(mtm: MainThreadMarker, pins: bool) -> Vec<Rect> {
    if pins {
        screens(mtm).into_iter().map(|(bounds, _)| bounds).collect()
    } else {
        work_areas(mtm)
    }
}

fn body(skin: &Skin, side: f64) -> Rect {
    let idle = &skin.theme.files_for(State::Idle.into())[0];
    rect(skin.theme.hit_rect(State::Idle, idle, side))
}

/// Where the drawing goes before it is turned: turning it moves everything with it.
fn canvas(skin: &Skin, on_screen: &OnScreen, side: f64) -> Rect {
    let state = on_screen.state();
    rect(skin.theme.canvas_rect(state, on_screen.drawn(skin), side))
}

/// Turned around the middle of a window of this side.
fn mirrored_rect(area: Rect, mirrored: bool, side: f64) -> Rect {
    let x = if mirrored {
        side - area.x - area.w
    } else {
        area.x
    };
    Rect { x, ..area }
}

fn mirrored_point([x, y]: [f64; 2], mirrored: bool, side: f64) -> [f64; 2] {
    [if mirrored { side - x } else { x }, y]
}

/// The work area closest to the middle of the window.
fn nearest(frame: Rect, areas: &[Rect]) -> Option<Rect> {
    platform::nearest_display(frame, areas).map(|at| areas[at])
}

/// How far the layers move in their own drawing for the eyes to move by `offset` on screen.
fn drawn_offset([x, y]: [f64; 2], mirrored: bool) -> [f64; 2] {
    [if mirrored { -x } else { x }, y]
}

fn rect([x, y, w, h]: [f64; 4]) -> Rect {
    Rect { x, y, w, h }
}

fn saved(Rect { x, y, w, .. }: Rect) -> Saved {
    Saved { x, y, side: w }
}

/// Any of them.
fn pick(files: &[String]) -> String {
    files[(random() * files.len() as f64) as usize % files.len()].clone()
}

/// From 0 to 1, without 1.
pub fn random() -> f64 {
    // The standard library has no random numbers, but its hash maps start with one.
    (RandomState::new().hash_one(0) >> 11) as f64 / (1_u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mirrored_click_area() {
        let area = Rect {
            x: 50.0,
            y: 100.0,
            w: 60.0,
            h: 40.0,
        };
        assert_eq!(mirrored_rect(area, false, 240.0), area);
        let turned = mirrored_rect(area, true, 240.0);
        assert_eq!(
            [turned.x, turned.y, turned.w, turned.h],
            [130.0, 100.0, 60.0, 40.0]
        );
        assert_eq!(mirrored_rect(turned, true, 240.0), area);
        // The middle of the window stays.
        let middle = Rect {
            x: 100.0,
            w: 40.0,
            ..area
        };
        assert_eq!(mirrored_rect(middle, true, 240.0), middle);
    }

    #[test]
    fn mirrored_eyes_still_look_at_the_cursor() {
        // The cursor is to the right of the eyes, on screen.
        let offset = [3.0, -1.0];
        assert_eq!(drawn_offset(offset, false), offset);
        // A mirrored drawing turns its own right into the screen's left, so it moves the other way.
        assert_eq!(drawn_offset(offset, true), [-3.0, -1.0]);
        // The eyes are found where they are drawn.
        assert_eq!(mirrored_point([40.0, 80.0], true, 240.0), [200.0, 80.0]);
        assert_eq!(mirrored_point([40.0, 80.0], false, 240.0), [40.0, 80.0]);
    }
}
