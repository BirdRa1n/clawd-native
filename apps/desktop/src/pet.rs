use crate::report;
use anim::{body_offset, eye_offset};
use objc2::MainThreadMarker;
use platform::macos::{DisplayMonitor, HitPanel, PetPanel, cursor_position, work_areas};
use platform::{PetInput, Rect, Saved, load_saved, place, store_saved};
use std::cell::{Cell, OnceCell};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const SIZE: [f64; 2] = [128.0, 128.0];
// The test character, in points: its canvas of 64 units fills the window.
const CANVAS: Rect = Rect {
    x: 0.0,
    y: 0.0,
    w: 128.0,
    h: 128.0,
};
const BODY: Rect = Rect {
    x: 24.0,
    y: 20.0,
    w: 80.0,
    h: 96.0,
};
const EYES: [f64; 2] = [64.0, 80.0];
const MAX_EYE_OFFSET: f64 = 3.0;
const BODY_SCALE: f64 = 0.33;

type Titles = Box<dyn Fn() -> Vec<String>>;
type Choose = Box<dyn Fn(usize)>;

/// The pet's window: draws a clip, can be dragged, looks at the cursor and opens the menu.
pub struct Pet {
    mtm: MainThreadMarker,
    panel: PetPanel,
    hit: OnceCell<HitPanel>,
    displays: OnceCell<DisplayMonitor>,
    menu: OnceCell<(Titles, Choose)>,
    clip: Cell<&'static str>,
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
        clip: &'static str,
    ) -> io::Result<Rc<Self>> {
        let frame = place(load_saved(&saved_at), SIZE, BODY, &work_areas(mtm));
        let pet = Rc::new(Self {
            mtm,
            panel: PetPanel::new(mtm, frame),
            hit: OnceCell::new(),
            displays: OnceCell::new(),
            menu: OnceCell::new(),
            clip: Cell::new(""),
            frame: Cell::new(frame),
            drag_from: Cell::new(frame),
            looking: Cell::default(),
            saved_at,
        });

        let weak = Rc::downgrade(&pet);
        let hit = HitPanel::new(mtm, body_at(frame), move |input| {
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

        pet.show(clip)?;
        pet.panel.show();
        pet.hit.get_or_init(|| hit).show();
        pet.displays.get_or_init(|| displays);
        Ok(pet)
    }

    /// For the right click. Only the first call counts.
    pub fn set_menu(
        &self,
        titles: impl Fn() -> Vec<String> + 'static,
        choose: impl Fn(usize) + 'static,
    ) {
        self.menu
            .get_or_init(|| (Box::new(titles), Box::new(choose)));
    }

    /// Plays a clip from its first frame, unless it is already playing.
    pub fn show(&self, clip: &'static str) -> io::Result<()> {
        if self.clip.get() == clip {
            return Ok(());
        }
        let dir = Path::new(env!("OUT_DIR")).join(clip);
        let content = serde_json::from_slice(&std::fs::read(dir.join("clip.json"))?)?;
        self.panel.load(&content, &dir, CANVAS)?;
        self.clip.set(clip);
        // The new layers look straight ahead.
        self.looking.set([0.0; 2]);
        self.look(cursor_position(self.mtm));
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
                let Rect { x, y, .. } = self.frame.get();
                report(store_saved(&self.saved_at, &Saved { x, y }));
            }
            PetInput::RightClick => {
                if let (Some(hit), Some((titles, choose))) = (self.hit.get(), self.menu.get())
                    && let Some(index) = hit.popup_menu(titles())
                {
                    choose(index);
                }
            }
        }
    }

    /// Moves to the closest place that is fully on a display.
    fn move_to(&self, Rect { x, y, .. }: Rect) {
        self.set_frame(place(
            Some(Saved { x, y }),
            SIZE,
            BODY,
            &work_areas(self.mtm),
        ));
    }

    fn set_frame(&self, frame: Rect) {
        self.frame.set(frame);
        self.panel.set_frame(frame);
        if let Some(hit) = self.hit.get() {
            hit.set_frame(body_at(frame));
        }
    }

    /// Turns the eyes, if the clip has any that move.
    pub fn look(&self, cursor: [f64; 2]) {
        let frame = self.frame.get();
        let eyes = [frame.x + EYES[0], frame.y + EYES[1]];
        let offset = eye_offset(cursor, eyes, MAX_EYE_OFFSET);
        if self.looking.replace(offset) != offset {
            let [x, y] = body_offset(offset, BODY_SCALE);
            self.panel.set_layer_offset("eyes-js", offset[0], offset[1]);
            self.panel.set_layer_offset("body-js", x, y);
        }
    }
}

fn body_at(frame: Rect) -> Rect {
    Rect {
        x: frame.x + BODY.x,
        y: frame.y + BODY.y,
        ..BODY
    }
}
