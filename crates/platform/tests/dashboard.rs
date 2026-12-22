//! The Dashboard's window: its cards, their buttons, the name typed on one of them, and the
//! keys of quick select. It is never shown, so it takes nobody's keyboard.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use clawd_core::dashboard::DigitKey;
    use clawd_core::hud::Badge;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSEvent, NSEventModifierFlags, NSEventType,
    };
    use objc2_foundation::{NSPoint, NSString};
    use platform::Rect;
    use platform::macos::{
        Board, Card, CardAction, CardButton, CardWords, Dashboard, DashboardEvent, Picker,
    };
    use std::cell::RefCell;
    use std::rc::Rc;

    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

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

    let key = |down: bool, code: u16, flags: NSEventModifierFlags, repeat: bool| {
        let kind = if down {
            NSEventType::KeyDown
        } else {
            NSEventType::KeyUp
        };
        let none = NSString::new();
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            kind, NSPoint::ZERO, flags, 0.0, 0, None, &none, &none, repeat, code,
        );
        window.send_key(&event.expect("a key"));
    };
    let plain = NSEventModifierFlags::empty();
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
    key(true, 23, plain, false);
    key(true, 23, plain, true);
    key(false, 23, plain, false);
    key(true, 92, NSEventModifierFlags::NumericPad, false);
    key(true, 18, NSEventModifierFlags::Shift, false);
    // Command and a digit is somebody's shortcut.
    key(true, 18, NSEventModifierFlags::Command, false);
    key(true, 53, plain, false);
    key(true, 48, plain, false);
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
    key(true, 23, plain, false);
    assert_eq!(seen.take(), []);
    window.rename("a", "First", true);
    seen.take();

    // Outside quick select no key means anything.
    board.digits = false;
    board.quick = false;
    window.show(&board);
    key(false, 23, plain, false);
    key(true, 53, plain, false);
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
    println!("dashboard: ok");
}
