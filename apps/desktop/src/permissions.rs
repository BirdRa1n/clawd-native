//! The permission requests waiting for the owner, one bubble each.

use clawd_core::permission::suggestion_label;
use clawd_core::permission::{Choice, Request, Route, claude_answer, detail, mcp_label, summary};
use objc2::MainThreadMarker;
use platform::Rect;
use platform::macos::{Bubble, BubbleChoice, BubbleText};
use server::{Asked, Reply};

const GAP: f64 = 8.0;

struct Waiting {
    id: u64,
    request: Request,
    /// `None` once answered.
    reply: Option<Reply>,
    bubble: Bubble,
}

/// Oldest first.
#[derive(Default)]
pub struct Permissions {
    waiting: Vec<Waiting>,
}

impl Permissions {
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    /// Shows a bubble for the request, or answers it at once when the rules say so.
    /// `on_choice` gets the request's id and the owner's choice.
    pub fn ask(
        &mut self,
        mtm: MainThreadMarker,
        Asked { id, request, reply }: Asked,
        asleep: bool,
        portuguese: bool,
        on_choice: impl Fn(u64, BubbleChoice) + 'static,
    ) -> Route {
        let route = clawd_core::permission::route(&request, asleep, true);
        match route {
            Route::Leave => reply.leave(),
            Route::Allow => answer(reply, &Choice::Allow),
            Route::Ask => {
                let bubble = Bubble::new(mtm, &text(&request, portuguese), move |choice| {
                    on_choice(id, choice)
                });
                self.waiting.push(Waiting {
                    id,
                    request,
                    reply: Some(reply),
                    bubble,
                });
            }
        }
        route
    }

    /// Sends the owner's choice and closes the bubble. Returns whether it was waiting.
    pub fn choose(&mut self, id: u64, choice: BubbleChoice) -> bool {
        let Some(at) = self.waiting.iter().position(|waiting| waiting.id == id) else {
            return false;
        };
        let mut waiting = self.waiting.remove(at);
        let choice = match choice {
            BubbleChoice::Allow => Choice::Allow,
            BubbleChoice::Deny => Choice::Deny,
            BubbleChoice::Suggestion(index) => match waiting.request.suggestions.get(index) {
                Some(suggestion) => Choice::Suggestion(suggestion.clone()),
                // Cannot happen; if it does, the terminal asks.
                None => {
                    if let Some(reply) = waiting.reply.take() {
                        reply.leave();
                    }
                    return true;
                }
            },
        };
        if let Some(reply) = waiting.reply.take() {
            answer(reply, &choice);
        }
        waiting.bubble.close();
        true
    }

    /// The agent stopped waiting: the bubble goes away. Returns whether it was there.
    pub fn withdraw(&mut self, id: u64) -> bool {
        let before = self.waiting.len();
        self.waiting.retain(|waiting| waiting.id != id);
        before != self.waiting.len()
    }

    /// Every request goes back to the terminal, unanswered.
    pub fn leave_all(&mut self) {
        for mut waiting in self.waiting.drain(..) {
            if let Some(reply) = waiting.reply.take() {
                reply.leave();
            }
        }
    }

    /// Puts the bubbles beside the pet.
    pub fn place(&self, pet: Rect, work: Rect, on_top: bool) {
        let sizes: Vec<[f64; 2]> = self.waiting.iter().map(|w| w.bubble.size()).collect();
        for (waiting, frame) in self.waiting.iter().zip(stack(pet, work, &sizes)) {
            waiting.bubble.set_on_top(on_top);
            waiting.bubble.show(frame);
        }
    }

    pub fn set_hidden(&self, hidden: bool) {
        if hidden {
            self.waiting
                .iter()
                .for_each(|waiting| waiting.bubble.close());
        }
    }
}

/// An answer the rules cannot make is no answer.
fn answer(reply: Reply, choice: &Choice) {
    match claude_answer(choice) {
        Some(body) => reply.answer(body),
        None => reply.leave(),
    }
}

fn text(request: &Request, portuguese: bool) -> BubbleText {
    let pick = |english: &str, other: &str| if portuguese { other } else { english }.to_string();
    BubbleText {
        caption: pick("Permission Request", "Pedido de permissão"),
        title: mcp_label(&request.tool).unwrap_or_else(|| request.tool.clone()),
        summary: summary(&request.tool, &request.input),
        detail: detail(&request.tool, &request.input),
        allow: pick("Allow", "Permitir"),
        deny: pick("Deny", "Negar"),
        suggestions: (request.suggestions.iter())
            .map(|suggestion| suggestion_label(suggestion, portuguese))
            .collect(),
    }
}

/// Where each bubble goes, oldest first: centred over the pet, the newest nearest to it, inside
/// the work area. Without room above, they go below.
pub fn stack(pet: Rect, work: Rect, sizes: &[[f64; 2]]) -> Vec<Rect> {
    let total: f64 = sizes.iter().map(|[_, h]| h + GAP).sum();
    let room_above = pet.y - work.y;
    let above = room_above >= total || room_above >= work.y + work.h - (pet.y + pet.h);
    let centre = pet.x + pet.w / 2.0;
    let mut edge = if above { pet.y } else { pet.y + pet.h };
    let mut frames = Vec::with_capacity(sizes.len());
    // The newest is the last; it is placed first, nearest to the pet.
    for &[w, h] in sizes.iter().rev() {
        let x = (centre - w / 2.0).clamp(work.x, (work.x + work.w - w).max(work.x));
        let y = if above { edge - GAP - h } else { edge + GAP };
        edge = if above { y } else { y + h };
        frames.push(Rect {
            x,
            y: y.max(work.y),
            w,
            h,
        });
    }
    frames.reverse();
    frames
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Rect = Rect {
        x: 0.0,
        y: 25.0,
        w: 1440.0,
        h: 800.0,
    };

    #[test]
    fn stacks_above_the_pet_newest_nearest() {
        let pet = Rect {
            x: 600.0,
            y: 500.0,
            w: 200.0,
            h: 200.0,
        };
        let frames = stack(pet, WORK, &[[340.0, 100.0], [340.0, 120.0]]);
        // Centred over the pet.
        assert_eq!(frames[1].x, 530.0);
        // The newest right above the pet, the older above it.
        assert_eq!(frames[1].y, 500.0 - 8.0 - 120.0);
        assert_eq!(frames[0].y, frames[1].y - 8.0 - 100.0);
    }

    #[test]
    fn stays_inside_the_work_area() {
        let at_the_edge = Rect {
            x: 1380.0,
            y: 500.0,
            w: 100.0,
            h: 100.0,
        };
        let frames = stack(at_the_edge, WORK, &[[340.0, 100.0]]);
        assert_eq!(frames[0].x, 1440.0 - 340.0);
        // Near the top, they go below.
        let high = Rect {
            x: 600.0,
            y: 40.0,
            w: 200.0,
            h: 200.0,
        };
        let frames = stack(high, WORK, &[[340.0, 100.0]]);
        assert_eq!(frames[0].y, 240.0 + 8.0);
    }
}
