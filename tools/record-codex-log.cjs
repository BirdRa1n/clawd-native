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

function dayDir(now) {
  const d = new Date(now);
  const pad = (n) => String(n).padStart(2, "0");
  return path.join(home, ".codex/sessions", String(d.getFullYear()), pad(d.getMonth() + 1), pad(d.getDate()));
}

const meta = (ts) => ({ timestamp: ts, type: "session_meta",
  payload: { id: THREAD, cwd: "/work/demo-project", originator: "codex_cli_rs", source: "cli" } });
const ev = (ts, type, extra = {}) => ({ timestamp: ts, type: "event_msg", payload: { type, ...extra } });
const item = (ts, type, extra = {}) => ({ timestamp: ts, type: "response_item", payload: { type, ...extra } });

// Each step appends `lines` (or a raw piece of text) and polls once.
function stories(t) {
  const at = (s) => new Date(t + s * 1000).toISOString();
  const old = (s) => new Date(t - 3600 * 1000 + s * 1000).toISOString();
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
    const fileName = name === "text_turn"
      ? `rollout-2026-12-21T10-00-00-${THREAD}_${TURN}.jsonl`
      : `rollout-2026-12-21T10-00-00-${THREAD}.jsonl`;
    const file = path.join(dir, fileName);
    fs.writeFileSync(file, "");
    const emitted = [];
    const monitor = new CodexLogMonitor(codex, (sessionId, state, event, extra) => {
      emitted.push({ session: sessionId, state, event, folder: extra && extra.cwd ? path.basename(extra.cwd) : null,
        headless: !!(extra && extra.headless) });
    }, {});
    monitor._startedAtMs = now - 500;
    monitor._poll();
    const recorded = [];
    for (const step of steps) {
      const text = Array.isArray(step) ? step.map((l) => JSON.stringify(l) + "\n").join("") : step.raw;
      fs.appendFileSync(file, text);
      const future = new Date(Date.now() + 1000);
      fs.utimesSync(file, future, future);
      const before = emitted.length;
      monitor._poll();
      await new Promise((r) => setTimeout(r, 5));
      monitor._poll();
      recorded.push({ append: text, emitted: emitted.slice(before) });
    }
    monitor.stop();
    out.cases[name] = { file: fileName, started_ms_before_now: 500, now_ms: now, steps: recorded };
  }
  fs.writeFileSync(OUT, JSON.stringify(out, null, 2) + "\n");
  fs.rmSync(home, { recursive: true, force: true });
  for (const [name, c] of Object.entries(out.cases)) {
    console.log(name, c.steps.map((s) => s.emitted.map((e) => `${e.state}/${e.event}`).join(",") || "-").join(" | "));
  }
}

main().catch((error) => { console.error(error); process.exit(1); });
