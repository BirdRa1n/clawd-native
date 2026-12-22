//! The landscape of a screen: hills, and over them the sky, the pet that stands there and the
//! steps of a guide. It is one window drawn by the program; the steps are the system's own
//! buttons, for the keyboard and screen readers, that this draws.

use super::canvas::{Canvas, Colour, circle};
use super::caption::Caption;
use super::kit::{Back, Control, Event, Kind};
use super::main_loop::{Listener, MainThreadMarker, Timer, Told, listen};
use super::motion::{self as moves, Arrival, SPRING_MS, frame_time, grown, now, sway, to_go};
use super::panel::reduce_motion;
use super::picture::{Affine, Picture, Target, draw, stamp};
use super::player::Player;
use super::text::{BOLD, DT_CENTER, Font, HEAVY, ONE_LINE, width};
use super::window::{Make, Window};
use crate::garden::{self, Paint, STARS};
use crate::{Fade, Motion, Portrait, Rect, motion};
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;
use windows_sys::Win32::Foundation::{HWND, LRESULT};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, EndPaint, GetDC, PAINTSTRUCT, ReleaseDC, SRCCOPY,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// How far the hills go by at each step of the guide, the far one and the near one.
const STRIDE: [f64; 2] = [12.0, 34.0];
const STEPS: f64 = 4.0;
/// A step, in points.
const SPROUT: [f64; 2] = [82.0, 56.0];
const PLANT: [f64; 2] = [30.0, 32.0];
/// Clouds and stars are slow: more pictures of them show nothing new.
const DRIFT_MS: f64 = 33.0;
const CLOUDS: [([f64; 2], f64); 2] = [([0.14, 62.0], 1.3), ([0.6, 40.0], 1.1)];

fn solid([r, g, b]: Paint) -> Colour {
    Colour(r, g, b, 1.0)
}

/// The drawing of a theme, as large as its body has to be, and where it is around its feet.
pub(super) struct Standing {
    pub clip: anim::Clip,
    /// The canvas, with the feet at 0.
    pub canvas: Rect,
}

impl Standing {
    /// `None` when it cannot be read: a screen without the pet is still a screen.
    pub fn read(portrait: &Portrait, body: f64) -> Option<Self> {
        let clip = std::fs::read(portrait.dir.join("clip.json")).ok()?;
        let clip = serde_json::from_slice(&clip).ok()?;
        let [x, y, w, h] = portrait.body;
        let unit = body / h.max(1.0);
        let [cx, cy, cw, ch] = portrait.canvas.map(|side| side * unit);
        let canvas = Rect {
            x: cx - (x + w / 2.0) * unit,
            y: cy - (y + h) * unit,
            w: cw,
            h: ch,
        };
        Some(Self { clip, canvas })
    }
}

struct Pet {
    player: Player,
    standing: Standing,
    portrait: Portrait,
    body: f64,
    /// What the owner let move, and the pixels per point, when it was made.
    made_for: (Motion, f64),
}

/// The parts of the land as pictures, for one time of day, size and scale.
struct Art {
    made_for: (bool, [f64; 2], f64),
    hills: Vec<Picture>,
    orb: Option<Picture>,
    clouds: Vec<Option<Picture>>,
    /// A seed and a plant.
    sprouts: Vec<Option<Picture>>,
}

struct Step {
    button: Control,
    /// Since when it is a plant.
    grown: Cell<Option<f64>>,
}

struct Inner {
    window: Cell<isize>,
    has_sky: bool,
    /// In points, and pixels per point.
    size: Cell<[f64; 2]>,
    scale: Cell<f64>,
    art: RefCell<Option<Art>>,
    /// All but the pet, and all.
    behind: RefCell<Option<Canvas>>,
    whole: RefCell<Option<Canvas>>,
    pet: RefCell<Option<Pet>>,
    steps: RefCell<Vec<Step>>,
    step: Cell<usize>,
    /// How many steps back the hills come from, and since when.
    walked: Cell<Option<(f64, f64)>>,
    /// How far down the land comes from after it changed its height, and since when.
    moved: Cell<Option<(f64, f64)>>,
    entered: Cell<Option<f64>>,
    /// The land has to be drawn again, and when it has to be anyway.
    stale: Cell<bool>,
    drifts_at: Cell<f64>,
    dark_display: Cell<bool>,
    caption: Option<Rc<Caption>>,
    next: OnceCell<Timer>,
}

impl Inner {
    fn hwnd(&self) -> HWND {
        self.window.get() as HWND
    }

