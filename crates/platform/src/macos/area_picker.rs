//! A screen over the work area where the owner draws the rectangle free roam may use.

use super::to_appkit;
use crate::Rect;
use clawd_core::{Grip, drag_selection, hit_test};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Sel};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, Message, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSApplication, NSBackingStoreType, NSBezierPath, NSButton, NSColor, NSCursor, NSEvent, NSFont,
    NSScreenSaverWindowLevel, NSTextAlignment, NSTextField, NSTrackingArea, NSTrackingAreaOptions,
    NSView, NSWindingRule, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::cell::RefCell;

/// The words on the screen.
#[derive(Clone, Debug)]
pub struct PickerText {
    pub hint: String,
    pub too_small: String,
    pub cancel: String,
    pub apply: String,
}

type Done = Box<dyn FnOnce(Option<[f64; 4]>)>;

struct State {
    selection: Option<[f64; 4]>,
    /// What the drag does, where it started and the selection then.
    drag: Option<(Grip, [f64; 2], Option<[f64; 4]>)>,
    minimum: [f64; 2],
    text: PickerText,
    done: Option<Done>,
}

struct Ivars {
    state: RefCell<State>,
    size_label: Retained<NSTextField>,
    hint_label: Retained<NSTextField>,
    apply: RefCell<Option<Retained<NSButton>>>,
}

define_class!(
    // SAFETY: NSWindow has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSWindow))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdPickerWindow"]
    struct PickerWindow;

    impl PickerWindow {
        // A window without a title bar only takes the keyboard when it says so.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key_window(&self) -> bool {
            true
        }
    }
);

define_class!(
    // SAFETY: NSView has no subclassing requirements and the type has no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "ClawdPickerView"]
    #[ivars = Ivars]
    struct PickerView;

    impl PickerView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            true
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            self.draw();
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let point = self.point(event);
            let mut state = self.ivars().state.borrow_mut();
            let grip = hit_test(state.selection, point);
            state.drag = Some((grip, point, state.selection));
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            let point = self.point(event);
            let size = self.size();
            {
                let mut state = self.ivars().state.borrow_mut();
                let Some((grip, start, initial)) = state.drag else { return };
                state.selection = Some(drag_selection(grip, start, point, initial, size));
            }
            self.changed();
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {
            self.ivars().state.borrow_mut().drag = None;
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            let point = self.point(event);
            let grip = hit_test(self.ivars().state.borrow().selection, point);
            cursor(grip).set();
        }

        #[unsafe(method(keyDown:))]
        fn key_down(&self, event: &NSEvent) {
            match event.keyCode() {
                // Escape.
                53 => self.finish(false),
                // Return and Enter.
                36 | 76 => self.finish(true),
                _ => {}
            }
        }

        #[unsafe(method(cancelPicking:))]
        fn cancel_picking(&self, _sender: Option<&AnyObject>) {
            self.finish(false);
        }

        #[unsafe(method(applyPicking:))]
        fn apply_picking(&self, _sender: Option<&AnyObject>) {
            self.finish(true);
        }
    }
);

#[expect(
    deprecated,
    reason = "their replacements need macOS 15, and these still work there"
)]
fn cursor(grip: Grip) -> Retained<NSCursor> {
    match grip {
        Grip::Move => NSCursor::openHandCursor(),
        Grip::East | Grip::West => NSCursor::resizeLeftRightCursor(),
        Grip::North | Grip::South => NSCursor::resizeUpDownCursor(),
        _ => NSCursor::crosshairCursor(),
    }
}

fn label(mtm: MainThreadMarker, size: f64) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(&NSString::from_str(""), mtm);
    label.setFont(Some(&NSFont::boldSystemFontOfSize(size)));
    label.setTextColor(Some(&NSColor::whiteColor()));
    label.setAlignment(NSTextAlignment::Center);
    label
}

fn plate(label: Retained<NSTextField>) -> Retained<NSTextField> {
    label.setDrawsBackground(true);
    label.setBackgroundColor(Some(&NSColor::colorWithWhite_alpha(0.0, 0.7)));
    label
}

