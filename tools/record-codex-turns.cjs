// Records the original's Codex turn rule (src/server-codex-official-turns.js) for invented event
// sequences, for crates/core/tests/codex.rs. `answer` stands for a non-empty
// `assistant_last_output`: this version only sends whether there is one.
// Usage: node tools/record-codex-turns.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const { resolveCodexOfficialHookState } = require(path.join(upstream, "src/server-codex-official-turns.js"));

const STATES = {
  SessionStart: "idle", UserPromptSubmit: "thinking", PreToolUse: "working", PostToolUse: "working",
  PreCompact: "sweeping", PostCompact: "sweeping", Interrupt: "idle", Stop: "codex-turn-end",
  SessionEnd: "sleeping",
};

const e = (event, fields = {}) => ({ event, session: "a", turn: "t1", ...fields });

const SCENARIOS = {
  turn_with_tool: [e("SessionStart", { turn: null }), e("UserPromptSubmit"), e("PreToolUse"), e("PostToolUse"), e("Stop")],
  turn_with_answer_only: [e("UserPromptSubmit"), e("Stop", { answer: true })],
  quiet_stop: [e("UserPromptSubmit"), e("Stop")],
  interrupted: [e("UserPromptSubmit"), e("PreToolUse"), e("Interrupt"), e("Stop")],
  stop_hook_active: [e("UserPromptSubmit"), e("PreToolUse"), e("Stop", { stop_hook_active: true }), e("Stop")],
  compaction: [e("UserPromptSubmit"), e("PreCompact"), e("PostCompact"), e("Stop", { answer: true })],
  stop_without_turn_id: [e("UserPromptSubmit", { turn: null }), e("PreToolUse", { turn: null }), e("Stop", { turn: null }), e("Stop", { turn: null, answer: true })],
  subagent: [e("UserPromptSubmit", { role: "subagent" }), e("PreToolUse", { role: "subagent" }), e("Stop", { role: "subagent", answer: true })],
  two_sessions: [e("UserPromptSubmit"), e("UserPromptSubmit", { session: "b" }), e("PreToolUse", { session: "b" }), e("Stop"), e("Stop", { session: "b" })],
  two_turns: [e("UserPromptSubmit"), e("PreToolUse"), e("Stop"), e("UserPromptSubmit", { turn: "t2" }), e("Stop", { turn: "t2" })],
  tool_before_prompt: [e("PostToolUse", { turn: "t9" }), e("Stop", { turn: "t9" })],
};

const classifier = { registerSession: (_id, { hookPayload }) => hookPayload.codex_session_role || "unknown" };
const out = {};
for (const [name, steps] of Object.entries(SCENARIOS)) {
  const turns = new Map();
  out[name] = steps.map((step) => {
    const data = {
      agent_id: "codex", hook_source: "codex-official", event: step.event, session_id: step.session,
      ...(step.turn ? { turn_id: step.turn } : {}),
      ...(step.answer ? { assistant_last_output: "done" } : {}),
      ...(step.stop_hook_active ? { stop_hook_active: true } : {}),
      ...(step.role ? { codex_session_role: step.role } : {}),
    };
    const result = resolveCodexOfficialHookState(data, STATES[step.event], turns, classifier);
    return { step, state: result.state, drop: result.drop, headless: !!result.headless };
  });
}
const target = path.join(__dirname, "../crates/core/tests/codex_cases.json");
fs.writeFileSync(target, JSON.stringify(out, null, 2) + "\n");
console.log(`${Object.keys(out).length} scenarios -> ${path.relative(process.cwd(), target)}`);
