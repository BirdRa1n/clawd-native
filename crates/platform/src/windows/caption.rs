//! The top of a window without the system's title bar: it is dragged there, and its three buttons
//! are in the right corner, over whatever the window shows.

use super::canvas::{Canvas, Colour};
use super::palette::Palette;
use super::text::{DT_CENTER, Font, ONE_LINE, SEMIBOLD};
use super::window::point_of;
use std::cell::{Cell, RefCell};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// In points.
pub(super) const TALL: f64 = 34.0;
const WIDE: f64 = 46.0;
/// The top edge that resizes.
const EDGE: f64 = 5.0;

/// As the system numbers the places of a window, from the left.
const BUTTONS: [u32; 3] = [HTMINBUTTON, HTMAXBUTTON, HTCLOSE];
const OF_FIXED: [u32; 2] = [HTMINBUTTON, HTCLOSE];

#[derive(Default)]
pub(super) struct Caption {
    over: Cell<u32>,
    down: Cell<u32>,
    /// Shown at the left; most windows say it in their page.
    pub title: RefCell<String>,
    /// The window has one size: it cannot be made larger, and has no button for it.
    pub fixed: Cell<bool>,
    /// Draws again whatever is behind the buttons.
    pub on_change: RefCell<Option<Box<dyn Fn()>>>,
}

fn scale_of(window: HWND) -> f64 {
    // SAFETY: a question about our own window.
    f64::from(unsafe { GetDpiForWindow(window) }.max(96)) / 96.0
}

/// What is at this point of a window this wide, both in points.
fn place_at([x, y]: [f64; 2], wide: f64, zoomed: bool, buttons: &[u32]) -> u32 {
    let from_right = wide - x;
    let count = buttons.len();
    if (0.0..TALL).contains(&y) && from_right > 0.0 && from_right <= count as f64 * WIDE {
        return buttons[count - 1 - ((from_right / WIDE) as usize).min(count - 1)];
    }
    if y < EDGE && !zoomed {
        HTTOP
    } else if y < TALL {
        HTCAPTION
    } else {
        HTCLIENT
    }
}

