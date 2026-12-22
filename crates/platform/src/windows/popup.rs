//! The window of a bubble: beside the pet, over every app, with controls that work without
//! taking the keyboard from the app in front. Only a click into a field does that.
//!
//! The window with the controls has square corners, which the system draws. It lies on a larger
//! one that only shows a picture: the round card with its shadow. The pet stands on that.

use super::canvas::{Canvas, Colour};
use super::displays::{self, Place};
use super::kit::{self, Back, Holder};
use super::main_loop::{Listener, MainThreadMarker, Told, filter_keys, listen};
use super::motion::{Arrival, Rising};
use super::palette::Palette;
use super::panel::PetPanel;
use super::scenery::Standing;
use super::tooltip::Hints;
use super::window::{FLOATING, Make, Panel, set_level, show_without_focus, stay_above, wide};
use crate::{Fade, Portrait, Rect};
use std::cell::{Cell, RefCell};
use std::ptr::null;
use std::rc::Rc;
use windows_sys::Win32::Foundation::{HWND, LRESULT, POINT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows_sys::Win32::UI::Controls::SetWindowTheme;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Round corners, and a title bar, menus and scroll bars in the owner's colours.
pub(super) fn dress(window: HWND) {
    dress_with(window, DWMWCP_ROUND);
}

fn dress_with(window: HWND, corners: i32) {
    let dark = i32::from(super::system_is_dark());
    let theme = wide(if dark != 0 {
        "DarkMode_Explorer"
    } else {
        "Explorer"
    });
    // SAFETY: our own window, with values of the size given. Older versions refuse what they
    // do not know.
    unsafe {
        DwmSetWindowAttribute(
            window,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const dark).cast(),
            size_of::<i32>() as u32,
        );
        DwmSetWindowAttribute(
            window,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            (&raw const corners).cast(),
            size_of_val(&corners) as u32,
        );
        SetWindowTheme(window, theme.as_ptr(), null());
    }
}

/// Whether the class of the window under the pointer is one to type in.
fn on_field() -> bool {
    // SAFETY: questions about the pointer and the window below it.
    let window = unsafe {
        let at = GetMessagePos();
        let [x, y] = [at as u16 as i16, (at >> 16) as u16 as i16].map(i32::from);
        WindowFromPoint(POINT { x, y })
    };
    let class = super::system::class_of(window).to_lowercase();
    class == "edit" || class.starts_with("richedit")
}

/// The corners of the card.
const RADIUS: f64 = 20.0;
/// How far inside the card its controls' window is: as deep as the corners reach in.
const INSET: f64 = 6.0;
/// Room around the card for its shadow.
const SHADE: f64 = 22.0;
/// Room over the card for the pet, and how tall its body is.
const PEEK: f64 = 58.0;
const PEEK_BODY: f64 = 27.0;

fn grown(area: Rect, by: f64) -> Rect {
    Rect {
        x: area.x - by,
        y: area.y - by,
        w: area.w + 2.0 * by,
        h: area.h + 2.0 * by,
    }
}

/// The card and its shadow, without what is on it.
fn card(size: [i32; 2], scale: f64) -> Option<Canvas> {
    const RINGS: u32 = 12;
    let mut canvas = Canvas::new(size)?;
    let [w, h] = size.map(f64::from);
    let shade = SHADE * scale;
    // Rings over each other, more of them the nearer they are.
    for ring in 0..RINGS {
        let out = shade * 0.8 * (1.0 - f64::from(ring) / f64::from(RINGS));
        let edge = shade - out;
        let area = [edge, edge + 3.0 * scale, w - 2.0 * edge, h - 2.0 * edge];
        canvas.fill_round(area, RADIUS * scale + out, Colour::BLACK.alpha(0.022));
    }
    let area = [shade, shade, w - 2.0 * shade, h - 2.0 * shade];
    canvas.fill_round(area, RADIUS * scale, Palette::now().card);
    Some(canvas)
}

struct Pet {
    panel: PetPanel,
    /// The drawing, with the feet at 0.
    canvas: Rect,
}

/// What is around the controls.
struct Around {
    plate: Panel,
    pet: Option<Pet>,
    /// The window with the controls.
    inside: Cell<isize>,
    /// Drawn once while it comes.
    card: RefCell<Option<Canvas>>,
}

