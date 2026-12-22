use super::canvas::Canvas;
use super::displays;
use super::main_loop::MainThreadMarker;
use super::menu::popup_menu;
use super::window::{Panel, point_of};
use crate::{Gesture, MenuItem, PetInput, Rect};
use std::cell::RefCell;
use std::rc::Rc;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

struct Input {
    gesture: RefCell<Gesture>,
    on_input: Box<dyn Fn(PetInput)>,
}

impl Input {
    fn cancel(&self) {
        let ended = self.gesture.borrow_mut().cancel();
        ended.into_iter().for_each(&self.on_input);
    }

    fn hear(&self, hwnd: HWND, message: u32, _w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        // SAFETY: our own window.
        let cursor = || unsafe {
            let [x, y] = point_of(l);
            let mut at = POINT { x, y };
            ClientToScreen(hwnd, &mut at);
            displays::point([at.x, at.y])
        };
        match message {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                // SAFETY: our own window.
                unsafe { SetCapture(hwnd) };
                let lost = self.gesture.borrow_mut().press(cursor());
                lost.into_iter().for_each(&self.on_input);
            }
            WM_MOUSEMOVE => {
                let inputs = self.gesture.borrow_mut().moved(cursor());
                inputs.into_iter().for_each(&self.on_input);
            }
            WM_LBUTTONUP => {
                let input = self.gesture.borrow_mut().release();
                // SAFETY: a plain call.
                unsafe { ReleaseCapture() };
                input.into_iter().for_each(&self.on_input);
            }
            // Something else took the mouse.
            WM_CAPTURECHANGED => self.cancel(),
            WM_RBUTTONDOWN => self.cancel(),
            WM_RBUTTONUP => (self.on_input)(PetInput::RightClick),
            _ => return None,
        }
        Some(0)
    }
}

/// Invisible window over the pet's body that takes the mouse.
pub struct HitPanel {
    mtm: MainThreadMarker,
    panel: Panel,
    input: Rc<Input>,
}

impl HitPanel {
    /// Starts hidden.
    pub fn new(mtm: MainThreadMarker, frame: Rect, on_input: impl Fn(PetInput) + 'static) -> Self {
        let input = Rc::new(Input {
            gesture: RefCell::default(),
            on_input: Box::new(on_input),
        });
        let own = input.clone();
        let panel = Panel::new(mtm, frame, false, move |hwnd, message, w, l| {
            own.hear(hwnd, message, w, l)
        });
        let this = Self { mtm, panel, input };
        this.fill();
        this
    }

    /// Almost invisible: Windows lets clicks through what is wholly transparent.
    fn fill(&self) {
        if let Some(mut canvas) = Canvas::new(self.panel.pixels()) {
            canvas.pixels_mut().fill(0x0100_0000);
            self.panel.present(&canvas);
        }
    }

    /// The button is up. Ends a drag whose release went to something else, such as a dialog.
    pub fn end_press(&self) {
        self.input.cancel();
    }

    pub fn show(&self) {
        self.panel.show();
    }

    pub fn hide(&self) {
        self.panel.hide();
    }

    /// At the pet's level, so it stays over it.
    pub fn set_on_top(&self, on_top: bool) {
        self.panel.set_on_top(on_top);
    }

    /// Shows a menu at the cursor, in front of the pet, and waits. Returns which
    /// action was chosen.
    pub fn popup_menu(&self, items: Vec<MenuItem>) -> Option<usize> {
        popup_menu(self.mtm, &items)
    }

    pub fn set_frame(&self, frame: Rect) {
        if self.panel.set_frame(frame) {
            self.fill();
        }
    }

    /// The window, for tests.
    pub fn window(&self) -> isize {
        self.panel.hwnd() as isize
    }
}
