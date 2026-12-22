// Records what the original's Codex log reader (agents/codex-log-monitor.js) reports for invented
// rollout files, for crates/agents/tests/codex_log.rs. Runs in a temporary home: never the real
// ~/.codex.
// Usage: node tools/record-codex-log.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const os = require("os");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const OUT = path.join(__dirname, "../crates/agents/tests/codex_log_cases.json");
const home = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-codex-log-"));
process.env.HOME = home;
process.env.USERPROFILE = home;
process.env.CODEX_HOME = path.join(home, ".codex");

const CodexLogMonitor = require(path.join(upstream, "agents/codex-log-monitor.js"));
const codex = require(path.join(upstream, "agents/codex.js"));

const THREAD = "0199a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";
const TURN = "0199a1b2-c3d4-7e5f-8a9b-ffffffffffff";
const CHILD = "0199a1b2-c3d4-7e5f-8a9b-cccccccccccc";
const rollout = (thread) => `rollout-2026-12-21T10-00-00-${thread}.jsonl`;

function dayDir(now) {
  const d = new Date(now);
  const pad = (n) => String(n).padStart(2, "0");
  return path.join(home, ".codex/sessions", String(d.getFullYear()), pad(d.getMonth() + 1), pad(d.getDate()));
}

const meta = (ts) => ({ timestamp: ts, type: "session_meta",
  payload: { id: THREAD, cwd: "/work/demo-project", originator: "codex_cli_rs", source: "cli" } });
const ev = (ts, type, extra = {}) => ({ timestamp: ts, type: "event_msg", payload: { type, ...extra } });
const item = (ts, type, extra = {}) => ({ timestamp: ts, type: "response_item", payload: { type, ...extra } });

const plan = (ts, call, states) => item(ts, "function_call", { name: "update_plan", call_id: call,
  arguments: JSON.stringify({ plan: states.map((status) => ({ step: "secret step", status })) }) });
const ask = (ts, call) => item(ts, "function_call", { name: "request_user_input", call_id: call,
  arguments: JSON.stringify({ questions: [
    { id: "a", header: "  Colour\n ", question: "Which  one?", options: [{ label: "Red", description: "warm" }, { label: " " }, { label: "Blue" }, { label: "Lost" }], isOther: true },
    { question: "" }, { question: "x".repeat(300) }, { question: "a fourth is dropped" }] }) });
const childMeta = (ts) => ({ timestamp: ts, type: "session_meta", payload: { id: CHILD, cwd: "/work/demo-project",
  source: { subagent: { thread_spawn: { parent_thread_id: THREAD, depth: 1 } } } } });
const child = (lines) => ({ file: rollout(CHILD), lines });
const LIMITS = { limit_id: "codex", primary: { used_percent: 12, window_minutes: 300, resets_at: 1800000000 },
  secondary: { used_percent: 40, window_minutes: 10080, resets_at: 1800500000 } };

