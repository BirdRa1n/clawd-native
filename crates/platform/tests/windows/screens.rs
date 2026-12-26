//! The Dashboard and Settings: their controls, what they report, and their keys.

use crate::look::{Picture, click, keep, mouse, photo, pixels, place_at, scale, show};
use clawd_core::dashboard::DigitKey;
use clawd_core::hud::Badge;
use platform::windows::*;
use platform::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::WindowsAndMessaging::{WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE};

const SHIFT: u8 = 0x10;
const CONTROL: u8 = 0x11;
const ALT: u8 = 0x12;

/// These keys are down, for this program only.
fn hold(keys: &[u8]) {
    let mut state = [0_u8; 256];
    for key in keys {
        state[usize::from(*key)] = 0x80;
    }
    // SAFETY: a table of the size it asks for.
    unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::SetKeyboardState(state.as_ptr()) };
}

pub fn dashboard(mtm: MainThreadMarker) {
    let card = |id: &str, title: &str| Card {
        session: id.into(),
        heading: None,
        plain: false,
        digit: None,
        gone: false,
        tag: "#abc".into(),
        initials: "CC".into(),
        title: title.into(),
        badge: Badge::Running,
        lines: vec!["Claude Code · Running".into(), "/work".into()],
        buttons: vec![CardButton {
            action: CardAction::Focus,
            title: "Go to Terminal".into(),
            ready: true,
        }],
        picker: None,
    };
    let mut board = Board {
        title: "Dashboard".into(),
        cards: vec![card("a", "First"), card("b", "Second")],
        words: CardWords {
            rename: "Rename".into(),
            name: "Name".into(),
            hide: "Hide".into(),
        },
        scale: 1.0,
        ..Board::default()
    };
    let seen: Rc<RefCell<Vec<DashboardEvent>>> = Rc::default();
    let heard = seen.clone();
    let frame = Rect {
        x: 100.0,
        y: 100.0,
        w: 480.0,
        h: 600.0,
    };
    let window = Dashboard::new(mtm, frame, [320.0, 400.0], move |event| {
        heard.borrow_mut().push(event);
    });
    assert_eq!(window.frame(), frame);
    window.show(&board);
    assert_eq!(
        window.words()[1],
        ["Second", "Claude Code · Running", "/work"]
    );

    // Each button tells its card, and VoiceOver whose it is.
    let name = window.press("b", CardAction::Focus);
    assert_eq!(name.as_deref(), Some("Go to Terminal, Second"));
    let name = window.press("a", CardAction::Hide);
    assert_eq!(name.as_deref(), Some("Hide, First"));
    let pressed = |session: &str, action| DashboardEvent::Pressed {
        session: session.into(),
        action,
    };
    assert_eq!(
        seen.take(),
        [
            pressed("b", CardAction::Focus),
            pressed("a", CardAction::Hide)
        ]
    );

    // New words alone keep the same views.
    board.cards[1].title = "Other".into();
    board.cards[1].lines[0] = "Claude Code · Done".into();
    window.show(&board);
    assert_eq!(window.words()[1][..2], ["Other", "Claude Code · Done"]);
    let name = window.press("b", CardAction::Focus);
    assert_eq!(name.as_deref(), Some("Go to Terminal, Other"));
    seen.take();

    // A name kept, given up, and left as it was.
    let named = |name: Option<&str>| DashboardEvent::Named {
        session: "b".into(),
        name: name.map(str::to_owned),
    };
    window.rename("b", "Mine", true);
    window.rename("b", "Not this", false);
    window.rename("b", "Other", true);
    assert_eq!(
        seen.take(),
        [
            DashboardEvent::Editing,
            named(Some("Mine")),
            DashboardEvent::Editing,
            named(None),
            DashboardEvent::Editing,
            named(None),
        ]
    );

    // Nothing moves under the owner's typing, unless the session is gone.
    window.begin_rename("b");
    assert!(window.is_editing());
    let mut other = board.clone();
    other.cards.swap(0, 1);
    window.show(&other);
    assert_eq!(window.words()[0][0], "First");
    other.cards.remove(0);
    window.show(&other);
    assert!(!window.is_editing());
    assert_eq!(window.words().len(), 1);
    assert_eq!(seen.take(), [DashboardEvent::Editing, named(None)]);

    // The key, and its place on the keyboard.
    let key = |down: bool, (key, scan): (u32, u32), repeat: bool| {
        window.send_key(key, scan, down, repeat);
    };
    const FIVE: (u32, u32) = (0x35, 0x06);
    const ONE: (u32, u32) = (0x31, 0x02);
    const KEYPAD_NINE: (u32, u32) = (0x69, 0x49);
    const ESCAPE: (u32, u32) = (27, 1);
    const TAB: (u32, u32) = (9, 0x0F);
    let digit = |digit, keypad, down, repeat| DashboardEvent::Digit {
        key: DigitKey { digit, keypad },
        down,
        repeat,
    };
    board.digits = true;
    board.quick = true;
    board.notice = Some("Press a digit".into());
    for (at, card) in board.cards.iter_mut().enumerate() {
        card.digit = u8::try_from(at + 1).ok();
    }
    window.show(&board);
    key(true, FIVE, false);
    key(true, FIVE, true);
    key(false, FIVE, false);
    key(true, KEYPAD_NINE, false);
    hold(&[SHIFT]);
    key(true, ONE, false);
    // Control and a digit is somebody's shortcut.
    hold(&[CONTROL]);
    key(true, ONE, false);
    hold(&[]);
    key(true, ESCAPE, false);
    key(true, TAB, false);
    assert_eq!(
        seen.take(),
        [
            digit(5, false, true, false),
            digit(5, false, true, true),
            digit(5, false, false, false),
            digit(9, true, true, false),
            digit(1, false, true, false),
            DashboardEvent::Cancel,
            DashboardEvent::Cancel,
        ]
    );
    // While a name is typed the digits are letters.
    window.begin_rename("a");
    seen.take();
    key(true, FIVE, false);
    assert_eq!(seen.take(), []);
    window.rename("a", "First", true);
    seen.take();

    // Outside quick select no key means anything.
    board.digits = false;
    board.quick = false;
    window.show(&board);
    key(false, FIVE, false);
    key(true, ESCAPE, false);
    assert_eq!(seen.take(), []);

    // A second button, a choice, and a card that is no session.
    let mut more = board.clone();
    more.cards[1].buttons.push(CardButton {
        action: CardAction::MarkRead,
        title: "Mark read".into(),
        ready: true,
    });
    more.cards[1].picker = Some(Picker {
        label: "This session".into(),
        options: vec!["As all".into(), "Ask".into(), "Approve".into()],
        picked: 1,
    });
    let mut old = card("old", "Yesterday");
    old.plain = true;
    old.heading = Some(["Recent".into(), "Go on with one.".into()]);
    old.buttons[0].action = CardAction::Resume;
    more.cards.push(old);
    let before = window.words().len();
    window.show(&more);
    assert_eq!(window.words().len(), before + 1);
    // Shown for a moment, without the keyboard, for the picture.
    show(mtm, window.window());
    photo(window.window(), "dashboard");
    seen.take();
    let name = window.press("b", CardAction::MarkRead);
    assert_eq!(name.as_deref(), Some("Mark read, Other"));
    assert_eq!(window.press("old", CardAction::Hide), None);
    window.press("old", CardAction::Resume);
    assert_eq!(window.pick("b", 2), Some(1));
    assert_eq!(
        seen.take(),
        [
            pressed("b", CardAction::MarkRead),
            pressed("old", CardAction::Resume),
            DashboardEvent::Picked {
                session: "b".into(),
                option: 2
            },
        ]
    );
    // A choice that was not taken goes back.
    window.show(&more);
    assert_eq!(window.pick("b", 1), Some(1));
    window.begin_rename("old");
    assert!(!window.is_editing());
    seen.take();
    // One that cannot be pressed now says nothing.
    more.cards[2].buttons[0].ready = false;
    window.show(&more);
    window.press("old", CardAction::Resume);
    assert_eq!(seen.take(), []);

    window.show(&Board {
        cards: vec![],
        empty: ["No sessions".into(), "Start one".into()],
        ..board
    });
    assert!(window.words().is_empty());
}

