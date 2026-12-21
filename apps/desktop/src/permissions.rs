//! The permission requests waiting for the owner, one bubble each.

use clawd_core::permission::{
    Choice, Kind, Question, Request, Route, claude_answer, detail, mcp_label, questions,
    suggestion_label, summary,
};
use objc2::MainThreadMarker;
use platform::Rect;
use platform::macos::{
    Bubble, BubbleChoice, BubbleText, Form, FormAction, FormButton, FormItem, FormNeeds, FormPage,
    FormResult,
};
use server::{Asked, Reply};

const GAP: f64 = 8.0;
const PLAN_HEIGHT: f64 = 220.0;
const FEEDBACK_HEIGHT: f64 = 90.0;

/// What a finished form's code means.
mod code {
    pub const TERMINAL: usize = 0;
    pub const ANSWER: usize = 1;
    pub const APPROVE: usize = 2;
    pub const FEEDBACK: usize = 3;
}

/// What the owner did in a bubble.
#[derive(Clone, Debug)]
pub enum Picked {
    Button(BubbleChoice),
    Form(FormResult),
}

/// A tool's bubble, or the pages of a question or a plan.
enum Shown {
    Bubble(Bubble),
    Form(Form),
}

impl Shown {
    fn size(&self) -> [f64; 2] {
        match self {
            Self::Bubble(bubble) => bubble.size(),
            Self::Form(form) => form.size(),
        }
    }

    fn show(&self, frame: Rect, on_top: bool) {
        match self {
            Self::Bubble(bubble) => {
                bubble.set_on_top(on_top);
                bubble.show(frame);
            }
            Self::Form(form) => {
                form.set_on_top(on_top);
                form.show(frame);
            }
        }
    }

    fn close(&self) {
        match self {
            Self::Bubble(bubble) => bubble.close(),
            Self::Form(form) => form.close(),
        }
    }
}

