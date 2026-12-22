//! The permission requests waiting for the owner, one bubble each.

use crate::themes::Skin;
use clawd_core::State;
use clawd_core::automation::{self, Action, Intent, Mode};
use clawd_core::bubble_stack::{self, Bounds, Corner, Follow, Layout};
use clawd_core::permission::{
    Choice, Kind, Question, Request, Route, claude_answer, detail, mcp_label, questions,
    suggestion_label, summary,
};
use clawd_core::reminder;
use clawd_core::review::Verdict;
use clawd_core::shortcuts::hotkey_target;
use platform::native::MainThreadMarker;
use platform::native::{
    Bubble, BubbleChoice, BubbleText, Form, FormAction, FormButton, FormItem, FormNeeds, FormPage,
    FormResult,
};
use platform::{Portrait, Rect};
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
    /// Seen; nothing is sent.
    pub const SEEN: usize = 4;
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
    /// `None` once answered, and for what is only told (see [`Permissions::tell`]).
    reply: Option<Reply>,
    /// It closes by itself: see [`Told::passes`].
    passes: bool,
    bubble: Shown,
    /// Its bubble is on screen now.
    on_screen: bool,
}

/// What only the agent's own window can answer.
pub struct Told<'a> {
    pub agent: &'a str,
    pub session: &'a str,
    /// Which of its questions this is.
    pub call: String,
    pub questions: &'a [agents::codex_log::Question],
    pub title: String,
    /// Where to answer.
    pub hint: String,
    /// The button that leads there, when the window is known.
    pub go: Option<String>,
    /// A notice, which closes by itself after a while.
    pub passes: bool,
    pub portuguese: bool,
    /// The pet that stands on the bubble.
    pub pet: Option<Portrait>,
}

/// Oldest first.
#[derive(Default)]
pub struct Permissions {
    waiting: Vec<Waiting>,
    /// Without a bubble, as bubbles are off: only a channel can answer them.
    far: Vec<(u64, Request, Reply)>,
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
    /// Who asks, when it is not Claude Code on this Mac.
    pub from: String,
    /// Its session is certain, so the owner may stop being asked in it.
    pub trust: bool,
    /// What the owner's own check said of it.
    pub review: Option<Verdict>,
    /// The pet that stands on the bubble.
    pub skin: Option<Skin>,
}

impl Rules {
    fn portrait(&self, state: State) -> Option<Portrait> {
        self.skin.as_ref()?.portrait(state)
    }
}

/// Whether the owner's own check has something to say: automation would allow this, and nothing
/// else holds it.
pub fn wants_review(request: &Request, rules: &Rules) -> bool {
    let route = clawd_core::permission::route(request, rules.asleep, rules.bubbles);
    let is_tool = matches!(
        automation::classify(&request.tool).intent,
        Intent::Tool | Intent::Unknown
    );
    route == Route::Ask && is_tool && matches!(automatic(request, rules), Some(Choice::Allow))
}

/// The last thing the owner's own check said, when it is why the request waits.
pub fn held_by_review(request: &Request, rules: &Rules) -> Option<Verdict> {
    let verdict = rules.review.as_ref().filter(|verdict| verdict.holds)?;
    let without = Rules {
        from: String::new(),
        review: None,
        reminder: false,
        skin: None,
        ..*rules
    };
    wants_review(request, &without).then(|| verdict.clone())
}

/// The last button of a bubble, when automation could answer this kind of request.
fn offers_trust(request: &Request, rules: &Rules) -> bool {
    let automation = Mode::AutoTools;
    let trusted = Rules {
        automation,
        from: String::new(),
        review: None,
        skin: None,
        ..*rules
    };
    rules.trust && matches!(automatic(request, &trusted), Some(Choice::Allow))
}

/// The agent, and the computer it runs on when followed through SSH. Empty for Claude Code here.
pub fn from(agent: Option<&str>, computer: Option<&str>) -> String {
    let agent = agent.unwrap_or("claude-code");
    let name = crate::remote::agent_name(agent);
    match computer {
        Some(computer) => format!("{name} · {computer}"),
        None if agent == "claude-code" => String::new(),
        None => name,
    }
}