    fn on_screen(&self) -> bool {
        // SAFETY: questions about our own windows.
        unsafe {
            IsWindowVisible(self.hwnd()) != 0
                && IsIconic(GetAncestor(self.hwnd(), GA_ROOT)) == 0
                && !self.dark_display.get()
        }
    }

    /// Draws soon, once for everything that changes together.
    fn soon(&self, land: bool) {
        if land {
            self.stale.set(true);
        }
        let next = self.next.get();
        next.inspect(|next| next.set(Some(Duration::from_millis(1))));
    }

    fn paint_art(&self, dark: bool) {
        let (size, scale) = (self.size.get(), self.scale.get());
        let made_for = (dark, size, scale);
        if (self.art.borrow().as_ref()).is_some_and(|art| art.made_for == made_for) {
            return;
        }
        let (walk, tall) = if self.has_sky {
            (STRIDE[1] * STEPS, 0.0)
        } else {
            // Only their feet show in the little room there is.
            (0.0, size[1] * 1.9)
        };
        let of = |it: &garden::Picture| Picture::of(it, scale);
        let hills = garden::hills(dark, size[0] + walk, tall);
        let sky = |yes: bool| yes && self.has_sky;
        self.art.replace(Some(Art {
            made_for,
            hills: hills.iter().filter_map(of).collect(),
            orb: sky(true).then(|| of(&garden::orb(dark))).flatten(),
            clouds: (CLOUDS.iter().filter(|_| sky(!dark)))
                .map(|(_, scale)| of(&garden::cloud(*scale)))
                .collect(),
            sprouts: ([false, true].iter().filter(|_| sky(true)))
                .map(|grown| Picture::from_svg(garden::sprout(*grown), PLANT, scale))
                .collect(),
        }));
    }

    /// Something passes by for a moment: every picture counts.
    fn is_moving(&self, now: f64) -> bool {
        let during =
            |since: Option<(f64, f64)>, lasts: f64| since.is_some_and(|(_, at)| now - at < lasts);
        during(self.walked.get(), 900.0)
            || during(self.moved.get(), 600.0)
            || self.entered.get().is_some_and(|at| now - at < 2200.0)
            || (self.steps.borrow().iter())
                .any(|step| step.grown.get().is_some_and(|at| now - at < SPRING_MS))
    }

