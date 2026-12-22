use crate::codex::{CodexTurns, Turn};
use crate::focus::Target;
use crate::hud::Badge;
use crate::sessions::{HELPER_TTL, Helper, Limits, Plan, Session, Stale};
use crate::turns::{Phase, Turns};
use crate::{ContextUsage, Display, Event, Hint, Rules, Shown, State};
use std::collections::{BTreeSet, VecDeque};

const MAX_SESSIONS: usize = 20;
const MAX_ENDED: usize = 20;
const MAX_HELPERS: usize = 200;
/// The event of a question that Codex asks in its own window.
pub const CODEX_QUESTION: &str = "CodexUserInputRequest";
/// Another stop hook can still refuse the stop, unseen by us.
const QUIET_BEFORE_COMPLETION: u64 = 2_000;

/// Sessions at one moment. A new `version` means something in it changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub version: u64,
    pub sessions: Vec<SessionView>,
}

impl Snapshot {
    /// An agent is at work in a session with a window, as the original's
    /// `isSessionInProgress`: what keeps the Mac awake when the owner asks for it.
    pub fn in_progress(&self) -> bool {
        (self.sessions.iter())
            .any(|s| !s.headless && !matches!(s.state, State::Idle | State::Sleeping))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionView {
    pub id: String,
    pub agent: String,
    pub state: State,
    pub headless: bool,
    pub updated_at: u64,
    pub title: Option<String>,
    pub folder: Option<String>,
    /// The whole path of the folder.
    pub cwd: Option<String>,
    pub context: Option<ContextUsage>,
    /// The language model, as the agent names it.
    pub model: Option<String>,
    /// It is certain which conversation it is, so it may have a permission rule of its own.
    pub certain: bool,
    pub plan: Option<Plan>,
    /// Sessions at work for this one.
    pub helpers: usize,
    pub badge: Badge,
    /// A Codex chat with no saved record, such as a side chat.
    pub temporary: bool,
    /// The last event and when it came; empty for a stop that is not the end yet.
    pub event: String,
    pub event_at: u64,
    /// It ended and its terminal is gone: only a moment is left until it is forgotten.
    pub detached: bool,
    /// Where its terminal is, while it is open.
    pub focus: Option<Target>,
}

/// What a session that works for another one did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelperPhase {
    Start,
    Activity,
    Stop,
}

/// Follows the sessions of all agents and decides what the pet shows. Every method that takes the
/// time first runs what was due, and returns what changed on screen.
pub struct Machine {
    display: Display,
    /// Oldest first.
    sessions: Vec<Session>,
    turns: Turns,
    codex: CodexTurns,
    /// Codex helper threads, never shown.
    hidden: VecDeque<String>,
    /// Sessions that ended, oldest first, with their last prompt.
    ended: VecDeque<(String, Option<String>)>,
    do_not_disturb: bool,
    limits: Limits,
    /// Helpers heard before the session they work for, and that session.
    early: VecDeque<(String, Helper)>,
    /// Agents that another pet shows: this one does not react to them.
    elsewhere: Vec<String>,
    /// Temporary Codex chats at work do not move the pet.
    quiet_temporary: bool,
    version: u64,
    /// The latest time seen.
    clock: u64,
}

impl Machine {
    pub fn new(rules: Rules, now_ms: u64) -> Self {
        Self {
            display: Display::new(rules, now_ms),
            sessions: Vec::new(),
            turns: Turns::default(),
            codex: CodexTurns::default(),
            hidden: VecDeque::new(),
            ended: VecDeque::new(),
            early: VecDeque::new(),
            elsewhere: Vec::new(),
            quiet_temporary: false,
            do_not_disturb: false,
            limits: Limits::default(),
            version: 0,
            clock: now_ms,
        }
    }

    pub fn shown(&self) -> Shown {
        self.display.shown()
    }

    pub fn on_event(&mut self, event: Event, now_ms: u64) -> Option<Shown> {
        self.change(now_ms, |machine| machine.event(event, now_ms))
    }

