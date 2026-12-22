//! A screen over the work area where the owner draws the rectangle free roam may use.

use super::canvas::{Canvas, Colour};
use super::displays;
use super::main_loop::MainThreadMarker;
use super::palette::Palette;
use super::text::{self, BOLD, DT_CENTER, Font, MEDIUM, ONE_LINE};
use super::window::{Make, Window, point_of};
use crate::{PickerText, Rect};
use clawd_core::{Grip, drag_selection, hit_test};
use std::cell::{Cell, OnceCell, RefCell};
use std::ptr::null_mut;
use std::rc::{Rc, Weak};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, SetFocus, VK_ESCAPE, VK_RETURN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

type Done = Box<dyn FnOnce(Option<[f64; 4]>)>;

struct State {
    selection: Option<[f64; 4]>,
    /// What the drag does, where it started and the selection then.
    drag: Option<(Grip, [f64; 2], Option<[f64; 4]>)>,
    minimum: [f64; 2],
    text: PickerText,
    done: Option<Done>,
}

struct Shared {
    state: RefCell<State>,
    window: OnceCell<Window>,
    canvas: RefCell<Option<Canvas>>,
    /// In points.
    size: [f64; 2],
    scale: f64,
    /// The button pressed: whether it is *Use*.
    pressed: Cell<Option<bool>>,
}

/// Behind everything outside the selection, and inside it, where it only has to take the mouse.
const SHADE: u32 = 0x7300_0000;
const CLEAR: u32 = 0x0100_0000;

impl Shared {
    fn fits(&self) -> bool {
        let state = self.state.borrow();
        let [_, _, w, h] = state.selection.unwrap_or_default();
        w >= state.minimum[0].ceil() && h >= state.minimum[1].ceil()
    }

    /// Cancel's place and *Use*'s.
    fn buttons(&self) -> [[f64; 4]; 2] {
        let state = self.state.borrow();
        let font = Font::new(13.0 * self.scale, MEDIUM);
        let width = |title: &str| (text::width(title, font) / self.scale + 32.0).max(96.0);
        let (cw, aw) = (width(&state.text.cancel), width(&state.text.apply));
        let [w, h] = self.size;
        let left = (w - cw - aw - 12.0) / 2.0;
        [
            [left, h - 64.0, cw, 32.0],
            [left + cw + 12.0, h - 64.0, aw, 32.0],
        ]
    }

    fn button_at(&self, [x, y]: [f64; 2]) -> Option<bool> {
        let inside = |[left, top, w, h]: [f64; 4]| {
            (left..left + w).contains(&x) && (top..top + h).contains(&y)
        };
        self.buttons()
            .into_iter()
            .position(inside)
            .map(|at| at == 1)
    }

