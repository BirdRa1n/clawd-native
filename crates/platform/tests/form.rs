//! A bubble with pages: options, a text field and buttons that wait for an answer. It shows
//! without taking focus, and reports one finish only.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
    use platform::Rect;
    use platform::macos::{
        Form, FormAction, FormButton, FormItem, FormNeeds, FormPage, FormResult,
    };
    use std::cell::RefCell;
    use std::rc::Rc;

    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let button = |title: &str, action, needs| FormButton {
        title: title.into(),
        action,
        needs,
        default: false,
    };
    let options = |multi| FormItem::Options {
        multi,
        options: vec![
            ("Red".into(), "Warm".into()),
            ("Blue".into(), String::new()),
        ],
        other: Some(("Other".into(), "Type your answer…".into())),
    };
    let pages = vec![
        FormPage {
            items: vec![
                FormItem::Caption("Needs Input · 1 / 2".into()),
                FormItem::Text("Which colour?".into()),
                options(false),
                FormItem::Buttons(vec![
                    button("Go to Terminal", FormAction::Finish(0), FormNeeds::Nothing),
                    button("Next", FormAction::Page(1), FormNeeds::Answer),
                ]),
            ],
        },
        FormPage {
            items: vec![
                FormItem::Caption("Needs Input · 2 / 2".into()),
                FormItem::Text("Which others?".into()),
                options(true),
                FormItem::Buttons(vec![
                    button("Back", FormAction::Page(0), FormNeeds::Nothing),
                    button("Submit", FormAction::Finish(1), FormNeeds::Answer),
                ]),
            ],
        },
        FormPage {
            items: vec![
                FormItem::Scroll {
                    text: "# Plan\n\n1. Do **it** with `code`\n".repeat(40),
                    max_height: 200.0,
                    markdown: true,
                },
                FormItem::Field {
                    placeholder: "What should change?".into(),
                    height: 60.0,
                },
                FormItem::Buttons(vec![button("Send", FormAction::Finish(2), FormNeeds::Text)]),
            ],
        },
    ];
    let finished: Rc<RefCell<Vec<FormResult>>> = Rc::default();
    let seen = finished.clone();
    let form = Form::new(mtm, &pages, move |result| seen.borrow_mut().push(result));
    let [w, h] = form.size();
    assert!((300.0..=400.0).contains(&w) && h > 100.0, "{w}×{h}");
    assert!(h < 500.0, "a long plan scrolls instead of growing: {h}");
    form.show(Rect {
        x: 100.0,
        y: 100.0,
        w,
        h,
    });
    assert!(form.is_visible());
    assert!(!form.is_key(), "the terminal keeps the keyboard");
    assert!(!app.isActive(), "the app was not brought to the front");
    assert_eq!(form.page(), 0);

    // Next waits for an answer.
    assert!(!form.press("Next"), "no answer yet");
    assert_eq!(form.page(), 0);
    form.pick(0);
    form.pick(1);
    assert!(form.press("Next"));
    assert_eq!(form.page(), 1);
    // Back keeps the first answer.
    assert!(form.press("Back"));
    assert_eq!(form.page(), 0);
    assert!(form.press("Next"));
    // Escape goes back as the button does, and only where there is one.
    assert!(form.press_key_in_field(false));
    assert_eq!(form.page(), 0);
    assert!(!form.press_key_in_field(false));
    // Up from Other's field picks the option before it.
    form.pick(2);
    assert!(!form.press("Next"), "Other is empty");
    assert!(form.press_key_in_field(true));
    assert!(form.press("Next"));
    // Other needs words; typing chooses it.
    assert!(!form.press("Submit"));
    form.pick(2);
    assert!(!form.press("Submit"), "Other is empty");
    form.type_text("  Green  ");
    form.pick(0);
    assert!(form.press("Submit"));
    assert!(!form.press("Submit"), "one finish only");
    let results = finished.borrow();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].code, 1);
    // Several choices are joined in the order they are shown.
    assert_eq!(results[0].answers, ["Blue", "Red, Green"]);
    drop(results);
    form.close();
    assert!(!form.is_visible());

    // A page with a field: Send waits for words.
    let finished: Rc<RefCell<Vec<FormResult>>> = Rc::default();
    let seen = finished.clone();
    let form = Form::new(mtm, &pages[2..], move |result| {
        seen.borrow_mut().push(result)
    });
    assert!(!form.press("Send"));
    form.type_text("   ");
    assert!(!form.press("Send"), "blank is not an answer");
    form.type_text("Smaller steps");
    assert!(form.press("Send"));
    let results = finished.borrow();
    assert_eq!(
        (results[0].code, results[0].text.as_str()),
        (2, "Smaller steps")
    );
    println!("form: ok");
}