    pub fn on_cursor(&mut self, now_ms: u64) -> Option<Shown> {
        self.change(now_ms, |machine| {
            machine.display.cursor_moved(now_ms);
        })
    }

    /// The cursor went around it. Only an idle pet cares, and only if the theme says for how long.
    pub fn on_dizzy(&mut self, now_ms: u64) -> Option<Shown> {
        self.change(now_ms, |machine| {
            let times = &machine.display.rules().auto_return;
            if times.contains_key(&State::Dizzy) && machine.shown().state == State::Idle {
                machine.display.request(State::Dizzy.into(), now_ms);
            }
        })
    }

    pub fn on_process_gone(&mut self, pid: u32, now_ms: u64) -> Option<Shown> {
        self.change(now_ms, |machine| {
            let before = machine.sessions.len();
            machine
                .sessions
                .retain(|session| session.agent_pid != Some(pid));
            for session in &mut machine.sessions {
                if session.source_pid == Some(pid) && !session.source_gone {
                    session.source_gone = true;
                    machine.version += 1;
                }
            }
            if machine.sessions.len() != before {
                machine.version += 1;
                machine.settle(now_ms);
            }
            machine.run_due(now_ms);
        })
    }

    pub fn set_do_not_disturb(&mut self, on: bool, now_ms: u64) -> Option<Shown> {
        self.change(now_ms, |machine| {
            machine.do_not_disturb = on;
            machine.display.set_do_not_disturb(on, now_ms);
        })
    }

    /// How long quiet sessions are kept from now on.
    pub fn set_limits(&mut self, limits: Limits, now_ms: u64) -> Option<Shown> {
        self.limits = limits;
        self.tick(now_ms)
    }

    /// These agents are shown by other pets from now on, and any other by this one.
    pub fn set_elsewhere(&mut self, agents: Vec<String>, now_ms: u64) -> Option<Shown> {
        self.change(now_ms, |machine| {
            if machine.elsewhere != agents {
                machine.elsewhere = agents;
                machine.version += 1;
                machine.settle(now_ms);
            }
        })
    }

    /// Whether temporary Codex chats at work leave the pet alone.
    pub fn set_quiet_temporary(&mut self, on: bool, now_ms: u64) -> Option<Shown> {
        self.change(now_ms, |machine| {
            if machine.quiet_temporary != on {
                machine.quiet_temporary = on;
                machine.settle(now_ms);
            }
        })
    }

    /// What the agent's status line says of a session it already has.
    pub fn on_status_line(
        &mut self,
        id: &str,
        context: Option<ContextUsage>,
        model: Option<String>,
    ) {
        let Some(session) = self.sessions.iter_mut().find(|s| s.id == id) else {
            return;
        };
        let context = context.or(session.context);
        let model = model.or_else(|| session.model.clone());
        if (context, &model) != (session.context, &session.model) {
            (session.context, session.model) = (context, model);
            self.version += 1;
        }
    }

    /// The agent's log on this computer says whose conversation this is.
    pub fn on_certain(&mut self, id: &str, certain: bool) {
        let session = self.sessions.iter_mut().find(|s| s.id == id);
        if let Some(session) = session.filter(|s| s.certain != certain) {
            session.certain = certain;
            self.version += 1;
        }
    }

    /// What the agent's log says of a session it already has. Without a title or a context, the
    /// ones known stay; without a plan, there is none.
    pub fn on_details(
        &mut self,
        id: &str,
        title: Option<String>,
        context: Option<ContextUsage>,
        plan: Option<Plan>,
    ) {
        let Some(session) = self.sessions.iter_mut().find(|s| s.id == id) else {
            return;
        };
        let title = title.or_else(|| session.title.clone());
        let context = context.or(session.context);
        if (&title, context, plan) != (&session.title, session.context, session.plan) {
            (session.title, session.context, session.plan) = (title, context, plan);
            self.version += 1;
        }
    }

