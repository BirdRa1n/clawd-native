//! Turns mouse presses into clicks and drags.

/// Points the cursor may wander before a press becomes a drag.
const DRAG_THRESHOLD: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PetInput {
    /// Where on the display.
    Click([f64; 2]),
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
}

impl Gesture {
    /// Reports the end of a drag whose release got lost.
    pub fn press(&mut self, cursor: [f64; 2]) -> Option<PetInput> {
        let lost = self.cancel();
        self.pressed_at = Some(cursor);
        lost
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
        vec![PetInput::DragStart, PetInput::DragMove(travel)]
    }

    pub fn release(&mut self) -> Option<PetInput> {
        let start = self.pressed_at.take()?;
        Some(if std::mem::take(&mut self.dragging) {
            PetInput::DragEnd
        } else {
            PetInput::Click(start)
        })
    }

    /// Something else took the mouse. Ends a drag, and the press is not a click.
    pub fn cancel(&mut self) -> Option<PetInput> {
        self.release().filter(|input| *input == PetInput::DragEnd)
    }
}
