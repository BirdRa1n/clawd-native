use clawd_core::focus::Pane;
use clawd_core::turn_ask::TurnAsk;
use clawd_core::{ContextUsage, Event, Hint, State, focus};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

const MAX_ID: usize = 512;
const MAX_BATCH: usize = 256;
const MAX_NAME: usize = 200;

/// What a hook sent.
#[derive(Clone, Debug)]
pub struct Report {
    /// Without process ids: finding those needs the system.
    pub event: Event,
    /// The process that ran the hook.
    pub hook_pid: Option<u32>,
    /// The agent runs inside tmux.
    pub tmux: Option<Tmux>,
    /// The agent's subscription limits from its status line, checked by the app: Claude's
    /// `{claudeFiveHour, claudeWeekly}` buckets, or Antigravity's four.
    pub quota: Option<Value>,
    /// What the owner calls the other computer it comes from.
    pub computer: Option<String>,
    /// Only for what it carries, such as `quota`: no session starts or changes.
    pub metadata_only: bool,
    /// The command that just ended ran tests, and they passed or failed.
    pub tests_passed: Option<bool>,
    /// The question Claude Desktop shows at the end of a turn.
    pub turn_ask: Option<TurnAsk>,
    /// What Kimi asks permission for in its terminal.
    pub asks_for: Option<String>,
}

/// What the hook knew of tmux, to find the terminal behind its server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tmux {
    pub socket: Option<String>,
    pub server: Option<u32>,
    /// Such as `%7`.
    pub pane: Option<String>,
}

/// The pane named by the terminal: `{ kind, id, socket }`.
fn pane(value: &Value) -> Option<Pane> {
    let id = value["id"].as_str()?;
    let socket = value["socket"].as_str();
    match value["kind"].as_str()? {
        "orca" => Pane::orca(id),
        "herdr" => Pane::herdr(id, socket),
        "cmux" => Pane::cmux(id, socket),
        _ => None,
    }
}

impl Tmux {
    fn read(tmux: &Value, pane: &Value) -> Option<Self> {
        let tmux = tmux.as_str()?;
        let server = tmux
            .split(',')
            .nth(1)
            .and_then(|pid| pid.trim().parse().ok());
        let pane = pane.as_str().filter(|pane| {
            let digits = pane.strip_prefix('%').unwrap_or_default();
            (1..=9).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())
        });
        Some(Self {
            socket: focus::tmux_socket_from_env(tmux),
            server: server.filter(|pid| *pid > 1),
            pane: pane.map(str::to_owned),
        })
    }
}

#[derive(Deserialize)]
struct Body {
    state: String,
    event: String,
    session_id: String,
    agent_id: String,
    hook_pid: Option<u32>,
    prompt_id: Option<String>,
    tool_name: Option<String>,
    tool_use_id: Option<String>,
    #[serde(default)]
    tool_use_ids: Vec<String>,
    subagent_id: Option<String>,
    subagent_lifecycle_source: Option<String>,
    session_start_source: Option<String>,
    claude_entrypoint: Option<String>,
    #[serde(default)]
    final_text: bool,
    #[serde(default)]
    background_tasks_count: u32,
    background_subagents_count: Option<u32>,
    #[serde(default)]
    session_crons_count: u32,
    #[serde(default)]
    stop_hook_active: bool,
    turn_id: Option<String>,
    #[serde(default)]
    subagent_session: bool,
    #[serde(default)]
    internal_thread: bool,
    #[serde(default)]
    temporary_chat: Option<bool>,
    #[serde(default, deserialize_with = "hint")]
    display_hint: Hint,
    // Only shown: a strange value here does not spoil the event.
    #[serde(default)]
    session_title: Value,
    #[serde(default)]
    folder: Value,
    #[serde(default)]
    cwd: Value,
    #[serde(default)]
    model: Value,
    #[serde(default)]
    claude_quota: Value,
    #[serde(default)]
    antigravity_quota: Value,
    #[serde(default)]
    metadata_only: bool,
    #[serde(default)]
    test_result: Value,
    #[serde(default)]
    claude_turn_ask: Value,
    #[serde(default)]
    asks_for: Value,
    #[serde(default)]
    context_usage: Value,
    #[serde(default)]
    tmux: Value,
    #[serde(default)]
    tmux_pane: Value,
    #[serde(default)]
    pane: Value,
}

fn name(value: &Value) -> Option<String> {
    let text = value.as_str()?.trim();
    (!text.is_empty()).then(|| text.chars().take(MAX_NAME).collect())
}

fn turn_ask(value: &Value) -> Option<TurnAsk> {
    let actions = value["actions"].as_array().into_iter().flatten();
    let labels = actions.filter_map(Value::as_str).map(str::to_owned);
    TurnAsk::new(value["ask"].as_str()?, labels)
}