    /// A session that works for `parent` started a turn, goes on or ended it, as the original's
    /// `src/codex-subagent-presentation.js`: the parent's own state and times stay as they are.
    pub fn on_helper(
        &mut self,
        parent: &str,
        id: &str,
        turn: &str,
        phase: HelperPhase,
        now_ms: u64,
    ) -> Option<Shown> {
        self.change(now_ms, |machine| {
            if phase == HelperPhase::Stop {
                return machine.helper_gone(id, Some(turn), now_ms);
            }
            let helper = Helper {
                id: id.into(),
                turn: turn.into(),
                at: now_ms,
                live: true,
            };
            let Some(session) = machine.sessions.iter_mut().find(|s| s.id == parent) else {
                // An ended session is not helped, and its helpers do not bring it back.
                if phase == HelperPhase::Start && !machine.ended.iter().any(|(id, _)| id == parent)
                {
                    machine.early.retain(|(_, early)| early.id != id);
                    if machine.early.len() >= MAX_HELPERS {
                        machine.early.pop_front();
                    }
                    machine.early.push_back((parent.into(), helper));
                }
                return;
            };
            if session.headless {
                return;
            }
            let before = session.live_helpers();
            let room = session.helpers.len() < MAX_HELPERS;
            match session.helpers.iter_mut().find(|known| known.id == id) {
                Some(known) if phase == HelperPhase::Start || known.turn == turn => *known = helper,
                None if phase == HelperPhase::Start && room => {
                    session.helpers.push(helper);
                }
                _ => return,
            }
            session.helped_at = now_ms;
            if session.live_helpers() != before {
                machine.version += 1;
                machine.settle(now_ms);
            }
        })
    }

    /// The helper ended this turn, or for good. The celebration that waited for the last one
    /// comes now.
    fn helper_gone(&mut self, id: &str, turn: Option<&str>, now_ms: u64) {
        let is_it = |helper: &Helper| helper.id == id && turn.is_none_or(|t| t == helper.turn);
        self.early.retain(|(_, helper)| !is_it(helper));
        let mut celebrates = false;
        let mut changed = false;
        for session in &mut self.sessions {
            let before = session.helpers.len();
            session.helpers.retain(|helper| !is_it(helper));
            if session.helpers.len() == before {
                continue;
            }
            changed = true;
            session.helped_at = now_ms;
            if session.live_helpers() == 0 && std::mem::take(&mut session.cue_held) {
                celebrates |= !self.elsewhere.contains(&session.agent);
            }
        }
        if !changed {
            return;
        }
        self.version += 1;
        self.settle(now_ms);
        if celebrates {
            self.display.request(State::Attention.into(), now_ms);
        }
    }

    /// The owner no longer follows this agent: its sessions go.
    pub fn forget_agent(&mut self, agent: &str, now_ms: u64) -> Option<Shown> {
        self.change(now_ms, |machine| {
            let before = machine.sessions.len();
            machine.sessions.retain(|session| session.agent != agent);
            if machine.sessions.len() != before {
                machine.version += 1;
                machine.settle(now_ms);
            }
        })
    }

    /// The owner took this session off the Dashboard. It comes back with its next event.
    pub fn forget_session(&mut self, id: &str, now_ms: u64) -> Option<Shown> {
        self.change(now_ms, |machine| {
            let before = machine.sessions.len();
            machine.sessions.retain(|session| session.id != id);
            if machine.sessions.len() != before {
                machine.version += 1;
                machine.settle(now_ms);
            }
        })
    }

    /// For another theme. The sessions and the state on screen stay.
    pub fn set_rules(&mut self, rules: Rules, now_ms: u64) -> Option<Shown> {
        self.change(now_ms, |machine| {
            machine.display.set_rules(rules);
            machine.display.set_base(machine.base());
            machine.display.refresh_variant();
        })
    }

