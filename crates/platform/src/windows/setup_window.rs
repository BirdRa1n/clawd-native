//! The window that installs the program, and the one that takes it away: the landscape of the
//! guide over a few pages of its own, among them one with a bed where plants grow as it works.

use super::canvas::Canvas;
use super::kit::{self, ABOUT, Back, Control, Event, Ink, Kind, Side, Words, words};
use super::main_loop::{FrameClock, MainThreadMarker};
use super::motion::{Arrival, enters, frame_time, grown, now};
use super::palette::Palette;
use super::picture::{Affine, Picture, Target, draw};
use super::scenery::Scenery;
use super::screen::{BAR, Mark, Said, Screen, put};
use super::text::{BOLD, HEAVY, REGULAR, SEMIBOLD};
use super::work_areas;
use crate::{Portrait, Rect, garden};
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::{Rc, Weak};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;
use windows_sys::Win32::UI::WindowsAndMessaging::{MSG, WM_KEYDOWN};

const SIZE: [f64; 2] = [774.0, 648.0];
/// The landscape and the body of its pet, tall and not.
const SCENE: [f64; 2] = [330.0, 206.0];
const BODY: [f64; 2] = [102.0, 78.0];
/// The buttons under the page.
const FOOT: f64 = 72.0;
const MARGIN: f64 = 36.0;
const ACROSS: f64 = 18.0;
const TALL: f64 = 34.0;
const BUTTON: f64 = 38.0;
const SWITCH: [f64; 2] = [54.0, 30.0];

const TITLE: Words = words(26.0, HEAVY, Ink::Text).wrapped();
const TEXT: Words = words(15.0, REGULAR, Ink::Muted).wrapped();
const LABEL: Words = words(14.0, SEMIBOLD, Ink::Text);
const PRESSED: Words = words(kit::BUTTON_SIZE, BOLD, Ink::Text);
const LINE: Words = words(13.0, REGULAR, Ink::Muted);
const SHARE: Words = words(13.0, BOLD, Ink::Text).at(Side::Right);

/// One page. Pages of the same step and kind change in place.
#[derive(Clone, Debug)]
pub struct SetupPage {
    /// Which of the steps it belongs to.
    pub step: usize,
    pub title: String,
    pub text: String,
    pub pet: Option<Portrait>,
    /// The landscape takes more of the window.
    pub tall: bool,
    pub body: SetupBody,
    pub back: Option<String>,
    /// Beside `next`, and less than it.
    pub other: Option<String>,
    pub next: Option<String>,
    /// `next` can be pressed.
    pub ready: bool,
    /// The window cannot be closed now.
    pub busy: bool,
}

#[derive(Clone, Debug)]
pub enum SetupBody {
    /// Each a title and what it says.
    Facts(Vec<[String; 2]>),
    Choices {
        folder: Option<SetupFolder>,
        options: Vec<SetupOption>,
    },
    /// From 0 to 1, and what is being done.
    Progress { share: f64, line: String },
}

/// Where to install.
#[derive(Clone, Debug)]
pub struct SetupFolder {
    pub label: String,
    pub path: String,
    pub browse: String,
    /// Under the field: what it takes, or what is wrong.
    pub note: String,
    pub wrong: bool,
}

#[derive(Clone, Debug)]
pub struct SetupOption {
    pub label: String,
    pub about: String,
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SetupEvent {
    Back,
    Other,
    Next,
    /// A step was pressed.
    Step(usize),
    Browse,
    /// Typed as the folder.
    Folder(String),
    Option(usize, bool),
    /// Everything has grown: the progress shown came to its end.
    Grown,
    Closed,
}

enum BodyView {
    Facts(Vec<[Control; 2]>),
    Choices {
        /// Its label, field, button and note.
        folder: Option<[Control; 4]>,
        /// Each its label, what it says and its switch.
        options: Vec<[Control; 3]>,
    },
    Progress {
        bed: Control,
        line: Control,
        share: Control,
    },
}

impl BodyView {
    fn controls(&self) -> Vec<&Control> {
        match self {
            Self::Facts(facts) => facts.iter().flatten().collect(),
            Self::Choices { folder, options } => {
                let folder = folder.iter().flatten();
                folder.chain(options.iter().flatten()).collect()
            }
            Self::Progress { bed, line, share } => vec![bed, line, share],
        }
    }