// Each step appends `lines` (or a raw piece of text) and polls once.
function stories(t) {
  const at = (s) => new Date(t + s * 1000).toISOString();
  const old = (s) => new Date(t - 3600 * 1000 + s * 1000).toISOString();
  const ancient = (s) => new Date(t - 25 * 3600 * 1000 + s * 1000).toISOString();
  return {
    tool_turn: [
      [meta(at(0))],
      [ev(at(1), "task_started", { turn_id: "t1" })],
      [ev(at(2), "user_message", { message: "secret words" })],
      [item(at(3), "function_call", { name: "shell", call_id: "c1", arguments: "{}" })],
      [ev(at(4), "exec_command_end", { call_id: "c1" })],
      [ev(at(5), "exec_command_end", { call_id: "c2" })],
      [item(at(6), "function_call", { name: "shell", call_id: "c3", arguments: "{}" })],
      [ev(at(7), "task_complete", { turn_id: "t1" })],
    ],
    text_turn: [
      [meta(at(0)), ev(at(1), "task_started", { turn_id: "t1" })],
      [ev(at(2), "agent_message", { message: "secret answer" })],
      [ev(at(3), "task_complete", { turn_id: "t1" })],
    ],
    quiet_turn: [
      [meta(at(0)), ev(at(1), "task_started", { turn_id: "t1" })],
      [ev(at(2), "token_count", {})],
      [ev(at(3), "task_complete", { turn_id: "t1" })],
    ],
    aborted_and_compacted: [
      [meta(at(0)), ev(at(1), "task_started", { turn_id: "t1" })],
      [item(at(2), "custom_tool_call", { name: "apply_patch", call_id: "c1" })],
      [ev(at(3), "turn_aborted", { turn_id: "t1" })],
      [ev(at(4), "task_started", { turn_id: "t2" })],
      [ev(at(5), "context_compacted", {})],
      [item(at(6), "web_search_call", {})],
      [ev(at(7), "guardian_assessment", {})],
      [ev(at(8), "task_complete", { turn_id: "t2" })],
    ],
    history_is_not_replayed: [
      [meta(old(0)), ev(old(1), "task_started", { turn_id: "t0" }),
        item(old(2), "function_call", { name: "shell", call_id: "c0" }), ev(old(3), "task_complete", { turn_id: "t0" })],
      [ev(at(1), "task_started", { turn_id: "t1" })],
      [ev(at(2), "task_complete", { turn_id: "t1" })],
    ],
    plan_and_context: [
      [meta(at(0)), ev(at(1), "task_started", { turn_id: "t1" })],
      [plan(at(2), "p1", ["completed", "in_progress", "pending"])],
      [ev(at(3), "token_count", { info: { last_token_usage: { total_tokens: 5000 }, model_context_window: 20000 } })],
      [item(at(4), "function_call", { name: "shell", call_id: "c1", arguments: "{}" })],
      [plan(at(5), "p2", ["completed", "completed", "completed"])],
      [item(at(6), "function_call", { name: "update_plan", call_id: "p3", arguments: "{broken" })],
      [plan(at(7), "p4", ["completed", "pending"])],
      [ev(at(8), "task_complete", { turn_id: "t1" })],
      [ev(at(9), "token_count", { total_tokens: 7000 })],
      [ev(at(10), "task_started", { turn_id: "t2" })],
      [plan(at(11), "p5", ["completed", "unknown"])],
      [ev(at(12), "token_count", { info: null })],
    ],
    titles: [
      [meta(at(0)), ev(at(1), "task_started", { turn_id: "t1" })],
      [{ timestamp: at(2), type: "turn_context", payload: { model: "gpt-x", summary: "auto" } }],
      [{ timestamp: at(3), type: "turn_context", payload: { model: "gpt-x", summary: "  A summary  " } }],
      [ev(at(4), "user_message", { message: "secret words" })],
      { index: [{ id: THREAD, thread_name: " First name " }, { id: CHILD, thread_name: "Another" }] },
      { index: [{ id: THREAD, thread_name: "Second name" }] },
      [ev(at(5), "task_complete", { turn_id: "t1" })],
    ],
    limits: [
      [meta(at(0)), ev(at(1), "task_started", { turn_id: "t1" })],
      [ev(at(2), "token_count", { rate_limits: LIMITS })],
      [ev(old(2), "token_count", { rate_limits: LIMITS })],
      [ev(at(3), "token_count", { total_tokens: 10, rate_limits: LIMITS })],
    ],
    question: [
      [meta(at(0)), ev(at(1), "task_started", { turn_id: "t1" })],
      [ask(at(2), "q1")],
      [item(at(3), "function_call_output", { call_id: "other", output: "x" })],
      [item(at(4), "function_call_output", { call_id: "q1", output: "secret answer" })],
      [ask(at(5), "q2")],
      [ev(at(6), "task_complete", { turn_id: "t1" })],
      [item(at(7), "function_call_output", { call_id: "q2" })],
      [ev(at(8), "task_started", { turn_id: "t2" }), ask(at(9), "q3")],
      [ev(at(10), "turn_aborted", { turn_id: "t2" })],
      [item(at(11), "function_call", { name: "request_user_input", call_id: "q4", arguments: "{\"questions\":[]}" })],
    ],
    question_open_at_start: [
      { initial: [meta(old(0)), ev(old(1), "task_started", { turn_id: "t0" }), ask(old(2), "q0"),
        item(old(3), "function_call_output", { call_id: "q0" }), ask(old(4), "q1")] },
      [item(at(4), "function_call_output", { call_id: "q1" })],
    ],
    question_too_old_at_start: [
      { initial: [meta(ancient(0)), ev(ancient(1), "task_started", { turn_id: "t0" }), ask(ancient(2), "q0")] },
    ],
    subagent: [
      [meta(at(0)), ev(at(1), "task_started", { turn_id: "t1" })],
      child([childMeta(at(2)), ev(at(1), "task_started", { turn_id: "t1" }), ev(at(3), "task_started", { turn_id: "c1" })]),
      child([item(at(4), "function_call", { name: "shell", call_id: "c1", arguments: "{}" })]),
      child([ev(at(4), "agent_reasoning", { text: "secret thought" })]),
      child([ask(at(5), "q1")]),
      child([ev(at(6), "task_complete", { turn_id: "c1" })]),
      child([ev(at(6), "exec_command_end", { call_id: "late" })]),
      child([ev(at(7), "task_started", { turn_id: "c2" })]),
      child([ev(at(8), "turn_aborted", { turn_id: "c2" })]),
      [ev(at(9), "task_complete", { turn_id: "t1" })],
    ],
    other_helper_threads: [
      [{ ...meta(at(0)), payload: { ...meta(at(0)).payload, source: { subagent: "review" } } }],
      [ev(at(1), "task_started", { turn_id: "t1" })],
      [item(at(2), "function_call", { name: "shell", call_id: "c1", arguments: "{}" })],
      [ev(at(3), "task_complete", { turn_id: "t1" })],
    ],
    a_line_in_two_pieces: [
      [meta(at(0))],
      { raw: JSON.stringify(ev(at(1), "task_started", { turn_id: "t1" })).slice(0, 30) },
      { raw: JSON.stringify(ev(at(1), "task_started", { turn_id: "t1" })).slice(30) + "\n" },
      { raw: "not json\n" },
      [ev(at(2), "task_complete", { turn_id: "t1" })],
    ],
  };
}