impl Around {
    fn draw(&self, shows: f64, down: f64) {
        let mut card_now = self.card.borrow_mut();
        let size = self.plate.pixels();
        if card_now.as_ref().is_none_or(|it| it.size() != size) {
            *card_now = card(size, self.plate.scale());
        }
        if let Some(card) = &*card_now {
            self.plate.present_as(card, shows, down);
        }
        if shows >= 1.0 {
            // The system keeps what it shows.
            card_now.take();
        }
    }

    /// This much of it, this far below its place in points.
    fn put(&self, place: Place, shows: f64, down: f64) {
        self.draw(shows, down);
        let [x, y, ..] = place.pixels;
        let y = y + (down * place.scale).round() as i32;
        let inside = self.inside.get() as HWND;
        // SAFETY: our own window.
        unsafe {
            let how = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOOWNERZORDER;
            SetLayeredWindowAttributes(inside, 0, (shows * 255.0) as u8, LWA_ALPHA);
            SetWindowPos(inside, std::ptr::null_mut(), x, y, 0, 0, how);
        }
    }
}

pub(super) struct Popup {
    /// Before the plate, which owns it.
    holder: Holder,
    rising: Rc<Rising>,
    around: Rc<Around>,
    pub hints: Hints,
    on_top: Rc<Cell<bool>>,
    visible: Rc<Cell<bool>>,
    frame: Cell<Rect>,
    place: Rc<Cell<Place>>,
    /// The window that had the keyboard before a click into a field.
    before: Rc<Cell<isize>>,
    _front: Listener,
    _colours: Listener,
}