    /// The same controls can show it.
    fn fits(&self, body: &SetupBody) -> bool {
        match (self, body) {
            (Self::Facts(old), SetupBody::Facts(new)) => old.len() == new.len(),
            (
                Self::Choices { folder, options },
                SetupBody::Choices {
                    folder: new_folder,
                    options: new,
                },
            ) => folder.is_some() == new_folder.is_some() && options.len() == new.len(),
            (Self::Progress { .. }, SetupBody::Progress { .. }) => true,
            _ => false,
        }
    }
}

struct View {
    step: usize,
    title: Control,
    text: Control,
    body: BodyView,
}

/// The bed of the progress: how much shows now, on its way to how much there is.
struct Bed {
    target: Cell<f64>,
    shown: Cell<f64>,
    last: Cell<f64>,
    /// Since when each plant grows.
    plants: [Cell<Option<f64>>; Bed::PLANTS],
    /// When all of it was full, until it was told.
    full: Cell<Option<f64>>,
    told: Cell<bool>,
    clock: OnceCell<FrameClock>,
    /// A seed and a plant, for this many pixels per point.
    art: RefCell<Option<(f64, [Option<Picture>; 2])>>,
}

impl Bed {
    const PLANTS: usize = 9;
    /// In points: the room for the plants, and the ground they grow in.
    const ROOM: f64 = 46.0;
    const GROUND: f64 = 14.0;
    const PLANT: [f64; 2] = [30.0, 32.0];

    fn new() -> Self {
        Self {
            target: Cell::new(0.0),
            shown: Cell::new(0.0),
            last: Cell::new(0.0),
            plants: Default::default(),
            full: Cell::new(None),
            told: Cell::new(false),
            clock: OnceCell::new(),
            art: RefCell::default(),
        }
    }

    fn place(at: usize) -> f64 {
        (at as f64 + 0.5) / Self::PLANTS as f64
    }

    fn begin(&self) {
        self.target.set(0.0);
        self.shown.set(0.0);
        self.last.set(now());
        self.full.set(None);
        self.told.set(false);
        self.plants.iter().for_each(|plant| plant.set(None));
    }

    /// One picture further. Whether this is the end.
    fn step(&self) -> bool {
        // As fast as a whole bed in this time, however fast the work was.
        const LEAST_MS: f64 = 1900.0;
        const REST_MS: f64 = 650.0;
        let now = now();
        let gone = (now - self.last.replace(now)).clamp(0.0, 100.0);
        let target = self.target.get();
        let far = if enters() { gone / LEAST_MS } else { 1.0 };
        let shown = (self.shown.get() + far).min(target).max(self.shown.get());
        self.shown.set(shown);
        for (at, plant) in self.plants.iter().enumerate() {
            if plant.get().is_none() && shown >= Self::place(at) {
                plant.set(Some(now));
            }
        }
        if shown >= 1.0 && self.full.get().is_none() {
            self.full.set(Some(now));
        }
        let rest = if enters() { REST_MS } else { 0.0 };
        let done = self.full.get().is_some_and(|full| now - full >= rest);
        done && !self.told.replace(true)
    }