    /// When to call `tick`, if nothing else happens before. This is the only timer the app needs.
    pub fn next_wake(&self) -> Option<u64> {
        let sessions = self.next_session_wake().map(|(at, _)| at);
        [sessions, self.display.next_wake()]
            .into_iter()
            .flatten()
            .min()
    }

    pub fn tick(&mut self, now_ms: u64) -> Option<Shown> {
        self.change(now_ms, |_| {})
    }

    /// Processes whose end must be reported with `on_process_gone`.
    pub fn pids(&self) -> BTreeSet<u32> {
        let pids = |session: &Session| {
            let source = session.source_pid.filter(|_| !session.source_gone);
            [session.agent_pid, source]
        };
        self.sessions.iter().flat_map(pids).flatten().collect()
    }

    /// Moves when a session changes.
    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn snapshot(&self) -> Snapshot {
        let view = |session: &Session| SessionView {
            id: session.id.clone(),
            agent: session.agent.clone(),
            state: session.state,
            headless: session.headless,
            updated_at: session.updated_at,
            title: session.title.clone(),
            folder: session.folder.clone(),
            cwd: session.cwd.clone(),
            context: session.context,
            model: session.model.clone(),
            certain: session.certain && session.agent_pid.is_some(),
            plan: session.plan,
            helpers: session.live_helpers(),
            badge: session.badge(),
            temporary: session.temporary,
            event: session.event.clone(),
            event_at: session.event_at,
            detached: self.limits.detached.is_some()
                && session.state == State::Idle
                && session.is_detached(),
            focus: session
                .source_pid
                .filter(|_| !session.source_gone)
                .map(|source| {
                    let mut target = Target::new(
                        source,
                        session.pid_chain.clone(),
                        session.tmux_socket.clone(),
                        session.tmux_client.clone(),
                    );
                    target.cwd.clone_from(&session.cwd);
                    target.pane.clone_from(&session.pane);
                    target
                }),
        };
        Snapshot {
            version: self.version,
            sessions: self.sessions.iter().map(view).collect(),
        }
    }

    fn change(&mut self, now_ms: u64, action: impl FnOnce(&mut Self)) -> Option<Shown> {
        let before = self.shown();
        self.run_due(now_ms);
        action(self);
        (self.shown() != before).then(|| self.shown())
    }

    fn next_session_wake(&self) -> Option<(u64, usize)> {
        let wake = |session: &Session| {
            let stale = session.stale(&self.limits).map(|(at, _)| at);
            [session.completes_at, stale, session.helper_wake()]
                .into_iter()
                .flatten()
                .min()
        };
        let wakes = self.sessions.iter().enumerate();
        wakes
            .filter_map(|(index, session)| Some((wake(session)?, index)))
            .min()
    }

    fn run_due(&mut self, now_ms: u64) {
        while let Some(at) = self.next_wake().filter(|at| *at <= now_ms) {
            // A limit can already be past when a process ends.
            let at = at.max(self.clock);
            self.clock = at;
            self.display.tick(at);
            if let Some((due, index)) = self.next_session_wake()
                && due <= at
            {
                self.run_session(index, at);
            }
        }
        self.clock = now_ms;
    }

    fn run_session(&mut self, index: usize, now_ms: u64) {
        self.version += 1;
        let session = &mut self.sessions[index];
        if session.completes_at.is_some_and(|at| at <= now_ms) {
            session.completes_at = None;
            session.forget_subagents();
            session.state = State::Idle;
            session.updated_at = now_ms;
            session.celebrated = true;
            session.ended = true;
            (session.event, session.event_at) = ("Stop".into(), now_ms);
            let hint = completion(self.display.rules(), session.hint.take().as_deref());
            self.display.set_base(self.base());
            let done = Shown {
                hint,
                ..State::Attention.into()
            };
            self.display.request(done, now_ms);
            return;
        }
        if session.helper_wake().is_some_and(|at| at <= now_ms) {
            for helper in &mut session.helpers {
                helper.live &= now_ms <= helper.at + HELPER_TTL;
            }
            if session.live_helpers() == 0 {
                session.cue_held = false;
            }
            return self.settle(now_ms);
        }
        match session.stale(&self.limits) {
            Some((_, Stale::Forget)) => {
                self.sessions.remove(index);
            }
            _ => {
                session.state = State::Idle;
                session.updated_at = now_ms;
                session.resume = None;
                session.completes_at = None;
                session.background_subagents = false;
                session.forget_subagents();
                session.hint = None;
            }
        }
        self.settle(now_ms);
    }

