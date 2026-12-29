//! The Settings window drawn from a small description: every control has its name and its
//! value, reports what the owner does, and shows again what the caller says is saved.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSEvent, NSEventModifierFlags, NSEventType,
    };
    use objc2_core_graphics::{CGEvent, CGScrollEventUnit};
    use objc2_foundation::{NSDate, NSPoint, NSRunLoop, NSString};
    use platform::Rect;
    use platform::macos::{
        Change, Input, Page, PageRow, PageSection, SettingsEvent, SettingsWindow, work_areas,
    };
    use platform::{Portrait, Scene, Steps, Thumb};
    use std::cell::RefCell;
    use std::rc::Rc;

    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let row = |id: usize, label: &str, input: Input| PageRow {
        id,
        label: label.into(),
        description: format!("About {label}"),
        input,
        enabled: true,
    };
    let page = Page {
        title: "General".into(),
        subtitle: "A little of everything".into(),
        sections: vec![
            PageSection {
                title: "First".into(),
                rows: vec![
                    row(10, "Sound", Input::Switch(true)),
                    row(
                        11,
                        "Corner",
                        Input::Choice {
                            options: vec!["Left".into(), "Right".into(), "Right".into()],
                            picked: 1,
                        },
                    ),
                    row(
                        12,
                        "Volume",
                        Input::Slider {
                            value: 50.0,
                            min: 0.0,
                            max: 100.0,
                            step: 5.0,
                            unit: "%".into(),
                        },
                    ),
                    row(
                        13,
                        "Close after",
                        Input::Number {
                            value: 0.0,
                            unit: "seconds".into(),
                            zero: "Never".into(),
                        },
                    ),
                ],
            },
            PageSection {
                title: String::new(),
                rows: vec![
                    row(
                        14,
                        "Allow",
                        Input::Shortcut {
                            text: "⇧⌘Y".into(),
                            listening: "Press keys…".into(),
                        },
                    ),
                    row(
                        15,
                        "User",
                        Input::Text {
                            value: "me".into(),
                            placeholder: "123".into(),
                        },
                    ),
                    row(
                        16,
                        "Token",
                        Input::Secret {
                            placeholder: "abc".into(),
                            remove: Some("Remove".into()),
                        },
                    ),
                    row(17, "Reset", Input::Button("Reset now".into())),
                    row(18, "Status", Input::Note("Running".into())),
                    // As few and short as those side by side, and still a menu.
                    row(
                        20,
                        "Language",
                        Input::Menu {
                            options: vec!["English".into(), "Português".into()],
                            picked: 1,
                        },
                    ),
                ],
            },
        ],
        ..Page::default()
    };
    let work = work_areas(mtm)[0];
    let place = Rect {
        x: work.x + 60.0,
        y: work.y + 40.0,
        w: 760.0,
        h: 520.0,
    };
    let seen: Rc<RefCell<Vec<SettingsEvent>>> = Rc::default();
    let log = seen.clone();
    let tabs = ["General".to_string(), "Pet".to_string()];
    let window = SettingsWindow::new(mtm, "Settings", &tabs, Some(place), move |event| {
        log.borrow_mut().push(event);
    });
    assert!(!window.is_visible());
    window.show_page(0, &page, 1.0);
    window.open();
    assert!(window.is_visible());
    let frame = window.frame();
    assert_eq!(
        [frame.x, frame.y, frame.w, frame.h],
        [place.x, place.y, place.w, place.h]
    );
    assert!(seen.take().is_empty(), "showing a page is no change");

    // Every control says its row's name and shows its value.
    for want in page.sections.iter().flat_map(|section| &section.rows) {
        if !matches!(want.input, Input::Note(_)) {
            let (name, enabled) = window.read_aloud(want.id).expect("the row");
            assert_eq!((name.as_str(), enabled), (want.label.as_str(), true));
        }
        match (&window.shown(want.id).unwrap(), &want.input) {
            // At 0 the unit gives way to what 0 means.
            (Input::Number { value, unit, .. }, Input::Number { .. }) => {
                assert_eq!((*value, unit.as_str()), (0.0, "Never"));
            }
            (shown, input) => assert_eq!(shown, input),
        }
    }

    // Each change is reported once, with the caller's number.
    let changed = |row, change| SettingsEvent::Changed { row, change };
    for (id, act, reported) in [
        (10, Change::Flag(false), Change::Flag(false)),
        (11, Change::Pick(2), Change::Pick(2)),
        // Snapped to its step.
        (12, Change::Amount(62.0), Change::Amount(60.0)),
        (13, Change::Text("2,5".into()), Change::Amount(2.5)),
        (15, Change::Text("you".into()), Change::Text("you".into())),
        (16, Change::Text("x1".into()), Change::Text("x1".into())),
        (16, Change::Text(String::new()), Change::Text(String::new())),
        (17, Change::Press, Change::Press),
        (20, Change::Pick(0), Change::Pick(0)),
    ] {
        assert!(window.act(id, &act), "{id} {act:?}");
        assert_eq!(seen.take(), [changed(id, reported)], "{id} {act:?}");
    }
    // Words that are no number, or say what is saved, change nothing.
    assert!(window.act(13, &Change::Text("soon".into())));
    assert!(window.act(15, &Change::Text("me".into())));
    assert!(seen.take().is_empty());

    // Refused: the caller shows what is saved, and the control goes back.
    assert_eq!(window.shown(10), Some(Input::Switch(false)));
    window.show_page(0, &page, 1.0);
    assert_eq!(window.shown(10), Some(Input::Switch(true)));
    assert_eq!(
        window.shown(11),
        Some(page.sections[0].rows[1].input.clone())
    );

    // A shortcut listens for one combination.
    let press = |code: u16, flags: NSEventModifierFlags| {
        let none = NSString::from_str("");
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown, NSPoint::new(0.0, 0.0), flags, 0.0, 0, None, &none, &none, false, code,
        ).expect("a key event");
        window.send_key(&event);
    };
    let text = |window: &SettingsWindow| match window.shown(14) {
        Some(Input::Shortcut { text, .. }) => text,
        other => panic!("{other:?}"),
    };
    let (none, option) = (NSEventModifierFlags::empty(), NSEventModifierFlags::Option);
    window.act(14, &Change::Listening(true));
    assert_eq!(text(&window), "Press keys…");
    press(0x00, none);
    assert_eq!(
        seen.take(),
        [changed(14, Change::Listening(true))],
        "a key alone is no combination"
    );
    press(0x00, option);
    assert_eq!(
        seen.take(),
        [
            changed(14, Change::Listening(false)),
            changed(14, Change::Keys("Alt+A".into()))
        ]
    );
    assert_eq!(text(&window), "⇧⌘Y", "until the caller says otherwise");
    // Escape leaves it as it was; Backspace clears it.
    window.act(14, &Change::Listening(true));
    press(0x35, none);
    window.act(14, &Change::Listening(true));
    press(0x33, none);
    assert_eq!(
        seen.take()
            .into_iter()
            .filter(|event| !matches!(
                event,
                SettingsEvent::Changed {
                    change: Change::Listening(_),
                    ..
                }
            ))
            .collect::<Vec<_>>(),
        [changed(14, Change::Keys(String::new()))]
    );

    // Rows come and go, and what cannot be changed is not.
    let mut other = page.clone();
    other.sections[0].rows.remove(1);
    other.sections[0].rows[0].enabled = false;
    window.show_page(0, &other, 1.5);
    assert_eq!(window.shown(11), None);
    assert_eq!(window.read_aloud(10), Some(("Sound".into(), false)));
    assert!(!window.act(10, &Change::Flag(false)));
    assert!(window.act(17, &Change::Press), "still the row numbered 17");
    assert_eq!(seen.take(), [changed(17, Change::Press)]);

    // A long description takes the lines it needs.
    let short = window.page_height();
    other.sections[0].rows[0].description = "Many words about this. ".repeat(20);
    window.show_page(0, &other, 1.5);
    assert!(window.page_height() > short + 40.0);

    // Another tab, and another language.
    window.show_page(
        1,
        &Page {
            title: "Pet".into(),
            ..Page::default()
        },
        1.0,
    );
    window.set_tabs("Ajustes", &["Geral".into(), "Pet".into()]);
    assert_eq!(window.shown(10), None);
    assert!(seen.take().is_empty(), "the owner picked no tab");

    window.close();
    assert!(!window.is_visible());
    let closed = seen.take();
    assert!(
        matches!(closed[..], [SettingsEvent::Closed(at)] if at.x == place.x && at.w == place.w),
        "{closed:?}"
    );
    drop(window);

    // A place on no display is not used.
    let far = Rect {
        x: 90_000.0,
        ..place
    };
    let window = SettingsWindow::new(mtm, "Settings", &tabs, Some(far), |_| {});
    assert!(window.frame().x < 80_000.0);
    drop(window);

    // A gallery: each pet has its name, and only those in sight are loaded.
    let folder = std::env::temp_dir().join(format!("clawd-gallery-{}", std::process::id()));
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
            tracks: vec![],
            children: vec![],
        },
    };
    std::fs::write(folder.join("clip.json"), serde_json::to_vec(&clip).unwrap()).unwrap();
    let pet = Portrait {
        dir: folder.clone(),
        canvas: [0.0, 0.0, 10.0, 10.0],
        body: [2.0, 2.0, 6.0, 6.0],
    };
    let pets = |ready: usize, picked: usize| Page {
        title: "Theme".into(),
        sections: vec![PageSection {
            title: String::new(),
            rows: vec![row(
                30,
                "Theme",
                Input::Gallery {
                    options: (0..20)
                        .map(|at| Thumb {
                            name: format!("Pet {at}"),
                            pet: (at < ready).then(|| pet.clone()),
                            waits: at >= ready,
                        })
                        .collect(),
                    picked,
                },
            )],
        }],
        ..Page::default()
    };
    let log = seen.clone();
    let window = SettingsWindow::new(mtm, "Settings", &tabs, Some(place), move |event| {
        log.borrow_mut().push(event);
    });
    window.show_page(0, &pets(0, 0), 1.0);
    window.open();
    assert_eq!(window.pets_loaded(30), 0, "none is ready");
    window.show_page(0, &pets(20, 0), 1.0);
    let loaded = window.pets_loaded(30);
    assert!((2..10).contains(&loaded), "{loaded} loaded");
    assert_eq!(window.read_aloud(30), Some(("Pet 0".into(), true)));
    assert!(window.act(30, &Change::Pick(3)));
    assert_eq!(seen.take(), [changed(30, Change::Pick(3))]);
    assert!(window.act(30, &Change::Pick(3)));
    assert!(seen.take().is_empty(), "it is the one picked");
    // Refused, it goes back; one far away comes in sight on another tab's return.
    window.show_page(0, &pets(20, 0), 1.0);
    assert!(matches!(
        window.shown(30),
        Some(Input::Gallery { picked: 0, .. })
    ));
    window.show_page(1, &pets(20, 19), 1.0);
    assert_eq!(window.read_aloud(30), Some(("Pet 19".into(), true)));
    assert!((2..10).contains(&window.pets_loaded(30)));
    // Over the gallery, up and down moves the page and sideways moves the pets.
    let mut tall = pets(20, 0);
    let below = (40..60).map(|id| row(id, "More", Input::Switch(true)));
    tall.sections[0].rows.extend(below);
    window.show_page(0, &tall, 1.0);
    let wheel = |down: i32, right: i32| {
        let unit = CGScrollEventUnit::Pixel;
        let event = CGEvent::new_scroll_wheel_event2(None, unit, 2, -down, -right, 0).unwrap();
        let event = NSEvent::eventWithCGEvent(&event).unwrap();
        window.scroll_over(30, &event);
        let soon = NSDate::dateWithTimeIntervalSinceNow(0.1);
        NSRunLoop::mainRunLoop().runUntilDate(&soon);
        window.scrolled(30).unwrap()
    };
    let start = wheel(0, 0);
    let down = wheel(40, 0);
    assert!(down.0 > start.0 && down.1 == start.1, "{start:?} {down:?}");
    let right = wheel(0, 40);
    assert!(right.0 == down.0 && right.1 > down.1, "{down:?} {right:?}");
    window.close();
    drop(window);
    seen.take();
    std::fs::remove_dir_all(&folder).unwrap();

    // The guide: the same rows, with its steps in a landscape and its own buttons under them.
    let heard = seen.clone();
    let steps = ["Hello".to_owned(), "Tools".into(), "Done".into()];
    let guide = SettingsWindow::guide(mtm, "Guide", &steps, move |event| {
        heard.borrow_mut().push(event)
    });
    let button = |id: usize, title: &str| Some(row(id, "", Input::Button(title.into())));
    let page = |step: usize| Page {
        title: steps[step].clone(),
        sections: vec![PageSection {
            title: String::new(),
            rows: vec![row(0, "Claude Code", Input::Switch(false))],
        }],
        scene: Some(Scene {
            // A pet that cannot be read leaves the page as it is.
            pet: Some(Portrait {
                dir: std::env::temp_dir().join("clawd-no-such-drawing"),
                canvas: [0.0, 0.0, 10.0, 10.0],
                body: [2.0, 2.0, 6.0, 6.0],
            }),
            tall: step != 1,
        }),
        steps: Steps {
            back: button(1, "Back").filter(|_| step > 0),
            skip: button(2, "Skip").filter(|_| step < 2),
            next: button(3, "Continue"),
        },
        ..Page::default()
    };
    guide.show_page(0, &page(0), 1.0);
    guide.open();
    assert!(guide.is_visible());
    assert_eq!(guide.shown(1), None, "nothing is before the first step");
    assert_eq!(guide.shown(2), Some(Input::Button("Skip".into())));
    guide.show_page(1, &page(1), 1.0);
    assert_eq!(guide.shown(1), Some(Input::Button("Back".into())));
    assert_eq!(guide.shown(0), Some(Input::Switch(false)));
    assert!(guide.act(0, &Change::Flag(true)));
    assert!(guide.act(1, &Change::Press) && guide.act(3, &Change::Press));
    let told = seen.take();
    assert!(
        matches!(
            told[..],
            [
                SettingsEvent::Changed {
                    row: 0,
                    change: Change::Flag(true)
                },
                SettingsEvent::Changed {
                    row: 1,
                    change: Change::Press
                },
                SettingsEvent::Changed {
                    row: 3,
                    change: Change::Press
                },
            ]
        ),
        "{told:?}"
    );
    guide.show_page(2, &page(2), 1.0);
    assert_eq!(guide.shown(2), None, "nothing is left to skip");
    guide.close();
    println!("settings window: ok");
}