    fn draw(&self, canvas: &mut Canvas, from: [f64; 2], [wide, _]: [f64; 2], scale: f64) {
        let palette = Palette::now();
        let now = now();
        let mut art = self.art.borrow_mut();
        if art.as_ref().is_none_or(|(made_for, _)| *made_for != scale) {
            let of = |grown| Picture::from_svg(garden::sprout(grown), Self::PLANT, scale);
            *art = Some((scale, [of(false), of(true)]));
        }
        let top = Self::ROOM * scale - from[1];
        let tall = Self::GROUND * scale;
        if let Some((_, [seed, plant])) = &*art {
            for (at, since) in self.plants.iter().enumerate() {
                let (picture, size) = match since.get() {
                    Some(since) if enters() => (plant, 0.3 + 0.7 * grown(now, since)),
                    Some(_) => (plant, 1.0),
                    None => (seed, 0.7),
                };
                let Some(picture) = picture else { continue };
                let foot = [Self::PLANT[0] / 2.0 * scale, Self::PLANT[1] * scale];
                let x = wide * Self::place(at) - from[0] - foot[0];
                // A little into the ground.
                let y = top + 1.5 * scale - foot[1];
                let place = Affine::scale(size, size)
                    .about(foot)
                    .then(Affine::translate(x, y));
                let [w, h] = canvas.size();
                let mut target = Target {
                    pixels: canvas.pixels_mut(),
                    width: w as usize,
                    clip: [0, 0, w, h],
                };
                draw(&mut target, picture, place, 1.0);
            }
        }
        let ground = [-from[0], top, wide, tall];
        canvas.fill_round(ground, tall / 2.0, palette.button);
        let long = wide * self.shown.get();
        if long > 0.5 {
            let done = [-from[0], top, long.max(tall), tall];
            canvas.fill_round(done, tall / 2.0, palette.accent);
            // Light that runs along it while there is more to come.
            if enters() && self.full.get().is_none() {
                let share = (now / 1100.0).fract();
                let glow = 70.0 * scale;
                let left = (long + glow) * share - glow;
                let (start, end) = (left.max(tall / 2.0), (left + glow).min(long - tall / 2.0));
                if end > start {
                    let light = [start - from[0], top + tall * 0.25, end - start, tall * 0.5];
                    let ink = palette.on_accent.alpha(0.28);
                    canvas.fill_round(light, tall * 0.25, ink);
                }
            }
        }
    }
}

struct Shared {
    on_event: Box<dyn Fn(SetupEvent)>,
    screen: OnceCell<Screen>,
    scenery: OnceCell<Scenery>,
    tall: Cell<bool>,
    view: RefCell<Option<View>>,
    /// Back, the other one and next.
    buttons: OnceCell<[Control; 3]>,
    /// Those there are now.
    shows: Cell<[bool; 3]>,
    bed: Rc<Bed>,
}

impl Shared {
    fn screen(&self) -> &Screen {
        self.screen.get().expect("made with the window")
    }

    fn tell(&self, event: SetupEvent) {
        (self.on_event)(event);
    }

    fn next(&self) -> Option<&Control> {
        let [_, _, next] = self.buttons.get()?;
        self.shows.get()[2].then_some(next)
    }

    /// The button with the keyboard when the window opens.
    fn first(&self) -> Option<&Control> {
        let [_, other, _] = self.buttons.get()?;
        self.shows.get()[1].then_some(other).or_else(|| self.next())
    }

    fn key(&self, message: &MSG) -> bool {
        if message.message != WM_KEYDOWN || message.wParam as u16 != VK_RETURN {
            return false;
        }
        // The way ahead, unless the page asks and no answer has the keyboard.
        let ahead = match kit::focused_kind() {
            Some(Kind::Field { .. }) => true,
            None => !self.shows.get()[1],
            Some(_) => false,
        };
        ahead && self.next().is_some_and(Control::press)
    }

    fn grow(&self) {
        let ended = self.bed.step();
        if let Some(View {
            body: BodyView::Progress { bed, share, .. },
            ..
        }) = &*self.view.borrow()
        {
            bed.redraw();
            share.set_text(&format!("{:.0}%", self.bed.shown.get() * 100.0));
        }
        if ended {
            self.bed.clock.get().inspect(|clock| clock.stop());
            self.tell(SetupEvent::Grown);
        }
    }

