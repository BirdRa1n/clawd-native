use platform::{Gesture, PetInput};

#[test]
fn small_movement_is_a_click() {
    let mut gesture = Gesture::default();
    gesture.press([10.0, 10.0]);
    assert_eq!(gesture.moved([12.0, 12.0]), []);
    assert_eq!(gesture.release(), Some(PetInput::Click([10.0, 10.0])));
}

#[test]
fn drag_starts_after_the_threshold_and_is_not_a_click() {
    let mut gesture = Gesture::default();
    gesture.press([10.0, 10.0]);
    assert_eq!(gesture.moved([13.0, 10.0]), []);
    let started = [PetInput::DragStart, PetInput::DragMove([4.0, 0.0])];
    assert_eq!(gesture.moved([14.0, 10.0]), started);
    // Coming back stays a drag.
    assert_eq!(
        gesture.moved([10.0, 10.0]),
        [PetInput::DragMove([0.0, 0.0])]
    );
    // Letting go of the button may throw the pet.
    assert_eq!(gesture.release(), Some(PetInput::DragEnd { let_go: true }));
}

#[test]
fn events_without_a_press_are_ignored() {
    let mut gesture = Gesture::default();
    assert_eq!(gesture.moved([50.0, 50.0]), []);
    assert_eq!(gesture.release(), None);
}

/// An open menu swallows the release of the button.
#[test]
fn a_menu_ends_the_drag() {
    let mut gesture = Gesture::default();
    gesture.press([0.0, 0.0]);
    gesture.moved([9.0, 0.0]);
    assert_eq!(gesture.cancel(), Some(PetInput::DragEnd { let_go: false }));
    assert_eq!(gesture.moved([20.0, 0.0]), []);
    gesture.press([0.0, 0.0]);
    assert_eq!(gesture.cancel(), None);
    assert_eq!(gesture.release(), None, "not a click either");
}

/// A dialog or the lock screen can take the release of the button.
#[test]
fn a_lost_release_still_ends_the_drag() {
    let mut gesture = Gesture::default();
    assert_eq!(gesture.press([0.0, 0.0]), None);
    gesture.moved([9.0, 0.0]);
    assert_eq!(
        gesture.press([9.0, 0.0]),
        Some(PetInput::DragEnd { let_go: false })
    );
    assert_eq!(gesture.release(), Some(PetInput::Click([9.0, 0.0])));
    gesture.press([0.0, 0.0]);
    assert_eq!(gesture.press([5.0, 0.0]), None, "there was no drag");
}
