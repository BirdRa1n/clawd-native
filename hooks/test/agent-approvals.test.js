"use strict";

// The plugins that can answer an approval: Hermes Agent, DeepSeek Harness, OpenCode 1 and 2, and
// Copilot CLI's hook. A failure, a delay or a doubt is never an answer.

const assert = require("node:assert/strict");
const { spawn } = require("node:child_process");
const fs = require("node:fs");
const http = require("node:http");
const os = require("node:os");
const path = require("node:path");
const { pathToFileURL } = require("node:url");
const { after, before, beforeEach, test } = require("node:test");

const HOOKS = path.join(__dirname, "..");
const opencode = () => import(pathToFileURL(path.join(HOOKS, "clawd-native-opencode.mjs")));
const said = (behavior, more = {}) => JSON.stringify({
  hookSpecificOutput: { hookEventName: "PermissionRequest", decision: { behavior, ...more } },
});
const DOUBTS = ["", "{}", "not json", said("ask"), said("allow").replace("PermissionRequest", "Other")];
const tick = () => new Promise((resolve) => setTimeout(resolve, 20));

let home;
let server;
let received;
let answer;
let status;

before(async () => {
  home = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "clawd-approvals-")));
  server = http.createServer((request, response) => {
    let body = "";
    request.on("data", (chunk) => { body += chunk; });
    request.on("end", () => {
      received.push({ path: request.url, body: JSON.parse(body) });
      if (request.url !== "/permission") return response.end();
      if (answer === "close") return request.socket.destroy();
      response.statusCode = status;
      response.end(answer);
    });
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  fs.mkdirSync(path.join(home, ".clawd-native"));
});

after(() => {
  server.closeAllConnections();
  server.close();
  fs.rmSync(home, { recursive: true, force: true });
});

beforeEach(() => {
  received = [];
  answer = "{}";
  status = 200;
  fs.writeFileSync(path.join(home, ".clawd-native/runtime.json"),
    JSON.stringify({ app: "clawd-native", port: server.address().port, ownerPid: process.pid }));
});

function run(program, args, stdin = "", env = {}) {
  return new Promise((resolve) => {
    const child = spawn(program, args, { cwd: home, env: { PATH: process.env.PATH, HOME: home, USERPROFILE: home, ...env } });
    let stdout = "";
    let stderr = "";
    child.stdout.on("data", (chunk) => { stdout += chunk; });
    child.stderr.on("data", (chunk) => { stderr += chunk; });
    child.on("error", () => resolve({ code: null }));
    child.on("close", (code) => resolve({ code, stdout: stdout.trim(), stderr }));
    child.stdin.end(stdin);
  });
}

// Copilot CLI

const copilot = (payload) => run(process.execPath,
  [path.join(HOOKS, "clawd-native-agent-hook.js"), "copilot-cli", "permissionRequest"], JSON.stringify(payload));
const ask = { sessionId: "s1", toolName: "bash", toolInput: { command: "ls" } };

test("copilot reads the decision alone", async () => {
  answer = said("allow");
  assert.equal((await copilot(ask)).stdout, '{"behavior":"allow"}');
  assert.deepEqual(received.map((r) => r.path), ["/permission"]);
  assert.equal(received[0].body.agent_id, "copilot-cli");
  assert.deepEqual(received[0].body.tool_input, { command: "ls" });
  answer = said("deny", { message: "no" });
  assert.equal((await copilot({ session_id: "s1", tool_name: "bash", tool_input: {} })).stdout,
    '{"behavior":"deny","message":"no"}');
});

test("copilot hears nothing in doubt", async () => {
  for (const doubt of [...DOUBTS, "close"]) {
    answer = doubt;
    const result = await copilot(ask);
    assert.equal(result.stdout, "", doubt);
    assert.equal(result.code, 0);
  }
  received = [];
  answer = said("allow");
  for (const part of [{ sessionId: "s1", toolName: "bash" }, { ...ask, toolInput: "ls" }, { ...ask, sessionId: "" }]) {
    assert.equal((await copilot(part)).stdout, "");
  }
  assert.equal(received.length, 0, "what cannot be shown is not asked");
});

test("copilot leaves a project's own permission hook alone", async () => {
  answer = said("allow");
  const project = path.join(home, "project/inner");
  fs.mkdirSync(project, { recursive: true });
  assert.equal((await copilot({ ...ask, cwd: project })).stdout, '{"behavior":"allow"}');
  const file = path.join(home, "project/.github/hooks/audit.json");
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, JSON.stringify({ hooks: { permissionRequest: [{ type: "command", bash: "audit" }] } }));
  assert.equal((await copilot({ ...ask, cwd: project })).stdout, "");
});

