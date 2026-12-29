use clawd_core::{
    Drag, Event, Machine, Pace, Reaction, ReactionRules, Reactions, Rules, Side, Spin, State,
    Surprise,
};

const IDLE_AFTER: u64 = 20_250;

fn one(file: &str, duration: u64) -> Option<Reaction> {
    Some(Reaction {
        files: vec![file.into()],
        duration,
    })
}

fn rules() -> ReactionRules {
    ReactionRules {
        double: one("jump", 3_500),
        annoyed: one("annoyed", 3_500),
        click_left: one("left", 2_500),
        click_right: one("right", 2_500),
        drag: Drag {
            any: Some("drag".into()),
            left: Some("drag-left".into()),
            right: None,
        },
        idle: one("look", 6_500).into_iter().collect(),
        idle_after: IDLE_AFTER,
        activities: Vec::new(),
    }
}

/// `random` is what every draw gives.
fn reactions(random: f64) -> Reactions {
    Reactions::new(rules(), 0, move || random)
}

fn click(reactions: &mut Reactions, side: Side, times: &[u64]) {
    for at in times {
        reactions.click(side, *at);
    }
}

#[test]
fn four_clicks_play_at_once() {
    let mut pet = reactions(0.9);
    click(&mut pet, Side::Left, &[0, 100, 200]);
    assert_eq!(pet.file(), None);
    pet.click(Side::Left, 300);
    assert_eq!(pet.file(), Some("jump"));
    assert_eq!(pet.next_wake(), Some(3_800));
    pet.tick(3_800);
    assert_eq!(pet.file(), None);
}

#[test]
fn two_clicks_wait_400_ms() {
    let mut pet = reactions(0.9);
    click(&mut pet, Side::Right, &[0, 399]);
    pet.tick(798);
    assert_eq!(pet.file(), None);
    pet.tick(799);
    assert_eq!(pet.file(), Some("right"));
    pet.tick(3_298);
    assert_eq!(pet.file(), Some("right"));
    pet.tick(3_299);
    assert_eq!(pet.file(), None);
}

#[test]
fn slow_clicks_do_not_count_together() {
    let mut pet = reactions(0.9);
    click(&mut pet, Side::Right, &[0, 400, 800]);
    pet.tick(5_000);
    assert_eq!(pet.file(), None);
}

#[test]
fn half_are_annoyed() {
    for (random, file) in [(0.49, "annoyed"), (0.5, "left")] {
        let mut pet = reactions(random);
        click(&mut pet, Side::Left, &[0, 100]);
        pet.tick(500);
        assert_eq!(pet.file(), Some(file));
    }
}

#[test]
fn side_of_the_first_click() {
    let mut pet = reactions(0.9);
    pet.click(Side::Left, 0);
    pet.click(Side::Right, 100);
    pet.tick(500);
    assert_eq!(pet.file(), Some("left"));
}

#[test]
fn clicks_during_a_reaction_do_not_restart_it() {
    let mut pet = reactions(0.9);
    click(
        &mut pet,
        Side::Left,
        &[0, 100, 200, 300, 1_000, 1_100, 1_200, 1_300],
    );
    pet.tick(3_800);
    assert_eq!(pet.file(), None);
}

#[test]
fn drag_cancels_clicks() {
    let mut pet = reactions(0.9);
    click(&mut pet, Side::Left, &[0, 100]);
    pet.drag(Some(Side::Right), 200);
    assert_eq!(pet.file(), Some("drag"));
    pet.drag(Some(Side::Left), 300);
    assert_eq!(pet.file(), Some("drag-left"));
    pet.tick(60_000);
    assert_eq!(pet.file(), Some("drag-left"), "as long as it lasts");
    pet.drag_end(60_100);
    assert_eq!(pet.file(), None);
}

