//! Changes of drawing in the real window.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use anim::{Clip, ImageRef, Layer, Pose};
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSWorkspace};
    use objc2_foundation::{NSDate, NSRunLoop};
    use platform::Rect;
    use platform::macos::{Fade, PetPanel};
    use std::time::{Duration, Instant};

    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    let area = Rect {
        x: 0.0,
        y: 0.0,
        w: 20.0,
        h: 20.0,
    };
    let pet = PetPanel::new(mtm, area);
    pet.show();
    let window = app.windows().firstObject().expect("the pet's window");
    let canvases = || {
        let host = window.contentView().and_then(|view| view.layer()).unwrap();
        // SAFETY: nothing changes the layers meanwhile.
        let flipped = unsafe { host.sublayers() }.unwrap().firstObject().unwrap();
        unsafe { flipped.sublayers() }.map_or(0, |layers| layers.len())
    };
    let run = |ms: u64| {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.01));
        }
    };
    let clip = |image: Option<&str>| Clip {
        version: 1,
        view_box: [0.0, 0.0, 10.0, 10.0],
        duration_ms: 0.0,
        root: Layer {
            id: None,
            image: image.map(|file| ImageRef {
                file: file.into(),
                rect: [0.0, 0.0, 10.0, 10.0],
            }),
            origin: [0.0; 2],
            base: Pose::IDENTITY,
            tracks: Vec::new(),
            children: Vec::new(),
        },
    };
    let folder = std::env::temp_dir();
    let slow = Fade {
        before: 300.0,
        after: 200.0,
    };

    pet.load(&clip(None), &folder, area, Fade::default())
        .unwrap();
    assert_eq!(canvases(), 1, "at once without a fade");
    let missing = pet.load(&clip(Some("clawd-missing.png")), &folder, area, slow);
    assert!(missing.is_err());
    assert_eq!(canvases(), 1, "the old drawing stays");

    if !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion() {
        pet.load(&clip(None), &folder, area, slow).unwrap();
        assert_eq!(canvases(), 2, "the old one fades out");
        pet.load(&clip(None), &folder, area, slow).unwrap();
        assert_eq!(canvases(), 2, "only the last one");
        run(800);
        assert_eq!(canvases(), 1, "gone after the fade");
    }
    pet.set_paused(true);
    pet.load(&clip(None), &folder, area, slow).unwrap();
    assert_eq!(canvases(), 1, "nothing moves while paused");
    // A thrown pet turns around a point of its body, which stays in place.
    let flipped = || {
        let host = window.contentView().and_then(|view| view.layer()).unwrap();
        // SAFETY: nothing changes the layers meanwhile.
        unsafe { host.sublayers() }.unwrap().firstObject().unwrap()
    };
    // Where a point, from the middle of the window with y up, goes.
    let moved = |[x, y]: [f64; 2]| {
        let m = flipped().transform();
        [x * m.m11 + y * m.m21 + m.m41, x * m.m12 + y * m.m22 + m.m42]
    };
    let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9;
    // Window 20 points wide: (15, 5) from the top left is (5, 5) from the middle, y up.
    pet.set_turn(90.0, [15.0, 5.0]);
    assert!(near(moved([5.0, 5.0]), [5.0, 5.0]), "the pivot stays");
    // Clockwise on screen: the middle, below and left of the pivot, goes to its upper left.
    assert!(
        near(moved([0.0, 0.0]), [0.0, 10.0]),
        "{:?}",
        moved([0.0, 0.0])
    );
    pet.set_turn(0.0, [15.0, 5.0]);
    assert!(near(moved([3.0, -4.0]), [3.0, -4.0]), "upright again");

    // How long the squash lasts, in seconds, if there is one.
    let squash = || {
        use objc2_quartz_core::CAMediaTiming;
        let key = objc2_foundation::NSString::from_str("squash");
        // SAFETY: only reads the animation.
        unsafe { flipped().animationForKey(&key) }.map(|animation| animation.duration())
    };
    let squashing = || squash().is_some();
    pet.squash(0.0, [10.0, 19.0]);
    assert!(!squashing(), "a soft landing does not squash");
    pet.squash(0.5, [10.0, 19.0]);
    assert!(squashing());
    pet.end_squash();
    assert!(!squashing());
    pet.squash(1.0, [10.0, 19.0]);
    assert_eq!(squash(), Some(0.36), "the hardest landing");
    pet.squash(0.25, [10.0, 19.0]);
    assert_eq!(squash(), Some(0.24), "a new one replaces it");

    pet.set_on_top(false);
    assert_eq!(window.level(), 0, "the normal level");
    pet.set_on_top(true);
    assert_eq!(window.level(), 1000, "the screen saver level");

    println!("pet_panel: ok");
}