    fn lay_out(&self) {
        let Some(screen) = self.screen.get() else {
            return;
        };
        let scale = screen.scale();
        let [wide, high] = screen.size();
        let above = SCENE[usize::from(!self.tall.get())];
        screen.set_room(above, FOOT);
        if let Some(scenery) = self.scenery.get() {
            let area = Rect {
                w: wide,
                h: above,
                ..Rect::default()
            };
            scenery.place(area, scale);
        }
        if let Some([back, other, next]) = self.buttons.get() {
            let y = high - FOOT + (FOOT - BUTTON) / 2.0 - 4.0;
            let long = |it: &Control| (PRESSED.width(&it.text(), scale) + 40.0).max(104.0);
            put(back, MARGIN, y, long(back), BUTTON, scale, 1.0);
            let mut right = wide - MARGIN;
            for (at, it) in [(2, next), (1, other)] {
                if self.shows.get()[at] {
                    right -= long(it);
                    put(it, right, y, long(it), BUTTON, scale, 1.0);
                    right -= 8.0;
                }
            }
        }
        let view = self.view.borrow();
        screen.lay_out(|width| match &*view {
            Some(view) => view.lay_out(width + BAR, scale),
            None => (0.0, Vec::new()),
        });
    }
}

impl View {
    /// In a page this wide, its bar with it.
    fn lay_out(&self, width: f64, scale: f64) -> (f64, Vec<Mark>) {
        let (left, inner) = (MARGIN, width - 2.0 * MARGIN);
        let put = |control: &Control, x: f64, y: f64, w: f64, h: f64| {
            put(control, x, y, w, h, scale, 1.0);
        };
        let mut marks = Vec::new();
        let mut y = 20.0;
        let height = |words: Words, control: &Control, width: f64| {
            words.height(&control.text(), width, scale, None)
        };
        let tall = height(TITLE, &self.title, inner);
        put(&self.title, left, y, inner, tall);
        y += tall + 4.0;
        let tall = height(TEXT, &self.text, inner);
        put(&self.text, left, y, inner, tall);
        y += tall + 14.0;
        let (x, room) = (left + ACROSS, inner - 2.0 * ACROSS);
        let card = |marks: &mut Vec<Mark>, top: f64, bottom: f64| {
            let area = Rect {
                x: left,
                y: top,
                w: inner,
                h: bottom - top,
            };
            marks.insert(0, Mark::Card(area));
        };
        let line = |marks: &mut Vec<Mark>, y: f64| {
            marks.push(Mark::Line(Rect {
                x,
                y,
                w: room,
                h: 1.0,
            }));
        };
        match &self.body {
            BodyView::Facts(facts) => {
                // Side by side, each on a card of its own.
                const GAP: f64 = 12.0;
                let count = facts.len().max(1) as f64;
                let each = (inner - GAP * (count - 1.0)) / count;
                let words = each - 2.0 * ACROSS;
                let most = (facts.iter())
                    .map(|[_, text]| height(ABOUT, text, words))
                    .fold(0.0, f64::max);
                let bottom = y + 14.0 + 20.0 + 4.0 + most + 14.0;
                for (at, [label, text]) in facts.iter().enumerate() {
                    let x = left + at as f64 * (each + GAP);
                    marks.push(Mark::Card(Rect {
                        x,
                        y,
                        w: each,
                        h: bottom - y,
                    }));
                    put(label, x + ACROSS, y + 14.0, words, 20.0);
                    put(text, x + ACROSS, y + 38.0, words, most);
                }
                y = bottom;
            }
            BodyView::Choices { folder, options } => {
                if let Some([label, field, browse, note]) = folder {
                    let top = y;
                    y += 12.0;
                    put(label, x, y, room, 20.0);
                    y += 26.0;
                    let long = PRESSED.width(&browse.text(), scale) + 32.0;
                    put(field, x, y, room - long - 10.0, TALL);
                    put(browse, x + room - long, y, long, TALL);
                    y += TALL + 7.0;
                    let tall = height(ABOUT, note, room).max(17.0);
                    put(note, x, y, room, tall);
                    y += tall + 11.0;
                    card(&mut marks, top, y);
                    y += 12.0;
                }
                let top = y;
                for (at, [label, about, switch]) in options.iter().enumerate() {
                    if at > 0 {
                        line(&mut marks, y);
                    }
                    let words = room - SWITCH[0] - 16.0;
                    let under = if about.text().is_empty() {
                        0.0
                    } else {
                        height(ABOUT, about, words)
                    };
                    let tall = 20.0 + under;
                    put(label, x, y + 8.0, words, 20.0);
                    put(about, x, y + 28.0, words, under);
                    let [w, h] = SWITCH;
                    put(switch, x + room - w, y + 8.0 + (tall - h) / 2.0, w, h);
                    y += tall.max(h) + 16.0;
                }
                if !options.is_empty() {
                    card(&mut marks, top, y);
                }
            }
            BodyView::Progress { bed, line, share } => {
                let tall = Bed::ROOM + Bed::GROUND;
                put(bed, left, y, inner, tall);
                y += tall + 12.0;
                put(line, left, y, inner - 64.0, 20.0);
                put(share, left + inner - 60.0, y, 60.0, 20.0);
                y += 20.0;
            }
        }
        (y + 6.0, marks)
    }

