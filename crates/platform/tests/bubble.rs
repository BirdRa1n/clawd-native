//! A permission bubble shows without taking focus, and reports each button once.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    use platform::Rect;
    use platform::macos::{Bubble, BubbleChoice, BubbleText};
    use std::cell::RefCell;
    use std::rc::Rc;

    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let text = |suggestions: Vec<String>| BubbleText {
        caption: "Permission Request".into(),
        title: "Bash".into(),
        summary: "rm -rf build && make, which is a long line that has to wrap at least once".into(),
        detail: "rm -rf build && make".into(),
        warning: "⚠ Destructive action — may not be recoverable".into(),
        allow: "Allow".into(),
        deny: "Deny".into(),
        suggestions,
    };
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let seen = chosen.clone();
    let bubble = Bubble::new(
        mtm,
        &text(vec!["Always allow `npm test:*`".into()]),
        move |choice| seen.borrow_mut().push(choice),
    );
    let [w, h] = bubble.size();
    assert!((300.0..=400.0).contains(&w) && h > 60.0, "{w}×{h}");
    let plain = Bubble::new(mtm, &text(Vec::new()), |_| {});
    assert!(plain.size()[1] < h, "a suggestion adds a row");

    bubble.show(Rect {
        x: 100.0,
        y: 100.0,
        w,
        h,
    });
    assert!(bubble.is_visible());
    assert!(!bubble.is_key(), "the terminal keeps the keyboard");
    assert!(!app.isActive(), "the app was not brought to the front");

    bubble.click(BubbleChoice::Suggestion(0));
    bubble.click(BubbleChoice::Allow);
    assert_eq!(
        *chosen.borrow(),
        [BubbleChoice::Suggestion(0)],
        "one choice only"
    );
    bubble.close();
    assert!(!bubble.is_visible());
    println!("bubble: ok");
}
