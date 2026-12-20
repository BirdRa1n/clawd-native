use crate::report;
use crate::themes::Skin;
use anim::{Clip, body_offset, eye_offset, rest_after, shadow};
use clawd_core::{Edge, Mini, MiniState, Mover, Path, Shown, Side, State};
use objc2::MainThreadMarker;
use platform::macos::{
    DisplayMonitor, Fade, FrameClock, HitPanel, PetPanel, cursor_position, reduce_motion,
    work_areas,
};
use platform::{MenuItem, PetInput, Rect, Saved, load_saved, place, store_saved};
use std::cell::{Cell, OnceCell, RefCell};
use std::cmp::Ordering;
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use theme::WINDOW;

const SIZE: [f64; 2] = [WINDOW, WINDOW];

type Items = Box<dyn Fn() -> Vec<MenuItem>>;
type Choose = Box<dyn Fn(usize)>;
type OnTouch = Box<dyn Fn(Touch)>;
type OnArrive = Box<dyn FnOnce()>;
type OnDisplays = Box<dyn Fn()>;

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
}

impl OnScreen {
    fn file(&self) -> &str {
        self.over.as_deref().unwrap_or(&self.resting)
    }

    /// The state whose rules place the drawing.
    fn state(&self) -> State {
        self.mini.map_or(self.shown.state, MiniState::as_state)
    }
}

/// The drawings to choose from.
fn files(skin: &Skin, shown: Shown, mini: Option<MiniState>) -> &[String] {
    match mini {
        Some(mini) => skin.theme.mini_files(mini),
        None => skin.theme.files_for(shown),
    }
}

/// What the mouse does to the pet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    /// On this half of the body.
    Click(Side),
    /// Starts or changes direction.
    Drag(Option<Side>),
    DragEnd,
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
    /// How far the drag went sideways, and the direction of its last step.
    dragged: Cell<(f64, Option<Side>)>,
    looking: Cell<[f64; 2]>,
    drawn: Cell<Instant>,
    /// How long after that the drawing may stand still, and whether it does.
    rest: Cell<(Option<f64>, bool)>,
    saved_at: PathBuf,
    /// Only while the window follows a path.
    clock: OnceCell<FrameClock>,
    mover: RefCell<Mover>,
    on_arrive: RefCell<Option<OnArrive>>,
    started: Instant,
    on_displays: OnceCell<OnDisplays>,
    /// In mini mode the pet cannot be dragged.
    mini_input: Cell<bool>,
    /// The x where the window is cut, and the side of the display it is on.
    seam: Cell<Option<(f64, Edge)>>,
}