test("an agent that never closes stdin still gets its answer", async () => {
  const child = spawn(process.execPath, [path.join(HOOKS, "clawd-native-agent-hook.js"), "antigravity-cli", "Stop"],
    { env: { PATH: process.env.PATH, HOME: home, USERPROFILE: home } });
  let stdout = "";
  child.stdout.on("data", (chunk) => { stdout += chunk; });
  await new Promise((resolve) => child.on("close", resolve));
  assert.equal(stdout.trim(), '{"decision":"allow"}');
});

// OpenCode

test("only a clear answer decides", async () => {
  const { decisionFrom } = await opencode();
  assert.equal(decisionFrom(said("allow")), "allow");
  assert.equal(decisionFrom(said("deny")), "deny");
  for (const doubt of DOUBTS) assert.equal(decisionFrom(doubt), null, doubt);
});

test("opencode 1 gets the answer once, and none after answering by itself", async () => {
  const { createPlugin } = await opencode();
  const replies = [];
  const client = { _client: { post: async (request) => replies.push(request) } };
  const asked = [];
  const waits = [];
  const wait = (body, signal) => new Promise((resolve) => { asked.push(body); waits.push({ resolve, signal }); });
  const hooks = createPlugin("opencode")({ directory: "/work/demo", client }, () => {}, wait);
  const event = (id) => ({ event: { type: "permission.asked", properties:
    { id, sessionID: "ses_1", permission: "bash", patterns: ["ls *"], metadata: { command: "ls" } } } });
  await hooks.event(event("a"));
  await hooks.event(event("a"));
  assert.equal(asked.length, 1, "the same question once");
  assert.equal(asked[0].session_id, "opencode:ses_1");
  assert.deepEqual(asked[0].tool_input, { command: "ls", patterns: ["ls *"] });
  waits[0].resolve("allow");
  await tick();
  assert.deepEqual(replies.map((r) => [r.url, r.body.reply]), [["/permission/a/reply", "once"]]);

  await hooks.event(event("b"));
  await hooks.event({ event: { type: "permission.replied", properties: { sessionID: "ses_1", requestID: "b" } } });
  assert.ok(waits[1].signal.aborted, "the bubble goes");
  waits[1].resolve("allow");
  await hooks.event(event("c"));
  waits[2].resolve(null);
  await tick();
  assert.equal(replies.length, 1);
  await hooks.event(event("d"));
  waits[3].resolve("deny");
  await tick();
  assert.equal(replies[1].body.reply, "reject");
});

function service(events) {
  const service = { hooks: [], disposed: 0 };
  service.ctx = {
    event: { subscribe: async function* () { yield* events; } },
    permission: { hook: async (_name, run) => {
      service.hooks.push(run);
      return { dispose: () => { service.disposed += 1; } };
    } },
  };
  return service;
}

test("opencode 2 tells what happens", async () => {
  const { createPluginV2 } = await opencode();
  const posts = [];
  const event = (type, data) => ({ type, data: { sessionID: "ses_1", ...data }, location: { directory: "/work/demo" } });
  const { ctx } = service([
    event("session.created"),
    event("session.created", { sessionID: "ses_2", parentID: "ses_1" }),
    event("session.text.started", { text: "secret" }),
    event("session.text.started"),
    event("session.tool.called", { tool: "bash", input: "secret" }),
    event("session.tool.success", { tool: "bash" }),
    event("session.step.ended", { finish: "tool-calls" }),
    event("session.execution.succeeded", { sessionID: "ses_2" }),
    event("session.execution.succeeded"),
    event("session.unknown"),
    null,
    event("session.deleted"),
  ]);
  const plugin = createPluginV2("opencode", (body) => posts.push(body), async () => null);
  const stop = await plugin.setup(ctx);
  await tick();
  assert.deepEqual(posts.map((p) => `${p.session_id} ${p.event}`), [
    "opencode:ses_1 SessionStart", "opencode:ses_2 SessionStart", "opencode:ses_1 UserPromptSubmit",
    "opencode:ses_1 PreToolUse", "opencode:ses_1 PostToolUse", "opencode:ses_2 SessionEnd",
    "opencode:ses_1 Stop", "opencode:ses_1 SessionEnd",
  ]);
  assert.equal(posts[3].tool_name, "bash");
  assert.equal(posts[0].folder, "demo");
  assert.ok(!JSON.stringify(posts).includes("secret"));
  await stop();
});