fn caption(what: String, from: &str) -> String {
    if from.is_empty() {
        what
    } else {
        format!("{what} · {from}")
    }
}

/// The reason for the channels' cards, by the same rules as the bubble's badge.
pub fn held(request: &Request, rules: &Rules) -> Option<channels::remote::Held> {
    let hold = reminder::evaluate(&request.tool, &request.input)?;
    let paused = rules.reminder && rules.automation != Mode::Off;
    (paused || hold.tag != reminder::SCAN_ERROR).then(|| channels::remote::Held {
        paused,
        reason: reminder_reason(hold.tag, rules.portuguese).into(),
    })
}

/// The answer automation gives, when it gives one.
fn automatic(request: &Request, rules: &Rules) -> Option<Choice> {
    let interaction = automation::classify(&request.tool);
    let hold = rules.reminder && reminder::evaluate(&request.tool, &request.input).is_some()
        || rules.review.as_ref().is_some_and(|verdict| verdict.holds);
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

    /// The agent of each request that waits.
    pub fn agents(&self) -> Vec<String> {
        let far = self.far.iter().map(|(_, request, _)| request);
        let near = self.waiting.iter().map(|waiting| &waiting.request);
        near.chain(far)
            .map(|request| request.agent.as_deref().unwrap_or("claude-code").to_owned())
            .collect()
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
                        .map(|asked| (question_pages(&asked, rules), State::Thinking)),
                    Kind::Plan => Some((plan_pages(&request, rules), State::Working)),
                };
                let bubble = match pages {
                    Some((pages, state)) => {
                        let pet = rules.portrait(state);
                        Shown::Form(Form::with_pet(mtm, &pages, pet.as_ref(), move |result| {
                            on_choice(id, Picked::Form(result))
                        }))
                    }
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
                    passes: false,
                    bubble,
                    on_screen: false,
                });
            }
        }
        route
    }

    /// Shows what only the agent's own window can answer: it has no way back, so nothing done here
    /// is an answer. The same question again takes the place of its bubble.
    pub fn tell(
        &mut self,
        mtm: MainThreadMarker,
        told: Told,
        on_choice: impl Fn(u64, Picked) + 'static,
    ) {
        self.told_enough(told.session, Some(&told.call));
        let id = server::next_id();
        let pages = told_pages(&told);
        self.waiting.push(Waiting {
            id,
            since: Instant::now(),
            request: Request {
                event: None,
                agent: Some(told.agent.into()),
                session: told.session.into(),
                // Neither the shortcuts nor the time limit of tools are for these.
                tool: "AskUserQuestion".into(),
                input: serde_json::Value::Object(serde_json::Map::new()),
                exact_input: false,
                tool_use: Some(told.call),
                suggestions: Vec::new(),
            },
            reply: None,
            passes: told.passes,
            bubble: Shown::Form(Form::with_pet(
                mtm,
                &pages,
                told.pet.as_ref(),
                move |result| on_choice(id, Picked::Form(result)),
            )),
            on_screen: false,
        });
    }

    /// Closes every bubble of [`Self::tell`].
    pub fn told_all(&mut self) {
        self.waiting.retain(|waiting| {
            let told = waiting.reply.is_none();
            if told {
                waiting.bubble.close();
            }
            !told
        });
    }

    /// Closes the bubbles of [`Self::tell`] for this question, or for all of the session.
    pub fn told_enough(&mut self, session: &str, call: Option<&str>) -> bool {
        let before = self.waiting.len();
        self.waiting.retain(|waiting| {
            let told = waiting.reply.is_none() && waiting.request.session == session;
            let same = call.is_none_or(|call| waiting.request.tool_use.as_deref() == Some(call));
            let goes = told && same;
            if goes {
                waiting.bubble.close();
            }
            !goes
        });
        before != self.waiting.len()
    }

    /// Whether a request that gets no bubble may still go to the channels: only bubbles are off,
    /// not the owner. Automation does not answer it.
    pub fn may_go_far(request: &Request, rules: &Rules) -> bool {
        !rules.asleep
            && !rules.bubbles
            && Kind::of(&request.tool) == Kind::Tool
            && clawd_core::permission::route(request, false, true) == Route::Ask
    }

    /// Waits for a channel's answer, with no bubble.
    pub fn wait_far(&mut self, Asked { id, request, reply }: Asked) {
        self.far.push((id, request, reply));
    }

    /// The session that this choice stops asking for, instead of answering the request.
    pub fn trusts(&self, id: u64, picked: &Picked) -> Option<String> {
        let Picked::Button(BubbleChoice::Suggestion(index)) = picked else {
            return None;
        };
        let request = &self.waiting.iter().find(|it| it.id == id)?.request;
        (*index == request.suggestions.len()).then(|| request.session.clone())
    }

    /// The owner thought better of it: the bubble's buttons work again.
    pub fn open_again(&self, id: u64) {
        if let Some(Waiting {
            bubble: Shown::Bubble(bubble),
            ..
        }) = self.waiting.iter().find(|it| it.id == id)
        {
            bubble.open_again();
        }
    }

    /// Sends the owner's choice and closes the bubble. Returns the session whose terminal the
    /// owner asked to go to.
    pub fn choose(&mut self, id: u64, picked: Picked) -> Option<String> {
        if let Some(at) = self.far.iter().position(|(far, ..)| *far == id) {
            let (_, request, reply) = self.far.remove(at);
            match picked {
                Picked::Remote(channels::remote::Outcome::Choose(choice)) => {
                    answer(reply, &request, &choice);
                }
                _ => reply.leave(),
            }
            return None;
        }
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
        let before = self.waiting.len() + self.far.len();
        self.waiting.retain(|waiting| waiting.id != id);
        self.far.retain(|(far, ..)| *far != id);
        before != self.waiting.len() + self.far.len()
    }

    /// The bubbles that waited for as long as they may, tools with one limit and notices with
    /// another, and how long until the next one has. Questions and plans wait for as long as it
    /// takes, as in the original.
    pub fn overdue(
        &self,
        tools: Option<Duration>,
        notices: Option<Duration>,
    ) -> (Vec<u64>, Option<Duration>) {
        let (mut due, mut next) = (Vec::new(), None);
        for waiting in &self.waiting {
            let limit = match Kind::of(&waiting.request.tool) {
                _ if waiting.passes => notices,
                Kind::Tool => tools,
                Kind::Question | Kind::Plan => None,
            };
            let Some(limit) = limit else { continue };
            match limit.checked_sub(waiting.since.elapsed()) {
                None | Some(Duration::ZERO) => due.push(waiting.id),
                Some(left) => next = Some(next.map_or(left, |next: Duration| next.min(left))),
            }
        }
        (due, next)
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
        let far = (self.far.iter())
            .filter(|(_, request, _)| request.agent.as_deref().unwrap_or("claude-code") == agent)
            .map(|(id, ..)| *id);
        let ids: Vec<u64> = (self.waiting.iter().filter(|waiting| own(waiting)))
            .map(|waiting| waiting.id)
            .chain(far)
            .collect();
        for id in &ids {
            self.leave(*id);
        }
        ids
    }

    /// Closes the bubble without an answer: the terminal asks.
    pub fn leave(&mut self, id: u64) {
        if let Some(at) = self.far.iter().position(|(far, ..)| *far == id) {
            self.far.remove(at).2.leave();
        }
        if let Some(at) = self.waiting.iter().position(|waiting| waiting.id == id) {
            let mut waiting = self.waiting.remove(at);
            waiting.bubble.close();
            if let Some(reply) = waiting.reply.take() {
                reply.leave();
            }
        }
    }

    /// Every request goes back to the terminal, unanswered. Returns which.
    pub fn leave_all(&mut self) -> Vec<u64> {
        let mut ids: Vec<u64> = self.waiting.iter().map(|waiting| waiting.id).collect();
        for (id, _, reply) in self.far.drain(..) {
            ids.push(id);
            reply.leave();
        }
        for mut waiting in self.waiting.drain(..) {
            if let Some(reply) = waiting.reply.take() {
                reply.leave();
            }
        }
        ids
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
    let reminder = reminder_warning(request, rules);
    let Some(verdict) = held_by_review(request, rules) else {
        return reminder;
    };
    let pick =
        |english: &str, other: &str| if rules.portuguese { other } else { english }.to_string();
    let mut text = pick(
        "Automatic approval paused: external review",
        "A aprovação automática foi pausada: revisão externa",
    );
    if let Some(note) = &verdict.note {
        text = format!("{text} — {note}");
    }
    if verdict.warning {
        let flagged = pick(
            "External review flagged a warning",
            "A revisão externa sinalizou um aviso",
        );
        text = format!("{text} ({flagged})");
    }
    if rules.reminder && !reminder.is_empty() {
        return format!("{reminder} · {text}");
    }
    format!("⚠ {text}")
}