pub fn settings(mtm: MainThreadMarker) {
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
                            text: "Ctrl+Shift+Y".into(),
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
    run_for(mtm, Duration::from_millis(150));
    photo(window.window(), "settings");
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
    let press = |key: u32, held: &[u8]| {
        hold(held);
        window.send_key(key);
        hold(&[]);
    };
    let text = |window: &SettingsWindow| match window.shown(14) {
        Some(Input::Shortcut { text, .. }) => text,
        other => panic!("{other:?}"),
    };
    const NONE: [u8; 0] = [];
    window.act(14, &Change::Listening(true));
    assert_eq!(text(&window), "Press keys…");
    press(0x41, &NONE);
    assert_eq!(
        seen.take(),
        [changed(14, Change::Listening(true))],
        "a key alone is no combination"
    );
    press(0x12, &[ALT]);
    assert!(seen.take().is_empty(), "nor what is held with it");
    press(0x41, &[ALT]);
    assert_eq!(
        seen.take(),
        [
            changed(14, Change::Listening(false)),
            changed(14, Change::Keys("Alt+A".into()))
        ]
    );
    assert_eq!(
        text(&window),
        "Ctrl+Shift+Y",
        "until the caller says otherwise"
    );
    // Escape leaves it as it was; Backspace clears it.
    window.act(14, &Change::Listening(true));
    press(27, &NONE);
    window.act(14, &Change::Listening(true));
    press(8, &NONE);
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

    // A row that opens says so, also when its own control is off, and keeps that control.
    let mut folded = page.clone();
    folded.sections[0].rows[0].enabled = false;
    let height = |open: bool| {
        let mut page = folded.clone();
        page.folds = vec![Fold {
            row: 10,
            open,
            name: "Options of Sound".into(),
        }];
        if open {
            let part = PageRow {
                id: 19,
                ..page.sections[0].rows[0].clone()
            };
            page.sections[0].rows.insert(1, part);
            page.parts = vec![19];
        }
        window.show_page(0, &page, 1.0);
        assert_eq!(window.read_aloud(10), Some(("Sound".into(), false)));
        assert!(window.act(10, &Change::Fold(!open)));
        assert_eq!(seen.take(), [changed(10, Change::Fold(!open))]);
        window.page_height()
    };
    assert!(height(true) > height(false) + 20.0);
    window.show_page(0, &page, 1.0);
    assert!(!window.act(10, &Change::Fold(true)), "nothing to open");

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
}

