"use strict";

// Replays what the original's hook scripts did (hooks/test/traces, from
// tools/record-agent-hooks.cjs) through clawd-native-agent-hook.js.

const assert = require("node:assert/strict");
const { spawn } = require("node:child_process");
const fs = require("node:fs");
const http = require("node:http");
const os = require("node:os");
const path = require("node:path");
const { after, before, beforeEach, test } = require("node:test");

const HOOK = path.join(__dirname, "..", "clawd-native-agent-hook.js");
const TRACES = path.join(__dirname, "traces");
const { AGENTS } = require(HOOK);
const permission = require(path.join(__dirname, "..", "clawd-native-permission.js"));

// What the pet compares. Titles are left out on purpose: some of the original's hooks name a
// session after the prompt, and ours never sends what was written.
const COMPARED = ["event", "state", "session_id", "agent_id"];

let home;
let server;
let received;
let answer;

before(async () => {
  home = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-agent-hook-"));
  server = http.createServer((request, response) => {
    let body = "";
    request.on("data", (chunk) => { body += chunk; });
    request.on("end", () => {
      received.push({ path: request.url, body: JSON.parse(body) });
      if (request.url === "/permission") {
        if (answer === "hang") return;
        if (answer === "close") return request.socket.destroy();
        response.end(answer);
      } else {
        response.end();
      }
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
  answer = "{}";
  writeRuntime({ app: "clawd-native", port: server.address().port, ownerPid: process.pid });
});

function writeRuntime(content) {
  const folder = path.join(home, ".clawd-native");
  fs.mkdirSync(folder, { recursive: true });
  fs.writeFileSync(path.join(folder, "runtime.json"), JSON.stringify(content));
}

function run(args, stdin, env = {}) {
  const started = Date.now();
  return new Promise((resolve) => {
    const child = spawn(process.execPath, [HOOK, ...args], {
      env: { PATH: process.env.PATH, HOME: home, USERPROFILE: home, ...env },
    });
    let stdout = "";
    let stderr = "";
    child.stdout.on("data", (chunk) => { stdout += chunk; });
    child.stderr.on("data", (chunk) => { stderr += chunk; });
    child.on("close", (code) => resolve({ code, stdout: stdout.trim(), stderr, ms: Date.now() - started }));
    child.stdin.end(typeof stdin === "string" ? stdin : JSON.stringify(stdin));
  });
}

const pick = (body) => Object.fromEntries(COMPARED.map((key) => [key, body[key]]));

for (const file of fs.readdirSync(TRACES).filter((name) => name.endsWith(".json"))) {
  const agent = file.replace(/\.json$/, "");
  const { cases } = JSON.parse(fs.readFileSync(path.join(TRACES, file), "utf8"));
  test(`${agent} posts what the original posts`, async () => {
    assert.ok(AGENTS[agent], `${agent} has a row`);
    for (const recorded of cases) {
      received = [];
      const raw = recorded.argv[0];
      // The hook gives up on a post after 100 ms, as the original, which a busy machine can
      // miss. Only a run where nothing arrived is tried again; what arrives is always compared.
      let result;
      for (let tries = 0; tries < 3; tries += 1) {
        result = await run([agent, raw], recorded.stdin, recorded.env);
        if (received.length > 0 || recorded.posts.length === 0) break;
      }
      assert.equal(result.code, 0, `${raw} succeeds`);
      assert.equal(result.stderr, "", `${raw} says nothing on stderr`);
      const states = received.filter((r) => r.path === "/state").map((r) => r.body);
      assert.deepEqual(states.map(pick), recorded.posts.map(pick), `${agent} ${raw}`);
      const original = recorded.posts[0];
      if (original && original.tool_name) assert.equal(states[0].tool_name, original.tool_name, `${raw} tool`);
      assert.equal(result.stdout, recorded.stdout, `${agent} ${raw} prints`);
      assert.equal(received.some((r) => r.path === "/permission"), recorded.asked_permission, `${raw} asks`);
      for (const body of states) {
        assert.ok(!JSON.stringify(body).includes("secret words"), "never what was written");
        if (body.folder) assert.equal(body.folder, "demo-project");
      }
    }
  });
}

const codexAsk = {
  hook_event_name: "PermissionRequest", session_id: "s-1", tool_name: "shell",
  tool_input: { command: "rm -rf build" }, turn_id: "t-1",
};

test("a permission request carries what the bubble shows", async () => {
  answer = JSON.stringify({ hookSpecificOutput: { hookEventName: "PermissionRequest", decision: { behavior: "allow" } } });
  const result = await run(["codex", "PermissionRequest"], codexAsk);
  assert.deepEqual(received.map((r) => r.path), ["/permission"]);
  assert.deepEqual(received[0].body, {
    hook_event_name: "PermissionRequest", agent_id: "codex", session_id: "codex:s-1", tool_name: "shell",
    tool_input: { command: "rm -rf build" }, turn_id: "t-1",
  });
  assert.equal(result.stdout, answer);
});

test("a deny keeps its message and nothing else", async () => {
  answer = JSON.stringify({ hookSpecificOutput: {
    hookEventName: "PermissionRequest", decision: { behavior: "deny", message: "no", extra: 1 }, other: 2,
  } });
  for (const agent of ["codex", "qwen-code", "zcode"]) {
    const result = await run([agent, "PermissionRequest"], codexAsk);
    assert.deepEqual(JSON.parse(result.stdout), {
      hookSpecificOutput: { hookEventName: "PermissionRequest", decision: { behavior: "deny", message: "no" } },
    });
  }
});

test("anything but a clear answer is no decision", async () => {
  for (const odd of ["", "not json", "{}", '{"behavior":"allow"}',
    JSON.stringify({ hookSpecificOutput: { hookEventName: "PreToolUse", decision: { behavior: "allow" } } }),
    JSON.stringify({ hookSpecificOutput: { hookEventName: "PermissionRequest", decision: { behavior: "ask" } } })]) {
    answer = odd;
    const result = await run(["codex", "PermissionRequest"], codexAsk);
    assert.equal(result.stdout, permission.NO_DECISION, JSON.stringify(odd));
  }
});

test("a closed connection is no decision", async () => {
  answer = "close";
  const result = await run(["qwen-code", "PermissionRequest"], codexAsk);
  assert.equal(result.stdout, permission.NO_DECISION);
});

test("the app not running is no decision, at once", async () => {
  writeRuntime({ app: "clawd-native", port: server.address().port, ownerPid: 999_999_999 });
  const result = await run(["zcode", "PermissionRequest"], codexAsk);
  assert.equal(result.stdout, permission.NO_DECISION);
  assert.equal(received.length, 0);
  assert.ok(result.ms < 2000, `${result.ms} ms`);
});

test("a slow app is no decision when the wait ends", async () => {
  answer = "hang";
  const port = server.address().port;
  const printed = [];
  const write = process.stdout.write;
  process.stdout.write = (text, ...rest) => {
    // The test runner writes here too.
    if (typeof text !== "string") return write.call(process.stdout, text, ...rest);
    printed.push(text);
    if (typeof rest[0] === "function") rest[0]();
    return true;
  };
  try {
    await new Promise((resolve) => permission.ask("codex", "PermissionRequest", codexAsk, {}, port, resolve, 200));
  } finally {
    process.stdout.write = write;
  }
  assert.deepEqual(printed, [`${permission.NO_DECISION}\n`]);
});

test("an unknown tool asks nothing", async () => {
  const result = await run(["codex", "PermissionRequest"], { ...codexAsk, tool_name: "unknown" });
  assert.equal(result.stdout, permission.NO_DECISION);
  assert.equal(received.length, 0);
});

test("ends quickly without the app, and with a bad or empty stdin", async () => {
  fs.rmSync(path.join(home, ".clawd-native", "runtime.json"));
  for (const stdin of ["", "not json", "[]", { session_id: "s" }]) {
    const result = await run(["gemini-cli", "BeforeTool"], stdin);
    assert.equal(result.code, 0);
    assert.equal(result.stdout, '{"decision":"allow"}');
    assert.ok(result.ms < 1500, `${result.ms} ms`);
  }
});

test("an unknown agent or event posts nothing", async () => {
  await run(["nobody", "Stop"], { session_id: "s" });
  await run(["gemini-cli", "Unknown"], { session_id: "s" });
  assert.equal(received.length, 0);
});

test("Kimi tells what it asks for, and its other events that it was answered", async () => {
  const ask = { session_id: "s", tool_name: "Bash", display: { command: "x".repeat(900) }, action: "run" };
  await run(["kimi-cli", "PermissionRequest"], ask);
  assert.equal(received.at(-1).body.asks_for, "x".repeat(200));
  await run(["kimi-cli", "PermissionRequest"], { session_id: "s", action: "write a file" });
  assert.equal(received.at(-1).body.asks_for, "write a file");
  await run(["kimi-cli", "PermissionResult"], { session_id: "s", decision: "approved" });
  assert.deepEqual([received.at(-1).body.event, received.at(-1).body.asks_for], ["PermissionResult", undefined]);
});