    /// The same controls with what this page says.
    fn update(&self, page: &SetupPage) {
        self.title.set_text(&page.title);
        self.text.set_text(&page.text);
        match (&self.body, &page.body) {
            (BodyView::Facts(old), SetupBody::Facts(new)) => {
                for (control, text) in old.iter().flatten().zip(new.iter().flatten()) {
                    control.set_text(text);
                }
            }
            (
                BodyView::Choices { folder, options },
                SetupBody::Choices {
                    folder: new_folder,
                    options: new,
                },
            ) => {
                if let (Some([label, field, browse, note]), Some(new)) = (folder, new_folder) {
                    label.set_text(&new.label);
                    field.set_text(&new.path);
                    browse.set_text(&new.browse);
                    note.set_text(&new.note);
                    let ink = if new.wrong { Ink::Warning } else { Ink::Muted };
                    note.set_kind(Kind::Label(ABOUT.inked(ink)));
                }
                for ([label, about, switch], new) in options.iter().zip(new) {
                    label.set_text(&new.label);
                    about.set_text(&new.about);
                    switch.set_name(&new.label);
                    switch.set_checked(new.on);
                }
            }
            (BodyView::Progress { bed, line, .. }, SetupBody::Progress { line: new, .. }) => {
                bed.set_name(new);
                line.set_text(new);
            }
            _ => {}
        }
    }
}

pub struct SetupWindow {
    shared: Rc<Shared>,
}

impl SetupWindow {
    /// Hidden, in the middle of the display. `steps` are the names under the plants.
    pub fn new(
        mtm: MainThreadMarker,
        title: &str,
        steps: &[String],
        on_event: impl Fn(SetupEvent) + 'static,
    ) -> Self {
        let work = work_areas(mtm).first().copied().unwrap_or_default();
        let [w, h] = [SIZE[0].min(work.w), SIZE[1].min(work.h)];
        let frame = Rect {
            x: work.x + ((work.w - w) / 2.0).round(),
            y: work.y + ((work.h - h) / 2.0).round(),
            w,
            h,
        };
        let shared = Rc::new(Shared {
            on_event: Box::new(on_event),
            screen: OnceCell::new(),
            scenery: OnceCell::new(),
            tall: Cell::new(true),
            view: RefCell::default(),
            buttons: OnceCell::new(),
            shows: Cell::default(),
            bed: Rc::new(Bed::new()),
        });
        let own: Weak<Shared> = Rc::downgrade(&shared);
        let said = move |said| {
            let Some(shared) = own.upgrade().filter(|it| it.screen.get().is_some()) else {
                return;
            };
            match said {
                Said::Resized => shared.lay_out(),
                Said::Closing => shared.tell(SetupEvent::Closed),
                Said::LeftKeyboard => {}
            }
        };
        let own: Weak<Shared> = Rc::downgrade(&shared);
        let key = move |message: &MSG| own.upgrade().is_some_and(|it| it.key(message));
        let screen = Screen::new(mtm, title, frame, [320.0, 240.0], 0.0, said, key);
        screen.fix_size();
        let own: Weak<Shared> = Rc::downgrade(&shared);
        let button = |kind, event: SetupEvent| {
            let own = own.clone();
            let made = Control::new(screen.window(), kind, Back::Window, "");
            made.show(false);
            made.on(move |what| {
                if let (Event::Press, Some(shared)) = (what, own.upgrade()) {
                    shared.tell(event.clone());
                }
            })
        };
        let made = [
            button(Kind::Button { strong: false }, SetupEvent::Back),
            button(Kind::Quiet, SetupEvent::Other),
            button(Kind::Button { strong: true }, SetupEvent::Next),
        ];
        let _ = shared.buttons.set(made);
        let scenery = Scenery::new(mtm, screen.window(), Some(screen.caption()));
        let own: Weak<Shared> = Rc::downgrade(&shared);
        scenery.set_steps(steps, move |step| {
            if let Some(shared) = own.upgrade() {
                shared.tell(SetupEvent::Step(step));
            }
        });
        let _ = shared.scenery.set(scenery);
        let _ = shared.screen.set(screen);
        let own: Weak<Shared> = Rc::downgrade(&shared);
        let clock = FrameClock::new(frame_time(), move || {
            if let Some(shared) = own.upgrade() {
                shared.grow();
            }
        });
        let _ = shared.bed.clock.set(clock);
        Self { shared }
    }