    /// The land without the pet. `dark` by night.
    fn paint_land(&self, canvas: &mut Canvas, dark: bool, now: f64) {
        let colours = garden::garden(dark);
        let art = self.art.borrow();
        let Some(art) = &*art else { return };
        let ([wide, tall], scale) = (self.size.get(), self.scale.get());
        let still = reduce_motion() || !motion().landscape;
        // Long ago when it did not come in: all of it is in its place.
        let entered = self.entered.get().unwrap_or(f64::MIN / 2.0);
        let comes = |delay: f64, lasts: f64| to_go(now, entered + delay, lasts);
        canvas.fill_all(solid(colours.sky));
        let [w, h] = canvas.size();
        let clip = [0, 0, w, h];
        let dot = |canvas: &mut Canvas, [x, y]: [f64; 2], radius: f64, colour: Colour| {
            let dot = circle([x * scale, y * scale], radius * scale);
            dot.inspect(|dot| canvas.fill(dot, colour));
        };
        if self.has_sky {
            if dark {
                for (at, [x, y]) in STARS.into_iter().enumerate() {
                    // Each at its own pace.
                    let seconds = 1.3 + (at * 7 % 5) as f64 * 0.45;
                    let shows = if still {
                        1.0
                    } else {
                        sway(now, [1.0, 0.25], seconds)
                    };
                    let size = grown(now, entered + 400.0 + x * 600.0);
                    let colour = solid(colours.orb).alpha(shows);
                    dot(canvas, [wide * x, y], 1.75 * size, colour);
                }
            }
            let left = comes(200.0, 1700.0);
            let sun = [wide * 0.85 - 120.0 * left, 82.0 + 210.0 * left];
            let large = if still {
                1.0
            } else {
                sway(now, [0.92, 1.12], 2.6)
            };
            let glow = solid(colours.orb).alpha(if dark { 0.08 } else { 0.22 });
            dot(canvas, sun, 52.0 * large, glow);
            let middle = |target: &mut Target, picture: &Picture, [x, y]: [f64; 2]| {
                let [w, h] = picture.size();
                let place = Affine::translate(x * scale - w / 2.0, y * scale - h / 2.0);
                draw(target, picture, place, 1.0);
            };
            let mut target = Target {
                pixels: canvas.pixels_mut(),
                width: w as usize,
                clip,
            };
            art.orb.iter().for_each(|orb| middle(&mut target, orb, sun));
            for (([x, y], size), cloud) in CLOUDS.into_iter().zip(&art.clouds) {
                let from = if x < 0.5 { -220.0 } else { 260.0 };
                let far = 26.0 * size;
                let drift = if still {
                    0.0
                } else {
                    sway(now, [-far, far], 9.0 * size)
                };
                let at = [wide * x + from * comes(0.0, 1800.0) + drift, y];
                cloud
                    .iter()
                    .for_each(|cloud| middle(&mut target, cloud, at));
            }
        }
        let back = self
            .walked
            .get()
            .map_or(0.0, |(steps, since)| steps * to_go(now, since, 900.0));
        let down = (self.moved.get()).map_or(0.0, |(far, since)| far * to_go(now, since, 600.0));
        for (at, hill) in art.hills.iter().enumerate() {
            let rises = [150.0 * comes(100.0, 1100.0), 110.0 * comes(0.0, 900.0)][at.min(1)];
            let gone = STRIDE[at.min(1)] * (self.step.get() as f64 - back);
            let foot = (tall + down + rises) * scale;
            let top = foot - hill.size()[1];
            let mut target = Target {
                pixels: canvas.pixels_mut(),
                width: w as usize,
                clip,
            };
            let place = [-gone * scale, top];
            if place.iter().all(|n| (n - n.round()).abs() < 0.02) || !self.is_moving(now) {
                stamp(&mut target, hill, place.map(|n| n.round() as i32));
            } else {
                draw(
                    &mut target,
                    hill,
                    Affine::translate(place[0], place[1]),
                    1.0,
                );
            }
            if at == 1 && foot < f64::from(h) {
                let under = [0.0, foot.floor() - 1.0, f64::from(w), f64::from(h)];
                canvas.fill_round(under, 0.0, solid(colours.near_hill));
            }
        }
        self.paint_steps(canvas, art, down, entered, now);
        if let Some(caption) = &self.caption {
            // SAFETY: a question about our own window.
            let root = unsafe { GetAncestor(self.hwnd(), GA_ROOT) };
            caption.draw(root, canvas, [0.0; 2], f64::from(w), scale);
        }
    }

    fn step_place(&self, at: usize) -> [f64; 2] {
        let ([wide, tall], count) = (self.size.get(), self.steps.borrow().len());
        [
            wide - 16.0 - SPROUT[0] * (count - at) as f64,
            tall - SPROUT[1] - 6.0,
        ]
    }

    fn paint_steps(&self, canvas: &mut Canvas, art: &Art, down: f64, entered: f64, now: f64) {
        let scale = self.scale.get();
        for (at, step) in self.steps.borrow().iter().enumerate() {
            let [x, y] = self.step_place(at);
            let y = y + down;
            let comes = entered + 750.0 + 90.0 * at as f64;
            let shows = 1.0 - to_go(now, comes, 200.0);
            let is_plant = at <= self.step.get();
            let plant = art.sprouts.get(usize::from(is_plant));
            if let Some(plant) = plant.and_then(Option::as_ref) {
                let own = step
                    .grown
                    .get()
                    .map_or(1.0, |at| 0.55 + 0.45 * grown(now, at));
                let large = own * (0.3 + 0.7 * grown(now, comes));
                let [px, py] = [x + (SPROUT[0] - PLANT[0]) / 2.0, y + 2.0];
                let foot = [PLANT[0] / 2.0 * scale, PLANT[1] * scale];
                let place = Affine::scale(large, large)
                    .about(foot)
                    .then(Affine::translate(px * scale, py * scale));
                let [w, h] = canvas.size();
                let mut target = Target {
                    pixels: canvas.pixels_mut(),
                    width: w as usize,
                    clip: [0, 0, w, h],
                };
                draw(&mut target, plant, place, shows);
            }
            let is_now = at == self.step.get();
            let font = Font::new(11.5 * scale, if is_now { HEAVY } else { BOLD });
            let line = [x, y + 36.0, SPROUT[0], 16.0].map(|n| n * scale);
            let white = Colour::WHITE.alpha(shows);
            let title = step.button.text();
            canvas.text(&title, font, line, ONE_LINE | DT_CENTER, white);
            let (over, ring) = step.button.is_looked_at();
            if is_now || over {
                let long = width(&title, font).min(line[2]);
                let left = line[0] + (line[2] - long) / 2.0;
                let under = [left, line[1] + line[3] + scale, long, 1.2 * scale];
                canvas.fill_round(under, 0.0, white.alpha(if is_now { shows } else { 0.6 }));
            }
            if ring {
                let around = [x, y, SPROUT[0], SPROUT[1]].map(|n| n * scale);
                canvas.stroke_round(around, 8.0 * scale, Colour::WHITE, 2.0 * scale);
            }
        }
    }

