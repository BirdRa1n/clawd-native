//! The pets of a list side by side, each moving in its place, one of them picked. It scrolls to
//! the sides. Each pet is drawn, and its drawing loaded, only as Windows asks for what is seen.

use super::canvas::{Canvas, Colour};
use super::kit::{Back, Control, Event, Holder, Kind, pixels};
use super::main_loop::{MainThreadMarker, Timer};
use super::motion::{frame_time, now};
use super::palette::Palette;
use super::panel::reduce_motion;
use super::player::Player;
use super::scenery::Standing;
use super::text::{BOLD, DT_CENTER, Font, HEAVY, ONE_LINE, SEMIBOLD};
use super::window::{Make, point_of};
use crate::screens::{TILE, TILE_BODY, TILE_FEET, TILE_GAP, TILE_NAME};
use crate::{Fade, Rect, Thumb, motion};
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::InvalidateRect;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Under the pets when they do not all fit, for the bar that scrolls them.
const BAR: f64 = 16.0;
const RADIUS: f64 = 14.0;
const LEAST_KNOB: f64 = 36.0;
/// How far one notch of a wheel goes.
const NOTCH: f64 = 120.0;
/// Shift is down, in what a wheel says.
const SHIFT: usize = 4;

struct Pet {
    player: Player,
    /// Where its canvas goes around its feet.
    canvas: Rect,
    scale: f64,
}

struct Tile {
    control: Control,
    thumb: RefCell<Thumb>,
    /// `Some(None)` when it cannot be read.
    pet: RefCell<Option<Option<Pet>>>,
}

struct Inner {
    tiles: OnceCell<Vec<Tile>>,
    picked: Cell<usize>,
    window: Cell<isize>,
    /// Of the words, 1 for the system's.
    size: f64,
    scale: Cell<f64>,
    /// In points, as the two below.
    width: Cell<f64>,
    offset: Cell<f64>,
    /// Where on the knob of the bar the pointer took it.
    held: Cell<Option<f64>>,
    placed: Cell<bool>,
    /// When the next picture of any of them is due.
    due: Cell<f64>,
    next: OnceCell<Timer>,
}

pub(super) struct GalleryView {
    inner: Rc<Inner>,
    holder: Holder,
}

fn load(thumb: &Thumb, scale: f64) -> Option<Pet> {
    let portrait = thumb.pet.as_ref()?;
    let standing = Standing::read(portrait, portrait.body_in(TILE_BODY))?;
    let mut player = Player::new();
    player.set_on_screen();
    let area = Rect {
        w: standing.canvas.w,
        h: standing.canvas.h,
        ..Rect::default()
    };
    (player.load(&standing.clip, &portrait.dir, area, scale, Fade::default())).ok()?;
    if !reduce_motion() && motion().screen_pet {
        player.play();
    }
    Some(Pet {
        player,
        canvas: standing.canvas,
        scale,
    })
}

impl Inner {
    fn tiles(&self) -> &[Tile] {
        self.tiles.get().map_or(&[], Vec::as_slice)
    }

    fn tile_height(&self) -> f64 {
        TILE[1] + TILE_NAME * self.size
    }

    /// The width of all of them.
    fn whole(&self) -> f64 {
        (self.tiles().len() as f64 * (TILE[0] + TILE_GAP) - TILE_GAP).max(0.0)
    }

    fn hidden(&self) -> f64 {
        (self.whole() - self.width.get()).max(0.0)
    }

    fn redraw(&self) {
        // SAFETY: our own window.
        unsafe { InvalidateRect(self.window.get() as HWND, std::ptr::null(), 0) };
    }

