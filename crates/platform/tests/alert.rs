//! An open message must not hold back work from other threads, such as an agent's events.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    use platform::macos::{on_main, show_alert};
    use std::time::Duration;

    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    std::thread::spawn(|| {
        on_main(|mtm| show_alert(mtm, "Test", "This closes by itself."));
        std::thread::sleep(Duration::from_secs(1));
        on_main(|mtm| {
            let app = NSApplication::sharedApplication(mtm);
            assert!(app.modalWindow().is_some(), "the message is open");
            println!("alert: ok");
            std::process::exit(0);
        });
        std::thread::sleep(Duration::from_secs(4));
        eprintln!("alert: work waited for the message to close");
        std::process::exit(1);
    });
    app.run();
}