    /// Where the pet stands.
    fn feet(&self) -> [f64; 2] {
        let [wide, tall] = self.size.get();
        if self.has_sky {
            [132.0, tall - 24.0]
        } else {
            [wide / 2.0, tall - 14.0]
        }
    }

    /// What changed, on the window. The next picture is asked for when it is needed.
    fn frame(&self) {
        let Some(next) = self.next.get() else { return };
        let pixels = self.pixels();
        if !self.on_screen() || pixels.contains(&0) {
            // Nobody sees it: neither work nor memory.
            self.behind.take();
            self.whole.take();
            return next.set(None);
        }
        let now = now();
        let dark = super::system_is_dark();
        self.paint_art(dark);
        let (mut behind, mut whole) = (self.behind.borrow_mut(), self.whole.borrow_mut());
        let mut land = self.stale.replace(false);
        for canvas in [&mut *behind, &mut *whole] {
            if canvas.as_ref().is_none_or(|it| it.size() != pixels) {
                *canvas = Canvas::new(pixels);
                land = true;
            }
        }
        let (Some(behind), Some(whole)) = (&mut *behind, &mut *whole) else {
            return;
        };
        let moving = self.is_moving(now);
        let drifts = self.has_sky && motion().landscape && !reduce_motion();
        land |= moving || drifts && now >= self.drifts_at.get();
        if land {
            self.paint_land(behind, dark, now);
            self.drifts_at.set(now + DRIFT_MS);
        }
        let scale = self.scale.get();
        let mut pet = self.pet.borrow_mut();
        let all = [0, 0, pixels[0], pixels[1]];
        // Around the pet, with room for it to give as it lands.
        let near = pet.as_ref().map(|pet| {
            let ([x, _], own) = (self.feet(), pet.standing.canvas);
            let left = ((x + own.x - own.w * 0.1) * scale).floor() as i32;
            let right = ((x + own.x + own.w * 1.1) * scale).ceil() as i32;
            [left.max(0), 0, right.min(pixels[0]), pixels[1]]
        });
        let part = if land { Some(all) } else { near };
        let mut wait: Option<f64> = drifts.then(|| self.drifts_at.get() - now);
        if let Some([left, top, right, bottom]) = part.filter(|part| part[0] < part[2]) {
            let across = pixels[0] as usize;
            let (from, to) = (behind.pixels_mut(), whole.pixels_mut());
            for row in top as usize..bottom as usize {
                let line = row * across + left as usize..row * across + right as usize;
                to[line.clone()].copy_from_slice(&from[line]);
            }
            if let (Some(pet), Some(near)) = (&mut *pet, near) {
                let ([x, y], own) = (self.feet(), pet.standing.canvas);
                let down = self.moved.get();
                let down = down.map_or(0.0, |(far, since)| far * to_go(now, since, 600.0));
                let from = [x + own.x, y + own.y + down];
                let held = (pet.player).draw_over(whole, [own.w, own.h], from, scale, near);
                if let Some(held) = held {
                    wait = Some(wait.map_or(held, |wait| wait.min(held)));
                }
            }
            let to = [left, top, right - left, bottom - top];
            // SAFETY: our own window's context, given back.
            unsafe {
                let context = GetDC(self.hwnd());
                blit(context, whole, to);
                ReleaseDC(self.hwnd(), context);
            }
        }
        if moving {
            wait = Some(0.0);
        }
        next.set(wait.map(|ms| Duration::from_secs_f64(ms.max(0.0) / 1000.0).max(frame_time())));
    }

    fn pixels(&self) -> [i32; 2] {
        let scale = self.scale.get();
        self.size.get().map(|side| (side * scale).round() as i32)
    }

