//! Delivers mouse and key events to a real picker. It shows briefly, over a small rectangle.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSWindow};
    use objc2_foundation::{NSPoint, NSString};
    use platform::Rect;
    use platform::macos::{AreaPicker, PickerText};
    use std::cell::RefCell;
    use std::rc::Rc;

    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    let text = PickerText {
        hint: "hint".into(),
        too_small: "small".into(),
        cancel: "Cancel".into(),
        apply: "Use".into(),
    };
    let work = Rect {
        x: 200.0,
        y: 200.0,
        w: 400.0,
        h: 300.0,
    };
    let open = |initial| {
        let result = Rc::new(RefCell::new(None));
        let seen = result.clone();
        let picker = AreaPicker::open(mtm, work, initial, [100.0, 80.0], text.clone(), move |r| {
            *seen.borrow_mut() = Some(r)
        });
        let windows = app.windows();
        let window = (windows.iter())
            .find(|w| w.isVisible() && w.frame().size.width == 400.0)
            .expect("the picker");
        (picker, window, result)
    };
    // AppKit's y grows upwards from the bottom of the window; the picker's from the top.
    let mouse = |window: &NSWindow, kind, x: f64, y: f64| {
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind, NSPoint::new(x, 300.0 - y), NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None, 0, 1, 1.0,
        )
        .expect("a mouse event");
        window.sendEvent(&event);
    };
    let key = |window: &NSWindow, code: u16, characters: &str| {
        let characters = NSString::from_str(characters);
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown, NSPoint::ZERO, NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None,
            &characters, &characters, false, code,
        )
        .expect("a key event");
        window.sendEvent(&event);
    };
    let drag = |window: &NSWindow, from: [f64; 2], to: [f64; 2]| {
        mouse(window, NSEventType::LeftMouseDown, from[0], from[1]);
        mouse(window, NSEventType::LeftMouseDragged, to[0], to[1]);
        mouse(window, NSEventType::LeftMouseUp, to[0], to[1]);
    };

    // Draw, then Enter.
    let (picker, window, result) = open(None);
    drag(&window, [20.0, 30.0], [220.0, 180.0]);
    key(&window, 36, "\r");
    assert_eq!(*result.borrow(), Some(Some([20.0, 30.0, 200.0, 150.0])));
    assert!(!picker.is_open());
    drop(picker);

    // Too small: Enter does nothing; Escape cancels.
    let (picker, window, result) = open(None);
    drag(&window, [20.0, 30.0], [100.0, 100.0]);
    key(&window, 36, "\r");
    assert_eq!(*result.borrow(), None, "smaller than the pet");
    key(&window, 53, "\u{1b}");
    assert_eq!(*result.borrow(), Some(None));
    drop(picker);

    // Move the rectangle, then resize it by its right edge.
    let (picker, window, result) = open(Some([50.0, 50.0, 150.0, 100.0]));
    drag(&window, [100.0, 100.0], [130.0, 120.0]);
    drag(&window, [230.0, 120.0], [300.0, 120.0]);
    key(&window, 76, "\u{3}");
    assert_eq!(*result.borrow(), Some(Some([80.0, 70.0, 220.0, 100.0])));
    drop(picker);

    // Dropping it while open calls nothing back.
    let (picker, _window, result) = open(None);
    picker.cancel();
    assert_eq!(*result.borrow(), None);
    println!("area_picker: ok");
}
