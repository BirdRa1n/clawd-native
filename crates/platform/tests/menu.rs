//! Opens the real menu for a moment and asks macOS which window is in front.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSApplication, NSMenu, NSMenuDidBeginTrackingNotification};
    use objc2_foundation::{
        NSNotification, NSNotificationCenter, NSRunLoop, NSRunLoopCommonModes, NSTimer,
    };
    use platform::Rect;
    use platform::macos::HitPanel;
    use std::cell::RefCell;
    use std::ptr::NonNull;
    use std::rc::Rc;

    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    let frame = Rect {
        x: 300.0,
        y: 300.0,
        w: 80.0,
        h: 80.0,
    };
    let hit = HitPanel::new(mtm, frame, |_| {});
    hit.show();
    let pet = app.windows().firstObject().expect("the hit panel");
    let pet = i64::try_from(pet.windowNumber()).expect("a window number");

    // Opening a menu blocks, so a timer looks at the windows and then closes it.
    let seen = Rc::new(RefCell::new(None));
    let log = seen.clone();
    let opened = RcBlock::new(move |note: NonNull<NSNotification>| {
        // SAFETY: AppKit passes a live notification, whose object is the menu.
        let menu: Retained<NSMenu> = unsafe { note.as_ref() }
            .object()
            .and_then(|menu| menu.downcast().ok())
            .expect("the menu");
        let log = log.clone();
        let look = RcBlock::new(move |_: NonNull<NSTimer>| {
            log.replace(Some(own_windows()));
            menu.cancelTrackingWithoutAnimation();
        });
        // SAFETY: the timer runs on the main run loop, the only thread that has the block.
        unsafe {
            let timer = NSTimer::timerWithTimeInterval_repeats_block(0.3, false, &look);
            NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
        }
    });
    // SAFETY: AppKit posts this on the main thread.
    let observer = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSMenuDidBeginTrackingNotification),
            None,
            None,
            &opened,
        )
    };

    assert_eq!(hit.popup_menu(vec!["Sleep".into(), "Quit".into()]), None);
    // SAFETY: the token came from this notification center.
    unsafe { NSNotificationCenter::defaultCenter().removeObserver((*observer).as_ref()) };

    let windows = seen.take().expect("the menu opened");
    println!("front to back (number, level): {windows:?}, pet {pet}");
    let pet_at = windows.iter().position(|(number, _)| *number == pet);
    assert!(windows.len() > 1, "the menu has a window");
    assert_eq!(pet_at, Some(windows.len() - 1), "the menu is in front");
    println!("menu: ok");
}

/// Number and level of this process's windows on screen, front to back.
#[cfg(target_os = "macos")]
fn own_windows() -> Vec<(i64, i64)> {
    use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType};
    use objc2_core_graphics::{
        CGWindowListCopyWindowInfo, CGWindowListOption, kCGWindowLayer, kCGWindowNumber,
        kCGWindowOwnerPID,
    };

    let list = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0)
        .expect("the window list");
    // SAFETY: documented as an array of dictionaries with string keys.
    let list: CFRetained<CFArray<CFDictionary<CFString, CFType>>> =
        unsafe { CFRetained::cast_unchecked(list) };
    let number = |window: &CFDictionary<CFString, CFType>, key: &CFString| {
        window
            .get(key)
            .and_then(|value| value.downcast_ref::<CFNumber>()?.as_i64())
            .unwrap_or(-1)
    };
    // SAFETY: constants exported by Core Graphics.
    let (pid, id, level) = unsafe { (kCGWindowOwnerPID, kCGWindowNumber, kCGWindowLayer) };
    list.iter()
        .filter(|window| number(window, pid) == i64::from(std::process::id()))
        .map(|window| (number(&window, id), number(&window, level)))
        .collect()
}
