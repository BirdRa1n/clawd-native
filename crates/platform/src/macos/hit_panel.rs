use super::menu::popup_menu;
use super::panel::floating_panel;
use super::{cursor_position, to_appkit};
use crate::{Gesture, MenuItem, PetInput, Rect};
use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSPanel, NSView};
use objc2_core_graphics::CGEvent;
use objc2_foundation::NSRect;
use std::cell::RefCell;

struct Ivars {
    gesture: RefCell<Gesture>,
    on_input: Box<dyn Fn(PetInput)>,
}

define_class!(
    // SAFETY: NSView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdHitView"]
    #[ivars = Ivars]
    struct HitView;

    impl HitView {
        // Without this the first click would only activate the window.
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            if event.modifierFlags().contains(NSEventModifierFlags::Control) {
                return self.right_click();
            }
            let cursor = self.cursor(event);
            self.ivars().gesture.borrow_mut().press(cursor);
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            let cursor = self.cursor(event);
            let inputs = self.ivars().gesture.borrow_mut().moved(cursor);
            inputs.into_iter().for_each(&self.ivars().on_input);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            let input = self.ivars().gesture.borrow_mut().release();
            input.into_iter().for_each(&self.ivars().on_input);
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, _event: &NSEvent) {
            self.right_click();
        }
    }
);

impl HitView {
    fn new(mtm: MainThreadMarker, on_input: Box<dyn Fn(PetInput)>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars {
            gesture: RefCell::default(),
            on_input,
        });
        // SAFETY: the designated initializer of NSView.
        unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] }
    }

    fn right_click(&self) {
        // The menu takes the release of the button.
        let ended = self.ivars().gesture.borrow_mut().cancel();
        let inputs = ended.into_iter().chain([PetInput::RightClick]);
        inputs.for_each(&self.ivars().on_input);
    }

    /// Where the event happened on screen. Unlike its position in the window, this does not
    /// depend on the window following the drag.
    fn cursor(&self, event: &NSEvent) -> [f64; 2] {
        match event.CGEvent() {
            Some(event) => {
                let point = CGEvent::location(Some(&event));
                [point.x, point.y]
            }
            None => cursor_position(self.mtm()),
        }
    }
}

/// Invisible window over the pet's body that takes the mouse.
pub struct HitPanel {
    mtm: MainThreadMarker,
    panel: Retained<NSPanel>,
}

impl HitPanel {
    /// Starts hidden.
    pub fn new(mtm: MainThreadMarker, frame: Rect, on_input: impl Fn(PetInput) + 'static) -> Self {
        let panel = floating_panel(mtm, frame);
        // Set explicitly: otherwise macOS lets clicks through transparent pixels.
        panel.setIgnoresMouseEvents(false);
        panel.setContentView(Some(&HitView::new(mtm, Box::new(on_input))));
        Self { mtm, panel }
    }

    pub fn show(&self) {
        self.panel.orderFrontRegardless();
    }

    pub fn hide(&self) {
        self.panel.orderOut(None);
    }

    /// Shows a menu at the cursor, in front of the pet, and waits. Returns which
    /// action was chosen.
    pub fn popup_menu(&self, items: Vec<MenuItem>) -> Option<usize> {
        popup_menu(&*self.panel.contentView()?, items)
    }

    pub fn set_frame(&self, frame: Rect) {
        self.panel
            .setFrame_display(to_appkit(frame, self.mtm), false);
    }
}

impl Drop for HitPanel {
    fn drop(&mut self) {
        self.panel.close();
    }
}