impl Pet {
    /// `saved_at` remembers the position.
    pub fn new(
        mtm: MainThreadMarker,
        saved_at: PathBuf,
        skin: Skin,
        shown: Shown,
    ) -> io::Result<Rc<Self>> {
        let frame = place(load_saved(&saved_at), SIZE, body(&skin), &work_areas(mtm));
        let on_screen = OnScreen {
            shown,
            resting: pick(skin.theme.files_for(shown)),
            over: None,
            mini: None,
        };
        let pet = Rc::new(Self {
            mtm,
            panel: PetPanel::new(mtm, frame),
            hit: OnceCell::new(),
            displays: OnceCell::new(),
            menu: OnceCell::new(),
            on_touch: OnceCell::new(),
            skin: RefCell::new(skin.clone()),
            on_screen: RefCell::new(on_screen.clone()),
            frame: Cell::new(frame),
            drag_from: Cell::new(frame),
            dragged: Cell::default(),
            looking: Cell::default(),
            drawn: Cell::new(Instant::now()),
            rest: Cell::default(),
            saved_at,
            clock: OnceCell::new(),
            mover: RefCell::new(Mover::new([frame.x, frame.y])),
            on_arrive: RefCell::default(),
            started: Instant::now(),
            on_displays: OnceCell::new(),
            mini_input: Cell::new(false),
            seam: Cell::new(None),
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
        pet.panel.show();
        pet.hit.get_or_init(|| hit).show();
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
        let files = files(&skin, shown, mini);
        // One of several drawings stays until the state or the choice changes.
        let same_choice = before.shown.state == shown.state
            && before.mini == mini
            && self::files(&skin, before.shown, before.mini) == files
            && files.contains(&before.resting);
        let resting = if same_choice {
            before.resting.clone()
        } else {
            pick(files)
        };
        let canvas = |on_screen: &OnScreen| canvas(&skin, on_screen);
        let after = OnScreen {
            shown,
            resting,
            over,
            mini,
        };
        if after.file() == before.file() && canvas(&after) == canvas(&before) {
            self.on_screen.replace(after);
            return Ok(());
        }
        self.draw(&skin, after)
    }

    /// Changes the theme. The state stays, and so does the pet's place. If the theme cannot be
    /// drawn, everything stays.
    pub fn set_skin(&self, skin: Skin) -> io::Result<()> {
        let (shown, mini) = {
            let on_screen = self.on_screen.borrow();
            (on_screen.shown, on_screen.mini)
        };
        let on_screen = OnScreen {
            shown,
            resting: pick(files(&skin, shown, mini)),
            over: None,
            mini,
        };
        self.stop_moving();
        // First, because drawing also turns the eyes.
        let before = self.skin.replace(skin.clone());
        if let Err(error) = self.draw(&skin, on_screen) {
            self.skin.replace(before);
            return Err(error);
        }
        // The body may have another size.
        if !self.mini_input.get() {
            self.keep_on_screen();
        }
        Ok(())
    }

    /// Stands still where that saves power, when it is time. Returns how long until then.
    pub fn rest(&self, low_power: bool) -> Option<Duration> {
        let (after, resting) = self.rest.get();
        let on_screen = self.on_screen.borrow();
        let may_rest = on_screen.over.is_none()
            && match on_screen.state() {
                State::Sleeping | State::Collapsing => true,
                State::Idle | State::Dozing => low_power,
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

    fn draw(&self, skin: &Skin, on_screen: OnScreen) -> io::Result<()> {
        let dir = skin.clips.join(on_screen.file());
        let clip: Clip = serde_json::from_slice(&std::fs::read(dir.join("clip.json"))?)?;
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
        let area = canvas(skin, &on_screen);
        self.panel.end_rest();
        self.rest.set((self.rest.get().0, false));
        self.panel.load(&clip, &dir, area, fade)?;
        self.drawn.set(Instant::now());
        self.rest.set((rest_after(&clip), false));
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
            PetInput::DragStart | PetInput::DragMove(_) | PetInput::DragEnd
        );
        if is_drag && self.mini_input.get() {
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
                self.stop_moving();
                self.drag_from.set(self.frame.get());
                self.dragged.set((0.0, None));
                self.touched(Touch::Drag(None));
            }
            PetInput::DragMove([x, y]) => {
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
            PetInput::DragEnd => {
                self.keep_on_screen();
                self.save_place();
                // Last: it may start mini mode from the place where the pet landed.
                self.touched(Touch::DragEnd);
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

    /// Whether the window follows a path.
    #[expect(dead_code, reason = "free roam uses it")]
    pub fn is_moving(&self) -> bool {
        self.mover.borrow().is_moving()
    }

    /// Follows a path from where the window is. `path` gets that place and the time; `on_arrive`
    /// runs at its end, unless something stops it first. With Reduce Motion it goes straight to the end.
    pub fn go(&self, path: impl FnOnce([f64; 2], f64) -> Path, on_arrive: impl FnOnce() + 'static) {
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

    /// Ends the path where the window is now, without its `on_arrive`.
    pub fn stop_moving(&self) {
        let now = self.ms();
        self.mover.borrow_mut().stop(now);
        self.on_arrive.take();
        if let Some(clock) = self.clock.get() {
            clock.stop();
        }
    }

    fn next_frame(&self) {
        let now = self.ms();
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
        let body = body(&self.skin.borrow());
        let areas = work_areas(self.mtm);
        let frame = Rect {
            x,
            y,
            ..self.frame.get()
        };
        let Rect { x, y, .. } = place(Some(saved(frame)), SIZE, body, &areas);
        [x, y]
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

    /// Mini mode: no dragging, no eyes following the cursor.
    pub fn set_mini_input(&self, on: bool) {
        self.mini_input.set(on);
        if on {
            self.looking.set([0.0; 2]);
        }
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
        let clip: Clip =
            serde_json::from_slice(&std::fs::read(dir.join("clip.json")).ok()?).ok()?;
        Some(clip.duration_ms).filter(|ms| ms.is_finite() && *ms > 0.0)
    }

    fn set_frame(&self, frame: Rect) {
        self.frame.set(frame);
        self.panel.set_frame(frame);
        self.panel.set_visible_part(self.visible_part());
        if let Some(hit) = self.hit.get() {
            hit.set_frame(self.click_area());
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
        let area = theme.hit_rect(on_screen.state(), on_screen.file(), WINDOW);
        let (mut area, frame) = (rect(area), self.frame.get());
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
        let [x, y] = theme.eye_center(on_screen.state(), on_screen.file(), WINDOW);
        [cursor[0] - frame.x - x, cursor[1] - frame.y - y]
    }

    /// Turns the eyes, where the theme lets them follow the cursor.
    pub fn look(&self, cursor: [f64; 2]) {
        let on_screen = self.on_screen.borrow();
        let theme = &self.skin.borrow().theme;
        let mini = on_screen.mini.is_some() || self.mini_input.get();
        if mini || on_screen.over.is_some() || !theme.follows_cursor(on_screen.state()) {
            return;
        }
        let eyes = &theme.eye_tracking;
        let offset = eye_offset(self.distance(cursor), [0.0; 2], eyes.max_offset);
        if self.looking.replace(offset) != offset {
            let [x, y] = body_offset(offset, eyes.body_scale);
            let (width, moves) = shadow(x, eyes.shadow_stretch, eyes.shadow_shift);
            self.panel.set_layer_offset("eyes-js", offset[0], offset[1]);
            self.panel.set_layer_offset("body-js", x, y);
            self.panel.set_layer_stretch("shadow-js", width, moves);
        }
    }
}

/// The part that stays on a display, the same for every state.
fn body(skin: &Skin) -> Rect {
    let idle = &skin.theme.files_for(State::Idle.into())[0];
    rect(skin.theme.hit_rect(State::Idle, idle, WINDOW))
}

fn canvas(skin: &Skin, on_screen: &OnScreen) -> Rect {
    let state = on_screen.state();
    rect(skin.theme.canvas_rect(state, on_screen.file(), WINDOW))
}

fn rect([x, y, w, h]: [f64; 4]) -> Rect {
    Rect { x, y, w, h }
}

fn saved(Rect { x, y, .. }: Rect) -> Saved {
    Saved { x, y, side: WINDOW }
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