    fn paint(&self, window: HWND) {
        // SAFETY: our own window; the paint begun is ended.
        unsafe {
            let mut paint: PAINTSTRUCT = std::mem::zeroed();
            let to = BeginPaint(window, &mut paint);
            let part = paint.rcPaint;
            if let Some(whole) = &*self.whole.borrow() {
                let area = [
                    part.left,
                    part.top,
                    part.right - part.left,
                    part.bottom - part.top,
                ];
                blit(to, whole, area);
            }
            EndPaint(window, &paint);
        }
    }
}

/// Copies this part, as left, top, width and height, to the same place.
///
/// # Safety
/// `to` is a context that can be drawn on.
unsafe fn blit(to: windows_sys::Win32::Graphics::Gdi::HDC, from: &Canvas, [x, y, w, h]: [i32; 4]) {
    // Finishes what is being drawn on it.
    from.bytes();
    // SAFETY: the canvas holds its bitmap in this context.
    unsafe { BitBlt(to, x, y, w, h, from.context(), x, y, SRCCOPY) };
}

pub(super) struct Scenery {
    // Before the window: they go first.
    _listener: Listener,
    inner: Rc<Inner>,
    window: Window,
}

impl Scenery {
    /// With the sun or the moon, the steps and the window's buttons when there is a `caption`;
    /// or else only the hills.
    pub fn new(mtm: MainThreadMarker, parent: HWND, caption: Option<Rc<Caption>>) -> Self {
        let inner = Rc::new(Inner {
            window: Cell::new(0),
            has_sky: caption.is_some(),
            size: Cell::default(),
            scale: Cell::new(1.0),
            art: RefCell::default(),
            behind: RefCell::default(),
            whole: RefCell::default(),
            pet: RefCell::default(),
            steps: RefCell::default(),
            step: Cell::new(0),
            walked: Cell::default(),
            moved: Cell::default(),
            entered: Cell::default(),
            stale: Cell::new(true),
            drifts_at: Cell::new(0.0),
            dark_display: Cell::new(false),
            caption,
            next: OnceCell::new(),
        });
        let make = Make {
            // Not clipped by its children: it draws them.
            style: WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
            extended: WS_EX_CONTROLPARENT,
            parent,
            ..Make::default()
        };
        let own: Weak<Inner> = Rc::downgrade(&inner);
        let window = Window::new(make, move |window, message, _, _| match message {
            WM_PAINT => {
                let inner = own.upgrade()?;
                if inner.whole.borrow().is_none() {
                    inner.frame();
                }
                inner.paint(window);
                Some(0)
            }
            WM_ERASEBKGND => Some(1),
            // The window is dragged by its sky.
            WM_NCHITTEST => Some(HTTRANSPARENT as LRESULT),
            _ => None,
        });
        inner.window.set(window.hwnd() as isize);
        let own: Weak<Inner> = Rc::downgrade(&inner);
        let timer = Timer::new(mtm, move || {
            if let Some(inner) = own.upgrade() {
                inner.frame();
            }
        });
        let _ = inner.next.set(timer);
        if let Some(caption) = &inner.caption {
            let own: Weak<Inner> = Rc::downgrade(&inner);
            caption.on_change.replace(Some(Box::new(move || {
                if let Some(inner) = own.upgrade() {
                    inner.soon(true);
                }
            })));
        }
        let own: Weak<Inner> = Rc::downgrade(&inner);
        let listener = listen(mtm, move |told| {
            let Some(inner) = own.upgrade() else { return };
            match told {
                Told::Sleep | Told::DisplayOff => inner.dark_display.set(true),
                Told::Wake | Told::DisplayOn => inner.dark_display.set(false),
                Told::Settings => {}
                _ => return,
            }
            inner.soon(true);
        });
        Self {
            _listener: listener,
            inner,
            window,
        }
    }

    pub fn window(&self) -> HWND {
        self.window.hwnd()
    }

    /// In points of its parent. Without height it is not there.
    pub fn place(&self, area: Rect, scale: f64) {
        let inner = &self.inner;
        inner.size.set([area.w, area.h]);
        inner.scale.set(scale);
        let [left, top, right, bottom] = super::kit::pixels(area, scale);
        // SAFETY: our own window.
        unsafe {
            let how = SWP_NOZORDER | SWP_NOACTIVATE;
            let (w, h) = ((right - left).max(0), (bottom - top).max(0));
            SetWindowPos(self.window(), std::ptr::null_mut(), left, top, w, h, how);
        }
        if let Some(pet) = &mut *inner.pet.borrow_mut()
            && pet.made_for.1 != scale
        {
            pet.made_for.1 = scale;
            pet.player.fit(scale);
        }
        for (at, step) in inner.steps.borrow().iter().enumerate() {
            let [x, y] = inner.step_place(at);
            let [w, h] = SPROUT;
            step.button.place(Rect { x, y, w, h }, scale, 1.0);
        }
        inner.soon(true);
    }