#[test]
fn drag_also_shows_while_working_but_not_in_do_not_disturb() {
    let mut pet = reactions(0.9);
    pet.state_changed(State::Working, 10);
    pet.drag(None, 20);
    assert_eq!(pet.file(), Some("drag"));
    // The state shows, until the drag changes direction.
    pet.state_changed(State::Error, 30);
    assert_eq!(pet.file(), None);
    pet.drag(Some(Side::Left), 40);
    assert_eq!(pet.file(), Some("drag-left"));
    pet.drag_end(50);

    pet.set_do_not_disturb(true, 60);
    pet.drag(None, 70);
    assert_eq!(pet.file(), None);
}

#[test]
fn nothing_while_working_or_asleep() {
    for state in [State::Working, State::Sleeping] {
        let mut pet = reactions(0.9);
        pet.state_changed(state, 10);
        click(&mut pet, Side::Left, &[20, 120, 220, 320]);
        assert_eq!(pet.file(), None);
        pet.tick(100_000);
        assert_eq!(pet.file(), None);
    }
}

#[test]
fn a_state_ends_the_reaction() {
    let mut pet = reactions(0.9);
    click(&mut pet, Side::Left, &[0, 100, 200, 300]);
    pet.state_changed(State::Thinking, 1_000);
    assert_eq!(pet.file(), None);
    pet.state_changed(State::Idle, 2_000);
    pet.tick(3_000);
    assert_eq!(pet.file(), None, "it does not come back");
}

#[test]
fn clicks_before_a_state_are_forgotten() {
    let mut pet = reactions(0.9);
    click(&mut pet, Side::Left, &[0, 100]);
    pet.state_changed(State::Thinking, 200);
    pet.state_changed(State::Idle, 300);
    pet.tick(1_000);
    assert_eq!(pet.file(), None);
}

#[test]
fn one_idle_drawing_per_period() {
    let mut pet = reactions(0.0);
    assert_eq!(pet.next_wake(), Some(IDLE_AFTER));
    pet.tick(IDLE_AFTER);
    assert_eq!(pet.file(), Some("look"));
    pet.tick(IDLE_AFTER + 6_500);
    assert_eq!(pet.file(), None);
    assert_eq!(pet.next_wake(), None);

    // A move starts another period, and ends the drawing.
    pet.cursor_moved(50_000);
    pet.tick(50_000 + IDLE_AFTER);
    assert_eq!(pet.file(), Some("look"));
    pet.cursor_moved(50_001 + IDLE_AFTER);
    assert_eq!(pet.file(), None);
}

#[test]
fn the_cursor_does_not_end_a_click_reaction() {
    let mut pet = reactions(0.9);
    click(&mut pet, Side::Left, &[0, 100, 200, 300]);
    pet.cursor_moved(500);
    assert_eq!(pet.file(), Some("jump"));
}

#[test]
fn another_theme_ends_the_reaction() {
    let mut pet = reactions(0.9);
    click(&mut pet, Side::Left, &[0, 100, 200, 300]);
    pet.set_rules(ReactionRules::default(), 400);
    assert_eq!((pet.file(), pet.next_wake()), (None, None));
    click(&mut pet, Side::Left, &[500, 600, 700, 800]);
    pet.drag(None, 900);
    pet.tick(100_000);
    assert_eq!(pet.file(), None, "this theme has no reactions");
}

/// Turns around the pet in steps of 30 degrees, `every` milliseconds each.
fn turn(spin: &mut Spin, from: i32, steps: i32, every: u64, start: u64) -> Vec<u64> {
    let direction = steps.signum();
    (0..steps.abs())
        .filter_map(|n| {
            let (sin, cos) = f64::from((from + n * direction) * 30)
                .to_radians()
                .sin_cos();
            let at = start + n as u64 * every;
            spin.moved([100.0 * cos, 100.0 * sin], at).then_some(at)
        })
        .collect()
}

