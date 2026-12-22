use clawd_core::shortcuts::Accelerator;
use platform::MenuItem;
use platform::windows::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

pub fn the_loop(mtm: MainThreadMarker) {
    // Timers fire once, when they should, and can be stopped, set again and dropped.
    let begun = Instant::now();
    let fired = Rc::new(RefCell::new(Vec::new()));
    let make = |name: &'static str| {
        let fired = fired.clone();
        Timer::new(mtm, move || {
            fired.borrow_mut().push((name, begun.elapsed()))
        })
    };
    let (once, stopped, again, dropped) = (
        make("once"),
        make("stopped"),
        make("again"),
        make("dropped"),
    );
    once.set(Some(ms(60)));
    stopped.set(Some(ms(30)));
    stopped.set(None);
    again.set(Some(ms(20)));
    again.set(Some(ms(150)));
    dropped.set(Some(ms(30)));
    drop(dropped);
    run_for(mtm, ms(400));
    let seen = fired.borrow().clone();
    let names: Vec<&str> = seen.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["once", "again"]);
    // A timer takes a millisecond early as on time.
    assert!(seen[0].1 >= ms(59) && seen[1].1 >= ms(149), "{seen:?}");

    // Work of other threads runs here, in order, and `run` ends with `quit`.
    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for n in 0..100 {
            let send = send.clone();
            on_main(move |_| send.send(n).unwrap());
        }
        on_main(quit);
    });
    run(mtm);
    assert_eq!(
        receive.try_iter().collect::<Vec<_>>(),
        (0..100).collect::<Vec<_>>()
    );

    // A value of this thread can be let go by another.
    struct Told(Rc<Cell<bool>>);
    impl Drop for Told {
        fn drop(&mut self) {
            assert!(
                MainThreadMarker::new().is_some(),
                "dropped on the main thread"
            );
            self.0.set(true);
        }
    }
    let gone = Rc::new(Cell::new(false));
    let bound = MainThreadBound::new(Told(gone.clone()), mtm);
    std::thread::spawn(move || drop(bound)).join().unwrap();
    assert!(!gone.get());
    run_for(mtm, ms(50));
    assert!(gone.get());

    // A second copy tells this one, from another process in real life.
    let heard = Rc::new(RefCell::new(Vec::new()));
    let (opened, link) = (heard.clone(), heard.clone());
    let monitor = ReopenMonitor::new(
        mtm,
        move || opened.borrow_mut().push(None),
        move |address| link.borrow_mut().push(Some(address)),
    );
    let told = std::thread::spawn(|| {
        tell_running_copy(None) && tell_running_copy(Some("clawd://import?x=ção"))
    });
    run_for(mtm, ms(200));
    assert!(told.join().unwrap());
    assert_eq!(
        *heard.borrow(),
        [None, Some("clawd://import?x=ção".to_owned())]
    );
    drop(monitor);

    // Displays: the primary one starts at zero, and the work area is inside.
    let displays = screens(mtm);
    assert!(!displays.is_empty());
    assert_eq!((displays[0].0.x, displays[0].0.y), (0.0, 0.0));
    for (whole, work) in &displays {
        assert!(work.w > 0.0 && work.w <= whole.w && work.h <= whole.h);
    }
}

pub fn hot_keys(mtm: MainThreadMarker) {
    let keys = |written: &str| Accelerator::parse(written).unwrap();
    // Combinations nobody uses.
    let (one, two) = (keys("Control+Shift+Alt+F23"), keys("Control+Shift+Alt+F22"));
    let first = HotKeys::new(mtm, |_| {});
    let second = HotKeys::new(mtm, |_| {});
    assert!(first.register(1, &one));
    assert!(first.register(1, &one), "the same again is fine");
    assert!(!second.register(1, &one), "held by the other set");
    assert!(second.register(2, &two));
    assert_eq!(first.held(1), Some(one.clone()));
    assert!(!first.register(1, &two));
    assert_eq!(first.held(1), None, "it let go of the first");
    assert!(second.register(1, &one));
    drop(second);
    assert!(first.register(1, &one) && first.register(2, &two));
    first.unregister(2);
    assert_eq!(first.held(2), None);
}

pub fn menu(mtm: MainThreadMarker) {
    let items = [
        MenuItem::from("Show & hide"),
        MenuItem::Submenu {
            title: "Size".into(),
            items: vec![
                MenuItem::Action {
                    title: "Small".into(),
                    checked: true,
                },
                MenuItem::from("Large"),
            ],
        },
        MenuItem::Separator,
        MenuItem::Label {
            title: "Usage".into(),
        },
        MenuItem::from("Quit"),
    ];
    let line = |id: u32, title: &str, checked| (id, title.to_owned(), checked);
    assert_eq!(
        written_menu(&items),
        [
            line(1, "Show && hide", false),
            line(0, "Size", false),
            line(2, "Small", true),
            line(3, "Large", false),
            line(0, "", false),
            line(0, "Usage", false),
            line(4, "Quit", false),
        ]
    );
    let icon = include_bytes!("../../../../assets/menu-bar.svg");
    let item = StatusItem::new(mtm, icon, "Clawd", Vec::new, |_| {}).expect("an icon");
    item.set_tool_tip(mtm, "Clawd: idle");
    assert!(StatusItem::new(mtm, b"no picture", "Clawd", Vec::new, |_| {}).is_none());
    run_for(mtm, ms(50));
}

pub fn processes(mtm: MainThreadMarker) {
    let ended = Rc::new(Cell::new(0));
    let count = || {
        let ended = ended.clone();
        move || ended.set(ended.get() + 1)
    };
    let sleep = || {
        std::process::Command::new("ping")
            .args(["-n", "60", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap()
    };
    let (mut one, mut two) = (sleep(), sleep());
    let _one = ExitMonitor::new(mtm, one.id(), count());
    let dropped = ExitMonitor::new(mtm, two.id(), count());
    run_for(mtm, ms(100));
    assert_eq!(ended.get(), 0);
    drop(dropped);
    one.kill().unwrap();
    two.kill().unwrap();
    run_for(mtm, ms(300));
    assert_eq!(ended.get(), 1, "only the one still watched");
    one.wait().unwrap();
    two.wait().unwrap();
    // Gone before: also reported, but not inside the call.
    let gone = ExitMonitor::new(mtm, u32::MAX - 3, count());
    assert_eq!(ended.get(), 1);
    run_for(mtm, ms(50));
    assert_eq!(ended.get(), 2);
    drop(gone);
}

pub fn awake(mtm: MainThreadMarker) {
    let held = KeepAwake::new("Clawd test").expect("Windows takes it");
    drop(held);
    let _ = (
        on_ac_power(),
        low_power_mode(),
        system_is_dark(),
        fullscreen_on(screens(mtm)[0].0),
    );
    let _ = (reduce_motion(), command_is_held(), prefers_portuguese());
    let _ = PowerMonitor::new(mtm, || {}).unwrap();
    let _ = WakeMonitor::new(mtm, || {});
    let _ = AppearanceMonitor::new(|| {});
    let _ = SpaceMonitor::new(mtm, || {});
    let _ = DisplayMonitor::new(mtm, || {});
    let _ = CursorMonitor::new(mtm, |_, _| {});
}