/// A settings window with one row, or a few, for the moves of its controls.
fn moving(mtm: MainThreadMarker, tabs: &[String], page: &Page) -> SettingsWindow {
    let work = work_areas(mtm)[0];
    let place = Rect {
        x: work.x + 60.0,
        y: work.y + 40.0,
        w: 760.0,
        h: 520.0,
    };
    let window = SettingsWindow::new(mtm, "Settings", tabs, Some(place), |_| {});
    window.show_page(0, page, 1.0);
    window.open();
    run_for(mtm, Duration::from_millis(700));
    window
}

fn one_row(input: Input) -> Page {
    let row = PageRow {
        id: 0,
        label: "Sound".into(),
        description: String::new(),
        input,
        enabled: true,
    };
    Page {
        title: "General".into(),
        sections: vec![PageSection {
            title: String::new(),
            rows: vec![row],
        }],
        ..Page::default()
    }
}

/// The page with a row more, so that it is made again.
fn longer(mut page: Page) -> Page {
    let rows = &mut page.sections[0].rows;
    rows.push(PageRow {
        id: 1,
        input: Input::Switch(false),
        ..rows[0].clone()
    });
    page
}

/// The colours in this part of a picture, from its left and top to its right and bottom in points,
/// without what the system draws at the edges of the window.
fn part((width, _, all): &Picture, area: [f64; 4], scale: f64) -> Vec<[u8; 3]> {
    let [left, top, right, bottom] = area.map(|n| (n * scale) as usize);
    let rows = all.chunks(*width as usize).take(bottom).skip(top);
    rows.flat_map(|row| row[left..right].iter().map(|[r, g, b, _]| [*r, *g, *b]))
        .collect()
}

/// The first row.
const ROW: [f64; 4] = [420.0, 97.0, 706.0, 141.0];

