//! What shows beside the pet: bubbles, forms, the HUD, the badge, the rings and the picker.

use crate::look::{click, drag, in_front, key, photo};
use clawd_core::hud::{Attention, Badge, Label, Row, Tone, height, scaled};
use platform::windows::*;
use platform::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

pub fn bubble(mtm: MainThreadMarker) {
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
    // A pet that cannot be read takes no room.
    let unread = BubbleText {
        pet: Some(Portrait {
            dir: std::env::temp_dir().join("clawd-no-such-drawing"),
            canvas: [0.0, 0.0, 10.0, 10.0],
            body: [2.0, 2.0, 6.0, 6.0],
        }),
        ..text(Vec::new())
    };
    assert_eq!(Bubble::new(mtm, &unread, |_| {}).size(), plain.size());

    bubble.show(Rect {
        x: 100.0,
        y: 100.0,
        w,
        h,
    });
    assert!(bubble.is_visible());
    assert!(!bubble.is_key(), "the terminal keeps the keyboard");
    run_for(mtm, Duration::from_millis(80));
    photo(bubble.window(), "bubble");
    assert_ne!(in_front(), bubble.window());

    // A real click on the button at the bottom.
    click(bubble.window(), [80.0, h - 36.0]);
    run_for(mtm, Duration::from_millis(80));
    assert!(!bubble.is_key(), "nor after a click");
    bubble.click(BubbleChoice::Allow);
    assert_eq!(
        *chosen.borrow(),
        [BubbleChoice::Suggestion(0)],
        "one choice only"
    );
    bubble.open_again();
    bubble.click(BubbleChoice::Deny);
    assert_eq!(chosen.borrow().len(), 2, "it can be asked again");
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
}

pub fn form(mtm: MainThreadMarker) {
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
    run_for(mtm, Duration::from_millis(80));
    photo(form.window(), "form-options");
    assert_ne!(in_front(), form.window());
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
    let [w, h] = form.size();
    form.show(Rect {
        x: 100.0,
        y: 100.0,
        w,
        h,
    });
    run_for(mtm, Duration::from_millis(80));
    photo(form.window(), "form-plan");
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
}

pub fn hud(mtm: MainThreadMarker) {
    let label = |text: &str, tone| {
        Some(Label {
            text: text.into(),
            tone,
            tooltip: "Context: 180k / 200k tokens (90%)".into(),
        })
    };
    let row = |title: &str| Row {
        session: Some(title.into()),
        dot: Some(Badge::Running),
        title: title.into(),
        tooltip: "A much longer title".into(),
        bell: true,
        state: label("Handling tools", Tone::Working),
        context: label("90%", Tone::Hot),
        elapsed: Some("4m 59s ago".into()),
        plan: Some(40),
    };
    let rows = [row("fix the login…"), row("clawd-native")];

    let clicks = Rc::new(RefCell::new(Vec::new()));
    let seen = clicks.clone();
    let hud = Hud::new(mtm, move |click| seen.borrow_mut().push(click));
    assert!(!hud.is_visible());
    let frame = |rows: usize| Rect {
        x: 200.0,
        y: 200.0,
        w: 296.0,
        h: height(rows),
    };
    hud.show(&rows, frame(2), false, "Pin HUD");
    assert!(hud.is_visible() && !hud.is_key());
    run_for(mtm, Duration::from_millis(80));
    photo(hud.window(), "hud");
    click(hud.window(), [40.0, 14.0]);
    click(hud.window(), [150.0, 42.0]);
    click(hud.window(), [285.0, 14.0]);
    click(hud.window(), [285.0, 42.0]);
    let expected = [
        HudClick::Row(0),
        HudClick::Row(1),
        HudClick::Pin,
        HudClick::Row(1),
    ];
    assert_eq!(*clicks.borrow(), expected);
    assert!(!hud.is_key(), "nor after clicks");

    hud.show(&rows[..1], frame(1), true, "Unpin HUD");
    click(hud.window(), [40.0, 14.0]);
    assert_eq!(clicks.borrow().len(), 5);

    // Larger text: the rows are taller, and the clicks still find them.
    set_text_scale(1.6);
    let [w, h] = scaled([296.0, height(2)], 1.6);
    let larger = Rect { w, h, ..frame(2) };
    hud.show(&rows, larger, false, "Pin HUD");
    for (x, y) in [
        (40.0, 40.0),
        (40.0, 50.0),
        (w - 40.0, 14.0),
        (w - 50.0, 14.0),
    ] {
        click(hud.window(), [x, y]);
    }
    let expected = [
        HudClick::Row(0),
        HudClick::Row(1),
        HudClick::Pin,
        HudClick::Row(0),
    ];
    assert_eq!(clicks.borrow()[5..], expected);
    set_text_scale(1.0);
    hud.hide();
    assert!(!hud.is_visible());

    let clicked = Rc::new(Cell::new(0));
    let seen = clicked.clone();
    let badge = AttentionBadge::new(mtm, move || seen.set(seen.get() + 1));
    let place = Rect {
        x: 200.0,
        y: 200.0,
        w: 20.0,
        h: 20.0,
    };
    badge.show(Attention::Waiting, place, "Input needed");
    assert!(badge.is_visible());
    photo(badge.window(), "badge");
    click(badge.window(), [10.0, 10.0]);
    assert_eq!(clicked.get(), 1);
    badge.hide();
    assert!(!badge.is_visible());
}

