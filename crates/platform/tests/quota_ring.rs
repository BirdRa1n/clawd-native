//! The quota ring shows without taking focus, draws its coins, and says when it is clicked.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSEvent, NSEventModifierFlags, NSEventType,
    };
    use objc2_foundation::NSPoint;
    use platform::Rect;
    use platform::macos::{QuotaRing, RingArc, RingCoin, reduce_motion};
    use std::cell::Cell;
    use std::rc::Rc;

    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let clicks = Rc::new(Cell::new(0));
    let seen = clicks.clone();
    let ring = QuotaRing::new(mtm, move || seen.set(seen.get() + 1));
    assert!(!ring.is_visible());

    let green = ([0x2d, 0xd4, 0xbf], 1.0);
    let arc = |share: f64| RingArc {
        bed: ([0x2d, 0xd4, 0xbf], 0.14),
        dashed: false,
        fill: Some((share, green)),
        // The outer one, drawn by a view above the coins that takes no clicks.
        breathes: share == 1.0,
    };
    let coin = RingCoin {
        mark: "C".into(),
        arcs: vec![arc(1.0), arc(0.25)],
        number: "100%".into(),
        note: "5h".into(),
        foot: Some("a machine with a long name".into()),
        faded: false,
    };
    let frame = Rect {
        x: 200.0,
        y: 200.0,
        w: 88.0,
        h: 38.0,
    };
    ring.show(std::slice::from_ref(&coin), frame, true, "Claude");
    assert!(ring.is_visible() && !app.isActive());

    let windows = app.windows();
    let window = (windows.iter())
        .find(|it| it.isVisible())
        .expect("the panel");
    let view = window.contentView().expect("its view");
    let above = view.subviews();
    if !reduce_motion() {
        let layer = above.firstObject().expect("the view above").layer();
        let layer = layer.expect("its layer");
        assert!(layer.animationKeys().is_some_and(|keys| keys.len() == 1));
    }
    let bitmap = view
        .bitmapImageRepForCachingDisplayInRect(view.bounds())
        .expect("a bitmap");
    view.cacheDisplayInRect_toBitmapImageRep(view.bounds(), &bitmap);
    let pixels = bitmap.pixelsWide() as f64 / 88.0;
    let at = |x: f64, y: f64| {
        let (x, y) = ((x * pixels) as isize, (y * pixels) as isize);
        bitmap
            .colorAtX_y(x, y)
            .map_or(0.0, |it| it.alphaComponent())
    };
    // The coin's middle is at 69, 19: the outer ring is whole, the inner one goes from the top
    // to the right, and the numbers are at the left.
    assert!(
        at(69.0, 30.0) > 0.9 && at(58.0, 19.0) > 0.9,
        "the outer ring"
    );
    assert!(at(73.8, 14.2) > 0.9, "the first quarter of the inner ring");
    assert!(at(64.2, 23.8) < 0.5, "the rest of it");
    let ink = (6..50).any(|x| (8..30).any(|y| at(f64::from(x), f64::from(y)) > 0.8));
    assert!(ink, "the number");

    for kind in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] {
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind, NSPoint::new(69.0, 19.0), NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None, 0, 1, 1.0,
        )
        .expect("a mouse event");
        window.sendEvent(&event);
    }
    assert_eq!(clicks.get(), 1);
    let still = RingCoin {
        arcs: vec![arc(0.25)],
        ..coin
    };
    ring.show(&[still], frame, true, "Claude");
    assert!(view.subviews().is_empty(), "nothing breathes any more");
    ring.hide();
    assert!(!ring.is_visible());
}