/// What `go` changes is there at once without moves, and passes through the places between with
/// them. It ends as it was without.
fn slides(
    mtm: MainThreadMarker,
    window: &SettingsWindow,
    area: [f64; 4],
    name: &str,
    go: impl Fn(bool),
) {
    let wait = |ms: u64| run_for(mtm, Duration::from_millis(ms));
    let scale = scale(window.window());
    let seen = || part(&pixels(window.window()), area, scale);
    set_motion(Motion {
        entrances: false,
        ..Motion::default()
    });
    let off = seen();
    // The picture is late, more so on a busy computer, but a slide takes twice this.
    go(true);
    wait(120);
    let on = seen();
    assert!(on != off, "{name}");
    wait(400);
    assert!(seen() == on, "{name}: nothing moves");
    go(false);
    wait(120);
    assert!(seen() == off, "{name}");
    set_motion(Motion::default());
    if reduce_motion() {
        return;
    }

    // Each picture with its time, from just before the change.
    let mut film: Vec<(u128, Picture)> = vec![(0, pixels(window.window()))];
    let begun = Instant::now();
    go(true);
    film.extend((0..20).map(|_| {
        wait(12);
        (begun.elapsed().as_millis(), pixels(window.window()))
    }));
    for (at, (ms, picture)) in film.iter().enumerate() {
        keep(picture, &format!("{name}-{at:02}-{ms}"));
    }
    let mut between: Vec<_> = film.iter().map(|it| part(&it.1, area, scale)).collect();
    between.dedup();
    between.retain(|it| *it != off && *it != on);
    let places = between.len();
    assert!(places > 4, "{name}: {places} places on its way");
    wait(400);
    assert!(seen() == on, "{name}: at rest where it was without moves");

    // Changed again on its way, it turns back.
    go(false);
    wait(90);
    go(true);
    wait(50);
    let now = seen();
    assert!(now != off && now != on, "{name}: from where it was");
    wait(500);
    assert!(seen() == on, "{name}");
}

/// A row that comes with the change makes the page again: the new control goes on from the old.
fn goes_on(mtm: MainThreadMarker, window: &SettingsWindow, name: &str, change: Change, to: Page) {
    if reduce_motion() {
        return;
    }
    let wait = |ms: u64| run_for(mtm, Duration::from_millis(ms));
    let scale = scale(window.window());
    let seen = || part(&pixels(window.window()), ROW, scale);
    assert!(window.act(0, &change));
    wait(60);
    window.show_page(0, &longer(to), 1.0);
    wait(30);
    let now = seen();
    wait(500);
    let rest = seen();
    assert!(now != rest, "{name}: still on its way on the new page");
    wait(100);
    assert!(seen() == rest, "{name}");
}

/// The knob of a switch slides to the other side, unless the owner wants nothing to move.
pub fn switch(mtm: MainThreadMarker) {
    let page = |on: bool| one_row(Input::Switch(on));
    let window = moving(mtm, &["General".into()], &page(false));
    slides(mtm, &window, ROW, "switch", |on| {
        assert!(window.act(0, &Change::Flag(on)));
        assert_eq!(window.shown(0), Some(Input::Switch(on)), "true at once");
    });
    goes_on(mtm, &window, "switch", Change::Flag(false), page(false));
}

/// What is behind the choice picked slides to the next one picked.
pub fn segments(mtm: MainThreadMarker) {
    let page = |picked: usize| {
        one_row(Input::Choice {
            options: vec!["Small".into(), "Medium".into(), "Large".into()],
            picked,
        })
    };
    let window = moving(mtm, &["General".into()], &page(0));
    slides(mtm, &window, ROW, "segments", |on| {
        assert!(window.act(0, &Change::Pick(if on { 2 } else { 0 })));
    });
    goes_on(mtm, &window, "segments", Change::Pick(0), page(0));
}

/// The same in the list of tabs.
pub fn tabs(mtm: MainThreadMarker) {
    let names = ["One", "Two", "Three", "Four", "Five"].map(String::from);
    let page = one_row(Input::Switch(false));
    let window = moving(mtm, &names, &page);
    let list = [20.0, 14.0, 230.0, 180.0];
    slides(mtm, &window, list, "tabs", |on| {
        window.show_page(if on { 3 } else { 0 }, &page, 1.0);
    });
}