    fn place(&self) {
        let (scale, offset) = (self.scale.get(), self.offset.get());
        for (at, tile) in self.tiles().iter().enumerate() {
            let x = at as f64 * (TILE[0] + TILE_GAP) - offset;
            let area = Rect {
                x,
                y: 0.0,
                w: TILE[0],
                h: self.tile_height(),
            };
            tile.control.place(area, scale, 1.0);
            if x + TILE[0] <= 0.0 || x >= self.width.get() {
                tile.pet.take();
            }
        }
        self.redraw();
    }

    fn to(&self, offset: f64) {
        let offset = offset.clamp(0.0, self.hidden());
        if self.offset.replace(offset) != offset {
            self.place();
        }
    }

    /// So that this one can be seen.
    fn show(&self, at: usize) {
        let left = at as f64 * (TILE[0] + TILE_GAP);
        let (offset, width) = (self.offset.get(), self.width.get());
        if left < offset {
            self.to(left);
        } else if left + TILE[0] > offset + width {
            self.to(left + TILE[0] - width);
        }
    }

    /// Where the knob of the bar begins and how long it is, in points.
    fn knob(&self) -> Option<[f64; 2]> {
        let (width, hidden) = (self.width.get(), self.hidden());
        if hidden <= 0.0 || width <= LEAST_KNOB {
            return None;
        }
        let long = (width * width / self.whole()).max(LEAST_KNOB);
        Some([(width - long) * self.offset.get() / hidden, long])
    }