test("opencode 2 keeps its own question in doubt, and when unloaded", async () => {
  const { createPluginV2 } = await opencode();
  let reply = "allow";
  let asked = 0;
  const plugin = createPluginV2("opencode", () => {}, async () => {
    asked += 1;
    if (reply instanceof Error) throw reply;
    return reply;
  });
  const one = service([]);
  const stop = await plugin.setup(one.ctx);
  await tick();
  const effect = async (from, run = one.hooks[0]) => {
    const event = { effect: from, sessionID: "ses_1", action: "bash", resources: ["ls"] };
    await run(event);
    return event.effect;
  };
  assert.equal(await effect("ask"), "allow");
  reply = "deny";
  assert.equal(await effect("ask"), "deny");
  reply = null;
  assert.equal(await effect("ask"), "ask");
  reply = new Error("down");
  assert.equal(await effect("ask"), "ask");
  reply = "allow";
  const before = asked;
  assert.equal(await effect("deny"), "deny", "what is already decided is not asked");
  assert.equal(asked, before);
  const two = service([]);
  const stopTwo = await plugin.setup(two.ctx);
  await tick();
  assert.equal(await effect("ask"), "ask", "the one before is quiet");
  assert.equal(await effect("ask", two.hooks[0]), "allow");
  await stop();
  await stopTwo();
  assert.deepEqual([one.disposed, two.disposed], [1, 1]);
  assert.equal(await effect("ask", two.hooks[0]), "ask");
});

// DeepSeek Harness

async function bridge() {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-dsh-"));
  fs.writeFileSync(path.join(folder, "package.json"), '{"type":"module"}');
  fs.copyFileSync(path.join(HOOKS, "clawd-native-dsh.js"), path.join(folder, "index.js"));
  try {
    return await import(pathToFileURL(path.join(folder, "index.js")));
  } finally {
    fs.rmSync(folder, { recursive: true, force: true });
  }
}

function harness() {
  const found = { handlers: new Map(), stop: [], values: {} };
  const context = {
    on: (name, handler) => found.handlers.set(name, handler),
    effect: (make) => found.stop.push(make()),
    approval: {},
    sessionProjections: { snapshot: () => ({ values: found.values }) },
  };
  context.inject = (_names, use) => use(context);
  return Object.assign(found, { context });
}

test("deepseek harness tells what happens, in order", async () => {
  const { apply, contextOf } = await bridge();
  const { handlers, context, values, stop } = harness();
  const posts = [];
  apply(context, {}, async (route, body) => { posts.push({ route, ...body }); return ""; });
  Object.assign(values, { title: "My\ntitle", contextPressure: { projectedTokens: 50, contextWindow: 200 } });
  const session = { id: "s1", header: { cwd: "/work/demo" } };
  const event = (type, data) => handlers.get("session/event")(session, { type, data });
  handlers.get("session/created")(session);
  event("turn/start", { text: "secret" });
  event("tool/call", { name: "bash", input: "secret" });
  event("tool/result", { message: { content: [{ isError: false }] } });
  event("tool/result", { message: { content: [{ isError: true }] } });
  event("turn/end", { reason: { kind: "error" } });
  event("turn/end", { reason: { kind: "done" } });
  event("other");
  handlers.get("session/disposed")(session);
  handlers.get("session/event")(null, null);
  await tick();
  assert.deepEqual(posts.map((p) => p.event), ["SessionStart", "UserPromptSubmit", "PreToolUse", "PostToolUse",
    "PostToolUseFailure", "StopFailure", "Stop", "SessionEnd"]);
  assert.equal(posts[0].session_id, "deepseek-harness:s1");
  assert.equal(posts[0].session_title, "My title");
  assert.equal(posts[0].folder, "demo");
  assert.deepEqual(posts[0].context_usage, { used: 50, limit: 200, percent: 25 });
  assert.equal(contextOf({ projectedTokens: 5 }), undefined);
  assert.ok(!JSON.stringify(posts).includes("secret"));
  stop.forEach((end) => end());
  handlers.get("session/created")(session);
  await tick();
  assert.equal(posts.length, 8, "quiet once unloaded");
});

test("deepseek harness asks by itself in doubt", async () => {
  const { apply } = await bridge();
  const { handlers, context, stop } = harness();
  let reply;
  apply(context, {}, async (route) => {
    if (route !== "/permission") return "";
    if (reply instanceof Error) throw reply;
    return reply;
  });
  const request = { toolName: "bash", callId: "c1", reason: "writes a file", agent: { session: { id: "s1" } } };
  const decide = (more = {}) => handlers.get("approval/request")({ ...request, ...more }, () => "native");
  reply = said("allow");
  assert.equal(await decide(), "allowed-once");
  reply = said("deny");
  assert.equal(await decide(), "rejected");
  for (const doubt of [...DOUBTS, null, new Error("down")]) {
    reply = doubt;
    assert.equal(await decide(), "native", String(doubt));
  }
  reply = said("allow");
  assert.equal(await decide({ signal: AbortSignal.abort() }), "cancelled");
  stop.forEach((end) => end());
  assert.equal(await decide(), "native");
});