/// The knob of a slider goes where the owner clicks, and stays under the mouse that drags it.
pub fn slider(mtm: MainThreadMarker) {
    let page = |value: f64| {
        one_row(Input::Slider {
            value,
            min: 0.0,
            max: 100.0,
            step: 1.0,
            unit: "%".into(),
        })
    };
    let window = moving(mtm, &["General".into()], &page(10.0));
    slides(mtm, &window, ROW, "slider", |on| {
        assert!(window.act(0, &Change::Amount(if on { 90.0 } else { 10.0 })));
    });
    let wait = |ms: u64| run_for(mtm, Duration::from_millis(ms));
    let scale = scale(window.window());
    let seen = || part(&pixels(window.window()), ROW, scale);
    // Where the slider is: the first place whose click changes it.
    let value = || match window.shown(0) {
        Some(Input::Slider { value, .. }) => value,
        other => panic!("{other:?}"),
    };
    let y = 119.0;
    let x = (420..700)
        .step_by(10)
        .map(f64::from)
        .find(|x| {
            click(window.window(), [*x, y]);
            value() < 60.0
        })
        .expect("a slider");
    wait(500);
    mouse(window.window(), WM_LBUTTONDOWN, [x, y]);
    wait(400);
    let before = seen();
    mouse(window.window(), WM_MOUSEMOVE, [x + 20.0, y]);
    wait(120);
    let now = seen();
    assert!(now != before);
    wait(400);
    assert!(seen() == now, "under the mouse at once");
    mouse(window.window(), WM_LBUTTONUP, [x + 20.0, y]);
    goes_on(mtm, &window, "slider", Change::Amount(95.0), page(95.0));
}

/// The steps in the landscape, the buttons under the page, and the top of the window.
pub fn guide(mtm: MainThreadMarker) {
    let seen: Rc<RefCell<Vec<SettingsEvent>>> = Rc::default();
    let heard = seen.clone();
    let steps = ["Hello".to_owned(), "Tools".into(), "Done".into()];
    let window = SettingsWindow::guide(mtm, "Guide", &steps, move |event| {
        heard.borrow_mut().push(event);
    });
    let button = |id: usize, title: &str| {
        Some(PageRow {
            id,
            label: String::new(),
            description: String::new(),
            input: Input::Button(title.into()),
            enabled: true,
        })
    };
    let page = |step: usize| Page {
        title: steps[step].clone(),
        subtitle: "What this step is for".into(),
        folds: vec![],
        parts: vec![],
        sections: vec![PageSection {
            title: String::new(),
            rows: vec![PageRow {
                id: 0,
                label: "Language".into(),
                description: String::new(),
                input: Input::Choice {
                    options: vec!["Português".into(), "English".into()],
                    picked: 0,
                },
                enabled: true,
            }],
        }],
        scene: Some(Scene {
            pet: None,
            tall: step != 1,
        }),
        steps: Steps {
            back: button(1, "Back").filter(|_| step > 0),
            skip: button(2, "Skip").filter(|_| step < 2),
            next: button(3, "Continue"),
        },
    };
    window.show_page(0, &page(0), 1.0);
    window.open();
    run_for(mtm, Duration::from_millis(2500));
    photo(window.window(), "guide");

    // The system asks the window where its buttons are, for the menu of places to snap to.
    let [caption, smaller, larger, close] = [2, 8, 9, 20];
    let wide = window.frame().w;
    let from_right = |x: f64| place_at(window.window(), [wide - x, 16.0]);
    assert_eq!(
        [30.0, 80.0, 124.0].map(from_right),
        [close, larger, smaller]
    );
    assert_eq!(from_right(300.0), caption, "it is dragged by its sky");

    let pressed = |row| SettingsEvent::Changed {
        row,
        change: Change::Press,
    };
    assert_eq!(window.shown(1), None, "nothing is before the first step");
    assert!(window.act(2, &Change::Press));
    window.act(0, &Change::Pick(1));
    window.act(0, &Change::Pick(1));
    let picked = SettingsEvent::Changed {
        row: 0,
        change: Change::Pick(1),
    };
    assert_eq!(seen.take(), [pressed(2), picked], "once for each change");
    window.show_page(1, &page(1), 1.0);
    run_for(mtm, Duration::from_millis(1200));
    photo(window.window(), "guide-second");
    assert_eq!(window.shown(1), Some(Input::Button("Back".into())));
    assert!(window.act(1, &Change::Press) && window.act(3, &Change::Press));
    assert_eq!(seen.take(), [pressed(1), pressed(3)]);
    window.close();
    assert!(matches!(seen.take()[..], [SettingsEvent::Closed(_)]));
}
