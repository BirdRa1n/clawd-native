//! Mini mode: the pet hides at the side of a display. Follows `src/mini.js`, the mini states of
//! `src/state.js` and the hover of `src/tick.js` in clawd-on-desk.

use clawd_core::{Edge, Mini, MiniRules, MiniState, Peek, PeekMove, Screen, State};

const W: f64 = 200.0;
const SIZE: [f64; 2] = [W, W];

/// 1440 by 900, with the menu bar and the Dock taken away.
fn laptop() -> Screen {
    Screen {
        bounds: [0.0, 0.0, 1440.0, 900.0],
        work: [0.0, 25.0, 1440.0, 800.0],
    }
}

/// To the right of the laptop.
fn monitor() -> Screen {
    Screen {
        bounds: [1440.0, 0.0, 1920.0, 1080.0],
        work: [1440.0, 25.0, 1920.0, 1055.0],
    }
}

fn rules() -> MiniRules {
    MiniRules {
        offset_ratio: 0.486,
        peek: Peek {
            offset_ratio: None,
            delay_ms: 0.0,
            duration_ms: 200.0,
        },
        sleep_peek: Peek {
            offset_ratio: Some(0.25),
            delay_ms: 300.0,
            duration_ms: 400.0,
        },
        has_working: true,
        has_sleep_peek: true,
        enter_ms: 1000,
        enter_sleep_ms: 1500,
    }
}

/// What it shows for this state of the machine.
fn shows(mini: &mut Mini, machine: State, dnd: bool, now: u64) -> MiniState {
    mini.set_machine(machine);
    mini.set_dnd(dnd);
    mini.shown(now).expect("a mini drawing")
}

fn window(x: f64, y: f64) -> [f64; 4] {
    [x, y, W, W]
}