    pub fn set_steps(&self, titles: &[String], on_press: impl Fn(usize) + Clone + 'static) {
        let made = titles.iter().enumerate().map(|(at, title)| {
            let (own, press) = (Rc::downgrade(&self.inner), on_press.clone());
            let button = Control::new(self.window(), Kind::Clear, Back::Side, title);
            let button = button.on(move |event| match event {
                Event::Press => press(at),
                Event::Changed => {
                    if let Some(inner) = own.upgrade() {
                        inner.soon(true);
                    }
                }
                _ => {}
            });
            Step {
                button,
                grown: Cell::new(None),
            }
        });
        let old = self.inner.steps.replace(made.collect());
        old.iter().for_each(|step| step.button.remove());
    }

    /// The hills go by on the way to this step; the land comes from `down` when it changed its
    /// height, and the pet jumps there.
    /// Returns whether it was another step.
    pub fn go_to(&self, step: usize, down: f64) -> bool {
        let inner = &self.inner;
        let before = inner.step.replace(step);
        let moves = moves::enters() && inner.on_screen();
        if before != step && moves {
            let now = now();
            inner.walked.set(Some((step as f64 - before as f64, now)));
            for (at, it) in inner.steps.borrow().iter().enumerate() {
                if at > before && at <= step {
                    it.grown.set(Some(now + 120.0));
                }
            }
            self.arrive(Arrival::Jump(30.0), 0.0);
        }
        if down != 0.0 && moves {
            inner.moved.set(Some((down, now())));
        }
        for (at, it) in inner.steps.borrow().iter().enumerate() {
            it.button.set_checked(at == step);
        }
        inner.soon(true);
        before != step
    }

    /// Whether it is another pet than before, or one that moves otherwise.
    pub fn set_pet(&self, portrait: Option<&Portrait>, body: f64) -> bool {
        let made_for = (motion(), self.inner.scale.get());
        {
            let pet = self.inner.pet.borrow();
            let same = match (&*pet, portrait) {
                (None, None) => true,
                (Some(pet), Some(new)) => {
                    pet.portrait == *new && pet.body == body && pet.made_for == made_for
                }
                _ => false,
            };
            if same {
                self.inner.soon(true);
                return false;
            }
        }
        let made = portrait.and_then(|portrait| {
            let standing = Standing::read(portrait, body)?;
            let mut player = Player::new();
            player.set_on_screen();
            let area = Rect {
                w: standing.canvas.w,
                h: standing.canvas.h,
                ..Rect::default()
            };
            let fade = Fade::default();
            player
                .load(&standing.clip, &portrait.dir, area, made_for.1, fade)
                .ok()?;
            if !reduce_motion() && motion().screen_pet {
                player.play();
            }
            Some(Pet {
                player,
                standing,
                portrait: portrait.clone(),
                body,
                made_for,
            })
        });
        let is_other = {
            let old = self.inner.pet.replace(made);
            old.map(|pet| pet.portrait).as_ref() != portrait
        };
        self.inner.soon(true);
        is_other
    }

    pub fn arrive(&self, how: Arrival, delay: f64) {
        if !moves::enters() {
            return;
        }
        if let Some(pet) = &mut *self.inner.pet.borrow_mut() {
            let own = pet.standing.canvas;
            pet.player.arrive(how, [-own.x, -own.y], delay);
        }
        self.inner.soon(false);
    }

    /// Paper bits over the pet.
    pub fn celebrate(&self) {
        if moves::enters() && motion().reactions {
            if let Some(pet) = &mut *self.inner.pet.borrow_mut() {
                pet.player.confetti();
            }
            self.inner.soon(false);
        }
    }

    /// As the window opens: the hills come up, then the sun behind them, and the pet.
    pub fn enter(&self) {
        if moves::enters() {
            self.inner.entered.set(Some(now()));
            if self.inner.has_sky {
                self.arrive(Arrival::Fall(300.0), 450.0);
            } else {
                self.arrive(Arrival::Pop, 450.0);
            }
        }
        self.inner.stale.set(true);
    }

    /// Draws now if it can be seen, or else lets go of what it holds.
    pub fn wake(&self) {
        self.inner.stale.set(true);
        self.inner.frame();
    }
}
