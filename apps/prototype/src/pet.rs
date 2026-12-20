use anim::{body_offset, eye_offset};
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use platform::macos::{
    CursorMonitor, DisplayMonitor, HitPanel, PetPanel, StatusItem, cursor_position, work_areas,
};
use platform::{PetInput, Rect, Saved, hit_rect, load_saved, place, store_saved};
use std::cell::{Cell, OnceCell, RefCell};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const SIZE: [f64; 2] = [128.0, 128.0];
// The test character, in viewBox units.
const VIEW_BOX: [f64; 4] = [0.0, 0.0, 64.0, 64.0];
const BODY: [f64; 4] = [12.0, 10.0, 40.0, 48.0];
const EYES: [f64; 2] = [32.0, 40.0];
const MAX_EYE_OFFSET: f64 = 3.0;
const BODY_SCALE: f64 = 0.33;

pub struct Pet {
    mtm: MainThreadMarker,
    panel: PetPanel,
    hit: OnceCell<HitPanel>,
    displays: OnceCell<DisplayMonitor>,
    status_item: OnceCell<StatusItem>,
    /// Only while awake.
    cursor: RefCell<Option<CursorMonitor>>,
    frame: Cell<Rect>,
    drag_from: Cell<Rect>,
    looking: Cell<[f64; 2]>,
    saved_at: PathBuf,
    open_screen: Option<Box<dyn Fn()>>,
}

impl Pet {
    /// `open_screen` adds a menu item for it.
    pub fn start(
        mtm: MainThreadMarker,
        open_screen: Option<Box<dyn Fn()>>,
    ) -> io::Result<Rc<Self>> {
        let home = std::env::home_dir().ok_or_else(|| io::Error::other("no home folder"))?;
        let saved_at = home.join(".clawd-native/prototype.json");
        let frame = place(load_saved(&saved_at), SIZE, &work_areas(mtm));
        let pet = Rc::new(Self {
            mtm,
            panel: PetPanel::new(mtm, frame),
            hit: OnceCell::new(),
            displays: OnceCell::new(),
            status_item: OnceCell::new(),
            cursor: RefCell::default(),
            frame: Cell::new(frame),
            drag_from: Cell::new(frame),
            looking: Cell::default(),
            saved_at,
            open_screen,
        });

        let weak = Rc::downgrade(&pet);
        let hit = HitPanel::new(mtm, hit_rect(frame, VIEW_BOX, BODY), move |input| {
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

        let (shown, choosing) = (Rc::downgrade(&pet), Rc::downgrade(&pet));
        let status_item = StatusItem::new(
            mtm,
            include_bytes!("../../../assets/test-pet/menu-bar.svg"),
            "Clawd Native",
            move || {
                shown
                    .upgrade()
                    .map_or_else(Vec::new, |pet| pet.menu_titles())
            },
            move |index| {
                if let Some(pet) = choosing.upgrade() {
                    pet.choose(index);
                }
            },
        )
        .ok_or_else(|| io::Error::other("unreadable menu bar icon"))?;

        pet.wake()?;
        pet.panel.show();
        pet.hit.get_or_init(|| hit).show();
        pet.displays.get_or_init(|| displays);
        pet.status_item.get_or_init(|| status_item);
        Ok(pet)
    }

    fn on_input(self: &Rc<Self>, input: PetInput) {
        match input {
            PetInput::Click | PetInput::DoubleClick => println!("{input:?}"),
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
                let hit = self.hit.get();
                if let Some(index) = hit.and_then(|hit| hit.popup_menu(self.menu_titles())) {
                    self.choose(index);
                }
            }
        }
    }

    /// The same menu opens from the pet and from the menu bar.
    fn menu_titles(&self) -> Vec<String> {
        let mut titles = vec![if self.awake() { "Sleep" } else { "Wake" }, "Quit"];
        if self.open_screen.is_some() {
            titles.push("Open test screen");
        }
        titles.into_iter().map(String::from).collect()
    }

    fn choose(self: &Rc<Self>, index: usize) {
        match (index, &self.open_screen) {
            (0, _) => report(if self.awake() {
                self.sleep()
            } else {
                self.wake()
            }),
            (1, _) => NSApplication::sharedApplication(self.mtm).terminate(None),
            (_, Some(open_screen)) => open_screen(),
            _ => {}
        }
    }

    fn awake(&self) -> bool {
        self.cursor.borrow().is_some()
    }

    fn wake(self: &Rc<Self>) -> io::Result<()> {
        self.load("idle")?;
        self.panel.set_paused(false);
        self.looking.set([0.0; 2]);
        self.look(cursor_position(self.mtm));
        let weak = Rc::downgrade(self);
        let monitor = CursorMonitor::new(self.mtm, move |cursor| {
            if let Some(pet) = weak.upgrade() {
                pet.look(cursor);
            }
        });
        self.cursor.replace(Some(monitor));
        Ok(())
    }

    pub fn sleep(&self) -> io::Result<()> {
        self.load("sleep")?;
        self.panel.set_paused(true);
        self.cursor.replace(None);
        Ok(())
    }

    pub fn hide(&self) {
        self.panel.hide();
        if let Some(hit) = self.hit.get() {
            hit.hide();
        }
        self.cursor.replace(None);
    }

    fn load(&self, name: &str) -> io::Result<()> {
        let dir = Path::new(env!("OUT_DIR")).join(name);
        let clip = serde_json::from_slice(&std::fs::read(dir.join("clip.json"))?)?;
        self.panel.load(&clip, &dir)
    }

    /// Moves to the closest place that is fully on a display.
    fn move_to(&self, Rect { x, y, .. }: Rect) {
        self.set_frame(place(Some(Saved { x, y }), SIZE, &work_areas(self.mtm)));
    }

    fn set_frame(&self, frame: Rect) {
        self.frame.set(frame);
        self.panel.set_frame(frame);
        if let Some(hit) = self.hit.get() {
            hit.set_frame(hit_rect(frame, VIEW_BOX, BODY));
        }
    }

    fn look(&self, cursor: [f64; 2]) {
        let eyes = hit_rect(self.frame.get(), VIEW_BOX, [EYES[0], EYES[1], 0.0, 0.0]);
        let offset = eye_offset(cursor, [eyes.x, eyes.y], MAX_EYE_OFFSET);
        if self.looking.replace(offset) != offset {
            let [x, y] = body_offset(offset, BODY_SCALE);
            self.panel.set_layer_offset("eyes-js", offset[0], offset[1]);
            self.panel.set_layer_offset("body-js", x, y);
        }
    }
}

fn report(result: io::Result<()>) {
    if let Err(error) = result {
        eprintln!("{error}");
    }
}
