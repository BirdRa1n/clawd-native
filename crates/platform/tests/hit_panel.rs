//! Delivers mouse events to the real window. Nothing visible appears and the cursor stays put.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSEvent, NSEventModifierFlags, NSEventType};
    use objc2_foundation::NSPoint;
    use platform::macos::HitPanel;
    use platform::{PetInput, Rect};
    use std::cell::RefCell;
    use std::rc::Rc;

    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    let frame = Rect {
        x: 300.0,
        y: 300.0,
        w: 80.0,
        h: 80.0,
    };
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    let hit = HitPanel::new(mtm, frame, move |input| log.borrow_mut().push(input));
    // AppKit drops mouse events for windows that are off screen; this one is invisible anyway.
    hit.show();
    let window = app.windows().firstObject().expect("the hit panel");
    assert!(!window.ignoresMouseEvents());
    assert!(!window.canBecomeMainWindow());

    let modified = |kind, x: f64, y: f64, time: f64, modifiers| {
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind, NSPoint::new(x, y), modifiers, time, window.windowNumber(), None, 0, 1, 1.0,
        )
        .expect("a mouse event");
        window.sendEvent(&event);
    };
    let send = |kind, x, y, time| modified(kind, x, y, time, NSEventModifierFlags::empty());
    let (down, dragged, up) = (
        NSEventType::LeftMouseDown,
        NSEventType::LeftMouseDragged,
        NSEventType::LeftMouseUp,
    );

    send(down, 40.0, 40.0, 1.0);
    send(up, 40.0, 40.0, 1.1);
    send(down, 40.0, 40.0, 1.2);
    send(up, 40.0, 40.0, 1.3);
    let clicks = seen.take();
    let [PetInput::Click(first), PetInput::Click(second)] = clicks[..] else {
        panic!("two clicks, not {clicks:?}");
    };
    assert_eq!((first, second), ([340.0, 340.0], [340.0, 340.0]));

    // AppKit's y grows upwards, ours downwards.
    send(down, 40.0, 40.0, 5.0);
    send(dragged, 60.0, 50.0, 5.1);
    send(up, 60.0, 50.0, 5.2);
    let expected = [
        PetInput::DragStart,
        PetInput::DragMove([20.0, -10.0]),
        PetInput::DragEnd { let_go: true },
    ];
    assert_eq!(seen.take(), expected);

    send(NSEventType::RightMouseDown, 40.0, 40.0, 6.0);
    assert_eq!(seen.take(), [PetInput::RightClick]);
    modified(down, 40.0, 40.0, 7.0, NSEventModifierFlags::Control);
    send(up, 40.0, 40.0, 7.1);
    assert_eq!(
        seen.take(),
        [PetInput::RightClick],
        "as everywhere on a Mac"
    );

    send(down, 40.0, 40.0, 8.0);
    send(dragged, 60.0, 40.0, 8.1);
    send(NSEventType::RightMouseDown, 60.0, 40.0, 8.2);
    send(dragged, 70.0, 40.0, 8.3);
    let inputs = seen.take();
    assert_eq!(
        inputs[2..],
        [PetInput::DragEnd { let_go: false }, PetInput::RightClick],
        "the menu takes the mouse"
    );

    send(down, 40.0, 40.0, 9.0);
    send(dragged, 60.0, 40.0, 9.1);
    hit.end_press();
    hit.end_press();
    assert_eq!(
        seen.take()[2..],
        [PetInput::DragEnd { let_go: false }],
        "once"
    );

    // Below other apps' windows, and back above them, without a restart.
    hit.set_on_top(false);
    assert_eq!(window.level(), 0, "the normal level");
    hit.set_on_top(true);
    assert_eq!(window.level(), 1000, "the screen saver level");

    drop(hit);
    println!("hit_panel: ok");
}