    /// Shows this page, with a way there when it is another one.
    pub fn show(&self, page: &SetupPage) {
        let shared = &self.shared;
        let screen = shared.screen();
        screen.hold(page.busy);
        let same = (shared.view.borrow().as_ref())
            .is_some_and(|view| view.step == page.step && view.body.fits(&page.body));
        let first = shared.view.borrow().is_none();
        if !same {
            screen.leave_controls();
            let made = self.build(page);
            let old = shared.view.replace(Some(made));
            if let Some(old) = old {
                let all = old.body.controls().into_iter();
                all.chain([&old.title, &old.text])
                    .for_each(|it| it.remove());
            }
        }
        if let Some(view) = &*shared.view.borrow() {
            view.update(page);
        }
        if let SetupBody::Progress { share, .. } = page.body {
            if !same {
                shared.bed.begin();
            }
            shared.bed.target.set(share.clamp(0.0, 1.0));
            shared.bed.clock.get().inspect(|clock| clock.start());
        } else {
            shared.bed.clock.get().inspect(|clock| clock.stop());
        }
        let titles = [&page.back, &page.other, &page.next];
        let mut shows = [false; 3];
        for (at, button) in shared.buttons.get().into_iter().flatten().enumerate() {
            shows[at] = titles[at].is_some();
            if let Some(title) = titles[at] {
                button.set_text(title);
            }
            button.show(shows[at]);
            button.enable(shows[at] && (at != 2 || page.ready));
        }
        shared.shows.set(shows);

        let before = shared.tall.replace(page.tall);
        let of = |tall: bool| usize::from(!tall);
        if let Some(scenery) = shared.scenery.get() {
            let is_other = scenery.set_pet(page.pet.as_ref(), BODY[of(page.tall)]);
            shared.lay_out();
            let moved = scenery.go_to(page.step, SCENE[of(before)] - SCENE[of(page.tall)]);
            if is_other && !moved && !first {
                scenery.arrive(Arrival::Jump(30.0), 0.0);
            }
        }
        if !same && !first && screen.is_visible() {
            screen.page_comes(0.0, 14.0);
            shared
                .next()
                .filter(|it| it.is_enabled())
                .inspect(|it| it.focus());
        }
    }

