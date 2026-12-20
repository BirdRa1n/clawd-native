use clawd_core::{Display, Rules, Shown, State};

fn display() -> Display {
    Display::new(Rules::default(), 0)
}

#[test]
fn higher_priority_interrupts() {
    let mut display = display();
    assert_eq!(
        display.request(State::Thinking.into(), 0),
        Some(State::Thinking.into())
    );
    // Past the minimum of one second.
    assert_eq!(
        display.request(State::Error.into(), 1_000),
        Some(State::Error.into())
    );
}

#[test]
fn lower_priority_waits_for_the_minimum() {
    let mut display = display();
    display.request(State::Error.into(), 0);
    display.set_base(State::Working.into());
    assert_eq!(display.request(State::Working.into(), 2_000), None);
    assert_eq!(display.next_wake(), Some(5_000));
    assert_eq!(display.tick(4_999), None);
    assert_eq!(display.tick(5_000), Some(State::Working.into()));
}

#[test]
fn a_waiting_state_is_not_replaced_by_a_weaker_one() {
    let mut display = display();
    display.request(State::Error.into(), 0);
    display.request(State::Notification.into(), 1_000);
    display.request(State::Thinking.into(), 2_000);
    assert_eq!(display.tick(5_000), Some(State::Notification.into()));
}

#[test]
fn one_shot_returns() {
    let mut display = display();
    display.set_base(State::Thinking.into());
    display.request(State::Attention.into(), 0);
    assert_eq!(display.next_wake(), Some(4_000));
    assert_eq!(display.tick(4_000), Some(State::Thinking.into()));
}

#[test]
fn a_waiting_one_shot_gets_its_full_time() {
    let mut display = display();
    display.request(State::Error.into(), 0);
    display.request(State::Attention.into(), 1_000);
    assert_eq!(display.tick(5_000), Some(State::Attention.into()));
    assert_eq!(display.next_wake(), Some(9_000));
}

#[test]
fn no_wake_needed_when_busy_or_asleep() {
    let mut display = display();
    display.request(State::Working.into(), 0);
    assert_eq!(display.next_wake(), None);

    display.request(State::Idle.into(), 1_000);
    // Yawn, doze, then sleep for good.
    assert_eq!(display.next_wake(), Some(61_250));
    assert_eq!(display.tick(61_250), Some(State::Yawning.into()));
    assert_eq!(display.tick(64_250), Some(State::Dozing.into()));
    assert_eq!(display.tick(601_000), Some(State::Collapsing.into()));
    assert_eq!(display.next_wake(), None);
}

#[test]
fn a_late_tick_catches_up() {
    let mut display = display();
    display.set_base(State::Idle.into());
    display.request(State::Attention.into(), 0);
    assert_eq!(display.tick(10_000_000), Some(State::Collapsing.into()));
}

#[test]
fn the_cursor_wakes_it() {
    let mut display = display();
    display.tick(70_000);
    assert_eq!(
        display.cursor_moved(80_000),
        None,
        "it first opens its eyes"
    );
    assert_eq!(display.tick(80_350), Some(State::Idle.into()));

    display.tick(1_000_000);
    assert_eq!(display.cursor_moved(1_000_000), Some(State::Waking.into()));
    assert_eq!(display.tick(1_001_500), Some(State::Idle.into()));
}

#[test]
fn the_cursor_keeps_it_awake() {
    let mut display = display();
    assert_eq!(display.cursor_moved(50_000), None);
    assert_eq!(display.next_wake(), Some(110_250));
}

#[test]
fn a_new_variant_waits_for_the_minimum_too() {
    let mut display = display();
    let two = Shown {
        state: State::Working,
        tier: 2,
        hint: None,
    };
    display.request(State::Working.into(), 0);
    display.set_base(two);
    assert_eq!(display.request(two, 400), None);
    assert_eq!(display.tick(1_000), Some(two));
}

#[test]
fn do_not_disturb_sleeps_until_it_ends() {
    let mut display = display();
    display.set_base(State::Working.into());
    display.request(State::Working.into(), 0);
    assert_eq!(
        display.set_do_not_disturb(true, 100),
        Some(State::Yawning.into())
    );
    assert_eq!(display.request(State::Error.into(), 200), None);
    assert_eq!(display.tick(3_100), Some(State::Collapsing.into()));
    assert_eq!(display.cursor_moved(4_000), None);
    assert_eq!(
        display.set_do_not_disturb(false, 5_000),
        Some(State::Waking.into())
    );
    assert_eq!(display.tick(6_500), Some(State::Working.into()));
}

fn direct(wake: u64) -> Display {
    let rules = Rules {
        direct_sleep: true,
        yawn_after: 60_000,
        wake,
        ..Rules::default()
    };
    Display::new(rules, 0)
}

#[test]
fn sleeps_directly() {
    let mut display = direct(1_500);
    assert_eq!(display.tick(59_999), None);
    assert_eq!(display.tick(60_000), Some(State::Sleeping.into()));
    assert_eq!(display.next_wake(), None);
    assert_eq!(display.cursor_moved(70_000), Some(State::Waking.into()));
    assert_eq!(display.tick(71_500), Some(State::Idle.into()));

    assert_eq!(
        display.set_do_not_disturb(true, 80_000),
        Some(State::Sleeping.into())
    );
}

#[test]
fn wakes_at_once_without_a_drawing_for_it() {
    let mut display = direct(0);
    display.tick(60_000);
    assert_eq!(display.cursor_moved(70_000), Some(State::Idle.into()));

    display.set_do_not_disturb(true, 80_000);
    display.set_base(State::Working.into());
    assert_eq!(
        display.set_do_not_disturb(false, 90_000),
        Some(State::Working.into())
    );
}

#[test]
fn do_not_disturb_can_skip_the_yawn() {
    let rules = Rules {
        skip_yawn: true,
        ..Rules::default()
    };
    let mut display = Display::new(rules, 0);
    assert_eq!(
        display.set_do_not_disturb(true, 100),
        Some(State::Collapsing.into())
    );
}

#[test]
fn a_sleeping_pet_sleeps_on_with_another_theme() {
    let asleep = || {
        let mut display = display();
        display.tick(700_000);
        assert_eq!(display.shown(), State::Collapsing.into());
        display
    };
    let direct = Rules {
        direct_sleep: true,
        ..Rules::default()
    };
    let collapses = Rules {
        collapse: 800,
        ..Rules::default()
    };
    for rules in [direct.clone(), collapses] {
        let mut display = asleep();
        display.set_rules(rules);
        assert_eq!(display.shown(), State::Sleeping.into());
    }
    // Pebble ends its collapse in the sleeping pose.
    let mut display = asleep();
    display.set_rules(Rules::default());
    assert_eq!(display.shown(), State::Collapsing.into());

    let mut dozing = self::display();
    dozing.tick(70_000);
    dozing.set_rules(direct);
    assert_eq!(dozing.shown(), State::Sleeping.into());
    assert_eq!(dozing.next_wake(), None);
}