fn close(a: [f64; 2], b: [f64; 2]) {
    assert!(
        (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9,
        "{a:?} instead of {b:?}"
    );
}

/// Mini mode at rest on the right edge of the laptop, from (900, 300).
fn resting() -> Mini {
    let mut mini = Mini::new(rules());
    // A quarter over the edge is 1440 - 200 + 50 = 1290; 30 points short of it still counts.
    let entry = mini.drop_at(window(1259.0, 300.0), &[laptop()]);
    assert!(entry.is_none(), "too far from the place");
    let entry = mini
        .drop_at(window(1265.0, 300.0), &[laptop()])
        .expect("enters");
    close(entry.rest, [1440.0 - 103.0, 300.0]);
    mini.arrived(0);
    mini.tick(1000);
    mini
}

#[test]
fn drops_near_the_edge_enter() {
    let mut mini = Mini::new(rules());
    assert!(mini.drop_at(window(600.0, 300.0), &[laptop()]).is_none());
    assert!(!mini.is_on());

    let entry = mini
        .drop_at(window(-35.0, 300.0), &[laptop()])
        .expect("left edge");
    assert_eq!(mini.edge(), Edge::Left);
    // 48.6% of the window outside, rounded as the original does.
    close(entry.rest, [-97.0, 300.0]);
    assert_eq!(entry.slide_ms, 100.0);
    assert_eq!(mini.shown(0), None, "the drawing stays while it slides");
    mini.arrived(5_000);
    assert_eq!(
        shows(&mut mini, State::Idle, false, 5_000),
        MiniState::Enter
    );
    assert_eq!(
        shows(&mut mini, State::Idle, true, 5_000),
        MiniState::EnterSleep
    );
    assert!(mini.tick(5_999).is_none());
    mini.tick(6_000);
    assert_eq!(shows(&mut mini, State::Idle, false, 6_000), MiniState::Idle);
    assert!(mini.is_resting());

    // Out of the work area vertically: kept inside.
    let mut mini = Mini::new(rules());
    let entry = mini
        .drop_at(window(1265.0, 700.0), &[laptop()])
        .expect("enters");
    close(entry.rest, [1337.0, 625.0]);
}

#[test]
fn the_menu_walks_then_jumps() {
    let mut mini = Mini::new(rules());
    let screens = [laptop()];
    let walk = mini.walk_from(window(900.0, 300.0), &screens);
    assert_eq!(mini.edge(), Edge::Right, "the nearer side");
    // A quarter of the window over the edge, at 120 points per second.
    close(walk.walk_to, [1290.0, 300.0]);
    assert_eq!(walk.walk_ms, 390.0 / 0.12);
    // Off the screen, then back at its place.
    close(walk.jump_to, [1439.0, 300.0]);
    close(walk.rest, [1337.0, 300.0]);
    assert_eq!(
        shows(&mut mini, State::Working, false, 0),
        MiniState::Crabwalk
    );

    // Toward a neighbour, it stops at the seam and lands in place.
    let mut mini = Mini::new(rules());
    let walk = mini.walk_from(window(900.0, 300.0), &[laptop(), monitor()]);
    close(walk.walk_to, [1240.0, 300.0]);
    close(walk.jump_to, walk.rest);
}

#[test]
fn peeks_and_hides_again() {
    let mut mini = resting();
    let at_rest = [1337.0, 300.0];
    // No delay: out at once, by 25 points.
    let out = mini.hover(true, 2_000).expect("peeks");
    assert_eq!(
        out,
        PeekMove {
            to: [1312.0, 300.0],
            ms: 200.0
        }
    );
    assert_eq!(shows(&mut mini, State::Idle, false, 2_000), MiniState::Peek);
    assert!(mini.hover(true, 2_100).is_none(), "once");
    let back = mini.hover(false, 2_500).expect("hides");
    close(back.to, at_rest);
    assert_eq!(shows(&mut mini, State::Idle, false, 2_500), MiniState::Idle);

    // Asleep: its own motion, after its delay, and only if still hovered. The drawing changes at once.
    mini.set_dnd(true);
    assert!(mini.hover(true, 3_000).is_none(), "waits");
    assert_eq!(mini.shown(3_000), Some(MiniState::SleepPeek));
    assert!(mini.tick(3_299).is_none());
    assert!(mini.hover(false, 3_100).is_none(), "never went out");
    assert_eq!(mini.shown(3_100), Some(MiniState::Sleep));
    assert!(mini.tick(3_400).is_none(), "the cursor left before");
    mini.hover(true, 4_000);
    let out = mini.tick(4_300).expect("peeks");
    assert_eq!(
        out,
        PeekMove {
            to: [1287.0, 300.0],
            ms: 400.0
        }
    );
    assert_eq!(mini.shown(4_300), Some(MiniState::SleepPeek));
    // Waking up hides it again.
    let back = mini.set_dnd(false).expect("hides");
    close(back.to, at_rest);
}

#[test]
fn no_peeking_while_busy_or_moving() {
    let mut mini = Mini::new(rules());
    mini.drop_at(window(1265.0, 300.0), &[laptop()]);
    assert!(mini.hover(true, 10).is_none(), "still entering");
    mini.arrived(20);
    assert!(mini.hover(true, 30).is_none(), "still entering");
    mini.tick(1020);
    let mut busy = mini.clone();
    busy.set_machine(State::Notification);
    assert!(busy.hover(true, 1100).is_none(), "alerts do not peek");
    mini.set_machine(State::Working);
    assert!(mini.hover(true, 1100).is_none(), "working does not peek");
    mini.set_machine(State::Idle);
    assert!(mini.hover(true, 1200).is_some(), "now it does");
}

#[test]
fn alerts_come_out() {
    let mut mini = resting();
    assert_eq!(
        shows(&mut mini, State::Notification, false, 0),
        MiniState::Alert
    );
    assert_eq!(
        shows(&mut mini, State::Attention, false, 0),
        MiniState::Happy
    );
    assert_eq!(
        shows(&mut mini, State::Juggling, false, 0),
        MiniState::Working
    );
    assert_eq!(
        shows(&mut mini, State::Executing, false, 0),
        MiniState::Working
    );
    // Without its own drawing, work stays hidden.
    let mut plain = rules();
    plain.has_working = false;
    let mut mini = Mini::new(plain);
    mini.drop_at(window(1265.0, 300.0), &[laptop()]);
    mini.arrived(0);
    mini.tick(1000);
    assert_eq!(shows(&mut mini, State::Working, false, 0), MiniState::Idle);
    // Errors, sleep and the rest are not shown in mini mode.
    for state in [State::Error, State::Sleeping, State::Dizzy, State::Carrying] {
        assert_eq!(
            shows(&mut mini, state, false, 0),
            MiniState::Idle,
            "{state:?}"
        );
    }
    // Do Not Disturb sleeps even through an alert.
    assert_eq!(
        shows(&mut mini, State::Notification, true, 0),
        MiniState::Sleep
    );
}

#[test]
fn leaving_returns_to_the_place_before() {
    let mut mini = Mini::new(rules());
    let screens = [laptop()];
    mini.walk_from(window(900.0, 300.0), &screens);
    mini.arrived(0);
    mini.tick(1000);
    let to = mini.leave(&screens, |at| at);
    close(to, [900.0, 300.0]);
    assert!(mini.is_on(), "until it lands");
    assert_eq!(shows(&mut mini, State::Idle, false, 0), MiniState::Idle);
    assert!(mini.hover(true, 10).is_none(), "no peeking on the way");
    mini.left();
    assert!(!mini.is_on());
    assert_eq!(mini.shown(0), None);

    // A place at the edge would enter again: 100 points away from it.
    let mut mini = Mini::new(rules());
    mini.drop_at(window(1270.0, 300.0), &screens);
    mini.arrived(0);
    let to = mini.leave(&screens, |at| at);
    close(to, [1440.0 - 200.0 + 50.0 - 100.0, 300.0]);
    let mut mini = Mini::new(rules());
    mini.drop_at(window(-40.0, 300.0), &screens);
    mini.arrived(0);
    let to = mini.leave(&screens, |at| at);
    close(to, [-50.0 + 30.0 + 100.0, 300.0]);
    // The caller keeps the body on a display first.
    let mut mini = Mini::new(rules());
    mini.drop_at(window(1270.0, 300.0), &screens);
    mini.arrived(0);
    let to = mini.leave(&screens, |[x, y]| [x - 500.0, y]);
    close(to, [770.0, 300.0]);
}

#[test]
fn restored_on_another_display() {
    let mini = resting();
    let saved = mini.saved().expect("on");
    // The laptop alone, and then a monitor that is now the only display.
    let restored = Mini::restore(rules(), saved, SIZE, &[laptop()]);
    close(restored.0.saved().unwrap().before, [1265.0, 300.0]);
    close(restored.1, [1337.0, 300.0]);
    let elsewhere = Screen {
        bounds: [-1920.0, 0.0, 1920.0, 1080.0],
        work: [-1920.0, 0.0, 1920.0, 1080.0],
    };
    let (mini, at) = Mini::restore(rules(), saved, SIZE, &[elsewhere]);
    close(at, [-1920.0 + 1920.0 - 103.0, 300.0]);
    assert!(mini.is_resting());
    assert_eq!(mini.edge(), Edge::Right);
    // A place far below gets back into the work area.
    let mut low = saved;
    low.y = 5_000.0;
    let (_, at) = Mini::restore(rules(), low, SIZE, &[laptop()]);
    close(at, [1337.0, 625.0]);
}

#[test]
fn display_changes_keep_it_at_an_edge() {
    let mut mini = resting();
    mini.hover(true, 2_000);
    let small = Screen {
        bounds: [0.0, 0.0, 1024.0, 768.0],
        work: [0.0, 25.0, 1024.0, 700.0],
    };
    close(
        mini.display_changed(SIZE, &[small]),
        [1024.0 - 103.0, 300.0],
    );
    assert_eq!(mini.shown(2_000), Some(MiniState::Idle), "peek ended");
}

#[test]
fn seam_is_clipped() {
    // On the right edge of the laptop, next to the monitor.
    let mut mini = Mini::new(rules());
    let screens = [laptop(), monitor()];
    mini.drop_at(window(1265.0, 300.0), &screens);
    assert_eq!(mini.seam(), Some(1440.0));
    // At the outer edge there is nothing to clip.
    let mut mini = Mini::new(rules());
    mini.drop_at(window(-35.0, 300.0), &screens);
    assert_eq!(mini.seam(), None);
    // A neighbour above or below the pet does not count.
    let high = Screen {
        bounds: [1440.0, -2000.0, 1000.0, 1000.0],
        work: [1440.0, -2000.0, 1000.0, 1000.0],
    };
    let mut mini = Mini::new(rules());
    mini.drop_at(window(1265.0, 300.0), &[laptop(), high]);
    assert_eq!(mini.seam(), None);
    // The part of the window that stays visible.
    assert_eq!(
        Mini::visible_part([1337.0, 300.0], W, Edge::Right, 1440.0),
        103.0 / W
    );
    assert_eq!(
        Mini::visible_part([-97.0, 300.0], W, Edge::Left, 0.0),
        103.0 / W
    );
}
