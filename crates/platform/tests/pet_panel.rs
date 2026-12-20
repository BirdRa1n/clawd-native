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
    println!("pet_panel: ok");
}