async function main() {
  const out = { thread: THREAD, cases: {} };
  const now = Date.now();
  for (const [name, steps] of Object.entries(stories(now))) {
    fs.rmSync(path.join(home, ".codex"), { recursive: true, force: true });
    const dir = dayDir(now);
    fs.mkdirSync(dir, { recursive: true });
    const fileName = name === "text_turn" ? `rollout-2026-12-21T10-00-00-${THREAD}_${TURN}.jsonl` : rollout(THREAD);
    const emitted = [];
    const details = (extra) => ({
      title: extra.sessionTitle || null,
      context: extra.contextUsage ? [extra.contextUsage.used, extra.contextUsage.limit ?? null] : null,
      plan: extra.planProgress ? [extra.planProgress.completed, extra.planProgress.total] : null,
    });
    // The clock of the subagents' rules, past every line of the story.
    const monitor = new CodexLogMonitor(codex, (session, state, event, extra) => {
      if (event === "event_msg:token_count" || event === "session_index:title") {
        emitted.push({ kind: "details", session, details: details(extra), quota: !!(extra.codexQuota || extra.codexSparkQuota) });
        return;
      }
      emitted.push({ kind: "state", session, state, event, folder: extra.cwd ? path.basename(extra.cwd) : null,
        headless: extra.headless === true, details: details(extra) });
    }, {
      now: () => now + 60_000,
      onUserInputRequest: (session, request) => emitted.push({ kind: "question", session, call: request.callId, questions: request.questions }),
      onUserInputResolved: (session, call) => emitted.push({ kind: "answered", session, call }),
      onSubagentActivity: (parent, activity) => emitted.push({ kind: "child", parent, child: activity.childId,
        turn: activity.turnId, phase: activity.phase, at_ms_after_now: activity.occurredAt - now }),
    });
    monitor._startedAtMs = now - 500;
    const write = (file, text) => {
      fs.appendFileSync(path.join(dir, file), text);
      const future = new Date(Date.now() + 1000);
      fs.utimesSync(path.join(dir, file), future, future);
    };
    write(fileName, "");
    if (!steps[0].initial) monitor._poll();
    const recorded = [];
    for (const step of steps) {
      const whole = (lines) => lines.map((l) => JSON.stringify(l) + "\n").join("");
      const text = step.raw ?? whole(Array.isArray(step) ? step : step.initial || step.lines || step.index);
      const file = step.file || fileName;
      if (step.index) fs.appendFileSync(path.join(home, ".codex/session_index.jsonl"), text);
      else write(file, text);
      const before = emitted.length;
      monitor._poll();
      await new Promise((r) => setTimeout(r, 5));
      monitor._poll();
      recorded.push({ ...(step.index ? { index: true } : step.file ? { file } : {}), ...(step.initial ? { initial: true } : {}),
        append: text, emitted: emitted.slice(before) });
    }
    monitor._onSubagentActivity = null;
    monitor.stop();
    out.cases[name] = { file: fileName, started_ms_before_now: 500, now_ms: now, steps: recorded };
  }
  fs.writeFileSync(OUT, JSON.stringify(out, null, 2) + "\n");
  fs.rmSync(home, { recursive: true, force: true });
  for (const [name, c] of Object.entries(out.cases)) {
    console.log(name, c.steps.map((s) => s.emitted.map((e) => e.kind === "state" ? `${e.state}/${e.event}${e.headless ? "(h)" : ""}${e.details.plan ? " plan" + e.details.plan : ""}${e.details.title ? " '" + e.details.title + "'" : ""}` : [e.kind, e.call || e.phase || JSON.stringify(e.details), e.quota ? "quota" : ""].join(" ")).join(",") || "-").join(" | "));
  }
}

main().catch((error) => { console.error(error); process.exit(1); });
