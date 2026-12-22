//! The HUD and the badge show without taking focus, and say what was clicked.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use clawd_core::hud::{Attention, Badge, Label, Row, Tone, height, scaled};
    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSEvent, NSEventModifierFlags, NSEventType,
    };
    use objc2_foundation::NSPoint;
    use platform::Rect;
    use platform::macos::{AttentionBadge, Hud, HudClick, set_text_scale};
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let click = |[w, h]: [f64; 2], x: f64, y: f64| {
        let windows = app.windows();
        let window = (windows.iter())
            .find(|window| {
                let size = window.frame().size;
                window.isVisible() && [size.width, size.height] == [w, h]
            })
            .expect("the panel");
        for kind in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] {
            let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                kind, NSPoint::new(x, h - y), NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None, 0, 1, 1.0,
            )
            .expect("a mouse event");
            window.sendEvent(&event);
        }
    };

    let label = |text: &str, tone| {
        Some(Label {
            text: text.into(),
            tone,
            tooltip: "Context: 180k / 200k tokens (90%)".into(),
        })
    };
    let row = |title: &str| Row {
        session: Some(title.into()),
        dot: Some(Badge::Running),
        title: title.into(),
        tooltip: "A much longer title".into(),
        bell: true,
        state: label("Handling tools", Tone::Working),
        context: label("90%", Tone::Hot),
        elapsed: Some("4m 59s ago".into()),
        plan: Some(40),
    };
    let rows = [row("fix the login…"), row("clawd-native")];

    let clicks = Rc::new(RefCell::new(Vec::new()));
    let seen = clicks.clone();
    let hud = Hud::new(mtm, move |click| seen.borrow_mut().push(click));
    assert!(!hud.is_visible());
    let frame = |rows: usize| Rect {
        x: 200.0,
        y: 200.0,
        w: 296.0,
        h: height(rows),
    };
    hud.show(&rows, frame(2), false, "Pin HUD");
    assert!(hud.is_visible() && !hud.is_key() && !app.isActive());
    let size = [296.0, height(2)];
    click(size, 40.0, 14.0);
    click(size, 150.0, 42.0);
    click(size, 285.0, 14.0);
    click(size, 285.0, 42.0);
    let expected = [
        HudClick::Row(0),
        HudClick::Row(1),
        HudClick::Pin,
        HudClick::Row(1),
    ];
    assert_eq!(*clicks.borrow(), expected);
    assert!(!hud.is_key() && !app.isActive(), "nor after clicks");

    hud.show(&rows[..1], frame(1), true, "Unpin HUD");
    click([296.0, height(1)], 40.0, 14.0);
    assert_eq!(clicks.borrow().len(), 5);

    // Larger text: the rows are taller, and the clicks still find them.
    set_text_scale(1.6);
    let [w, h] = scaled([296.0, height(2)], 1.6);
    let larger = Rect { w, h, ..frame(2) };
    hud.show(&rows, larger, false, "Pin HUD");
    for (x, y) in [
        (40.0, 40.0),
        (40.0, 50.0),
        (w - 40.0, 14.0),
        (w - 50.0, 14.0),
    ] {
        click([w, h], x, y);
    }
    let expected = [
        HudClick::Row(0),
        HudClick::Row(1),
        HudClick::Pin,
        HudClick::Row(0),
    ];
    assert_eq!(clicks.borrow()[5..], expected);
    set_text_scale(1.0);
    hud.hide();
    assert!(!hud.is_visible());

    let clicked = Rc::new(Cell::new(0));
    let seen = clicked.clone();
    let badge = AttentionBadge::new(mtm, move || seen.set(seen.get() + 1));
    let place = Rect {
        x: 200.0,
        y: 200.0,
        w: 20.0,
        h: 20.0,
    };
    badge.show(Attention::Waiting, place, "Input needed");
    assert!(badge.is_visible() && !app.isActive());
    click([20.0, 20.0], 10.0, 10.0);
    assert_eq!(clicked.get(), 1);
    badge.hide();
    assert!(!badge.is_visible());
    println!("hud: ok");
}