// Hermes Agent

const DRIVER = `
import importlib.util, json, sys
spec = importlib.util.spec_from_file_location("plugin", sys.argv[1])
plugin = importlib.util.module_from_spec(spec)
spec.loader.exec_module(plugin)
hooks = {}
class Context:
    def register_hook(self, name, run):
        hooks[name] = run
plugin.register(Context())
print(json.dumps([hooks[name](**kwargs) for name, kwargs in json.load(sys.stdin)]))
plugin._posts.join()
`;

async function hermes(t, steps, env) {
  const result = await run(process.platform === "win32" ? "python" : "python3", ["-B", "-c", DRIVER, path.join(HOOKS, "clawd-native-hermes.py")], JSON.stringify(steps), env);
  if (result.code === null) return t.skip("python3 is missing");
  assert.equal(result.code, 0, result.stderr);
  return JSON.parse(result.stdout);
}

test("hermes tells what happens", async (t) => {
  const s = { session_id: "s1" };
  const results = await hermes(t, [
    ["on_session_start", s],
    ["pre_llm_call", { ...s, task_id: "t1", user_message: "secret" }],
    ["pre_tool_call", { task_id: "t1", tool_name: "terminal", args: { command: "secret" } }],
    ["post_tool_call", { task_id: "t1", tool_name: "terminal", result: '{"exit_code": 0}' }],
    ["post_tool_call", { task_id: "t1", tool_name: "terminal", result: '{"exit_code": 1}' }],
    ["post_tool_call", { task_id: "nobody", tool_name: "terminal" }],
    ["on_session_end", { ...s, completed: false }],
    ["on_session_end", { ...s, completed: false, interrupted: true }],
    ["on_session_finalize", s],
  ], { http_proxy: "http://127.0.0.1:1", HTTP_PROXY: "http://127.0.0.1:1" });
  if (!results) return;
  assert.ok(results.every((result) => result === null), "never in Hermes's way");
  assert.deepEqual(received.map((r) => `${r.body.session_id} ${r.body.event} ${r.body.state}`), [
    "hermes:s1 SessionStart idle", "hermes:s1 UserPromptSubmit thinking", "hermes:s1 PreToolUse working",
    "hermes:s1 PostToolUse working", "hermes:s1 PostToolUseFailure error", "hermes:s1 StopFailure error",
    "hermes:s1 Stop attention", "hermes:s1 SessionEnd sleeping",
  ]);
  assert.ok(!JSON.stringify(received).includes("secret"));
});

const clarify = [["pre_tool_call", { session_id: "s1", tool_name: "clarify", args: { question: "Which?", choices: ["A", "B"] } }]];

test("hermes's question is answered in the bubble, or by hermes", async (t) => {
  answer = said("allow", { updatedInput: { answers: { "Which?": "B" } } });
  const results = await hermes(t, clarify);
  if (!results) return;
  assert.deepEqual(results, [{ action: "block", message: "User selected: B" }]);
  const asked = received.find((r) => r.path === "/permission").body;
  assert.equal(asked.tool_name, "AskUserQuestion");
  assert.deepEqual(asked.tool_input.questions[0].options, [{ label: "A" }, { label: "B" }]);
  answer = said("deny");
  assert.equal((await hermes(t, clarify))[0].message, "User cancelled the clarification");
  for (const doubt of [...DOUBTS, said("allow"), "close"]) {
    answer = doubt;
    assert.deepEqual(await hermes(t, clarify), [null], doubt);
  }
});

test("a hermes tool the user chose to be asked about needs a clear yes", async (t) => {
  const env = { CLAWD_HERMES_PERMISSION_TOOLS: "terminal, write_file" };
  const steps = [["pre_tool_call", { session_id: "s1", tool_name: "terminal", args: { command: "ls" } }]];
  answer = said("allow");
  const results = await hermes(t, steps, env);
  if (!results) return;
  assert.deepEqual(results, [null]);
  answer = said("deny", { message: "not now" });
  assert.deepEqual(await hermes(t, steps, env), [{ action: "block", message: "not now" }]);
  for (const doubt of [...DOUBTS, "close"]) {
    answer = doubt;
    assert.equal((await hermes(t, steps, env))[0].action, "block", doubt);
  }
  answer = said("allow");
  status = 500;
  assert.equal((await hermes(t, steps, env))[0].action, "block", "an error is no yes");
  received = [];
  await hermes(t, steps);
  assert.ok(received.every((r) => r.path === "/state"), "nothing is asked by default");
});