pub fn ring(mtm: MainThreadMarker) {
    let clicks = Rc::new(Cell::new(0));
    let seen = clicks.clone();
    let ring = QuotaRing::new(mtm, move || seen.set(seen.get() + 1));
    assert!(!ring.is_visible());
    let arc = |share: f64| RingArc {
        bed: ([0x2d, 0xd4, 0xbf], 0.14),
        dashed: false,
        fill: Some((share, ([0x2d, 0xd4, 0xbf], 1.0))),
        breathes: share == 1.0,
    };
    let coin = RingCoin {
        mark: "C".into(),
        arcs: vec![arc(1.0), arc(0.25)],
        number: "100%".into(),
        note: "5h".into(),
        foot: Some("a machine with a long name".into()),
        faded: false,
    };
    let frame = Rect {
        x: 200.0,
        y: 200.0,
        w: 88.0,
        h: 38.0,
    };
    ring.show(std::slice::from_ref(&coin), frame, true, "Claude");
    assert!(ring.is_visible());
    assert_ne!(in_front(), ring.window());
    assert_eq!(ring.is_moving(), !reduce_motion());
    // The coin's middle is at 69, 19: the outer ring is whole, the inner one goes from the top
    // to the right, and the numbers are at the left.
    let at = |x, y| f64::from(ring.shown([x, y])[3]) / 255.0;
    assert!(
        at(69.0, 30.0) > 0.6 && at(58.0, 19.0) > 0.6,
        "the outer ring"
    );
    assert!(at(73.8, 14.2) > 0.9, "the first quarter of the inner ring");
    assert!(at(64.2, 23.8) < 0.5, "the rest of it");
    let ink = (6..50).any(|x| (8..30).any(|y| at(f64::from(x), f64::from(y)) > 0.8));
    assert!(ink, "the number");
    click(ring.window(), [69.0, 19.0]);
    assert_eq!(clicks.get(), 1);
    let still = RingCoin {
        arcs: vec![arc(0.25)],
        ..coin.clone()
    };
    ring.show(&[still], frame, true, "Claude");
    assert!(!ring.is_moving(), "nothing breathes any more");
    ring.show(&[coin], frame, true, "Claude");
    ring.hide();
    assert!(!ring.is_visible() && !ring.is_moving());
}

pub fn picker(mtm: MainThreadMarker) {
    const ENTER: u16 = 13;
    const ESCAPE: u16 = 27;
    let text = PickerText {
        hint: "hint".into(),
        too_small: "small".into(),
        cancel: "Cancel".into(),
        apply: "Use".into(),
    };
    let work = Rect {
        x: 200.0,
        y: 200.0,
        w: 400.0,
        h: 300.0,
    };
    let open = |initial| {
        let result = Rc::new(RefCell::new(None));
        let seen = result.clone();
        let least = [100.0, 80.0];
        let picker = AreaPicker::open(mtm, work, initial, least, text.clone(), move |r| {
            *seen.borrow_mut() = Some(r)
        });
        let window = picker.window();
        (picker, window, result)
    };

    // Draw, then Enter.
    let (picker, window, result) = open(None);
    drag(window, [20.0, 30.0], [220.0, 180.0]);
    key(window, ENTER);
    assert_eq!(*result.borrow(), Some(Some([20.0, 30.0, 200.0, 150.0])));
    assert!(!picker.is_open());
    drop(picker);

    // Too small: neither Enter nor the button does anything; Escape cancels.
    let (picker, window, result) = open(None);
    drag(window, [20.0, 30.0], [100.0, 100.0]);
    key(window, ENTER);
    click(window, [250.0, 252.0]);
    assert_eq!(*result.borrow(), None, "smaller than the pet");
    key(window, ESCAPE);
    assert_eq!(*result.borrow(), Some(None));
    drop(picker);

    // Move the rectangle, then resize it by its right edge, and use it by its button.
    let (picker, window, result) = open(Some([50.0, 50.0, 150.0, 100.0]));
    drag(window, [100.0, 100.0], [130.0, 120.0]);
    drag(window, [230.0, 120.0], [300.0, 120.0]);
    click(window, [250.0, 252.0]);
    assert_eq!(*result.borrow(), Some(Some([80.0, 70.0, 220.0, 100.0])));
    drop(picker);

    // Dropping it while open calls nothing back.
    let (picker, _window, result) = open(None);
    picker.cancel();
    assert_eq!(*result.borrow(), None);
}