fn button(view: &PickerView, title: &str, action: Sel, key: &str) -> Retained<NSButton> {
    let target: &AnyObject = view.as_ref();
    // SAFETY: the view answers the action, and outlives the button it holds.
    let button = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str(title),
            Some(target),
            Some(action),
            view.mtm(),
        )
    };
    button.setKeyEquivalent(&NSString::from_str(key));
    view.addSubview(&button);
    button
}

impl PickerView {
    fn new(mtm: MainThreadMarker, frame: NSRect, state: State) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars {
            state: RefCell::new(state),
            size_label: plate(label(mtm, 22.0)),
            hint_label: label(mtm, 15.0),
            apply: RefCell::default(),
        });
        // SAFETY: the designated initializer of NSView.
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        view.addSubview(&view.ivars().size_label);
        view.addSubview(&view.ivars().hint_label);
        let text = view.ivars().state.borrow().text.clone();
        let cancel = button(&view, &text.cancel, sel!(cancelPicking:), "\u{1b}");
        let apply = button(&view, &text.apply, sel!(applyPicking:), "\r");
        let [w, h] = [frame.size.width, frame.size.height];
        let width = |b: &NSButton| b.fittingSize().width.max(96.0);
        let (cw, aw) = (width(&cancel), width(&apply));
        let left = (w - cw - aw - 12.0) / 2.0;
        cancel.setFrame(NSRect::new(
            NSPoint::new(left, h - 64.0),
            NSSize::new(cw, 32.0),
        ));
        apply.setFrame(NSRect::new(
            NSPoint::new(left + cw + 12.0, h - 64.0),
            NSSize::new(aw, 32.0),
        ));
        view.ivars().apply.replace(Some(apply));
        let options = NSTrackingAreaOptions::MouseMoved
            | NSTrackingAreaOptions::ActiveAlways
            | NSTrackingAreaOptions::InVisibleRect;
        // SAFETY: the view owns the area and is its owner, so it outlives it.
        let area = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                frame,
                options,
                Some(view.as_ref()),
                None,
            )
        };
        view.addTrackingArea(&area);
        view.changed();
        view
    }

    fn point(&self, event: &NSEvent) -> [f64; 2] {
        let point = self.convertPoint_fromView(event.locationInWindow(), None);
        [point.x, point.y]
    }

    fn size(&self) -> [f64; 2] {
        let size = self.bounds().size;
        [size.width, size.height]
    }

    fn fits(&self) -> bool {
        let state = self.ivars().state.borrow();
        let [_, _, w, h] = state.selection.unwrap_or_default();
        w >= state.minimum[0].ceil() && h >= state.minimum[1].ceil()
    }

    /// Labels and the button follow the selection.
    fn changed(&self) {
        let fits = self.fits();
        let ivars = self.ivars();
        let state = ivars.state.borrow();
        let [w, _] = self.size();
        let hint = if state.selection.is_some() && !fits {
            &state.text.too_small
        } else {
            &state.text.hint
        };
        ivars.hint_label.setStringValue(&NSString::from_str(hint));
        ivars
            .hint_label
            .setFrame(NSRect::new(NSPoint::new(0.0, 28.0), NSSize::new(w, 24.0)));
        match state.selection {
            Some([x, y, sw, sh]) => {
                let size = format!("{} × {}", sw.round(), sh.round());
                ivars.size_label.setStringValue(&NSString::from_str(&size));
                // On a dark plate, readable over anything inside the area.
                let fit = ivars.size_label.fittingSize();
                let (lw, lh) = (fit.width + 20.0, fit.height + 8.0);
                let middle = NSPoint::new(x + (sw - lw) / 2.0, y + (sh - lh) / 2.0);
                ivars
                    .size_label
                    .setFrame(NSRect::new(middle, NSSize::new(lw, lh)));
            }
            None => ivars.size_label.setStringValue(&NSString::from_str("")),
        }
        if let Some(apply) = ivars.apply.borrow().as_ref() {
            apply.setEnabled(fits);
        }
        self.setNeedsDisplay(true);
    }

    fn draw(&self) {
        let bounds = self.bounds();
        let selection = self.ivars().state.borrow().selection;
        let shade = NSBezierPath::bezierPathWithRect(bounds);
        shade.setWindingRule(NSWindingRule::EvenOdd);
        let Some([x, y, w, h]) = selection else {
            NSColor::colorWithWhite_alpha(0.0, 0.45).setFill();
            shade.fill();
            return;
        };
        let rect = NSRect::new(NSPoint::new(x, y), NSSize::new(w, h));
        shade.appendBezierPathWithRect(rect);
        NSColor::colorWithWhite_alpha(0.0, 0.45).setFill();
        shade.fill();
        let color = if self.fits() {
            NSColor::whiteColor()
        } else {
            NSColor::colorWithSRGBRed_green_blue_alpha(0.95, 0.45, 0.35, 1.0)
        };
        color.setStroke();
        let border = NSBezierPath::bezierPathWithRect(rect);
        border.setLineWidth(2.0);
        border.stroke();
        color.setFill();
        for (hx, hy) in [
            (x, y),
            (x + w / 2.0, y),
            (x + w, y),
            (x, y + h / 2.0),
            (x + w, y + h / 2.0),
            (x, y + h),
            (x + w / 2.0, y + h),
            (x + w, y + h),
        ] {
            let handle = NSRect::new(NSPoint::new(hx - 4.0, hy - 4.0), NSSize::new(8.0, 8.0));
            NSBezierPath::fillRect(handle);
        }
    }

    /// Calls back once, with the selection when it is applied and fits.
    fn finish(&self, apply: bool) {
        // The callback may close the window, which holds this view.
        let _keep = self.retain();
        let _window = self.window();
        if apply && !self.fits() {
            return;
        }
        let (done, selection) = {
            let mut state = self.ivars().state.borrow_mut();
            (state.done.take(), state.selection)
        };
        if let Some(window) = self.window() {
            window.orderOut(None);
        }
        if let Some(done) = done {
            done(selection.filter(|_| apply));
        }
    }
}

