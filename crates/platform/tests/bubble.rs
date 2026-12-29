//! A permission bubble shows without taking focus, and reports each button once.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    use platform::macos::{Bubble, BubbleChoice, BubbleText, set_text_scale};
    use platform::{Portrait, Rect};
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
        pet: None,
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
    // What is asked shows on as many lines as it needs, up to four.
    let height = |summary: &str| {
        let summary = summary.into();
        let text = BubbleText {
            summary,
            ..text(Vec::new())
        };
        Bubble::new(mtm, &text, |_| {}).size()[1]
    };
    let [one, two, many, more] = [2, 15, 60, 90].map(|count| height(&"words ".repeat(count)));
    assert!(one < two && two < many, "{one} {two} {many}");
    assert_eq!(many, more);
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

    let size = |scale: f64| {
        set_text_scale(scale);
        Bubble::new(mtm, &text(vec!["Always allow".into()]), |_| {}).size()
    };
    let [usual, larger, smaller] = [1.0, 1.6, 0.8].map(size);
    assert_eq!([larger[0], smaller[0]], [usual[0] * 1.6, usual[0] * 0.8]);
    assert!(larger[1] > usual[1] * 1.4 && smaller[1] < usual[1] * 0.9);
    set_text_scale(1.0);

    // The pet stands on the bubble, which leaves it room; one that cannot be read takes none.
    let folder = std::env::temp_dir().join(format!("clawd-bubble-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let clip = anim::Clip {
        version: 1,
        anchors: Default::default(),
        view_box: [0.0, 0.0, 10.0, 10.0],
        duration_ms: 0.0,
        root: anim::Layer {
            id: None,
            image: None,
            origin: [0.0; 2],
            base: anim::Pose::IDENTITY,
            tracks: Vec::new(),
            children: Vec::new(),
        },
    };
    std::fs::write(folder.join("clip.json"), serde_json::to_vec(&clip).unwrap()).unwrap();
    let with = |dir: std::path::PathBuf| {
        let pet = Some(Portrait {
            dir,
            canvas: [0.0, 0.0, 10.0, 10.0],
            body: [2.0, 2.0, 6.0, 6.0],
        });
        let text = BubbleText {
            pet,
            ..text(Vec::new())
        };
        Bubble::new(mtm, &text, |_| {}).size()
    };
    let (standing, unread) = (with(folder.clone()), with(folder.join("none")));
    std::fs::remove_dir_all(&folder).unwrap();
    let bare = Bubble::new(mtm, &text(Vec::new()), |_| {}).size();
    assert_eq!(unread, bare);
    assert_eq!(standing[0], bare[0]);
    assert!(standing[1] > bare[1] + 40.0, "{standing:?} {bare:?}");
    println!("bubble: ok");
}