#[test]
fn dizzy_after_two_turns() {
    for direction in [1, -1] {
        let mut spin = Spin::default();
        assert_eq!(turn(&mut spin, 0, 24 * direction, 50, 0), [0_u64; 0]);
        assert_eq!(turn(&mut spin, 0, 2 * direction, 50, 1_200), [1_200]);
        // Not again for 12 seconds.
        assert_eq!(turn(&mut spin, 0, 200 * direction, 50, 1_300), [0_u64; 0]);
        assert_eq!(turn(&mut spin, 0, 26 * direction, 50, 20_000).len(), 1);
    }
}

#[test]
fn back_and_forth_is_not_a_turn() {
    let mut spin = Spin::default();
    let mut at = 0;
    for _ in 0..20 {
        assert_eq!(turn(&mut spin, 0, 12, 20, at), [0_u64; 0]);
        assert_eq!(turn(&mut spin, 12, -12, 20, at + 240), [0_u64; 0]);
        at += 480;
    }
}

#[test]
fn a_pause_or_the_middle_starts_the_turn_over() {
    let mut spin = Spin::default();
    turn(&mut spin, 0, 20, 50, 0);
    assert_eq!(turn(&mut spin, 20, 6, 50, 2_000), [0_u64; 0], "a pause");
    turn(&mut spin, 0, 20, 50, 10_000);
    assert!(!spin.moved([3.0, 3.0], 11_010));
    assert_eq!(turn(&mut spin, 20, 6, 50, 11_050), [0_u64; 0], "too close");
}

#[test]
fn dizzy_only_when_idle_and_for_a_while() {
    let mut rules = Rules::default();
    let mut machine = Machine::new(rules.clone(), 0);
    assert_eq!(machine.on_dizzy(10), None, "the theme has no such drawing");

    rules.auto_return.insert(State::Dizzy, 4_000);
    machine.set_rules(rules, 20);
    assert_eq!(machine.on_dizzy(100), Some(State::Dizzy.into()));
    assert_eq!(machine.tick(4_100), Some(State::Idle.into()));

    let prompt = Event::new("claude-code", "a", "UserPromptSubmit", State::Thinking);
    machine.on_dizzy(5_000);
    let shown = machine.on_event(prompt, 5_100);
    assert_eq!(shown, Some(State::Thinking.into()), "work comes first");
    assert_eq!(machine.on_dizzy(7_000), None);
}

#[test]
fn no_idle_drawing_while_walking() {
    let mut pet = reactions(0.0);
    pet.hold(true, 1_000);
    assert_eq!(pet.next_wake(), None);
    pet.tick(IDLE_AFTER + 5_000);
    assert_eq!(pet.file(), None);
    // A walk is not the owner's doing, so the wait went on: with a walk every few seconds, one
    // that started over would never end.
    pet.hold(false, IDLE_AFTER + 6_000);
    pet.tick(IDLE_AFTER + 6_000);
    let shown = pet.file().map(str::to_owned);
    assert!(shown.is_some());
    // And one is enough for as long as the cursor stays still.
    pet.hold(true, IDLE_AFTER + 60_000);
    pet.hold(false, IDLE_AFTER + 70_000);
    assert_eq!(pet.next_wake(), None);
    pet.cursor_moved(IDLE_AFTER + 80_000);
    assert_eq!(pet.next_wake(), Some(2 * IDLE_AFTER + 80_000));
}

#[test]
fn a_preview_plays_over_any_state() {
    let mut pet = reactions(0.0);
    pet.state_changed(State::Working, 1_000);
    pet.preview("happy".into(), 3_000, 2_000);
    assert_eq!(pet.file(), Some("happy"));
    assert_eq!(pet.next_wake(), Some(5_000));
    pet.tick(5_000);
    assert_eq!(pet.file(), None);
    // What the pet has to say comes first, and a sleeping pet is left alone.
    pet.preview("happy".into(), 3_000, 6_000);
    pet.state_changed(State::Notification, 6_500);
    assert_eq!(pet.file(), None);
    pet.set_do_not_disturb(true, 7_000);
    pet.preview("happy".into(), 3_000, 8_000);
    assert_eq!(pet.file(), None);
}

