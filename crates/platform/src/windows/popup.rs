//! The window of a bubble: beside the pet, over every app, with controls that work without
//! taking the keyboard from the app in front. Only a click into a field does that.

use super::displays::{self, Place};
use super::kit::{self, Back, Holder};
use super::main_loop::{Listener, MainThreadMarker, Told, filter_keys, listen};
use super::tooltip::Hints;
use super::window::{FLOATING, Make, set_level, show_without_focus, stay_above, wide};
use crate::Rect;
use std::cell::{Cell, RefCell};
use std::ptr::null;
use std::rc::Rc;
use windows_sys::Win32::Foundation::{HWND, LRESULT, POINT};
use windows_sys::Win32::Graphics::Dwm::{
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmSetWindowAttribute,
};
use windows_sys::Win32::UI::Controls::SetWindowTheme;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Round corners, and a title bar, menus and scroll bars in the owner's colours.
pub(super) fn dress(window: HWND) {
    let dark = i32::from(super::system_is_dark());
    let corners = DWMWCP_ROUND;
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

pub(super) struct Popup {
    holder: Holder,
    pub hints: Hints,
    on_top: Rc<Cell<bool>>,
    visible: Rc<Cell<bool>>,
    frame: Cell<Rect>,
    place: Cell<Place>,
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
        keys: impl Fn(&MSG) -> bool + 'static,
    ) -> Self {
        let frame = Rect {
            x: 0.0,
            y: 0.0,
            w: size[0],
            h: size[1],
        };
        let place = displays::place(frame);
        let make = Make {
            extended: FLOATING,
            frame: place.pixels,
            ..Make::default()
        };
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
        dress(window);
        filter_keys(window, Some(Rc::new(keys)));
        let (on_top, visible) = (Rc::new(Cell::new(true)), Rc::new(Cell::new(false)));
        let front = stay_above(mtm, window, on_top.clone(), visible.clone());
        let own = window as isize;
        let colours = listen(mtm, move |told| {
            if *told == Told::Settings {
                dress(own as HWND);
                kit::redraw_all(own as HWND);
            }
        });
        Self {
            hints: Hints::new(window),
            holder,
            on_top,
            visible,
            frame: Cell::new(frame),
            place: Cell::new(place),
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

    /// At this place, in top-left coordinates, without taking the keyboard. Before it shows on a
    /// display of another scale, `fit` places the controls again.
    pub fn show(&self, frame: Rect, fit: impl FnOnce(f64)) {
        // It follows the pet frame by frame: nothing to do when it is already there.
        if self.visible.get() && self.frame.get() == frame {
            return;
        }
        self.frame.set(frame);
        let place = displays::place(frame);
        let before = self.place.replace(place);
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
        if !self.visible.replace(true) {
            show_without_focus(self.window(), self.on_top.get());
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
        }
    }

    pub fn set_on_top(&self, on_top: bool) {
        if self.on_top.replace(on_top) != on_top {
            set_level(self.window(), on_top);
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

/// Controls with their places in points, to be placed again on a display of another scale.
#[derive(Default)]
pub(super) struct Placed(RefCell<Vec<(kit::Control, Rect)>>);

impl Placed {
    pub fn add(&self, control: &kit::Control, area: Rect) {
        self.0.borrow_mut().push((control.clone(), area));
    }

    pub fn fit(&self, scale: f64, size: f64) {
        for (control, area) in &*self.0.borrow() {
            control.place(*area, scale, size);
        }
    }
}
