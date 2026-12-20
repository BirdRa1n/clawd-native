//! Timers, work from other threads and process exits, on a real main run loop.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use objc2::MainThreadMarker;
    use objc2_foundation::{NSDate, NSRunLoop};
    use platform::macos::{ExitMonitor, Timer, on_main};
    use std::cell::RefCell;
    use std::process::Command;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    let mtm = MainThreadMarker::new().expect("main thread");
    let run = |ms: u64| {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            NSRunLoop::mainRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.01));
        }
    };

    let fired = Rc::new(RefCell::new(0));
    let log = fired.clone();
    let timer = Timer::new(mtm, move || *log.borrow_mut() += 1);
    timer.set(Some(Duration::from_millis(50)));
    timer.set(Some(Duration::from_millis(100)));
    run(70);
    assert_eq!(*fired.borrow(), 0, "a new time replaces the old one");
    run(200);
    assert_eq!(*fired.borrow(), 1, "once");
    timer.set(Some(Duration::from_millis(20)));
    timer.set(None);
    timer.set(Some(Duration::from_millis(20)));
    drop(timer);
    run(100);
    assert_eq!(*fired.borrow(), 1, "never after a drop");

    let (send, receive) = std::sync::mpsc::channel();
    std::thread::spawn(move || on_main(move |_| send.send(()).unwrap()));
    run(100);
    receive.try_recv().expect("ran on the main thread");

    let gone = Rc::new(RefCell::new(Vec::new()));
    let watch = |pid: u32| {
        let log = gone.clone();
        ExitMonitor::new(mtm, pid, move || log.borrow_mut().push(pid))
    };
    let mut child = Command::new("sleep").arg("30").spawn().unwrap();
    let mut ignored = Command::new("true").spawn().unwrap();
    let monitor = watch(child.id());
    drop(watch(ignored.id()));
    run(100);
    ignored.wait().unwrap();
    assert!(gone.borrow().is_empty());
    child.kill().unwrap();
    child.wait().unwrap();
    run(200);
    assert_eq!(*gone.borrow(), [child.id()]);
    drop(monitor);

    let _late = watch(ignored.id());
    run(200);
    assert_eq!(*gone.borrow(), [child.id(), ignored.id()], "already gone");
    println!("main_loop: ok");
}
