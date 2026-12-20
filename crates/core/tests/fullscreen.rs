//! Hiding the pet while a fullscreen app is in front.

use clawd_core::FullscreenHide;
use std::cell::Cell;

/// A probe that counts its calls.
fn probe(answer: bool, calls: &Cell<u32>) -> impl FnOnce() -> bool + '_ {
    move || {
        calls.set(calls.get() + 1);
        answer
    }
}

#[test]
fn the_probe_is_not_called_while_off() {
    let calls = Cell::new(0);
    let mut hide = FullscreenHide::new(false, true);
    assert!(!hide.watches());
    assert_eq!(hide.space_changed(probe(true, &calls)), None);
    assert_eq!(calls.get(), 0);
    assert!(!hide.is_hidden());
}

#[test]
fn hides_in_fullscreen_and_comes_back() {
    let calls = Cell::new(0);
    let mut hide = FullscreenHide::new(true, true);
    assert_eq!(hide.space_changed(probe(true, &calls)), Some(true));
    assert!(hide.is_hidden());
    // Another fullscreen app: nothing to change.
    assert_eq!(hide.space_changed(probe(true, &calls)), None);
    assert_eq!(hide.space_changed(probe(false, &calls)), Some(false));
    assert!(!hide.is_hidden());
    assert_eq!(calls.get(), 3);
}

#[test]
fn not_on_top_hides_too() {
    // As the original: a pet below other windows stays out of fullscreen apps either way.
    let calls = Cell::new(0);
    let mut hide = FullscreenHide::new(false, false);
    assert!(hide.watches());
    assert_eq!(hide.space_changed(probe(true, &calls)), Some(true));
}

#[test]
fn a_change_of_options_looks_again() {
    let calls = Cell::new(0);
    let mut hide = FullscreenHide::new(false, true);
    // Turned on from the menu while a fullscreen app is in front.
    assert_eq!(
        hide.set_options(true, true, probe(true, &calls)),
        Some(true)
    );
    // Back on top, still hiding: nothing changes.
    assert_eq!(hide.set_options(true, true, probe(true, &calls)), None);
    assert_eq!(calls.get(), 2);
    // Turned off: back at once, without asking.
    assert_eq!(
        hide.set_options(false, true, probe(true, &calls)),
        Some(false)
    );
    assert_eq!(calls.get(), 2);
    assert!(!hide.is_hidden());
}