/// Open while it lives; dropping it cancels without a callback.
pub struct AreaPicker {
    window: Retained<PickerWindow>,
    view: Retained<PickerView>,
}

impl AreaPicker {
    /// Covers `work`, the work area of a display, above everything, and takes the keyboard.
    /// `initial` and the result are `[x, y, width, height]` from its top left corner; the
    /// result is `None` when cancelled. *Use* needs at least `minimum`.
    pub fn open(
        mtm: MainThreadMarker,
        work: Rect,
        initial: Option<[f64; 4]>,
        minimum: [f64; 2],
        text: PickerText,
        done: impl FnOnce(Option<[f64; 4]>) + 'static,
    ) -> Self {
        let frame = to_appkit(work, mtm);
        let this = PickerWindow::alloc(mtm).set_ivars(());
        // SAFETY: the designated initializer of NSWindow.
        let window: Retained<PickerWindow> = unsafe {
            msg_send![
                super(this),
                initWithContentRect: frame,
                styleMask: NSWindowStyleMask::Borderless,
                backing: NSBackingStoreType::Buffered,
                defer: false
            ]
        };
        // SAFETY: the window is kept by this struct, not released by closing.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setLevel(NSScreenSaverWindowLevel);
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        let state = State {
            selection: initial,
            drag: None,
            minimum,
            text,
            done: Some(Box::new(done)),
        };
        let bounds = NSRect::new(NSPoint::ZERO, frame.size);
        let view = PickerView::new(mtm, bounds, state);
        window.setContentView(Some(&view));
        window.setAcceptsMouseMovedEvents(true);
        NSApplication::sharedApplication(mtm).activate();
        window.makeKeyAndOrderFront(None);
        window.makeFirstResponder(Some(&view));
        Self { window, view }
    }

    /// Closes without calling back.
    pub fn cancel(self) {}

    pub fn is_open(&self) -> bool {
        self.view.ivars().state.borrow().done.is_some()
    }
}

impl Drop for AreaPicker {
    fn drop(&mut self) {
        self.view.ivars().state.borrow_mut().done = None;
        self.window.orderOut(None);
        self.window.close();
    }
}

/// The first language the user prefers is Portuguese.
pub fn prefers_portuguese() -> bool {
    let languages = objc2_foundation::NSLocale::preferredLanguages();
    languages
        .firstObject()
        .is_some_and(|first| first.to_string().starts_with("pt"))
}