impl Popup {
    /// Made hidden, with this size in points.
    pub fn new(
        mtm: MainThreadMarker,
        size: [f64; 2],
        pet: Option<&Portrait>,
        keys: impl Fn(&MSG) -> bool + 'static,
    ) -> Self {
        let frame = Rect {
            x: 0.0,
            y: 0.0,
            w: size[0],
            h: size[1],
        };
        let place = displays::place(grown(frame, -INSET));
        let plate = Panel::new(mtm, grown(frame, SHADE), true, |_, _, _, _| None);
        let make = Make {
            extended: FLOATING | WS_EX_LAYERED,
            frame: place.pixels,
            // Always over the card, and gone with it.
            parent: plate.hwnd(),
            ..Make::default()
        };
        let pet = pet.and_then(|portrait| {
            let standing = Standing::read(portrait, PEEK_BODY)?;
            let canvas = standing.canvas;
            let area = Rect {
                w: canvas.w,
                h: canvas.h,
                ..Rect::default()
            };
            let panel = PetPanel::on_screen(mtm, area);
            let fade = Fade::default();
            (panel.load(&standing.clip, &portrait.dir, area, fade)).ok()?;
            Some(Pet { panel, canvas })
        });
        let before = Rc::new(Cell::new(0));
        let front = before.clone();
        let hear = move |window: HWND, message, _w, _l| match message {
            WM_MOUSEACTIVATE if on_field() => {
                // SAFETY: a plain question, and our own window.
                unsafe {
                    let now = GetForegroundWindow();
                    if now != window {
                        front.set(now as isize);
                        SetForegroundWindow(window);
                    }
                }
                Some(MA_ACTIVATE as LRESULT)
            }
            WM_MOUSEACTIVATE => Some(MA_NOACTIVATE as LRESULT),
            WM_CLOSE => Some(0),
            _ => None,
        };
        let holder = Holder::new(make, Back::Card, Box::new(hear), Box::new(|_, _, _| {}));
        let window = holder.window();
        dress_with(window, DWMWCP_DONOTROUND);
        // SAFETY: our own window, which shows nothing until it has this.
        unsafe { SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA) };
        let around = Rc::new(Around {
            plate,
            pet,
            inside: Cell::new(window as isize),
            card: RefCell::default(),
        });
        let place = Rc::new(Cell::new(place));
        let (own, at) = (around.clone(), place.clone());
        let rising = Rising::new(move |shows, down| own.put(at.get(), shows, down));
        filter_keys(window, Some(Rc::new(keys)));
        let (on_top, visible) = (Rc::new(Cell::new(true)), Rc::new(Cell::new(false)));
        let front = stay_above(mtm, window, on_top.clone(), visible.clone());
        let own = window as isize;
        let card = around.clone();
        let colours = listen(mtm, move |told| {
            if *told == Told::Settings {
                dress_with(own as HWND, DWMWCP_DONOTROUND);
                card.draw(1.0, 0.0);
                kit::redraw_all(own as HWND);
            }
        });
        Self {
            hints: Hints::new(window),
            holder,
            on_top,
            visible,
            frame: Cell::new(frame),
            place,
            rising,
            around,
            before,
            _front: front,
            _colours: colours,
        }
    }

    pub fn window(&self) -> HWND {
        self.holder.window()
    }

    /// Pixels per point where it is.
    pub fn scale(&self) -> f64 {
        self.place.get().scale
    }

    /// How much taller than the card all of it is.
    pub fn above(&self) -> f64 {
        if self.around.pet.is_some() { PEEK } else { 0.0 }
    }

    /// At this place, in top-left coordinates, without taking the keyboard. Before it shows on a
    /// display of another scale, `fit` places the controls again.
    pub fn show(&self, frame: Rect, fit: impl FnOnce(f64)) {
        // It follows the pet frame by frame: nothing to do when it is already there.
        if self.visible.get() && self.frame.get() == frame {
            return;
        }
        self.frame.set(frame);
        let comes = !self.visible.get();
        if !comes {
            // It goes with the pet from here on.
            self.rising.end();
        }
        let above = self.above();
        let card = Rect {
            y: frame.y + above,
            h: frame.h - above,
            ..frame
        };
        let place = displays::place(grown(card, -INSET));
        let before = self.place.replace(place);
        if self.around.plate.set_frame(grown(card, SHADE)) || comes {
            self.around.draw(1.0, 0.0);
        }
        if let Some(pet) = &self.around.pet {
            let (feet, own) = ([card.x + card.w - 48.0, card.y + 2.0], pet.canvas);
            pet.panel.set_frame(Rect {
                x: feet[0] + own.x,
                y: feet[1] + own.y,
                ..own
            });
        }
        if before.scale != place.scale {
            fit(place.scale);
        }
        if before != place {
            let [x, y, w, h] = place.pixels;
            // SAFETY: our own window.
            unsafe {
                let how = SWP_NOZORDER | SWP_NOACTIVATE;
                SetWindowPos(self.window(), std::ptr::null_mut(), x, y, w, h, how);
            }
        }
        if comes {
            self.visible.set(true);
            self.rising.start();
            self.around.plate.show();
            show_without_focus(self.window(), self.on_top.get());
            if let Some(pet) = &self.around.pet {
                let own = pet.canvas;
                let feet = [-own.x, -own.y];
                pet.panel.arrive(Arrival::Pop, feet, 120.0);
                pet.panel.show();
            }
        }
    }

    pub fn close(&self) {
        if self.visible.replace(false) {
            // SAFETY: our own window; the app that had the keyboard gets it back.
            unsafe {
                let ours = GetForegroundWindow() == self.window();
                ShowWindow(self.window(), SW_HIDE);
                let before = self.before.replace(0);
                if ours && before != 0 {
                    SetForegroundWindow(before as HWND);
                }
            }
            self.rising.end();
            self.around.plate.hide();
            (self.around.pet.iter()).for_each(|pet| pet.panel.hide());
        }
    }

    pub fn set_on_top(&self, on_top: bool) {
        if self.on_top.replace(on_top) != on_top {
            self.around.plate.set_on_top(on_top);
            set_level(self.window(), on_top);
            (self.around.pet.iter()).for_each(|pet| pet.panel.set_on_top(on_top));
        }
    }

    pub fn is_visible(&self) -> bool {
        self.visible.get()
    }

    /// Has the keyboard.
    pub fn is_key(&self) -> bool {
        // SAFETY: a plain question.
        unsafe { GetForegroundWindow() == self.window() }
    }
}

impl Drop for Popup {
    fn drop(&mut self) {
        self.close();
        filter_keys(self.window(), None);
    }
}

/// A place on the card, in the window of the controls.
pub(super) fn inside(area: Rect) -> Rect {
    Rect {
        x: area.x - INSET,
        y: area.y - INSET,
        ..area
    }
}

/// Controls with their places on the card in points, to be placed again on a display of another scale.
#[derive(Default)]
pub(super) struct Placed(RefCell<Vec<(kit::Control, Rect)>>);

impl Placed {
    pub fn add(&self, control: &kit::Control, area: Rect) {
        self.0.borrow_mut().push((control.clone(), area));
    }

    pub fn fit(&self, scale: f64, size: f64) {
        for (control, area) in &*self.0.borrow() {
            control.place(inside(*area), scale, size);
        }
    }
}