struct Waiting {
    id: u64,
    request: Request,
    /// `None` once answered.
    reply: Option<Reply>,
    bubble: Shown,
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
        on_choice: impl Fn(u64, Picked) + 'static,
    ) -> Route {
        let route = clawd_core::permission::route(&request, asleep, true);
        match route {
            Route::Leave => reply.leave(),
            Route::Allow => answer(reply, &request, &Choice::Allow),
            Route::Ask => {
                let pages = match Kind::of(&request.tool) {
                    Kind::Tool => None,
                    Kind::Question => questions(&request.input)
                        .ok()
                        .map(|asked| question_pages(&asked, portuguese)),
                    Kind::Plan => Some(plan_pages(&request, portuguese)),
                };
                let bubble = match pages {
                    Some(pages) => Shown::Form(Form::new(mtm, &pages, move |result| {
                        on_choice(id, Picked::Form(result))
                    })),
                    None => Shown::Bubble(Bubble::new(
                        mtm,
                        &text(&request, portuguese),
                        move |choice| on_choice(id, Picked::Button(choice)),
                    )),
                };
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
    pub fn choose(&mut self, id: u64, picked: Picked) -> bool {
        let Some(at) = self.waiting.iter().position(|waiting| waiting.id == id) else {
            return false;
        };
        let mut waiting = self.waiting.remove(at);
        waiting.bubble.close();
        let Some(reply) = waiting.reply.take() else {
            return true;
        };
        // Anything else, including what cannot happen, leaves it to the terminal.
        let choice = match picked {
            Picked::Button(BubbleChoice::Allow) => Some(Choice::Allow),
            Picked::Button(BubbleChoice::Deny) => Some(Choice::Deny),
            Picked::Button(BubbleChoice::Suggestion(index)) => (waiting.request.suggestions)
                .get(index)
                .map(|suggestion| Choice::Suggestion(suggestion.clone())),
            Picked::Form(result) => match result.code {
                code::ANSWER => Some(Choice::Answers(result.answers)),
                code::APPROVE => Some(Choice::Allow),
                code::FEEDBACK => Some(Choice::Feedback(result.text)),
                _ => None,
            },
        };
        match choice {
            Some(choice) => answer(reply, &waiting.request, &choice),
            None => reply.leave(),
        }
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
            waiting.bubble.show(frame, on_top);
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
fn answer(reply: Reply, request: &Request, choice: &Choice) {
    match claude_answer(request, choice) {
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

fn button(title: String, action: FormAction, needs: FormNeeds, default: bool) -> FormButton {
    FormButton {
        title,
        action,
        needs,
        default,
    }
}

/// One page per question, as the original asks them: one at a time, with Other, and the
/// terminal always a click away.
fn question_pages(asked: &[Question], portuguese: bool) -> Vec<FormPage> {
    let pick = |english: &str, other: &str| if portuguese { other } else { english }.to_string();
    let count = asked.len();
    let terminal = || {
        let title = pick("Go to Terminal", "Ir para o terminal");
        button(
            title,
            FormAction::Finish(code::TERMINAL),
            FormNeeds::Nothing,
            false,
        )
    };
    (asked.iter().enumerate())
        .map(|(at, question)| {
            let mut caption = pick("Needs Input", "Precisa de resposta");
            if count > 1 {
                caption = format!("{caption} · {} / {count}", at + 1);
            }
            let mut items = vec![FormItem::Caption(caption)];
            if !question.header.is_empty() {
                items.push(FormItem::Title(question.header.clone()));
            }
            items.push(FormItem::Text(question.question.clone()));
            items.push(FormItem::Caption(if question.multi {
                pick(
                    "Multi-select, choose at least one",
                    "Múltipla escolha, marque pelo menos uma",
                )
            } else {
                pick("Choose one option", "Escolha uma opção")
            }));
            items.push(FormItem::Options {
                multi: question.multi,
                options: (question.options.iter())
                    .map(|option| (option.label.clone(), option.description.clone()))
                    .collect(),
                other: Some((
                    pick("Other", "Outra"),
                    pick("Type your answer…", "Digite sua resposta…"),
                )),
            });
            let mut row = vec![terminal()];
            if at > 0 {
                let back = pick("Back", "Voltar");
                row.push(button(
                    back,
                    FormAction::Page(at - 1),
                    FormNeeds::Nothing,
                    false,
                ));
            }
            row.push(if at + 1 < count {
                let next = pick("Next", "Avançar");
                button(next, FormAction::Page(at + 1), FormNeeds::Answer, true)
            } else {
                let submit = pick("Submit Answer", "Enviar resposta");
                button(
                    submit,
                    FormAction::Finish(code::ANSWER),
                    FormNeeds::Answer,
                    true,
                )
            });
            items.push(FormItem::Buttons(row));
            FormPage { items }
        })
        .collect()
}

/// The plan with Approve, and a second page to say what should change.
fn plan_pages(request: &Request, portuguese: bool) -> Vec<FormPage> {
    let pick = |english: &str, other: &str| if portuguese { other } else { english }.to_string();
    let caption = pick("Plan Review", "Revisão do plano");
    let terminal = pick("Go to Terminal", "Ir para o terminal");
    let review = FormPage {
        items: vec![
            FormItem::Caption(caption.clone()),
            FormItem::Scroll {
                text: detail(&request.tool, &request.input),
                max_height: PLAN_HEIGHT,
                markdown: true,
            },
            FormItem::Buttons(vec![
                button(
                    terminal,
                    FormAction::Finish(code::TERMINAL),
                    FormNeeds::Nothing,
                    false,
                ),
                button(
                    pick("Approve", "Aprovar"),
                    FormAction::Finish(code::APPROVE),
                    FormNeeds::Nothing,
                    true,
                ),
            ]),
            FormItem::Buttons(vec![button(
                pick("Suggest changes", "Sugerir mudanças"),
                FormAction::Page(1),
                FormNeeds::Nothing,
                false,
            )]),
        ],
    };
    let feedback = FormPage {
        items: vec![
            FormItem::Caption(caption),
            FormItem::Title(pick("Suggest changes", "Sugerir mudanças")),
            FormItem::Field {
                placeholder: pick("What should be changed?", "O que deveria mudar?"),
                height: FEEDBACK_HEIGHT,
            },
            FormItem::Buttons(vec![
                button(
                    pick("Back", "Voltar"),
                    FormAction::Page(0),
                    FormNeeds::Nothing,
                    false,
                ),
                button(
                    pick("Send", "Enviar"),
                    FormAction::Finish(code::FEEDBACK),
                    FormNeeds::Text,
                    true,
                ),
            ]),
        ],
    };
    vec![review, feedback]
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
