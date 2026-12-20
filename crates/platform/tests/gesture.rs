use platform::{Gesture, PetInput};

#[test]
fn small_movement_is_a_click() {
    let mut gesture = Gesture::default();
    gesture.press([10.0, 10.0]);
    assert_eq!(gesture.moved([12.0, 12.0]), []);
    assert_eq!(gesture.release(0.0), Some(PetInput::Click));
}

#[test]
fn second_click_within_the_window_is_double() {
    let mut gesture = Gesture::default();
    let mut click = |at| {
        gesture.press([0.0, 0.0]);
        gesture.release(at)
    };
    assert_eq!(click(1.0), Some(PetInput::Click));
    assert_eq!(click(1.3), Some(PetInput::DoubleClick));
    // The pair is spent: a third one starts over.
    assert_eq!(click(1.5), Some(PetInput::Click));
    assert_eq!(click(2.0), Some(PetInput::Click));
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
    assert_eq!(gesture.release(0.0), Some(PetInput::DragEnd));
}

#[test]
fn events_without_a_press_are_ignored() {
    let mut gesture = Gesture::default();
    assert_eq!(gesture.moved([50.0, 50.0]), []);
    assert_eq!(gesture.release(0.0), None);
}