    fn draw(&self) {
        let Some(window) = self.window.get().map(Window::hwnd) else {
            return;
        };
        let fits = self.fits();
        let buttons = self.buttons();
        let state = self.state.borrow();
        let mut kept = self.canvas.borrow_mut();
        let scale = self.scale;
        let size = self.size.map(|n| (n * scale).round() as i32);
        if kept.is_none() {
            *kept = Canvas::new(size);
        }
        let Some(canvas) = kept.as_mut() else { return };
        canvas.pixels_mut().fill(SHADE);
        let colour = if fits {
            Colour::WHITE
        } else {
            Colour(242, 115, 89, 1.0)
        };
        if let Some([x, y, w, h]) = state.selection {
            let area = [x, y, w, h].map(|n| n * scale);
            clear(canvas, area);
            let [x, y, w, h] = area;
            let edge = scale.max(1.0);
            let frame = [x - edge, y - edge, w + 2.0 * edge, h + 2.0 * edge];
            canvas.stroke_round(frame, 0.0, colour, 2.0 * edge);
            let half = 4.0 * scale;
            for across in [0.0, 0.5, 1.0] {
                for down in [0.0, 0.5, 1.0] {
                    if (across, down) != (0.5, 0.5) {
                        let (hx, hy) = (x + w * across - half, y + h * down - half);
                        canvas.fill_round([hx, hy, 2.0 * half, 2.0 * half], 0.0, colour);
                    }
                }
            }
            // On a dark plate, readable over anything inside the area.
            let words = format!(
                "{} × {}",
                state.selection.map_or(0.0, |it| it[2]).round(),
                state.selection.map_or(0.0, |it| it[3]).round()
            );
            let font = Font::new(22.0 * scale, BOLD);
            let (lw, lh) = (
                text::width(&words, font) + 20.0 * scale,
                text::line_height(font) + 8.0 * scale,
            );
            let plate = [x + (w - lw) / 2.0, y + (h - lh) / 2.0, lw, lh];
            canvas.fill_round(plate, 0.0, Colour::BLACK.alpha(0.7));
            canvas.text(&words, font, plate, ONE_LINE | DT_CENTER, Colour::WHITE);
        }
        let hint = if state.selection.is_some() && !fits {
            &state.text.too_small
        } else {
            &state.text.hint
        };
        let [w, _] = self.size;
        let place = [0.0, 28.0, w, 24.0].map(|n| n * scale);
        let font = Font::new(15.0 * scale, BOLD);
        canvas.text(hint, font, place, ONE_LINE | DT_CENTER, Colour::WHITE);
        let palette = Palette::now();
        let titles = [&state.text.cancel, &state.text.apply];
        for (at, (area, title)) in buttons.into_iter().zip(titles).enumerate() {
            let area = area.map(|n| n * scale);
            let (fill, ink) = match (at == 1, fits) {
                (true, true) => (palette.accent, palette.on_accent),
                (true, false) => (palette.button_down, palette.faint),
                (false, _) => (palette.button, palette.text),
            };
            canvas.fill_round(area, 6.0 * scale, fill);
            canvas.stroke_round(area, 6.0 * scale, palette.button_down, scale.max(1.0));
            let font = Font::new(13.0 * scale, MEDIUM);
            canvas.text(title, font, area, ONE_LINE | DT_CENTER, ink);
        }
        let [cx, cy] = size;
        let (all, from) = (SIZE { cx, cy }, POINT { x: 0, y: 0 });
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: the canvas holds its bitmap in this context.
        unsafe {
            UpdateLayeredWindow(
                window,
                null_mut(),
                std::ptr::null(),
                &all,
                canvas.context(),
                &from,
                0,
                &blend,
                ULW_ALPHA,
            );
        }
    }

    /// Calls back once, with the selection when it is applied and fits.
    fn finish(&self, apply: bool) {
        if apply && !self.fits() {
            return;
        }
        let (done, selection) = {
            let mut state = self.state.borrow_mut();
            (state.done.take(), state.selection)
        };
        self.canvas.take();
        if let Some(window) = self.window.get() {
            // SAFETY: our own window.
            unsafe { ShowWindow(window.hwnd(), SW_HIDE) };
        }
        if let Some(done) = done {
            done(selection.filter(|_| apply));
        }
    }

