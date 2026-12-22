"use strict";

const assert = require("node:assert/strict");
const { spawn } = require("node:child_process");
const fs = require("node:fs");
const http = require("node:http");
const os = require("node:os");
const path = require("node:path");
const { after, before, beforeEach, test } = require("node:test");

const HOOK = path.join(__dirname, "..", "clawd-native-hook.js");

let home;
let server;
let received;
let hang = false;

before(async () => {
  home = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-hook-"));
  server = http.createServer((request, response) => {
    let body = "";
    request.on("data", (chunk) => { body += chunk; });
    request.on("end", () => {
      received.push({ request, body: JSON.parse(body) });
      if (!hang) response.end();
    });
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
});

after(() => {
  server.closeAllConnections();
  server.close();
  fs.rmSync(home, { recursive: true, force: true });
});

beforeEach(() => {
  received = [];
  hang = false;
  writeRuntime({ app: "clawd-native", port: server.address().port, ownerPid: process.pid });
});

function writeRuntime(content) {
  const folder = path.join(home, ".clawd-native");
  fs.mkdirSync(folder, { recursive: true });
  fs.writeFileSync(path.join(folder, "runtime.json"), JSON.stringify(content));
}

function run(event, payload, env = {}) {
  const started = Date.now();
  return new Promise((resolve) => {
    const child = spawn(process.execPath, [HOOK, event], {
      env: { PATH: process.env.PATH, HOME: home, USERPROFILE: home, ...env },
    });
    let output = "";
    child.stdout.on("data", (chunk) => { output += chunk; });
    child.stderr.on("data", (chunk) => { output += chunk; });
    child.on("close", (code) => resolve({ code, output, ms: Date.now() - started }));
    child.stdin.end(typeof payload === "string" ? payload : JSON.stringify(payload));
  });
}

async function report(event, payload, env) {
  const result = await run(event, { session_id: "s", ...payload }, env);
  assert.deepEqual([result.code, result.output], [0, ""], "silent and successful");
  return received[0]?.body;
}

const STATES = {
  SessionStart: "idle",
  SessionEnd: "sleeping",
  UserPromptSubmit: "thinking",
  PreToolUse: "working",
  PostToolUse: "working",
  PostToolUseFailure: "error",
  Stop: "attention",
  StopFailure: "error",
  SubagentStart: "juggling",
  SubagentStop: "working",
  PreCompact: "sweeping",
  PostCompact: "thinking",
  Notification: "notification",
  Elicitation: "notification",
};

for (const [event, state] of Object.entries(STATES)) {
  test(`${event} is ${state}`, async () => {
    const body = await report(event, {});
    assert.deepEqual(
      [body.event, body.state, body.session_id, body.agent_id],
      [event, state, "s", "claude-code"],
    );
    assert.equal(body.hook_pid, process.pid, "the process that ran the hook");
    assert.equal(received[0].request.method, "POST");
    assert.equal(received[0].request.url, "/state");
    assert.equal(received[0].request.headers["content-type"], "application/json");
  });
}

test("sends the model's name", async () => {
  await run("SessionStart", { session_id: "s1", model: "claude-opus" });
  assert.equal(received[0].body.model, "claude-opus");
});

test("sends ids but no content", async () => {
  const secret = "do-not-send";
  const body = await report("PreToolUse", {
    prompt: secret,
    cwd: "/work/project",
    transcript_path: secret,
    tool_input: { command: secret },
    tool_name: "Bash",
    tool_use_id: "t",
    prompt_id: "p",
    agent_id: "sub",
  });
  assert.equal(JSON.stringify(body).includes(secret), false);
  assert.deepEqual(
    [body.tool_name, body.tool_use_id, body.prompt_id, body.subagent_id],
    ["Bash", "t", "p", "sub"],
  );
  assert.equal(body.folder, "project", "the name of the folder for the HUD");
  assert.equal(body.cwd, "/work/project", "the folder itself, for the session history");
});

function transcript(...entries) {
  const file = path.join(home, "transcript.jsonl");
  fs.writeFileSync(file, entries.map((entry) => JSON.stringify(entry)).join("\n"));
  return file;
}

test("names the session by its title, never by what was typed", async () => {
  const typed = { type: "user", message: { content: "do-not-send" } };
  let transcript_path = transcript(typed);
  let body = await report("UserPromptSubmit", { transcript_path, prompt: "do-not-send" });
  assert.equal(JSON.stringify(body).includes("do-not-send"), false);
  assert.equal(body.session_title, undefined);

  received = [];
  transcript_path = transcript(
    { type: "custom-title", customTitle: "  Given\n name " }, { type: "ai-title", aiTitle: "Made up" },
    { type: "ai-title", aiTitle: "Other", sessionId: "other" },
  );
  assert.equal((await report("PreToolUse", { transcript_path })).session_title, "Given name");

  received = [];
  transcript_path = transcript({ type: "ai-title", aiTitle: "x".repeat(100) });
  body = await report("PreToolUse", { transcript_path });
  assert.equal(body.session_title, `${"x".repeat(79)}\u2026`);

  received = [];
  body = await report("PreToolUse", { transcript_path, session_title: "From the payload" });
  assert.equal(body.session_title, "From the payload");
});

test("context usage matches the original", async (t) => {
  const upstream = path.join(__dirname, "../../../clawd-on-desk/hooks/context-usage.js");
  const answer = (model, usage, more) => ({ type: "assistant", message: { model, usage }, ...more });
  const some = { input_tokens: 10, cache_read_input_tokens: 40_000, cache_creation_input_tokens: 9_990 };
  const cases = [
    [[answer("claude-opus-5", some)], { used: 50_000, limit: 1_000_000, percent: 5 }],
    [[answer("claude-opus-5-5", some)], { used: 50_000 }],
    [[answer("claude-haiku-4-5-20251001", some)], { used: 50_000, limit: 200_000, percent: 25 }],
    [[answer("us.anthropic.claude-sonnet-4-5-20250929-v1:0", some)], { used: 50_000, limit: 200_000, percent: 25 }],
    [[answer("claude-opus-4-5[1m]", some)], { used: 50_000, limit: 1_000_000, percent: 5 }],
    [[answer("claude-opus-4-8", some)], { used: 50_000, limit: 1_000_000, percent: 5 }],
    [[answer("claude-sonnet-4", { input_tokens: 900_000 })], { used: 900_000, limit: 200_000, percent: 100 }],
    [[answer("something-else", some)], { used: 50_000 }],
    [[answer("claude-opus-5", some), answer("claude-opus-5", { input_tokens: 7 }, { isSidechain: true })],
      { used: 50_000, limit: 1_000_000, percent: 5 }],
    [[answer("claude-opus-5", some), answer("<synthetic>", { input_tokens: 0 }, { isApiErrorMessage: true })],
      { used: 50_000, limit: 1_000_000, percent: 5 }],
    [[{ type: "user" }], undefined],
  ];
  for (const [entries, expected] of cases) {
    received = [];
    const body = await report("PostToolUse", { transcript_path: transcript(...entries) });
    assert.deepEqual(body.context_usage, expected, JSON.stringify(entries));
    if (fs.existsSync(upstream)) {
      const { source, ...theirs } = require(upstream).extractClaudeContextUsageFromEntries(entries, "s") ?? {};
      assert.deepEqual(expected ?? {}, theirs, "as the original");
    } else {
      t.diagnostic("the original is not beside this repository");
    }
  }
});

test("launching an agent starts a subagent", async () => {
  for (const tool of ["Task", "Agent"]) {
    received = [];
    const body = await report("PreToolUse", { tool_name: tool, tool_use_id: "t" });
    assert.deepEqual(
      [body.event, body.state, body.subagent_lifecycle_source],
      ["SubagentStart", "juggling", "synthetic-tool"],
    );
  }
});

test("the question at the end of a turn is told, and nothing else of the box", async () => {
  const ask = (input) => {
    received = [];
    return report("PreToolUse", { tool_name: "mcp__ccd_turn__wrap_up", tool_input: input });
  };
  const input = { ask: ` ${"é".repeat(400)}`, recap: "secret", actions: [{ label: "Yes" }, { action: "commit" }, { label: " No " }] };
  const body = await ask(input);
  assert.equal(Array.from(body.claude_turn_ask.ask).length, 300);
  assert.deepEqual(body.claude_turn_ask.actions, ["Yes", "No"]);
  assert.ok(!JSON.stringify(body).includes("secret"));
  assert.equal((await ask({ recap: "done" })).claude_turn_ask, undefined);
  received = [];
  const other = await report("PreToolUse", { tool_name: "Bash", tool_input: { ask: "x" } });
  assert.equal(other.claude_turn_ask, undefined);
});

test("clear sweeps and says why the next session started", async () => {
  assert.equal((await report("SessionEnd", { reason: "clear" })).state, "sweeping");
  received = [];
  assert.equal((await report("SessionStart", { source: "clear" })).session_start_source, "clear");
});

test("a manual compaction ends in idle", async () => {
  assert.equal((await report("PostCompact", { trigger: "manual" })).state, "idle");
});

test("only /design is named", async () => {
  const typed = { expansion_type: "slash_command", command_name: "design" };
  const body = await report("UserPromptExpansion", { ...typed, command_args: "secret" });
  assert.deepEqual([body.state, body.display_hint], ["thinking", "claude-design"]);
  assert.ok(!JSON.stringify(body).includes("secret"));
  received = [];
  assert.equal(await report("UserPromptExpansion", { ...typed, command_name: "review" }), undefined);
  assert.equal(await report("UserPromptExpansion", { ...typed, expansion_type: "skill" }), undefined);

  assert.equal((await report("UserPromptSubmit", { prompt: "secret" })).display_hint, null);
  received = [];
  assert.ok(!("display_hint" in await report("UserPromptSubmit", { prompt: " /design a logo" })));
});

test("a batch names its tools", async () => {
  const tool_calls = [{ tool_use_id: "a", tool_input: "x" }, { tool_use_id: "b" }];
  const body = await report("PostToolBatch", { prompt_id: "p", tool_calls });
  assert.deepEqual([body.state, body.tool_use_ids], ["thinking", ["a", "b"]]);
  received = [];
  assert.equal(await report("PostToolBatch", { tool_calls }), undefined, "no prompt");
  assert.equal(await report("PostToolBatch", { prompt_id: "p", tool_calls: [{}] }), undefined);
  assert.equal(
    await report("PostToolBatch", { prompt_id: "p", tool_calls, agent_id: "sub" }),
    undefined,
    "a subagent's batch says nothing about the main turn",
  );
});

test("a stop counts what still runs", async () => {
  const body = await report("Stop", {
    background_tasks: [{ type: "shell" }, { type: "Subagent" }],
    session_crons: [{}],
    stop_hook_active: true,
  });
  assert.deepEqual(
    [body.background_tasks_count, body.background_subagents_count, body.session_crons_count],
    [2, 1, 1],
  );
  assert.equal(body.stop_hook_active, true);
  received = [];
  assert.equal("background_subagents_count" in (await report("Stop", {})), false);
});

function transcript(...entries) {
  const file = path.join(home, "transcript.jsonl");
  const lines = entries.map((entry) => JSON.stringify({ sessionId: "s", ...entry }));
  fs.writeFileSync(file, `${lines.join("\n")}\n`);
  return file;
}

const user = { type: "user", message: { content: "hi" } };
const answer = { type: "assistant", message: { content: [{ type: "text", text: "done" }] } };
const failure = { ...answer, isApiErrorMessage: true, error: "rate_limit" };

test("a stop after an API error is an error", async () => {
  const stop = (...entries) => report("Stop", { transcript_path: transcript(...entries) });
  const body = await stop(user, failure);
  assert.deepEqual([body.event, body.state], ["ApiError", "error"]);
  received = [];
  assert.equal((await stop(failure, user, answer)).event, "Stop", "an old error");
});

test("a stop says whether there is an answer", async () => {
  const stop = (...entries) => report("Stop", { transcript_path: transcript(...entries) });
  assert.equal((await stop(user, answer)).final_text, true);
  received = [];
  assert.equal((await stop(answer, user)).final_text, undefined, "the answer of an older turn");
  received = [];
  assert.equal((await stop(user, { ...answer, isSidechain: true })).final_text, undefined);
  received = [];
  assert.equal((await report("Stop", { last_assistant_message: "done" })).final_text, true);
});

test("the desktop app is recognised", async () => {
  const body = await report("SessionStart", {}, { CLAUDE_CODE_ENTRYPOINT: "claude-desktop" });
  assert.equal(body.claude_entrypoint, "claude-desktop");
});

test("tmux is named for terminal focus", async () => {
  const env = { TMUX: "/private/tmp/tmux-501/default,1234,0", TMUX_PANE: "%7" };
  const body = await report("SessionStart", {}, env);
  assert.equal(body.tmux, env.TMUX);
  assert.equal(body.tmux_pane, "%7");
  received = [];
  const outside = await report("SessionStart", {});
  assert.equal(outside.tmux, undefined);
  assert.equal(outside.tmux_pane, undefined);
  received = [];
  const odd = await report("SessionStart", {}, { TMUX: "x".repeat(5000), TMUX_PANE: "7; rm" });
  assert.equal(odd.tmux, undefined);
  assert.equal(odd.tmux_pane, undefined);
});

const { terminalIn } = require("../clawd-native-agent-hook.js");
const TERMINAL = `term_${"0f".repeat(16)}`;
const PANES = [
  [{ TERM_PROGRAM: "Orca", ORCA_PANE_KEY: "t:l" }, { kind: "orca", id: "t:l" }],
  [{ TERM_PROGRAM: "iTerm.app", ORCA_PANE_KEY: "t:l" }, undefined],
  [{ TERM_PROGRAM: "Orca", ORCA_PANE_KEY: "t:l", KITTY_WINDOW_ID: "1" }, undefined],
  [{ HERDR_ENV: "1", HERDR_PANE_ID: "w5:p4", HERDR_SOCKET_PATH: "/tmp/h" }, { kind: "herdr", id: "w5:p4", socket: "/tmp/h" }],
  [{ HERDR_ENV: "1", HERDR_PANE_ID: "w5:p4", TMUX: "/tmp/t,1,0" }, undefined],
  [{ TERM_PROGRAM: "cmux", CMUX_TUI_TERMINAL_ID: TERMINAL }, { kind: "cmux", id: TERMINAL }],
  [{ TERM_PROGRAM: "ghostty", CMUX_TUI_TERMINAL_ID: TERMINAL }, undefined],
  [{ TERM_PROGRAM: "ghostty", CMUX_TUI_TERMINAL_ID: TERMINAL, CMUX_TUI_CODEX_WRAPPER_ACTIVE: "1" }, { kind: "cmux", id: TERMINAL }],
];

test("the pane is named by terminals that have one", async () => {
  for (const [env, want] of PANES) {
    const clean = { TERM_PROGRAM: "", TMUX: "", KITTY_WINDOW_ID: "", ...env };
    received = [];
    assert.deepEqual((await report("SessionStart", {}, clean)).pane, want, JSON.stringify(env));
    const other = terminalIn(env).pane;
    assert.deepEqual(other && JSON.parse(JSON.stringify(other)), want, JSON.stringify(env));
  }
});

test("both hook scripts find the terminal the same way", () => {
  const text = (name) => {
    const all = fs.readFileSync(path.join(__dirname, "..", name), "utf8");
    return all.slice(all.indexOf("const INNER_TERMINALS"), all.indexOf("\n}\n", all.indexOf("function terminalIn")));
  };
  assert.equal(text("clawd-native-hook.js"), text("clawd-native-agent-hook.js"));
});

test("other agents that read Claude's settings are left out", async () => {
  assert.equal(await report("Stop", {}, { GROK_HOOK_EVENT: "Stop" }), undefined);
  assert.equal(await report("Stop", { cursor_version: "3.0" }), undefined);
});

test("bad input sends nothing", async () => {
  for (const [event, input] of [["Stop", "{"], ["Stop", ""], ["Stop", "[]"], ["Stop", {}], ["Nope", { session_id: "s" }]]) {
    const result = await run(event, input);
    assert.deepEqual([result.code, result.output], [0, ""]);
  }
  assert.equal(received.length, 0);
});

test("ends quickly without the app", async () => {
  fs.rmSync(path.join(home, ".clawd-native"), { recursive: true });
  assert.ok((await run("Stop", { session_id: "s" })).ms < 1000, "never started");
  writeRuntime({ app: "clawd-native", port: 1, ownerPid: process.pid });
  assert.ok((await run("Stop", { session_id: "s" })).ms < 1000, "nobody listens");
});

test("does not post to another app or after a crash", async () => {
  const port = server.address().port;
  writeRuntime({ app: "clawd-on-desk", port, ownerPid: process.pid });
  await run("Stop", { session_id: "s" });
  writeRuntime({ app: "clawd-native", port, ownerPid: 2 ** 30 });
  await run("Stop", { session_id: "s" });
  assert.equal(received.length, 0);
});

test("a stuck app does not hold the agent", async () => {
  hang = true;
  assert.ok((await run("PreToolUse", { session_id: "s" })).ms < 1000);
});

test("says how the tests went, and nothing else of them", async () => {
  const cases = [
    ["PostToolUse", "cargo test", "test result: ok. 3 passed; 0 failed", "pass"],
    ["PostToolUse", "cd app && npm test", "2 failed, 3 passed", "fail"],
    ["PostToolUse", "FOO=1 npx vitest", "✓ works", "pass"],
    ["PostToolUse", 'echo "run npm test"', "3 passed", undefined],
    ["PostToolUse", "npm test", "no idea", undefined],
    ["PostToolUseFailure", "cd app && pytest -q", "", "fail"],
    // The build may be what failed.
    ["PostToolUseFailure", "make && npm test", "exit code 2", undefined],
    ["PostToolUseFailure", "npm test; make", "# fail 2", "fail"],
  ];
  for (const [event, command, output, result] of cases) {
    received = [];
    await run(event, {
      session_id: "s1", tool_name: "Bash", tool_input: { command }, tool_response: { stdout: output },
    });
    const [{ body }] = received;
    assert.equal(body.test_result, result, command);
    const sent = JSON.stringify(body);
    assert.ok(!sent.includes(command) && (!output || !sent.includes(output)));
  }
});
