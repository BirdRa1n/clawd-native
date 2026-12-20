//! Puts a real icon in the menu bar for a moment, opens its menu and chooses an item.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSApplication, NSButton, NSMenu, NSMenuDidBeginTrackingNotification, NSView,
    };
    use objc2_foundation::{
        NSNotification, NSNotificationCenter, NSRunLoop, NSRunLoopCommonModes, NSTimer,
    };
    use platform::MenuItem;
    use platform::macos::StatusItem;
    use std::cell::{Cell, RefCell};
    use std::ptr::NonNull;
    use std::rc::Rc;

    fn button(view: &NSView) -> Option<Retained<NSButton>> {
        view.subviews()
            .iter()
            .find_map(|view| view.clone().downcast().ok().or_else(|| button(&view)))
    }

    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    let icon = include_bytes!("../../../assets/menu-bar.svg");
    let awake = Rc::new(Cell::new(true));
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let (now, log) = (awake.clone(), chosen.clone());
    let item = StatusItem::new(
        mtm,
        icon,
        "Clawd",
        move || {
            vec![
                if now.get() { "Sleep" } else { "Wake" }.into(),
                MenuItem::Submenu {
                    title: "Theme".into(),
                    items: vec![
                        "One".into(),
                        MenuItem::Action {
                            title: "Two".into(),
                            checked: true,
                        },
                    ],
                },
                "Quit".into(),
            ]
        },
        move |index| log.borrow_mut().push(index),
    )
    .expect("a readable icon");

    let window = app
        .windows()
        .firstObject()
        .expect("a window in the menu bar");
    let button = button(&window.contentView().expect("content")).expect("the icon");
    let image = button.image().expect("an image");
    assert!(image.isTemplate(), "macOS picks the colour");
    assert!(image.size().height <= 18.0 && image.size().width <= 18.0);

    // Opening a menu blocks, so a timer reads the titles and then closes it.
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
            log.replace(Some(menu.clone()));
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
    let open = || {
        // SAFETY: the button accepts any sender.
        unsafe { button.performClick(None) };
        let menu = seen.take().expect("the menu opened");
        let titles = menu
            .itemArray()
            .into_iter()
            .map(|item| item.title().to_string());
        (titles.collect::<Vec<_>>(), menu)
    };

    let (titles, menu) = open();
    assert_eq!(titles, ["Sleep", "Theme", "Quit"]);
    assert!(chosen.borrow().is_empty(), "closing chooses nothing");
    menu.performActionForItemAtIndex(2);
    assert_eq!(chosen.take(), [3], "the submenu has actions 1 and 2");
    let themes = menu.itemAtIndex(1).and_then(|item| item.submenu());
    let themes = themes.expect("a submenu");
    let checked = themes.itemArray().into_iter().map(|item| item.state());
    assert_eq!(checked.collect::<Vec<_>>(), [0, 1]);
    themes.performActionForItemAtIndex(1);
    assert_eq!(chosen.take(), [2]);

    // The titles follow the state each time the menu opens.
    awake.set(false);
    assert_eq!(open().0, ["Wake", "Theme", "Quit"]);

    // SAFETY: the token came from this notification center.
    unsafe { NSNotificationCenter::defaultCenter().removeObserver((*observer).as_ref()) };
    drop(item);
    assert!(
        StatusItem::new(mtm, b"not an image", "Clawd", Vec::new, |_| {}).is_none(),
        "an unreadable icon is reported"
    );
    println!("status_item: ok");
}