    fn hear(&self, window: HWND, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let scale = self.scale.get();
        let [x, y] = point_of(l).map(|n| f64::from(n) / scale);
        let turned = f64::from((w >> 16) as u16 as i16) / 120.0 * NOTCH;
        match message {
            // Without a bar it all shows, and the page takes the wheel.
            WM_MOUSEHWHEEL if self.hidden() > 0.0 => self.to(self.offset.get() + turned),
            WM_MOUSEWHEEL if w & SHIFT != 0 && self.hidden() > 0.0 => {
                self.to(self.offset.get() - turned);
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if y >= self.tile_height() => {
                let [left, long] = self.knob()?;
                if (left..left + long).contains(&x) {
                    self.held.set(Some(x - left));
                    // SAFETY: our own window.
                    unsafe { SetCapture(window) };
                    self.redraw();
                } else {
                    let far = self.width.get() * 0.9;
                    self.to(self.offset.get() + if x < left { -far } else { far });
                }
            }
            WM_MOUSEMOVE => {
                let (Some(held), Some([_, long])) = (self.held.get(), self.knob()) else {
                    return None;
                };
                let room = (self.width.get() - long).max(1.0);
                self.to((x - held) / room * self.hidden());
            }
            WM_LBUTTONUP if self.held.get().is_some() => {
                self.held.set(None);
                // SAFETY: a plain call.
                unsafe { ReleaseCapture() };
                self.redraw();
            }
            WM_CAPTURECHANGED => {
                self.held.set(None);
                self.redraw();
            }
            _ => return None,
        }
        Some(0)
    }

    fn draw_bar(&self, canvas: &mut Canvas, from: [f64; 2]) {
        let Some([left, long]) = self.knob() else {
            return;
        };
        let scale = self.scale.get();
        let held = self.held.get().is_some();
        let thick = if held { 7.0 } else { 5.0 };
        let y = self.tile_height() + (BAR - thick) / 2.0 + 1.0;
        let area = [
            left * scale - from[0],
            y * scale - from[1],
            long * scale,
            thick * scale,
        ];
        let ink = (Palette::now().muted).alpha(if held { 0.75 } else { 0.4 });
        canvas.fill_round(area, thick * scale / 2.0, ink);
    }

    /// `from` is where the part to draw starts, in pixels as `size`, which is that of it all.
    fn draw(&self, at: usize, canvas: &mut Canvas, from: [f64; 2], size: [f64; 2], scale: f64) {
        let Some(tile) = self.tiles().get(at) else {
            return;
        };
        let palette = Palette::now();
        let whole = [-from[0], -from[1], size[0], size[1]];
        let on = self.picked.get() == at;
        let (over, ring) = tile.control.is_looked_at();
        let radius = RADIUS * scale;
        canvas.fill_round(whole, radius, palette.line);
        if on {
            canvas.fill_round(whole, radius, palette.accent.alpha(0.16));
        } else if over {
            canvas.fill_round(whole, radius, palette.text.alpha(0.07));
        }
        let thumb = tile.thumb.borrow();
        if thumb.waits {
            let area = [whole[0], whole[1], size[0], TILE_FEET * scale];
            let font = Font::new(20.0 * scale, BOLD);
            canvas.text("…", font, area, ONE_LINE | DT_CENTER, palette.muted);
        }
        let mut pet = tile.pet.borrow_mut();
        if let Some(pet) = pet.get_or_insert_with(|| load(&thumb, scale)) {
            if pet.scale != scale {
                pet.scale = scale;
                pet.player.fit(scale);
            }
            let own = pet.canvas;
            let start = [
                TILE[0] / 2.0 + own.x - from[0] / scale,
                TILE_FEET + own.y - from[1] / scale,
            ];
            let [w, h] = canvas.size();
            let held = (pet.player).draw_over(canvas, [own.w, own.h], start, scale, [0, 0, w, h]);
            if let Some(held) = held {
                self.again_in(held);
            }
        }
        let enabled = tile.control.is_enabled();
        let ink: Colour = if enabled { palette.text } else { palette.faint };
        let times = scale * self.size;
        let font = Font::new(12.0 * times, if on { HEAVY } else { SEMIBOLD });
        let tall = TILE_NAME * times;
        let line = [
            whole[0] + 8.0 * scale,
            whole[1] + size[1] - tall - 5.0 * scale,
            size[0] - 16.0 * scale,
            tall,
        ];
        canvas.text(&thumb.name, font, line, ONE_LINE | DT_CENTER, ink);
        if ring {
            canvas.stroke_round(whole, radius, palette.text, 2.0 * scale.max(1.0));
        } else if on {
            canvas.stroke_round(whole, radius, palette.accent, 2.5 * scale);
        }
    }

    /// One of them changes after this many milliseconds. Asked for only as they are drawn, so
    /// nothing runs while none can be seen.
    fn again_in(&self, held: f64) {
        let least = frame_time().as_secs_f64() * 1000.0;
        let (now, held) = (now(), held.max(least));
        if now + held < self.due.get() {
            self.due.set(now + held);
            let wait = Duration::from_secs_f64(held / 1000.0);
            self.next.get().inspect(|next| next.set(Some(wait)));
        }
    }

    fn frame(&self) {
        self.due.set(f64::INFINITY);
        for tile in self.tiles() {
            if matches!(&*tile.pet.borrow(), Some(Some(_))) {
                tile.control.redraw();
            }
        }
    }
}

impl GalleryView {
    pub fn new(
        mtm: MainThreadMarker,
        parent: HWND,
        thumbs: &[Thumb],
        size: f64,
        on_pick: impl Fn(usize) + Clone + 'static,
    ) -> Self {
        let inner = Rc::new(Inner {
            tiles: OnceCell::new(),
            picked: Cell::new(0),
            window: Cell::new(0),
            size,
            scale: Cell::new(1.0),
            width: Cell::new(0.0),
            offset: Cell::new(0.0),
            held: Cell::new(None),
            placed: Cell::new(false),
            due: Cell::new(f64::INFINITY),
            next: OnceCell::new(),
        });
        let make = Make {
            style: WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
            parent,
            ..Make::default()
        };
        let (hears, draws) = (Rc::downgrade(&inner), Rc::downgrade(&inner));
        let holder = Holder::new(
            make,
            Back::Card,
            Box::new(move |window, message, w, l| hears.upgrade()?.hear(window, message, w, l)),
            Box::new(move |canvas, from, _| {
                if let Some(inner) = draws.upgrade() {
                    inner.draw_bar(canvas, from);
                }
            }),
        );
        inner.window.set(holder.window() as isize);
        let own: Weak<Inner> = Rc::downgrade(&inner);
        let timer = Timer::new(mtm, move || {
            if let Some(inner) = own.upgrade() {
                inner.frame();
            }
        });
        let _ = inner.next.set(timer);
        let made = thumbs.iter().enumerate().map(|(at, thumb)| {
            let (draws, hears) = (Rc::downgrade(&inner), Rc::downgrade(&inner));
            let pick = on_pick.clone();
            let control = Control::new(holder.window(), Kind::Radio, Back::Card, &thumb.name)
                .drawn_by(move |canvas, from, size, scale| {
                    if let Some(inner) = draws.upgrade() {
                        inner.draw(at, canvas, from, size, scale);
                    }
                })
                .on(move |event| match event {
                    Event::Press => pick(at),
                    // The keyboard may go to one out of sight.
                    Event::Focus => {
                        if let Some(inner) = hears.upgrade() {
                            inner.show(at);
                        }
                    }
                    _ => {}
                });
            Tile {
                control,
                thumb: RefCell::new(thumb.clone()),
                pet: RefCell::default(),
            }
        });
        let _ = inner.tiles.set(made.collect());
        Self { inner, holder }
    }

