//! The frame clock on a real main run loop.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use objc2::MainThreadMarker;
    use objc2_foundation::{NSDate, NSRunLoop};
    use platform::Rect;
    use platform::macos::PetPanel;
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    let mtm = MainThreadMarker::new().expect("main thread");
    let run = |ms: u64| {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.01));
        }
    };
    let area = Rect {
        x: 0.0,
        y: 0.0,
        w: 20.0,
        h: 20.0,
    };
    let pet = PetPanel::new(mtm, area);
    pet.show();
    let frames = Rc::new(Cell::new(0_u32));
    let count = frames.clone();
    let clock = pet.frame_clock(move || count.set(count.get() + 1));

    run(200);
    assert_eq!(frames.get(), 0, "stopped until started");
    clock.start();
    clock.start();
    assert!(clock.is_running());
    run(1000);
    let ticked = frames.get();
    // A hidden display, or a machine busy with other tests, may tick slower, but it ticks.
    assert!(ticked >= 3, "ticks while running: {ticked}");
    // 30 per second is asked for; a display may give up to 60.
    assert!(ticked <= 65, "not faster than asked: {ticked}");
    clock.stop();
    let after_stop = frames.get();
    run(200);
    assert_eq!(frames.get(), after_stop, "nothing after a stop");
    clock.start();
    drop(clock);
    let after_drop = frames.get();
    run(200);
    assert_eq!(frames.get(), after_drop, "nothing after a drop");
    println!("frame_clock: ok");
}