/// An absolute folder, without control characters.
fn path(value: &Value) -> Option<String> {
    let text = value.as_str()?;
    // One that starts with `/` may be another computer's, also on Windows.
    let full = text.starts_with('/') || std::path::Path::new(text).is_absolute();
    let fine = full && text.len() <= 4096 && !text.chars().any(char::is_control);
    fine.then(|| text.to_string())
}

fn context(value: &Value) -> Option<ContextUsage> {
    let count = |name: &str| {
        let count = value.get(name)?.as_f64()?;
        (count >= 0.0).then(|| count.round() as u64)
    };
    let usage = ContextUsage {
        used: count("used"),
        limit: count("limit").filter(|limit| *limit > 0),
        percent: count("percent").map(|percent| percent.min(100) as u8),
    };
    (usage.used.is_some() || usage.percent.is_some()).then_some(usage)
}

/// `null` takes back what was said before, and a missing field says nothing.
fn hint<'de, D: Deserializer<'de>>(input: D) -> Result<Hint, D::Error> {
    let text = Option::<String>::deserialize(input)?;
    Ok(text.map_or(Hint::Clear, Hint::Set))
}

impl Report {
    /// `Ok(None)` is a good request from an agent we do not follow.
    /// `is_custom` tells the custom applications the owner registered.
    pub(crate) fn parse(body: &[u8], is_custom: &dyn Fn(&str) -> bool) -> Result<Option<Self>, ()> {
        let body: Body = serde_json::from_slice(body).map_err(drop)?;
        let state = State::from_name(&body.state).ok_or(())?;
        let ids = [&body.session_id, &body.event, &body.agent_id];
        let optional = [
            &body.prompt_id,
            &body.tool_name,
            &body.tool_use_id,
            &body.subagent_id,
            &body.session_start_source,
            &body.turn_id,
        ];
        let hint = match &body.display_hint {
            Hint::Set(hint) => Some(hint),
            Hint::Keep | Hint::Clear => None,
        };
        let fine = ids
            .into_iter()
            .chain(optional.into_iter().flatten())
            .chain(&body.tool_use_ids)
            .chain(hint)
            .all(|id| is_id(id));
        if body.tool_use_ids.len() > MAX_BATCH || !fine {
            return Err(());
        }
        if !is_followed(&body.agent_id, is_custom) {
            return Ok(None);
        }
        let event = Event {
            desktop: body.claude_entrypoint.as_deref() == Some("claude-desktop"),
            start_source: body.session_start_source,
            subagent: body.subagent_id,
            synthetic_subagent: body.subagent_lifecycle_source.as_deref() == Some("synthetic-tool"),
            tool: body.tool_name,
            tool_use: body.tool_use_id,
            prompt: body.prompt_id,
            batch: body.tool_use_ids,
            final_text: body.final_text,
            background_tasks: body.background_tasks_count,
            background_subagents: body.background_subagents_count,
            session_crons: body.session_crons_count,
            stop_hook_active: body.stop_hook_active,
            hint: body.display_hint,
            title: name(&body.session_title),
            folder: name(&body.folder),
            cwd: path(&body.cwd),
            context: context(&body.context_usage),
            model: name(&body.model).filter(|model| !model.chars().any(char::is_control)),
            turn: body.turn_id,
            subagent_session: body.subagent_session,
            internal: body.internal_thread,
            pane: pane(&body.pane),
            temporary: body.temporary_chat,
            ..Event::new(&body.agent_id, &body.session_id, &body.event, state)
        };
        Ok(Some(Self {
            event,
            hook_pid: body.hook_pid,
            tmux: Tmux::read(&body.tmux, &body.tmux_pane),
            quota: Some(if body.agent_id == "antigravity-cli" {
                body.antigravity_quota
            } else {
                body.claude_quota
            })
            .filter(Value::is_object),
            computer: None,
            metadata_only: body.metadata_only,
            turn_ask: turn_ask(&body.claude_turn_ask),
            asks_for: name(&body.asks_for),
            tests_passed: match body.test_result.as_str() {
                Some("pass") => Some(true),
                Some("fail") => Some(false),
                _ => None,
            },
        }))
    }
}

fn is_id(text: &str) -> bool {
    !text.is_empty() && text.len() <= MAX_ID && !text.chars().any(char::is_control)
}

/// An agent of the table, or a registered custom application, as the original's
/// `resolveHookAgentId`.
fn is_followed(agent: &str, is_custom: &dyn Fn(&str) -> bool) -> bool {
    agents::registry::find(agent).is_some() || (is_custom_id(agent) && is_custom(agent))
}

/// `custom-<name>-<12 hex digits>`, as `src/custom-applications.js` makes them.
pub fn is_custom_id(id: &str) -> bool {
    agents::custom::is_id(id)
}