    /// The height it takes in this width.
    pub fn height_in(&self, width: f64) -> f64 {
        let bar = if self.inner.whole() > width { BAR } else { 0.0 };
        self.inner.tile_height() + bar
    }

    /// In points of its parent.
    pub fn place(&self, area: Rect, scale: f64) {
        let [left, top, right, bottom] = pixels(area, scale);
        // SAFETY: our own window.
        unsafe {
            let how = SWP_NOZORDER | SWP_NOACTIVATE;
            let (w, h) = ((right - left).max(0), (bottom - top).max(0));
            let window = self.holder.window();
            SetWindowPos(window, std::ptr::null_mut(), left, top, w, h, how);
        }
        let inner = &self.inner;
        inner.width.set(area.w);
        inner.scale.set(scale);
        let offset = inner.offset.get().clamp(0.0, inner.hidden());
        inner.offset.set(offset);
        inner.place();
        if !inner.placed.replace(true) {
            inner.show(inner.picked.get());
        }
    }

    pub fn picked(&self) -> usize {
        self.inner.picked.get()
    }

    pub fn pick(&self, picked: usize) {
        self.inner.picked.set(picked);
        for (at, tile) in self.inner.tiles().iter().enumerate() {
            tile.control.set_checked(at == picked);
        }
    }

    /// The same pets, some of which may have become ready.
    pub fn update(&self, thumbs: &[Thumb]) {
        for (tile, thumb) in self.inner.tiles().iter().zip(thumbs) {
            if *tile.thumb.borrow() != *thumb {
                tile.thumb.replace(thumb.clone());
                tile.pet.take();
                tile.control.redraw();
            }
        }
    }

    pub fn controls(&self) -> impl Iterator<Item = &Control> {
        self.inner.tiles().iter().map(|tile| &tile.control)
    }

    /// How far it is scrolled, in points.
    pub fn offset(&self) -> f64 {
        self.inner.offset.get()
    }

    /// Where it goes once it has its place.
    pub fn start_at(&self, offset: f64) {
        self.inner.offset.set(offset);
        self.inner.placed.set(true);
    }

    /// The keyboard goes to the one beside it.
    pub fn focus_beside(&self, after: bool) {
        let tiles = self.inner.tiles();
        let Some(at) = tiles.iter().position(|tile| tile.control.has_focus()) else {
            return;
        };
        let next = if after { at + 1 } else { at.wrapping_sub(1) };
        if let Some(tile) = tiles.get(next) {
            super::kit::set_keyboard(true);
            tile.control.focus();
        }
    }
}
