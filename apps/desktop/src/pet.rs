use crate::report;
use crate::themes::Skin;
use anim::{body_offset, eye_offset};
use clawd_core::{Shown, State};
use objc2::MainThreadMarker;
use platform::macos::{DisplayMonitor, HitPanel, PetPanel, cursor_position, work_areas};
use platform::{MenuItem, PetInput, Rect, Saved, load_saved, place, store_saved};
use std::cell::{Cell, OnceCell, RefCell};
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::path::PathBuf;
use std::rc::Rc;
use theme::WINDOW;

const SIZE: [f64; 2] = [WINDOW, WINDOW];

type Items = Box<dyn Fn() -> Vec<MenuItem>>;
type Choose = Box<dyn Fn(usize)>;

/// What the window shows.
#[derive(Clone, PartialEq)]
struct OnScreen {
    shown: Shown,
    file: String,
}

/// The pet's window: draws a clip, can be dragged, looks at the cursor and opens the menu.
pub struct Pet {
    mtm: MainThreadMarker,
    panel: PetPanel,
    hit: OnceCell<HitPanel>,
    displays: OnceCell<DisplayMonitor>,
    menu: OnceCell<(Items, Choose)>,
    skin: RefCell<Skin>,
    on_screen: RefCell<OnScreen>,
    frame: Cell<Rect>,
    drag_from: Cell<Rect>,
    looking: Cell<[f64; 2]>,
    saved_at: PathBuf,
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
            file: pick(skin.theme.files_for(shown)),
        };
        let pet = Rc::new(Self {
            mtm,
            panel: PetPanel::new(mtm, frame),
            hit: OnceCell::new(),
            displays: OnceCell::new(),
            menu: OnceCell::new(),
            skin: RefCell::new(skin.clone()),
            on_screen: RefCell::new(on_screen.clone()),
            frame: Cell::new(frame),
            drag_from: Cell::new(frame),
            looking: Cell::default(),
            saved_at,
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
                pet.move_to(pet.frame.get());
            }
        });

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

    /// Shows a state. What it draws starts from its first frame, unless it is already playing.
    pub fn show(&self, shown: Shown) -> io::Result<()> {
        let skin = self.skin.borrow().clone();
        let before = self.on_screen.borrow().clone();
        let files = skin.theme.files_for(shown);
        // One of several drawings stays until the state or the choice changes.
        let same_choice = before.shown.state == shown.state
            && skin.theme.files_for(before.shown) == files
            && files.contains(&before.file);
        let file = if same_choice {
            before.file.clone()
        } else {
            pick(files)
        };
        let canvas = |on_screen: &OnScreen| canvas(&skin, on_screen);
        let after = OnScreen { shown, file };
        if after.file == before.file && canvas(&after) == canvas(&before) {
            self.on_screen.replace(after);
            return Ok(());
        }
        self.draw(&skin, after)
    }

    /// Changes the theme. The state stays, and so does the pet's place. If the theme cannot be
    /// drawn, everything stays.
    pub fn set_skin(&self, skin: Skin) -> io::Result<()> {
        let shown = self.on_screen.borrow().shown;
        let file = pick(skin.theme.files_for(shown));
        // First, because drawing also turns the eyes.
        let before = self.skin.replace(skin.clone());
        if let Err(error) = self.draw(&skin, OnScreen { shown, file }) {
            self.skin.replace(before);
            return Err(error);
        }
        // The body may have another size.
        self.move_to(self.frame.get());
        Ok(())
    }

    /// ID of the current theme.
    pub fn theme(&self) -> String {
        self.skin.borrow().theme.id.clone()
    }

    fn draw(&self, skin: &Skin, on_screen: OnScreen) -> io::Result<()> {
        let dir = skin.clips.join(&on_screen.file);
        let clip = serde_json::from_slice(&std::fs::read(dir.join("clip.json"))?)?;
        self.panel.load(&clip, &dir, canvas(skin, &on_screen))?;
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
        match input {
            // Reactions come with the themes.
            PetInput::Click | PetInput::DoubleClick => {}
            PetInput::DragStart => self.drag_from.set(self.frame.get()),
            PetInput::DragMove([x, y]) => {
                let from = self.drag_from.get();
                self.set_frame(Rect {
                    x: from.x + x,
                    y: from.y + y,
                    ..from
                });
            }
            PetInput::DragEnd => {
                self.move_to(self.frame.get());
                let saved = saved(self.frame.get());
                report(store_saved(&self.saved_at, &saved));
            }
            PetInput::RightClick => {
                if let (Some(hit), Some((items, choose))) = (self.hit.get(), self.menu.get())
                    && let Some(index) = hit.popup_menu(items())
                {
                    choose(index);
                }
            }
        }
    }

    /// Moves to the closest place with the body fully on a display.
    fn move_to(&self, frame: Rect) {
        let body = body(&self.skin.borrow());
        let areas = work_areas(self.mtm);
        self.set_frame(place(Some(saved(frame)), SIZE, body, &areas));
    }

    fn set_frame(&self, frame: Rect) {
        self.frame.set(frame);
        self.panel.set_frame(frame);
        if let Some(hit) = self.hit.get() {
            hit.set_frame(self.click_area());
        }
    }

    /// On the display.
    fn click_area(&self) -> Rect {
        let on_screen = self.on_screen.borrow();
        let theme = &self.skin.borrow().theme;
        let area = theme.hit_rect(on_screen.shown.state, &on_screen.file, WINDOW);
        let (area, frame) = (rect(area), self.frame.get());
        Rect {
            x: frame.x + area.x,
            y: frame.y + area.y,
            ..area
        }
    }

    /// Turns the eyes, where the theme lets them follow the cursor.
    pub fn look(&self, cursor: [f64; 2]) {
        let on_screen = self.on_screen.borrow();
        let theme = &self.skin.borrow().theme;
        let state = on_screen.shown.state;
        if !theme.follows_cursor(state) {
            return;
        }
        let frame = self.frame.get();
        let [x, y] = theme.eye_center(state, &on_screen.file, WINDOW);
        let eyes = &theme.eye_tracking;
        let offset = eye_offset(cursor, [frame.x + x, frame.y + y], eyes.max_offset);
        if self.looking.replace(offset) != offset {
            let [x, y] = body_offset(offset, eyes.body_scale);
            self.panel.set_layer_offset("eyes-js", offset[0], offset[1]);
            self.panel.set_layer_offset("body-js", x, y);
        }
    }
}

/// The part that stays on a display, the same for every state.
fn body(skin: &Skin) -> Rect {
    let idle = &skin.theme.files_for(State::Idle.into())[0];
    rect(skin.theme.hit_rect(State::Idle, idle, WINDOW))
}

fn canvas(skin: &Skin, on_screen: &OnScreen) -> Rect {
    let state = on_screen.shown.state;
    rect(skin.theme.canvas_rect(state, &on_screen.file, WINDOW))
}

fn rect([x, y, w, h]: [f64; 4]) -> Rect {
    Rect { x, y, w, h }
}

fn saved(Rect { x, y, .. }: Rect) -> Saved {
    Saved { x, y, side: WINDOW }
}

/// Any of them.
fn pick(files: &[String]) -> String {
    // The standard library has no random numbers, but its hash maps start with one.
    let random = RandomState::new().hash_one(0);
    files[random as usize % files.len()].clone()
}
