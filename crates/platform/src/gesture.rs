//! Turns mouse presses into clicks and drags.

/// Points the cursor may wander before a press becomes a drag.
const DRAG_THRESHOLD: f64 = 3.0;
const DOUBLE_CLICK_SECONDS: f64 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PetInput {
    /// Sent at once; a second click in time follows as `DoubleClick`.
    Click,
    DoubleClick,
    RightClick,
    DragStart,
    /// Travel since the press, in points.
    DragMove([f64; 2]),
    DragEnd,
}

#[derive(Debug, Default)]
pub struct Gesture {
    pressed_at: Option<[f64; 2]>,
    dragging: bool,
    last_click: Option<f64>,
}

impl Gesture {
    pub fn press(&mut self, cursor: [f64; 2]) {
        self.pressed_at = Some(cursor);
        self.dragging = false;
    }

    pub fn moved(&mut self, cursor: [f64; 2]) -> Vec<PetInput> {
        let Some(start) = self.pressed_at else {
            return Vec::new();
        };
        let travel = [cursor[0] - start[0], cursor[1] - start[1]];
        if self.dragging {
            return vec![PetInput::DragMove(travel)];
        }
        if travel.iter().all(|side| side.abs() <= DRAG_THRESHOLD) {
            return Vec::new();
        }
        self.dragging = true;
        self.last_click = None;
        vec![PetInput::DragStart, PetInput::DragMove(travel)]
    }

    /// `now` in seconds, from any steady clock.
    pub fn release(&mut self, now: f64) -> Option<PetInput> {
        self.pressed_at.take()?;
        if std::mem::take(&mut self.dragging) {
            return Some(PetInput::DragEnd);
        }
        if self
            .last_click
            .take()
            .is_some_and(|last| now - last <= DOUBLE_CLICK_SECONDS)
        {
            return Some(PetInput::DoubleClick);
        }
        self.last_click = Some(now);
        Some(PetInput::Click)
    }
}