fn reminder_warning(request: &Request, rules: &Rules) -> String {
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
        caption: caption(
            pick("Permission Request", "Pedido de permissão"),
            &rules.from,
        ),
        title: mcp_label(&request.tool).unwrap_or_else(|| request.tool.clone()),
        summary: summary(&request.tool, &request.input),
        detail: detail(&request.tool, &request.input),
        warning: warning(request, rules),
        allow: pick("Allow", "Permitir"),
        deny: pick("Deny", "Negar"),
        suggestions: (request.suggestions.iter())
            .map(|suggestion| suggestion_label(suggestion, portuguese))
            .chain(offers_trust(request, rules).then(|| {
                pick(
                    "Don’t ask again in this session",
                    "Não perguntar de novo nesta sessão",
                )
            }))
            .collect(),
        pet: rules.portrait(State::Notification),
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
fn question_pages(asked: &[Question], rules: &Rules) -> Vec<FormPage> {
    let portuguese = rules.portuguese;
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
            let mut caption = caption(pick("Needs Input", "Precisa de resposta"), &rules.from);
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

/// One page per question, to read: the options are not buttons.
fn told_pages(told: &Told) -> Vec<FormPage> {
    let portuguese = told.portuguese;
    let pick = |english: &str, other: &str| if portuguese { other } else { english }.to_string();
    let count = told.questions.len();
    (told.questions.iter().enumerate())
        .map(|(at, question)| {
            let mut caption = told.title.clone();
            if count > 1 {
                caption = format!("{caption} · {} / {count}", at + 1);
            }
            let mut items = vec![FormItem::Caption(caption)];
            if !question.header.is_empty() {
                items.push(FormItem::Title(question.header.clone()));
            }
            if !question.question.is_empty() {
                items.push(FormItem::Text(question.question.clone()));
            }
            let options = (question.options.iter()).map(|(label, description)| {
                if description.is_empty() {
                    format!("• {label}")
                } else {
                    format!("• {label}: {description}")
                }
            });
            let other = (question.other).then(|| pick("• Other", "• Outra"));
            let options: Vec<String> = options.chain(other).collect();
            if !options.is_empty() {
                items.push(FormItem::Text(options.join("\n")));
            }
            items.push(FormItem::Caption(told.hint.clone()));
            let plain = |title, action| button(title, action, FormNeeds::Nothing, false);
            let mut steps = Vec::new();
            if at > 0 {
                steps.push(plain(pick("Back", "Voltar"), FormAction::Page(at - 1)));
            }
            if at + 1 < count {
                steps.push(plain(pick("Next", "Avançar"), FormAction::Page(at + 1)));
            }
            if !steps.is_empty() {
                items.push(FormItem::Buttons(steps));
            }
            let seen = FormAction::Finish(code::SEEN);
            let mut last = vec![button(
                pick("Got it", "Entendi"),
                seen,
                FormNeeds::Nothing,
                told.go.is_none(),
            )];
            if let Some(go) = &told.go {
                last.push(button(
                    go.clone(),
                    FormAction::Finish(code::TERMINAL),
                    FormNeeds::Nothing,
                    true,
                ));
            }
            items.push(FormItem::Buttons(last));
            FormPage { items }
        })
        .collect()
}

/// The plan with Approve, and a second page to say what should change.
fn plan_pages(request: &Request, rules: &Rules) -> Vec<FormPage> {
    let portuguese = rules.portuguese;
    let pick = |english: &str, other: &str| if portuguese { other } else { english }.to_string();
    let caption = caption(pick("Plan Review", "Revisão do plano"), &rules.from);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(automation: Mode, reminder: bool, from: String) -> Rules {
        Rules {
            asleep: false,
            bubbles: true,
            portuguese: false,
            automation,
            reminder,
            from,
            trust: false,
            review: None,
            skin: None,
        }
    }

    #[test]
    fn a_certain_session_can_be_trusted_from_the_bubble() {
        let parse = |tool: &str, command: &str| {
            let body = serde_json::json!({
                "session_id": "s", "tool_name": tool, "tool_input": { "command": command },
            });
            Request::parse(body.to_string().as_bytes()).unwrap()
        };
        let labels = |request: &Request, trust: bool, reminder: bool| {
            let mut rules = rules(Mode::Off, reminder, String::new());
            rules.trust = trust;
            text(request, &rules).suggestions
        };
        let bash = parse("Bash", "ls");
        assert!(labels(&bash, false, false).is_empty());
        let offered = labels(&bash, true, false);
        assert_eq!(offered, ["Don’t ask again in this session"]);
        // Not where trust would still ask.
        assert!(labels(&parse("Bash", "rm -rf /x"), true, true).is_empty());
        assert!(labels(&parse("NeverSeen", "ls"), true, false).is_empty());
    }

    #[test]
    fn the_bubble_says_who_asks_and_where() {
        assert_eq!(from(None, None), "");
        assert_eq!(from(Some("codex"), None), "Codex CLI");
        let far = from(None, Some("Work"));
        assert_eq!(far, "Claude Code · Work");
        let body = br#"{"session_id":"s","tool_name":"Bash","tool_input":{"command":"ls"}}"#;
        let request = Request::parse(body).unwrap();
        let shown = text(&request, &rules(Mode::Off, false, far));
        assert_eq!(shown.caption, "Permission Request · Claude Code · Work");
        let shown = text(&request, &rules(Mode::Off, false, String::new()));
        assert_eq!(shown.caption, "Permission Request");
    }

    #[test]
    fn the_cards_say_why_an_action_is_held() {
        let body =
            br#"{"session_id":"s","tool_name":"Bash","tool_input":{"command":"git push --force"}}"#;
        let request = Request::parse(body).unwrap();
        let reason = |rules| held(&request, &rules).map(|held| (held.paused, held.reason));
        assert_eq!(
            reason(rules(Mode::Off, true, String::new())),
            Some((false, "force push".into()))
        );
        assert!(
            !text(&request, &rules(Mode::Off, true, String::new()))
                .warning
                .is_empty()
        );
        let body = br#"{"session_id":"s","tool_name":"Bash","tool_input":{"command":"ls"}}"#;
        let request = Request::parse(body).unwrap();
        assert!(held(&request, &rules(Mode::Off, true, String::new())).is_none());
    }

    #[test]
    fn the_owners_check_only_holds() {
        use clawd_core::review::Ended;
        let parse = |tool: &str, input: serde_json::Value| {
            let body =
                serde_json::json!({"session_id": "s", "tool_name": tool, "tool_input": input});
            Request::parse(body.to_string().as_bytes()).unwrap()
        };
        let bash = |command: &str| parse("Bash", serde_json::json!({ "command": command }));
        let with = |mode, reminder, review: Option<(i32, &str)>| Rules {
            review: review.map(|(code, said)| Verdict::new(Ended::Exit(code), said)),
            ..rules(mode, reminder, String::new())
        };
        let ls = bash("ls");
        let push = bash("git push --force");
        // Asked only where an automatic allow would come.
        assert!(wants_review(&ls, &with(Mode::AutoTools, true, None)));
        assert!(!wants_review(&ls, &with(Mode::Off, true, None)));
        assert!(!wants_review(&push, &with(Mode::AutoTools, true, None)));
        assert!(wants_review(&push, &with(Mode::AutoTools, false, None)));
        let mut asleep = with(Mode::AutoTools, false, None);
        asleep.asleep = true;
        assert!(!wants_review(&ls, &asleep));
        let plan = parse("ExitPlanMode", serde_json::json!({ "plan": "x" }));
        assert!(!wants_review(&plan, &with(Mode::Unattended, false, None)));

        let allows = |request: &Request, rules: &Rules| {
            matches!(automatic(request, rules), Some(Choice::Allow))
        };
        assert!(allows(
            &ls,
            &with(Mode::AutoTools, false, Some((0, "fine")))
        ));
        assert!(!allows(&ls, &with(Mode::AutoTools, false, Some((1, "")))));
        // Zero is not an allow of its own.
        assert!(!allows(&ls, &with(Mode::Off, false, Some((0, "")))));
        assert!(!allows(&push, &with(Mode::AutoTools, true, Some((0, "")))));

        let badge = |request: &Request, rules: &Rules| text(request, rules).warning;
        assert_eq!(
            badge(
                &ls,
                &with(Mode::AutoTools, false, Some((2, "touches prod")))
            ),
            "⚠ Automatic approval paused: external review — touches prod \
             (External review flagged a warning)"
        );
        // Not the reason once automation is off.
        assert_eq!(badge(&ls, &with(Mode::Off, false, Some((1, "no")))), "");
    }

    #[test]
    fn a_codex_question_is_only_told() {
        let question = |options: Vec<(String, String)>| agents::codex_log::Question {
            header: "Colour".into(),
            question: "Which one?".into(),
            options,
            other: true,
        };
        let options = vec![
            ("Red".into(), "warm".into()),
            ("Blue".into(), String::new()),
        ];
        let told = |questions: &[agents::codex_log::Question], go: Option<&str>| {
            told_pages(&Told {
                agent: "codex",
                session: "s",
                call: "c".into(),
                questions,
                title: "Codex Needs Input".into(),
                hint: "Answer in Codex.".into(),
                go: go.map(str::to_owned),
                passes: false,
                portuguese: false,
                pet: None,
            })
        };
        let pages = told(
            &[question(options), question(Vec::new())],
            Some("Go to Codex"),
        );
        assert_eq!(pages.len(), 2);
        let nowhere = told(&[question(Vec::new())], None);
        assert!(!format!("{nowhere:?}").contains("Go to Codex"));
        let text = format!("{:?}", pages[0].items);
        assert!(text.contains("• Red: warm\\n• Blue\\n• Other"), "{text}");
        for page in &pages {
            for item in &page.items {
                assert!(!matches!(
                    item,
                    FormItem::Options { .. } | FormItem::Field { .. }
                ));
                let FormItem::Buttons(buttons) = item else {
                    continue;
                };
                assert!(buttons.iter().all(|button| matches!(
                    button.action,
                    FormAction::Page(_) | FormAction::Finish(code::SEEN | code::TERMINAL)
                )));
            }
        }
    }

    #[test]
    fn with_bubbles_off_only_a_channel_answers() {
        let body = br#"{"session_id":"s","tool_name":"Bash","tool_input":{"command":"ls"}}"#;
        let request = Request::parse(body).unwrap();
        let mut off = rules(Mode::Off, false, String::new());
        assert!(!Permissions::may_go_far(&request, &off), "it gets a bubble");
        off.bubbles = false;
        assert!(Permissions::may_go_far(&request, &off));
        off.asleep = true;
        assert!(!Permissions::may_go_far(&request, &off), "Do Not Disturb");
        off.asleep = false;
        let body = br#"{"session_id":"s","tool_name":"ExitPlanMode","tool_input":{"plan":"x"}}"#;
        let plan = Request::parse(body).unwrap();
        assert!(!Permissions::may_go_far(&plan, &off), "it gets its form");
    }
}
