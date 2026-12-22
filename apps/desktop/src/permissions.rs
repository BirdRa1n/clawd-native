//! The permission requests waiting for the owner, one bubble each.

use clawd_core::automation::{self, Action, Mode};
use clawd_core::bubble_stack::{self, Bounds, Corner, Follow, Layout};
use clawd_core::permission::{
    Choice, Kind, Question, Request, Route, claude_answer, detail, mcp_label, questions,
    suggestion_label, summary,
};
use clawd_core::reminder;
use clawd_core::shortcuts::hotkey_target;
use objc2::MainThreadMarker;
use platform::Rect;
use platform::macos::{
    Bubble, BubbleChoice, BubbleText, Form, FormAction, FormButton, FormItem, FormNeeds, FormPage,
    FormResult,
};
use server::{Asked, Reply};
use std::time::{Duration, Instant};

const MARGIN: f64 = 8.0;
const GAP: f64 = 6.0;
/// Room the stack needs beyond its height before it leaves the queue, as upstream.
const EXIT_SLACK: f64 = 30.0;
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
    /// A global shortcut: allow, or deny.
    Hotkey(bool),
    /// The first decision of a remote channel.
    Remote(channels::remote::Outcome),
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
    since: Instant,
    request: Request,
    /// `None` once answered.
    reply: Option<Reply>,
    bubble: Shown,
    /// Its bubble is on screen now.
    on_screen: bool,
}

/// Oldest first.
#[derive(Default)]
pub struct Permissions {
    waiting: Vec<Waiting>,
    /// Shown while some bubbles wait off screen: how many, and its bubble.
    queue: Option<(usize, Form)>,
    /// Whether some bubbles wait off screen; leaving that takes a little more room.
    overflowing: bool,
    /// The queue bubble's size, measured once.
    queue_size: Option<[f64; 2]>,
}

/// What decides a request before any bubble.
pub struct Rules {
    /// Do Not Disturb.
    pub asleep: bool,
    /// Permission bubbles are on: not hidden, and not turned off.
    pub bubbles: bool,
    pub portuguese: bool,
    pub automation: Mode,
    /// The original's opt-in `destructiveActionReminder`.
    pub reminder: bool,
}

/// The answer automation gives, when it gives one.
fn automatic(request: &Request, rules: &Rules) -> Option<Choice> {
    let interaction = automation::classify(&request.tool);
    let hold = rules.reminder && reminder::evaluate(&request.tool, &request.input).is_some();
    match automation::evaluate(rules.automation, &interaction, hold) {
        Action::Defer => None,
        Action::Allow => Some(Choice::Allow),
        Action::Answer => {
            let count = questions(&request.input).ok()?.len();
            Some(Choice::Answers(vec![
                automation::AUTO_ANSWER.to_string();
                count
            ]))
        }
    }
}

/// Where bubbles go: the settings, and the pet and displays now.
pub struct Placement {
    pub follow: bool,
    pub preference: String,
    pub corner: Corner,
    /// The pet's body on screen.
    pub body: Rect,
    /// The work area nearest the pet, used when following it.
    pub pet_work: Rect,
    /// The main display's, used for the corner.
    pub main_work: Rect,
    pub on_top: bool,
    pub portuguese: bool,
    /// The HUD and the badge, which bubbles do not cover.
    pub avoid: Vec<Bounds>,
}

impl Permissions {
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    /// The newest request of this session that waits for the owner.
    pub fn waiting_in(&self, session: &str) -> Option<u64> {
        let own = (self.waiting.iter()).filter(|waiting| waiting.request.session == session);
        own.map(|waiting| waiting.id).max()
    }