    fn hear(&self, window: HWND, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let point = || point_of(l).map(|n| f64::from(n) / self.scale);
        match message {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let point = point();
                self.pressed.set(self.button_at(point));
                // SAFETY: our own window.
                unsafe { SetCapture(window) };
                if self.pressed.get().is_none() {
                    let mut state = self.state.borrow_mut();
                    let grip = hit_test(state.selection, point);
                    state.drag = Some((grip, point, state.selection));
                }
            }
            WM_MOUSEMOVE => {
                {
                    let mut state = self.state.borrow_mut();
                    let Some((grip, start, initial)) = state.drag else {
                        return Some(0);
                    };
                    state.selection =
                        Some(drag_selection(grip, start, point(), initial, self.size));
                }
                self.draw();
            }
            WM_LBUTTONUP => {
                // SAFETY: a plain call.
                unsafe { ReleaseCapture() };
                self.state.borrow_mut().drag = None;
                let pressed = self.pressed.take();
                if let Some(apply) = pressed
                    && self.button_at(point()) == pressed
                {
                    self.finish(apply);
                }
            }
            WM_CAPTURECHANGED => self.state.borrow_mut().drag = None,
            WM_SETCURSOR => {
                let [x, y] = displays::cursor_pixels();
                let mut at = POINT { x, y };
                // SAFETY: our own window, and pointers of the system.
                unsafe {
                    windows_sys::Win32::Graphics::Gdi::ScreenToClient(window, &mut at);
                    let point = [at.x, at.y].map(|n| f64::from(n) / self.scale);
                    let name = if self.button_at(point).is_some() {
                        IDC_ARROW
                    } else {
                        match hit_test(self.state.borrow().selection, point) {
                            Grip::Move => IDC_SIZEALL,
                            Grip::East | Grip::West => IDC_SIZEWE,
                            Grip::North | Grip::South => IDC_SIZENS,
                            _ => IDC_CROSS,
                        }
                    };
                    SetCursor(LoadCursorW(null_mut(), name));
                }
                return Some(1);
            }
            WM_KEYDOWN => match w as u16 {
                VK_ESCAPE => self.finish(false),
                VK_RETURN => self.finish(true),
                _ => return None,
            },
            WM_CLOSE => self.finish(false),
            _ => return None,
        }
        Some(0)
    }
}

/// Only takes the mouse there.
fn clear(canvas: &mut Canvas, [x, y, w, h]: [f64; 4]) {
    let [width, height] = canvas.size();
    let side = |n: f64, most: i32| (n.round() as i32).clamp(0, most) as usize;
    let (left, right) = (side(x, width), side(x + w, width));
    let (top, bottom) = (side(y, height), side(y + h, height));
    let across = width as usize;
    let pixels = canvas.pixels_mut();
    for row in top..bottom {
        pixels[row * across + left..row * across + right].fill(CLEAR);
    }
}

/// Open while it lives; dropping it cancels without a callback.
pub struct AreaPicker {
    shared: Rc<Shared>,
}

impl AreaPicker {
    /// Covers `work`, the work area of a display, above everything, and takes the keyboard.
    /// `initial` and the result are `[x, y, width, height]` from its top left corner; the
    /// result is `None` when cancelled. *Use* needs at least `minimum`.
    pub fn open(
        _mtm: MainThreadMarker,
        work: Rect,
        initial: Option<[f64; 4]>,
        minimum: [f64; 2],
        text: PickerText,
        done: impl FnOnce(Option<[f64; 4]>) + 'static,
    ) -> Self {
        let place = displays::place(work);
        let title = text.hint.clone();
        let shared = Rc::new(Shared {
            state: RefCell::new(State {
                selection: initial,
                drag: None,
                minimum,
                text,
                done: Some(Box::new(done)),
            }),
            window: OnceCell::new(),
            canvas: RefCell::default(),
            size: [work.w, work.h],
            scale: place.scale,
            pressed: Cell::new(None),
        });
        let own: Weak<Shared> = Rc::downgrade(&shared);
        let make = Make {
            title: &title,
            extended: WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            frame: place.pixels,
            ..Make::default()
        };
        let window = Window::new(make, move |window, message, w, l| {
            own.upgrade()?.hear(window, message, w, l)
        });
        let hwnd = window.hwnd();
        let _ = shared.window.set(window);
        shared.draw();
        // SAFETY: our own window, which the owner asked for.
        unsafe {
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
        }
        Self { shared }
    }

    /// Closes without calling back.
    pub fn cancel(self) {}

    pub fn is_open(&self) -> bool {
        self.shared.state.borrow().done.is_some()
    }

    /// The window, for tests.
    pub fn window(&self) -> isize {
        self.shared
            .window
            .get()
            .map_or(0, |window| window.hwnd() as isize)
    }
}

impl Drop for AreaPicker {
    fn drop(&mut self) {
        self.shared.state.borrow_mut().done = None;
        if let Some(window) = self.shared.window.get() {
            // SAFETY: our own window, whose last holder may still be running.
            unsafe { ShowWindow(window.hwnd(), SW_HIDE) };
        }
    }
}