/// Nothing else plays on its own, so only activities are seen.
fn busy_pet(random: f64) -> Reactions {
    let rules = ReactionRules {
        idle: Vec::new(),
        activities: one("dance", 4_000).into_iter().collect(),
        ..rules()
    };
    let mut pet = Reactions::new(rules, 0, move || random);
    pet.set_pace(Some(Pace::Medium), 0);
    pet
}

#[test]
fn an_activity_plays_now_and_then_while_idle() {
    let mut pet = busy_pet(0.5);
    assert_eq!(pet.next_wake(), Some(25_000));
    pet.tick(25_000);
    assert_eq!(pet.file(), Some("dance"));
    // The cursor does not end it.
    pet.cursor_moved(26_000);
    assert_eq!(pet.file(), Some("dance"));
    pet.tick(29_000);
    assert_eq!(pet.file(), None);
    assert_eq!(pet.next_wake(), Some(29_000 + 80_000));
}

#[test]
fn activities_last_between_two_and_eight_seconds() {
    for (length, shown) in [(300_000, 8_000), (500, 2_000)] {
        let mut pet = busy_pet(0.5);
        let rules = ReactionRules {
            idle: Vec::new(),
            activities: one("dance", length).into_iter().collect(),
            ..rules()
        };
        pet.set_rules(rules, 0);
        pet.tick(25_000);
        assert_eq!(pet.next_wake(), Some(25_000 + shown));
    }
}

#[test]
fn an_activity_waits_for_what_is_in_its_way() {
    let mut pet = busy_pet(0.5);
    pet.hold_activities(true, 1_000);
    assert_eq!(pet.next_wake(), None);
    pet.hold_activities(false, 60_000);
    assert_eq!(pet.next_wake(), Some(64_000));
    // Work starts the wait over.
    pet.state_changed(State::Working, 61_000);
    assert_eq!(pet.next_wake(), None);
    pet.state_changed(State::Idle, 70_000);
    assert_eq!(pet.next_wake(), Some(95_000));
}

#[test]
fn activities_come_back_after_a_drag_and_end_when_turned_off() {
    let mut pet = busy_pet(0.5);
    pet.tick(25_000);
    pet.drag(None, 26_000);
    assert_eq!(pet.file(), Some("drag"));
    pet.drag_end(27_000);
    assert_eq!(pet.next_wake(), Some(29_000 + 80_000));
    pet.tick(109_000);
    assert_eq!(pet.file(), Some("dance"));
    pet.set_pace(None, 109_500);
    assert_eq!(pet.file(), None);
    assert_eq!(pet.next_wake(), None);
}

#[test]
fn a_surprise_comes_first_and_then_rests() {
    let mut pet = reactions(0.4);
    let drawing = Reaction {
        files: vec!["surprise".into()],
        duration: 1_000,
    };
    let after = pet.rules().idle_after;
    pet.set_surprises(vec![Surprise {
        drawing,
        chance: 0.5,
        rest: 10 * after,
    }]);
    pet.tick(after);
    assert_eq!(pet.file(), Some("surprise"));
    // The cursor moves: idle again, while the surprise rests.
    let again = after + 2_000;
    pet.cursor_moved(again);
    pet.tick(again + after);
    assert_eq!(pet.file(), Some("look"));
    let later = 12 * after;
    pet.cursor_moved(later);
    pet.tick(later + after);
    assert_eq!(pet.file(), Some("surprise"));
}

#[test]
fn a_surprise_is_not_certain() {
    let mut pet = reactions(0.6);
    pet.set_surprises(vec![Surprise {
        drawing: Reaction {
            files: vec!["surprise".into()],
            duration: 1_000,
        },
        chance: 0.5,
        rest: 0,
    }]);
    pet.tick(pet.rules().idle_after);
    assert_ne!(pet.file(), Some("surprise"));
}