    /// Shows a bubble for the request, or answers it at once when the rules say so.
    /// `on_choice` gets the request's id and the owner's choice.
    pub fn ask(
        &mut self,
        mtm: MainThreadMarker,
        Asked { id, request, reply }: Asked,
        rules: &Rules,
        on_choice: impl Fn(u64, Picked) + 'static,
    ) -> Route {
        let portuguese = rules.portuguese;
        let route = clawd_core::permission::route(&request, rules.asleep, rules.bubbles);
        let automatic = match route {
            Route::Ask => automatic(&request, rules),
            _ => None,
        };
        match (route, automatic) {
            (Route::Leave, _) => reply.leave(),
            (Route::Allow, _) => answer(reply, &request, &Choice::Allow),
            (Route::Ask, Some(choice)) => {
                answer(reply, &request, &choice);
                return Route::Allow;
            }
            (Route::Ask, None) => {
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
                    None => {
                        Shown::Bubble(Bubble::new(mtm, &text(&request, rules), move |choice| {
                            on_choice(id, Picked::Button(choice))
                        }))
                    }
                };
                self.waiting.push(Waiting {
                    id,
                    since: Instant::now(),
                    request,
                    reply: Some(reply),
                    bubble,
                    on_screen: false,
                });
            }
        }
        route
    }

    /// Sends the owner's choice and closes the bubble. Returns the session whose terminal the
    /// owner asked to go to.
    pub fn choose(&mut self, id: u64, picked: Picked) -> Option<String> {
        let at = self.waiting.iter().position(|waiting| waiting.id == id)?;
        let mut waiting = self.waiting.remove(at);
        waiting.bubble.close();
        let to_terminal = matches!(&picked, Picked::Form(result) if result.code == code::TERMINAL)
            || matches!(&picked, Picked::Remote(channels::remote::Outcome::Terminal));
        let session = to_terminal.then(|| waiting.request.session.clone());
        let Some(reply) = waiting.reply.take() else {
            return session;
        };
        // Anything else, including what cannot happen, leaves it to the terminal.
        let choice = match picked {
            Picked::Button(BubbleChoice::Allow) => Some(Choice::Allow),
            Picked::Button(BubbleChoice::Deny) => Some(Choice::Deny),
            Picked::Button(BubbleChoice::Suggestion(index)) => (waiting.request.suggestions)
                .get(index)
                .map(|suggestion| Choice::Suggestion(suggestion.clone())),
            Picked::Hotkey(true) => Some(Choice::Allow),
            Picked::Hotkey(false) => Some(Choice::DenyBecause("Denied via hotkey".into())),
            Picked::Form(result) => match result.code {
                code::ANSWER => Some(Choice::Answers(result.answers)),
                code::APPROVE => Some(Choice::Allow),
                code::FEEDBACK => Some(Choice::Feedback(result.text)),
                _ => None,
            },
            Picked::Remote(channels::remote::Outcome::Choose(choice)) => Some(choice),
            Picked::Remote(channels::remote::Outcome::Terminal) => None,
        };
        match choice {
            Some(choice) => answer(reply, &waiting.request, &choice),
            None => reply.leave(),
        }
        session
    }

    /// The agent stopped waiting: the bubble goes away. Returns whether it was there.
    pub fn withdraw(&mut self, id: u64) -> bool {
        let before = self.waiting.len();
        self.waiting.retain(|waiting| waiting.id != id);
        before != self.waiting.len()
    }

    /// Tool bubbles that waited this long, and how long until the next one has. Questions and
    /// plans wait for as long as it takes, as in the original.
    pub fn overdue(&self, limit: Duration) -> (Vec<u64>, Option<Duration>) {
        let tools = (self.waiting.iter())
            .filter(|waiting| Kind::of(&waiting.request.tool) == Kind::Tool)
            .map(|waiting| (waiting.id, waiting.since.elapsed()));
        let (due, rest): (Vec<_>, Vec<_>) = tools.partition(|(_, waited)| *waited >= limit);
        let next = rest.into_iter().map(|(_, waited)| limit - waited).min();
        (due.into_iter().map(|(id, _)| id).collect(), next)
    }

    /// The text size changed: the queue's bubble is made again. The others keep theirs.
    pub fn forget_sizes(&mut self) {
        self.queue_size = None;
        if let Some((_, form)) = self.queue.take() {
            form.close();
        }
    }

    /// The requests of this agent go back to its terminal, unanswered. Returns which.
    pub fn leave_agent(&mut self, agent: &str) -> Vec<u64> {
        let own =
            |waiting: &Waiting| waiting.request.agent.as_deref().unwrap_or("claude-code") == agent;
        let ids: Vec<u64> = (self.waiting.iter().filter(|waiting| own(waiting)))
            .map(|waiting| waiting.id)
            .collect();
        for id in &ids {
            self.leave(*id);
        }
        ids
    }

    /// Closes the bubble without an answer: the terminal asks.
    pub fn leave(&mut self, id: u64) {
        if let Some(at) = self.waiting.iter().position(|waiting| waiting.id == id) {
            let mut waiting = self.waiting.remove(at);
            waiting.bubble.close();
            if let Some(reply) = waiting.reply.take() {
                reply.leave();
            }
        }
    }

    /// Every request goes back to the terminal, unanswered.
    pub fn leave_all(&mut self) {
        for mut waiting in self.waiting.drain(..) {
            if let Some(reply) = waiting.reply.take() {
                reply.leave();
            }
        }
    }

    /// Puts the bubbles where the settings say, as the original does. When they do not all
    /// fit, the oldest of each session stays and the rest wait behind a count.
    pub fn place(&mut self, mtm: MainThreadMarker, at: &Placement) {
        let work = if at.follow { at.pet_work } else { at.main_work };
        let body = at.body;
        let input = |sizes: Vec<[f64; 2]>| Layout {
            follow: at.follow.then(|| Follow {
                preference: at.preference.clone(),
                hit: Some(bubble_stack::Edges {
                    left: body.x,
                    top: body.y,
                    right: body.x + body.w,
                    bottom: body.y + body.h,
                }),
            }),
            corner: at.corner,
            sizes,
            margin: MARGIN,
            gap: GAP,
            work: bounds(work),
            reserve: 0.0,
            avoid: at.avoid.clone(),
        };
        let fits = |sizes: Vec<[f64; 2]>, slack: f64| {
            let input = input(sizes);
            let frames = bubble_stack::layout(&input);
            let height = frames.iter().map(|f| f.height + GAP).sum::<f64>() - GAP;
            bubble_stack::safe(&frames, &input.work, &input.avoid)
                && height + slack <= work.h - MARGIN * 2.0
        };
        let sizes: Vec<[f64; 2]> = self.waiting.iter().map(|w| w.bubble.size()).collect();
        let slack = if self.overflowing { EXIT_SLACK } else { 0.0 };
        let (shown, hidden) = if sizes.is_empty() || fits(sizes.clone(), slack) {
            ((0..sizes.len()).collect(), Vec::new())
        } else {
            let queue =
                *(self.queue_size).get_or_insert_with(|| queue_form(mtm, 1, at.portuguese).size());
            let sessions: Vec<&str> = (self.waiting.iter())
                .map(|w| w.request.session.as_str())
                .collect();
            bubble_stack::overflow(&sessions, |chosen| {
                let mut sizes: Vec<[f64; 2]> = chosen.iter().map(|&i| sizes[i]).collect();
                sizes.push(queue);
                fits(sizes, 0.0)
            })
        };
        self.overflowing = !hidden.is_empty();
        if hidden.is_empty() {
            self.queue = None;
        } else if self.queue.as_ref().map(|(count, _)| *count) != Some(hidden.len()) {
            self.queue = Some((hidden.len(), queue_form(mtm, hidden.len(), at.portuguese)));
        }
        let mut sizes: Vec<[f64; 2]> = shown.iter().map(|&i| sizes[i]).collect();
        if let Some((_, form)) = &self.queue {
            sizes.push(form.size());
        }
        let frames = bubble_stack::layout(&input(sizes));
        for (&index, frame) in shown.iter().zip(&frames) {
            self.waiting[index].bubble.show(rect(*frame), at.on_top);
            self.waiting[index].on_screen = true;
        }
        for &index in &hidden {
            self.waiting[index].bubble.close();
            self.waiting[index].on_screen = false;
        }
        if let (Some((_, form)), Some(frame)) = (&self.queue, frames.get(shown.len())) {
            form.set_on_top(at.on_top);
            form.show(rect(*frame));
        }
    }

    /// What the permission shortcuts answer: the newest tool bubble on screen.
    pub fn hotkey_target(&self) -> Option<u64> {
        let waiting = self.waiting.iter();
        hotkey_target(waiting.map(|w| (w.id, Kind::of(&w.request.tool), w.on_screen)))
    }

    pub fn set_hidden(&mut self, hidden: bool) {
        if hidden {
            for waiting in &mut self.waiting {
                waiting.bubble.close();
                waiting.on_screen = false;
            }
            if let Some((_, form)) = &self.queue {
                form.close();
            }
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

/// The original's badge: why automation stopped, or that the command may not be undone.
fn warning(request: &Request, rules: &Rules) -> String {
    let Some(hold) = reminder::evaluate(&request.tool, &request.input) else {
        return String::new();
    };
    let paused = rules.reminder && rules.automation != Mode::Off;
    let reason = reminder_reason(hold.tag, rules.portuguese);
    let text = match (paused, rules.portuguese) {
        (true, true) => format!("A aprovação automática foi pausada: {reason}"),
        (true, false) => format!("Automatic approval paused: {reason}"),
        // A command this cannot read is no badge: the hint is only for what it recognised.
        (false, _) if hold.tag == reminder::SCAN_ERROR => return String::new(),
        (false, true) => "Ação destrutiva — pode não ter volta".to_string(),
        (false, false) => "Destructive action — may not be recoverable".to_string(),
    };
    format!("⚠ {text}")
}

/// As upstream `REMINDER_REASON_LABELS`.
fn reminder_reason(tag: &str, portuguese: bool) -> &'static str {
    let (english, other) = match tag {
        "force-push" => ("force push", "push forçado"),
        "remote-delete" => ("remote branch deletion", "exclusão de branch remota"),
        "branch-delete" => ("local branch deletion", "exclusão de branch local"),
        "history-rewrite" => ("history rewrite", "reescrita do histórico"),
        "file-delete" => ("file deletion", "exclusão de arquivos"),
        "git-clean" => (
            "Git worktree cleanup",
            "limpeza da árvore de trabalho do Git",
        ),
        "publish" => ("package publication", "publicação de pacote"),
        "repo-delete" => (
            "repository or release deletion",
            "exclusão de repositório ou versão",
        ),
        "go-public" => (
            "public visibility change",
            "mudança para visibilidade pública",
        ),
        "infra-destroy" => ("infrastructure deletion", "exclusão de infraestrutura"),
        "db-destroy" => (
            "database or schema deletion",
            "exclusão de banco de dados ou esquema",
        ),
        "scan-error" => (
            "command could not be safely analyzed",
            "não foi possível analisar o comando com segurança",
        ),
        _ => ("destructive action", "ação destrutiva"),
    };
    if portuguese { other } else { english }
}

fn text(request: &Request, rules: &Rules) -> BubbleText {
    let portuguese = rules.portuguese;
    let pick = |english: &str, other: &str| if portuguese { other } else { english }.to_string();
    BubbleText {
        caption: pick("Permission Request", "Pedido de permissão"),
        title: mcp_label(&request.tool).unwrap_or_else(|| request.tool.clone()),
        summary: summary(&request.tool, &request.input),
        detail: detail(&request.tool, &request.input),
        warning: warning(request, rules),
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

fn bounds(rect: Rect) -> Bounds {
    Bounds {
        x: rect.x,
        y: rect.y,
        width: rect.w,
        height: rect.h,
    }
}

fn rect(bounds: Bounds) -> Rect {
    Rect {
        x: bounds.x,
        y: bounds.y,
        w: bounds.width,
        h: bounds.height,
    }
}

fn queue_pages(count: usize, portuguese: bool) -> Vec<FormPage> {
    let (caption, title, text) = if portuguese {
        (
            "Fila".to_string(),
            format!("Mais {count} esperando"),
            "Aparecem aqui quando houver espaço.".to_string(),
        )
    } else {
        (
            "Queue".to_string(),
            format!("{count} more waiting"),
            "They show here once there is room.".to_string(),
        )
    };
    vec![FormPage {
        items: vec![
            FormItem::Caption(caption),
            FormItem::Title(title),
            FormItem::Caption(text),
        ],
    }]
}

fn queue_form(mtm: MainThreadMarker, count: usize, portuguese: bool) -> Form {
    Form::new(mtm, &queue_pages(count, portuguese), |_| {})
}