impl Caption {
    fn buttons(&self) -> &'static [u32] {
        if self.fixed.get() {
            &OF_FIXED
        } else {
            &BUTTONS
        }
    }

    fn set(&self, over: u32, down: u32) {
        let changed = self.over.replace(over) != over;
        if self.down.replace(down) != down || changed {
            self.on_change.borrow().as_ref().inspect(|draw| draw());
        }
    }

    /// Takes the messages of the window's edge.
    pub fn hear(&self, window: HWND, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let place = w as u32;
        match message {
            WM_NCCALCSIZE if w != 0 => {
                // SAFETY: the system gives this structure to change, whose first rectangle is
                // the whole window's. The sides and the bottom stay as it wants them.
                unsafe {
                    let area = &mut (*(l as *mut NCCALCSIZE_PARAMS)).rgrc[0];
                    let top = area.top;
                    let answer = DefWindowProcW(window, message, w, l);
                    area.top = top;
                    if IsZoomed(window) != 0 {
                        // That much of it is over the edge of the display.
                        let dpi = GetDpiForWindow(window).max(96);
                        area.top += GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi)
                            + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                    }
                    Some(answer)
                }
            }
            WM_NCHITTEST => {
                // SAFETY: questions about our own window.
                unsafe {
                    let answer = DefWindowProcW(window, message, w, l);
                    if answer != HTCLIENT as LRESULT {
                        return Some(answer);
                    }
                    let [x, y] = point_of(l);
                    let mut at = POINT { x, y };
                    ScreenToClient(window, &mut at);
                    let mut inside = RECT::default();
                    GetClientRect(window, &mut inside);
                    let scale = scale_of(window);
                    let at = [f64::from(at.x) / scale, f64::from(at.y) / scale];
                    let wide = f64::from(inside.right) / scale;
                    // Without an edge to take it by.
                    let still = self.fixed.get() || IsZoomed(window) != 0;
                    Some(place_at(at, wide, still, self.buttons()) as LRESULT)
                }
            }
            WM_NCMOUSEMOVE => {
                let over = if BUTTONS.contains(&place) { place } else { 0 };
                self.set(over, self.down.get());
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE | TME_NONCLIENT,
                    hwndTrack: window,
                    dwHoverTime: 0,
                };
                // SAFETY: a structure with its size, about our own window.
                unsafe { TrackMouseEvent(&mut track) };
                None
            }
            WM_NCMOUSELEAVE | WM_MOUSELEAVE => {
                self.set(0, 0);
                None
            }
            // The system would draw its own old buttons.
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if BUTTONS.contains(&place) => {
                self.set(place, place);
                Some(0)
            }
            WM_NCLBUTTONUP if BUTTONS.contains(&place) => {
                let pressed = self.down.get() == place;
                self.set(0, 0);
                if pressed {
                    // SAFETY: messages without pointers to our own window.
                    unsafe {
                        let what = match place {
                            HTMINBUTTON => SC_MINIMIZE,
                            HTMAXBUTTON if IsZoomed(window) != 0 => SC_RESTORE,
                            HTMAXBUTTON => SC_MAXIMIZE,
                            _ => SC_CLOSE,
                        };
                        PostMessageW(window, WM_SYSCOMMAND, what as usize, 0);
                    }
                }
                Some(0)
            }
            _ => None,
        }
    }

    /// Draws them over a canvas that starts `from` this pixel of the window, `wide` pixels wide.
    pub fn draw(&self, window: HWND, canvas: &mut Canvas, from: [f64; 2], wide: f64, scale: f64) {
        let palette = Palette::now();
        let title = self.title.borrow();
        if !title.is_empty() {
            let room = wide - (3.0 * WIDE + 24.0) * scale;
            let area = [16.0 * scale - from[0], -from[1], room, TALL * scale];
            let font = Font::new(13.0 * scale, SEMIBOLD);
            canvas.text(&title, font, area, ONE_LINE, palette.text);
        }
        // SAFETY: a question about our own window.
        let zoomed = unsafe { IsZoomed(window) != 0 };
        let buttons = self.buttons();
        for (at, place) in buttons.iter().copied().enumerate() {
            let sign = match place {
                HTMINBUTTON => "\u{E921}",
                HTMAXBUTTON if zoomed => "\u{E923}",
                HTMAXBUTTON => "\u{E922}",
                _ => "\u{E8BB}",
            };
            let left = wide - (buttons.len() - at) as f64 * WIDE * scale;
            let area = [left - from[0], -from[1], WIDE * scale, TALL * scale];
            let mut ink = palette.text;
            if self.over.get() == place {
                let strong = self.down.get() == place;
                let behind = if place == HTCLOSE {
                    ink = Colour::WHITE;
                    Colour(196, 43, 28, if strong { 0.85 } else { 1.0 })
                } else {
                    palette.text.alpha(if strong { 0.2 } else { 0.1 })
                };
                canvas.fill_round(area, 0.0, behind);
            }
            let font = Font::signs(10.0 * scale);
            canvas.text(sign, font, area, ONE_LINE | DT_CENTER, ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_are_in_the_right_corner() {
        let at = |x, y| place_at([x, y], 800.0, false, &BUTTONS);
        assert_eq!(at(790.0, 1.0), HTCLOSE, "up to the very corner");
        assert_eq!(at(740.0, 20.0), HTMAXBUTTON);
        assert_eq!(at(670.0, 20.0), HTMINBUTTON);
        assert_eq!(at(300.0, 20.0), HTCAPTION);
        assert_eq!(at(300.0, 1.0), HTTOP);
        assert_eq!(place_at([300.0, 1.0], 800.0, true, &BUTTONS), HTCAPTION);
        assert_eq!(at(790.0, 60.0), HTCLIENT);
        let fixed = |x| place_at([x, 20.0], 800.0, true, &OF_FIXED);
        assert_eq!(
            [790.0, 740.0, 670.0].map(fixed),
            [HTCLOSE, HTMINBUTTON, HTCAPTION]
        );
    }
}