    /// Shows what the sessions are doing, without waking the pet for nothing.
    fn settle(&mut self, now_ms: u64) {
        let base = self.base();
        self.display.set_base(base);
        if base.state != State::Idle || self.shown().state.priority() > State::Idle.priority() {
            self.display.request(base, now_ms);
        }
    }

    /// What the visible sessions are doing.
    fn base(&self) -> Shown {
        let visible = || {
            (self.sessions.iter())
                .filter(|session| !session.headless && !self.elsewhere.contains(&session.agent))
                .filter(|session| !(self.quiet_temporary && session.is_background()))
        };
        let Some(state) = visible()
            .map(Session::visual)
            .max_by_key(|state| state.priority())
        else {
            return State::Idle.into();
        };
        let rules = self.display.rules();
        // What the latest session with that state says.
        let hint = visible()
            .filter(|session| state.is_busy() && session.visual() == state)
            .filter(|session| session.live_helpers() == 0)
            .max_by_key(|session| session.updated_at)
            .and_then(|session| position(&rules.hints, session.hint.as_deref()?));
        let (tiers, count) = match state {
            State::Working | State::Executing => {
                let busy = visible().filter(|session| session.visual().is_busy());
                (&rules.working_tiers, busy.count())
            }
            State::Juggling => {
                let juggling = visible().filter(|session| session.visual() == State::Juggling);
                let helpers = |session: &Session| session.live_helpers() + session.subagents.len();
                let count = juggling.map(|session| helpers(session).max(1)).sum();
                (&rules.juggling_tiers, count)
            }
            _ => (&Vec::new(), 1),
        };
        let tier = tiers.iter().copied().filter(|tier| *tier <= count).max();
        Shown {
            state,
            tier: tier.unwrap_or(1),
            hint,
        }
    }

