//! The same events must give the same pictures as the original, at the same times. The files come
//! from `tools/record-states.cjs`.

use clawd_core::{Event, Hint, Machine, Rules, SessionView, Shown, State, hud};
use serde::Deserialize;

#[derive(Deserialize)]
struct Trace {
    until: u64,
    tolerance_ms: u64,
    /// The drawings the owner switched off.
    #[serde(default)]
    off: Vec<String>,
    steps: Vec<Step>,
    shown: Vec<Entry>,
    listed: Vec<Listed>,
}

/// What the HUD says about each session, latest first: `id:badge:event`.
#[derive(Deserialize)]
struct Listed {
    at: u64,
    sessions: String,
}

#[derive(Deserialize)]
struct Step {
    at: u64,
    #[serde(flatten)]
    op: Op,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Op {
    Event { event: Box<Input> },
    Cursor,
    Dnd { on: bool },
    Gone { pid: u32 },
}

#[derive(Deserialize)]
struct Entry {
    at: u64,
    state: String,
    tier: usize,
    #[serde(default)]
    hint: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Input {
    session: String,
    name: String,
    state: String,
    headless: bool,
    agent_pid: Option<u32>,
    source_pid: Option<u32>,
    start_source: Option<String>,
    subagent: Option<String>,
    synthetic: bool,
    tool: Option<String>,
    tool_use: Option<String>,
    prompt: Option<String>,
    batch: Vec<String>,
    final_text: bool,
    background_tasks: u32,
    background_subagents: Option<u32>,
    hook_active: bool,
    #[serde(deserialize_with = "hint")]
    hint: Hint,
}

/// `null` and a missing field are not the same.
fn hint<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Hint, D::Error> {
    let text = Option::<String>::deserialize(input)?;
    Ok(text.map_or(Hint::Clear, Hint::Set))
}

impl From<Input> for Event {
    fn from(input: Input) -> Self {
        Self {
            headless: input.headless,
            agent_pid: input.agent_pid,
            source_pid: input.source_pid,
            start_source: input.start_source,
            subagent: input.subagent,
            synthetic_subagent: input.synthetic,
            tool: input.tool,
            tool_use: input.tool_use,
            prompt: input.prompt,
            batch: input.batch,
            final_text: input.final_text,
            background_tasks: input.background_tasks,
            background_subagents: input.background_subagents,
            stop_hook_active: input.hook_active,
            hint: input.hint,
            ..Self::new(
                "claude-code",
                &input.session,
                &input.name,
                State::from_name(&input.state).expect("a known state"),
            )
        }
    }
}

/// Every timer runs on time, as in the app.
fn wait(
    machine: &mut Machine,
    until: u64,
    seen: &mut Vec<(u64, Shown)>,
    listed: &mut Vec<(u64, String)>,
) {
    while let Some(at) = machine.next_wake().filter(|at| *at <= until) {
        seen.extend(machine.tick(at).map(|shown| (at, shown)));
        list(machine, at, listed);
    }
}

fn list(machine: &Machine, at: u64, listed: &mut Vec<(u64, String)>) {
    let sessions = machine.snapshot().sessions;
    let text = |s: &&SessionView| {
        let badge = format!("{:?}", s.badge).to_lowercase();
        let event = if s.event.is_empty() { "null" } else { &s.event };
        format!("{}:{badge}:{event}", s.id)
    };
    let text: Vec<String> = hud::visible(&sessions).iter().map(text).collect();
    let text = text.join(" ");
    // Two steps at the same moment are one.
    listed.retain(|(before, _)| *before != at);
    if listed.last().map_or("", |(_, last)| last) != text {
        listed.push((at, text));
    }
}

#[test]
fn matches_the_original() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/traces");
    let mut failures = Vec::new();
    let mut count = 0;
    for file in std::fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        let trace: Trace = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let design = || vec!["claude-design".to_string()];
        let rules = Rules {
            hints: design(),
            completion_hints: design(),
            off: (trace.off.iter())
                .filter_map(|n| State::from_name(n))
                .collect(),
            ..Rules::default()
        };
        let mut machine = Machine::new(rules, 0);
        let mut seen = Vec::new();
        let mut listed = Vec::new();
        for Step { at, op } in trace.steps {
            wait(&mut machine, at, &mut seen, &mut listed);
            let shown = match op {
                Op::Event { event } => machine.on_event((*event).into(), at),
                Op::Cursor => machine.on_cursor(at),
                Op::Dnd { on } => machine.set_do_not_disturb(on, at),
                Op::Gone { pid } => machine.on_process_gone(pid, at),
            };
            seen.extend(shown.map(|shown| (at, shown)));
            list(&machine, at, &mut listed);
        }
        wait(&mut machine, trace.until, &mut seen, &mut listed);

        // The recorder looks once a second at the long ones, where the original's sweep can be
        // late twice: when a session settles and when it is forgotten.
        let slack = if trace.until > 60_000 {
            2 * trace.tolerance_ms + 1_000
        } else {
            trace.tolerance_ms
        };
        let same_list = listed.len() == trace.listed.len()
            && (listed.iter().zip(&trace.listed)).all(|((at, sessions), expected)| {
                *sessions == expected.sessions && at.abs_diff(expected.at) <= slack
            });
        if !same_list {
            let theirs = trace.listed.iter().map(|l| (l.at, l.sessions.clone()));
            failures.push(format!(
                "{} lists\n  original {:?}\n  ours     {listed:?}",
                path.file_stem().unwrap().display(),
                theirs.collect::<Vec<_>>(),
            ));
        }

        let same = seen.len() == trace.shown.len()
            && seen
                .iter()
                .zip(&trace.shown)
                .all(|((at, shown), expected)| {
                    State::from_name(&expected.state) == Some(shown.state)
                        && (shown.tier == expected.tier || expected.hint)
                        && shown.hint.is_some() == expected.hint
                        && at.abs_diff(expected.at) <= trace.tolerance_ms
                });
        if !same {
            let star = |hint| if hint { "*" } else { "" };
            let list = |entries: Vec<String>| entries.join(" ");
            failures.push(format!(
                "{}\n  original {}\n  ours     {}",
                path.file_stem().unwrap().display(),
                list(
                    trace
                        .shown
                        .iter()
                        .map(|e| format!("{}:{}x{}{}", e.at, e.state, e.tier, star(e.hint)))
                        .collect()
                ),
                list(
                    seen.iter()
                        .map(|(at, s)| format!(
                            "{at}:{:?}x{}{}",
                            s.state,
                            s.tier,
                            star(s.hint.is_some())
                        ))
                        .collect()
                ),
            ));
        }
        count += 1;
    }
    assert!(count >= 23, "the recordings are there");
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}
