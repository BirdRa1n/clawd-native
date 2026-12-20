//! The same events must give the same pictures as the original, at the same times. The files come
//! from `tools/record-states.cjs`.

use clawd_core::{Event, Hint, Machine, Rules, Shown, State};
use serde::Deserialize;

#[derive(Deserialize)]
struct Trace {
    until: u64,
    tolerance_ms: u64,
    steps: Vec<Step>,
    shown: Vec<Entry>,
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
fn wait(machine: &mut Machine, until: u64, seen: &mut Vec<(u64, Shown)>) {
    while let Some(at) = machine.next_wake().filter(|at| *at <= until) {
        seen.extend(machine.tick(at).map(|shown| (at, shown)));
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
            ..Rules::default()
        };
        let mut machine = Machine::new(rules, 0);
        let mut seen = Vec::new();
        for Step { at, op } in trace.steps {
            wait(&mut machine, at, &mut seen);
            let shown = match op {
                Op::Event { event } => machine.on_event((*event).into(), at),
                Op::Cursor => machine.on_cursor(at),
                Op::Dnd { on } => machine.set_do_not_disturb(on, at),
                Op::Gone { pid } => machine.on_process_gone(pid, at),
            };
            seen.extend(shown.map(|shown| (at, shown)));
        }
        wait(&mut machine, trace.until, &mut seen);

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