    fn build(&self, page: &SetupPage) -> View {
        let shared = &self.shared;
        let parent = shared.screen().page();
        let label = |words, back| Control::new(parent, Kind::Label(words), back, "");
        let hear = |control: Control, react: fn(&Control, Event) -> Option<SetupEvent>| {
            let own: Weak<Shared> = Rc::downgrade(shared);
            let this = control.clone();
            control.on(move |event| {
                if let (Some(shared), Some(event)) = (own.upgrade(), react(&this, event)) {
                    shared.tell(event);
                }
            })
        };
        let body = match &page.body {
            SetupBody::Facts(facts) => BodyView::Facts(
                (facts.iter())
                    .map(|_| [label(LABEL, Back::Card), label(ABOUT, Back::Card)])
                    .collect(),
            ),
            SetupBody::Choices { folder, options } => {
                let folder = folder.as_ref().map(|_| {
                    let field = Kind::Field {
                        many: false,
                        secret: false,
                    };
                    let field = Control::new(parent, field, Back::Card, "");
                    let browse = Kind::Button { strong: false };
                    let browse = Control::new(parent, browse, Back::Card, "");
                    [
                        label(LABEL, Back::Card),
                        hear(field, |this, event| {
                            (event == Event::Changed).then(|| SetupEvent::Folder(this.text()))
                        }),
                        hear(browse, |_, event| {
                            (event == Event::Press).then_some(SetupEvent::Browse)
                        }),
                        label(ABOUT, Back::Card),
                    ]
                });
                let options = options.iter().enumerate().map(|(at, _)| {
                    let own: Weak<Shared> = Rc::downgrade(shared);
                    let switch = Control::new(parent, Kind::Switch, Back::Card, "");
                    let this = switch.clone();
                    let switch = switch.on(move |event| {
                        if let (Event::Press, Some(shared)) = (event, own.upgrade()) {
                            this.set_checked(!this.is_checked());
                            shared.tell(SetupEvent::Option(at, this.is_checked()));
                        }
                    });
                    [label(LABEL, Back::Card), label(ABOUT, Back::Card), switch]
                });
                BodyView::Choices {
                    folder,
                    options: options.collect(),
                }
            }
            SetupBody::Progress { .. } => {
                let own = shared.bed.clone();
                let bed = Control::new(parent, Kind::Drawing, Back::Window, "");
                BodyView::Progress {
                    bed: bed.drawn_by(move |canvas, from, size, scale| {
                        own.draw(canvas, from, size, scale);
                    }),
                    line: label(LINE, Back::Window),
                    share: label(SHARE, Back::Window),
                }
            }
        };
        View {
            step: page.step,
            title: label(TITLE, Back::Window),
            text: label(TEXT, Back::Window),
            body,
        }
    }

    /// In front, with the keyboard, coming in the first time. It may take a key meant for another
    /// window, so a page that can be declined starts there.
    pub fn open(&self) {
        let screen = self.shared.screen();
        let scenery = self.shared.scenery.get();
        if !screen.is_visible() {
            scenery.inspect(|scenery| scenery.enter());
            screen.page_comes(550.0, 22.0);
        }
        screen.open();
        scenery.inspect(|scenery| scenery.wake());
        self.shared.first().inspect(|first| first.focus());
    }

    /// The pet throws paper bits.
    pub fn celebrate(&self) {
        let scenery = self.shared.scenery.get();
        scenery.inspect(|scenery| scenery.celebrate());
    }

    /// As its close button.
    pub fn close(&self) {
        self.shared.screen().close();
    }

    pub fn is_visible(&self) -> bool {
        self.shared.screen().is_visible()
    }

    /// For dialogs over it, and for tests.
    pub fn window(&self) -> isize {
        self.shared.screen().window() as isize
    }

    /// As if the owner did this, for tests. Whether it could be done.
    pub fn act(&self, what: &SetupEvent) -> bool {
        let press = |at: usize| {
            let buttons = self.shared.buttons.get();
            self.shared.shows.get()[at] && buttons.is_some_and(|all| all[at].press())
        };
        let control = |pick: &dyn Fn(&BodyView) -> Option<Control>| {
            let view = self.shared.view.borrow();
            view.as_ref().and_then(|view| pick(&view.body))
        };
        match what {
            SetupEvent::Back => press(0),
            SetupEvent::Other => press(1),
            SetupEvent::Next => press(2),
            SetupEvent::Folder(text) => {
                let field = control(&|body| match body {
                    BodyView::Choices {
                        folder: Some([_, field, ..]),
                        ..
                    } => Some(field.clone()),
                    _ => None,
                });
                field.inspect(|field| field.type_text(text)).is_some()
            }
            SetupEvent::Option(at, on) => {
                let switch = control(&|body| match body {
                    BodyView::Choices { options, .. } => options.get(*at).map(|it| it[2].clone()),
                    _ => None,
                });
                switch.is_some_and(|it| it.is_checked() != *on && it.press())
            }
            _ => false,
        }
    }
}