    fn event(&mut self, mut event: Event, now_ms: u64) {
        if event.agent == "codex" && !self.codex_turn(&mut event) {
            return;
        }
        let name = event.name.as_str();
        let found = self.sessions.iter().position(|s| s.id == event.session);
        if found.is_none() && event.is_claude() && self.is_late(&event) {
            return;
        }
        let existing = found.map(|index| &self.sessions[index]);
        let headless = event.headless || existing.is_some_and(|session| session.headless);
        let is_main = event.subagent.is_none();
        let elsewhere = self.elsewhere.contains(&event.agent);

        if name == "PostToolBatch" && (existing.is_none() || headless || self.do_not_disturb) {
            return;
        }
        let phase = if event.is_claude() {
            self.turns.observe(&event)
        } else {
            Phase::Normal
        };
        let mut state = event.state;
        let mut keep_state = false;
        match phase {
            Phase::Ignore => return,
            Phase::Normal => {}
            Phase::LateFailure => keep_state = true,
            Phase::Thinking { failed } => {
                keep_state = failed;
                if !failed && name != "SubagentStart" {
                    state = State::Thinking;
                }
            }
            // A question or a plan waits for the user, it does not run.
            Phase::ToolStart
                if state == State::Working
                    && !headless
                    && is_main
                    && !self.do_not_disturb
                    && !matches!(
                        event.tool.as_deref(),
                        Some("AskUserQuestion" | "ExitPlanMode")
                    ) =>
            {
                state = State::Executing;
            }
            Phase::ToolStart => {}
        }

        let is_end = name == "SessionEnd";
        let closes_subagent = name == "SubagentStop" || (is_end && !is_main);
        if is_end && is_main {
            let mut prompt = None;
            if let Some(index) = found {
                prompt = self.sessions.remove(index).prompt;
                self.version += 1;
            }
            if self.ended.len() >= MAX_ENDED {
                self.ended.pop_front();
            }
            if event.agent == "codex" {
                self.helper_gone(&event.session, None, now_ms);
            }
            self.ended.push_back((event.session, prompt));
            if elsewhere {
                return self.settle(now_ms);
            }
            self.display.set_base(self.base());
            // `/clear` ends the session and starts another.
            let shown = if state == State::Sweeping && !headless {
                state.into()
            } else {
                self.base()
            };
            self.display.request(shown, now_ms);
            return;
        }
        if closes_subagent && found.is_none() {
            return;
        }

        let index = found.unwrap_or_else(|| self.add(&event, now_ms));
        self.version += 1;
        let session = &mut self.sessions[index];
        let already_celebrated = name == "Stop"
            && state == State::Attention
            && session.state == State::Idle
            && session.celebrated;
        if matches!(name, "UserPromptSubmit" | "event_msg:task_started") {
            session.cue_held = false;
        }
        let hint = session.hint.take();
        let mut outcome = update(
            session,
            &event,
            state,
            phase,
            keep_state,
            already_celebrated,
            now_ms,
        );
        let rules = self.display.rules();
        let is_done = event.is_claude() && is_main && name == "Stop" && state == State::Attention;
        let completion = completion(rules, hint.as_deref()).filter(|_| is_done);
        session.hint = next_hint(rules, hint, event.hint.clone(), session.state, || {
            event.is_claude() && is_main && interrupts(&event)
        });
        if outcome == Outcome::Forget {
            self.sessions.remove(index);
        }
        let session = self
            .sessions
            .get_mut(index)
            .filter(|_| event.agent == "codex");
        if let Some(session) = session
            && outcome == Outcome::Show(State::Attention)
            && session.live_helpers() > 0
        {
            session.cue_held = !already_celebrated;
            outcome = Outcome::Settle;
        }
        if elsewhere {
            return self.settle(now_ms);
        }
        let base = self.base();
        self.display.set_base(base);
        let cue = match outcome {
            Outcome::Show(state)
                if state.is_one_shot()
                    && !already_celebrated
                    && !(event.muted && event.name == "Notification") =>
            {
                Shown {
                    hint: completion.filter(|_| state == State::Attention),
                    ..state.into()
                }
            }
            _ => base,
        };
        self.display.request(cue, now_ms);
    }

    /// Applies Codex's turn rules. Returns whether the event goes on.
    fn codex_turn(&mut self, event: &mut Event) -> bool {
        if event.internal {
            if let Some(index) = self.sessions.iter().position(|s| s.id == event.session) {
                self.sessions.remove(index);
                self.version += 1;
            }
            if !self.hidden.contains(&event.session) {
                if self.hidden.len() >= MAX_ENDED {
                    self.hidden.pop_front();
                }
                self.hidden.push_back(event.session.clone());
            }
            return false;
        }
        if let Some(index) = self.hidden.iter().position(|id| *id == event.session) {
            if event.name == "SessionEnd" {
                self.hidden.remove(index);
            }
            return false;
        }
        match self.codex.resolve(event) {
            Turn::Drop => false,
            Turn::Show { state, headless } => {
                event.state = state;
                event.headless |= headless;
                true
            }
        }
    }

    /// Whether the event belongs to a session that ended. Only a start or a new prompt resumes it.
    fn is_late(&mut self, event: &Event) -> bool {
        let Some(index) = self.ended.iter().position(|(id, _)| *id == event.session) else {
            return false;
        };
        let resumes = match event.name.as_str() {
            "SessionStart" => true,
            "UserPromptSubmit" => event.prompt.is_none() || event.prompt != self.ended[index].1,
            _ => false,
        };
        if resumes {
            self.ended.remove(index);
        }
        !resumes
    }

    fn add(&mut self, event: &Event, now_ms: u64) -> usize {
        if self.sessions.len() >= MAX_SESSIONS {
            let sessions = self.sessions.iter().enumerate();
            let oldest = sessions.min_by_key(|(_, session)| session.updated_at);
            if let Some((index, _)) = oldest {
                self.sessions.remove(index);
            }
        }
        let mut session = Session::new(&event.session, &event.agent, now_ms);
        let (own, others) = std::mem::take(&mut self.early)
            .into_iter()
            .partition(|(parent, _)| *parent == session.id);
        self.early = others;
        let own: VecDeque<(String, Helper)> = own;
        session.helpers = (own.into_iter().map(|(_, helper)| helper))
            .filter(|helper| !event.headless && now_ms <= helper.at + HELPER_TTL)
            .collect();
        session.helped_at = session.helpers.iter().map(|h| h.at).max().unwrap_or(0);
        self.sessions.push(session);
        self.sessions.len() - 1
    }
}

fn position(hints: &[String], hint: &str) -> Option<usize> {
    hints.iter().position(|known| known == hint)
}

/// The drawing for the end of this kind of work, if the theme has one.
fn completion(rules: &Rules, hint: Option<&str>) -> Option<usize> {
    let hint = hint?;
    position(&rules.completion_hints, hint)?;
    position(&rules.hints, hint)
}

fn next_hint(
    rules: &Rules,
    before: Option<String>,
    new: Hint,
    state: State,
    is_interrupted: impl FnOnce() -> bool,
) -> Option<String> {
    // Some events show something else for a moment, but the work goes on.
    let goes_on = || completion(rules, before.as_deref()).is_some() && is_interrupted();
    if !state.is_busy() && !goes_on() {
        return None;
    }
    match new {
        Hint::Set(hint) if position(&rules.hints, &hint).is_some() => Some(hint),
        Hint::Clear => None,
        _ => before,
    }
}

fn interrupts(event: &Event) -> bool {
    match event.name.as_str() {
        "SessionStart" => event.start_source.as_deref() == Some("compact"),
        name => matches!(
            name,
            "PostToolUseFailure" | "Notification" | "Elicitation" | "PreCompact" | "WorktreeCreate"
        ),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// The state the event asked for.
    Show(State),
    Settle,
    Forget,
}

/// Applies an event to its session.
fn update(
    session: &mut Session,
    event: &Event,
    mut state: State,
    phase: Phase,
    keep_state: bool,
    already_celebrated: bool,
    now_ms: u64,
) -> Outcome {
    let name = event.name.as_str();
    let is_main = event.subagent.is_none();
    let is_main_stop = name == "Stop" && state == State::Attention && event.is_claude() && is_main;
    let previous = session.state;
    let had_subagents = session.has_subagents();

    if is_main && event.prompt.is_some() {
        session.prompt.clone_from(&event.prompt);
    }
    session.headless |= event.headless;
    session.desktop |= event.desktop;
    session.temporary = event.temporary.unwrap_or(session.temporary);
    if event.agent_pid.is_some() {
        session.agent_pid = event.agent_pid;
    }
    if event.source_pid.is_some() {
        session.source_pid = event.source_pid;
        session.source_gone = false;
        session.pid_chain.clone_from(&event.pid_chain);
        session.tmux_socket.clone_from(&event.tmux_socket);
        session.tmux_client.clone_from(&event.tmux_client);
        session.pane.clone_from(&event.pane);
    }
    session.updated_at = now_ms;
    for (known, new) in [
        (&mut session.title, &event.title),
        (&mut session.folder, &event.folder),
        (&mut session.cwd, &event.cwd),
    ] {
        if new.is_some() {
            known.clone_from(new);
        }
    }
    // A subagent has a context and a model of its own.
    session.context = event.context.filter(|_| is_main).or(session.context);
    if is_main && event.model.is_some() {
        session.model.clone_from(&event.model);
    }
    if name == CODEX_QUESTION {
        // The turn goes on once the user answers.
        (session.event, session.event_at) = (name.into(), now_ms);
        return Outcome::Show(state);
    }
    // A finishing subagent or a notification is not progress of the turn.
    if !matches!(
        name,
        "Stop" | "SubagentStop" | "Notification" | "SessionStart" | "WorktreeCreate"
    ) {
        session.completes_at = None;
    }

    let mut held = false;
    if is_main_stop {
        session.background_subagents = match event.background_subagents {
            _ if already_celebrated => false,
            Some(count) => count > 0,
            None => session.background_subagents,
        };
        if !already_celebrated {
            let still_working = session.background_subagents
                || event.session_crons > 0
                || event.stop_hook_active
                || (event.background_tasks > 0 && !event.final_text);
            let unsure = event.background_tasks > 0 || session.headless;
            session.completes_at =
                (!still_working && unsure).then_some(now_ms + QUIET_BEFORE_COMPLETION);
            held = still_working || unsure;
            if held {
                state = State::Working;
            }
        }
    }

    session.event = if held { "" } else { name }.into();
    session.event_at = now_ms;
    match name {
        "Stop" if held => session.ended = false,
        "Stop" => (session.celebrated, session.ended) = (true, true),
        "Notification" => session.ended = false,
        _ => {
            session.celebrated = false;
            session.ended = matches!(name, "StopFailure" | "PostToolUseFailure" | "ApiError");
        }
    }

    track_subagents(session, event);
    let none_in_background = event.background_subagents == Some(0);
    let closes_subagent = name == "SubagentStop" || name == "SessionEnd";
    if closes_subagent && none_in_background && !session.has_subagents() {
        session.background_subagents = false;
    }
    if (name == "Stop" && is_main && !held)
        || (is_main_stop && (none_in_background || already_celebrated))
    {
        session.forget_subagents();
    }

    if closes_subagent {
        if !session.subagents.is_empty() {
            session.state = State::Juggling;
        } else if previous == State::Juggling {
            session.state = match session.resume.take() {
                Some(resume) => resume,
                None if session.background_subagents => State::Working,
                None => return Outcome::Forget,
            };
        }
        return Outcome::Settle;
    }

    let has_subagents = session.has_subagents();
    let is_brief = state.is_one_shot() || state.priority() == 0;
    if keep_state {
        session.state = match phase {
            Phase::Thinking { .. } if has_subagents => State::Juggling,
            Phase::Thinking { .. } if session.background_subagents => State::Working,
            Phase::Thinking { .. } => State::Thinking,
            _ => previous,
        };
    } else if name == "SubagentStart" && !is_brief {
        if !had_subagents && previous != State::Juggling {
            session.resume = Some(match previous {
                State::Executing => State::Working,
                other => other,
            });
        }
        session.state = state;
    } else if has_subagents {
        session.state = State::Juggling;
    } else if session.background_subagents && (is_brief || state == State::Idle) {
        session.state = State::Working;
    } else {
        session.state = if is_brief { State::Idle } else { state };
        session.resume = None;
    }
    Outcome::Show(state)
}

fn track_subagents(session: &mut Session, event: &Event) {
    let name = event.name.as_str();
    let id = event.subagent.as_ref();
    match name {
        "SessionStart" if id.is_none() => {
            // Other sources, such as resume, may still have subagents running.
            if matches!(event.start_source.as_deref(), Some("startup" | "clear")) {
                session.forget_subagents();
                session.background_subagents = false;
            }
        }
        "UserPromptSubmit" if id.is_none() => session.unnamed_subagent = false,
        "SubagentStart" => {
            session.unnamed_subagent |= event.synthetic_subagent || id.is_none();
            session.subagents.extend(id.cloned());
        }
        "SubagentStop" | "SessionEnd" => {
            if let Some(id) = id {
                session.subagents.remove(id);
            }
            session.unnamed_subagent = false;
        }
        // Any sign of life counts, even after its stop: another hook can refuse it.
        _ => session.subagents.extend(id.cloned()),
    }
}
