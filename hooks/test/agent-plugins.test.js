"use strict";

// The plugins that live inside Pi, OMP and OpenCode, against the original's
// (hooks/test/plugins/traces.json, from tools/record-agent-plugins.cjs).

const assert = require("node:assert/strict");
const path = require("node:path");
const { pathToFileURL } = require("node:url");
const { test } = require("node:test");
const trace = require("./plugins/traces.json");
const pi = require("../clawd-native-pi.js");

const ctx = (hasUI) => ({ hasUI, cwd: "/work/demo-project", sessionManager: { getSessionId: () => "s1" } });
const pick = ({ event, state, session_id, tool_name }) => ({ event, state, session_id, tool_name });

for (const agent of ["pi", "omp"]) {
  for (const [story, steps] of Object.entries(trace[agent])) {
    test(`${agent} ${story} reports what the original reports`, async () => {
      const handlers = new Map();
      const posts = [];
      pi.attach({ on: (name, handler) => handlers.set(name, handler) }, agent, (body) => {
        posts.push(body);
        return true;
      });
      for (const step of steps) {
        const before = posts.length;
        const handler = handlers.get(step.event);
        if (handler) await handler(step.native, ctx(step.has_ui));
        const got = posts.slice(before).map(pick);
        assert.deepEqual(got, step.posts.map(pick), `${story}: ${step.event}`);
        for (const body of posts.slice(before)) assert.equal(body.folder, "demo-project");
      }
    });
  }
}

test("opencode maps events as the original", async () => {
  const { createPlugin, translate } = await import(pathToFileURL(path.join(__dirname, "..", "clawd-native-opencode.mjs")));
  const plugin = createPlugin("opencode");
  for (const { event, mapped } of trace.opencode) {
    const got = translate(event, new Set());
    assert.deepEqual(got && { state: got.state, event: got.event }, mapped, event.type);
  }
});

test("opencode reports a session once per change, and a subagent's end quietly", async () => {
  const { createPlugin, translate } = await import(pathToFileURL(path.join(__dirname, "..", "clawd-native-opencode.mjs")));
  const plugin = createPlugin("opencode");
  const posts = [];
  const hooks = plugin({ directory: "/work/demo-project" }, (body) => posts.push(body));
  const tool = (status) => ({ type: "message.part.updated",
    properties: { part: { sessionID: "ses_1", type: "tool", tool: "bash", state: { status } } } });
  for (const event of [
    { type: "session.created", properties: { info: { id: "ses_1" } } },
    { type: "session.created", properties: { info: { id: "ses_2", parentID: "ses_1" } } },
    tool("running"), tool("running"), tool("completed"),
    { type: "message.part.updated", properties: { part: { sessionID: "ses_1", type: "text", text: "secret" } } },
    { type: "session.idle", properties: { sessionID: "ses_2" } },
    { type: "session.idle", properties: { sessionID: "ses_1" } },
  ]) await hooks.event({ event });
  assert.deepEqual(posts.map((p) => `${p.session_id} ${p.event} ${p.state}`), [
    "opencode:ses_1 SessionStart idle",
    "opencode:ses_2 SessionStart idle",
    "opencode:ses_1 PreToolUse working",
    "opencode:ses_1 PostToolUse working",
    "opencode:ses_2 SessionEnd sleeping",
    "opencode:ses_1 Stop attention",
  ]);
  assert.equal(posts[2].tool_name, "bash");
  assert.equal(posts[0].folder, "demo-project");
  assert.ok(!JSON.stringify(posts).includes("secret"));
});

test("a broken event never throws into OpenCode", async () => {
  const { createPlugin, translate } = await import(pathToFileURL(path.join(__dirname, "..", "clawd-native-opencode.mjs")));
  const plugin = createPlugin("opencode");
  const hooks = plugin({}, () => { throw new Error("down"); });
  await hooks.event({ event: { type: "session.created", properties: null } });
  await hooks.event({});
});

test("openclaw maps its hooks as the original", async () => {
  const os = require("node:os");
  const fs = require("node:fs");
  const load = async (text) => {
    // A folder whose package says these are modules, as the installer writes.
    const folder = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-openclaw-"));
    fs.writeFileSync(path.join(folder, "package.json"), '{"type":"module"}');
    fs.writeFileSync(path.join(folder, "index.js"), text);
    try {
      return await import(pathToFileURL(path.join(folder, "index.js")));
    } finally {
      fs.rmSync(folder, { recursive: true, force: true });
    }
  };
  const { attach } = await load(fs.readFileSync(path.join(__dirname, "..", "clawd-native-openclaw.js"), "utf8"));
  const handlers = new Map();
  const posts = [];
  attach({ on: (name, handler) => handlers.set(name, handler) }, (body) => posts.push(body), 30);
  const ctx = { sessionId: "s1", runId: "r1", workspaceDir: "/work/demo-project" };
  const say = (hook, event = {}) => handlers.get(hook)(event, ctx);
  const pause = () => new Promise((resolve) => setTimeout(resolve, 80));

  say("session_start");
  say("model_call_started", { prompt: "secret" });
  say("model_call_ended");
  say("before_tool_call", { toolName: "bash", params: { command: "secret" } });
  await pause();
  say("after_tool_call", { toolName: "bash" });
  say("after_tool_call", { toolName: "bash", error: "secret" });
  say("model_call_ended");
  await pause();
  say("model_call_ended", { outcome: "error", failureKind: "aborted" });
  say("model_call_ended", { outcome: "error", failureKind: "timeout" });
  say("before_compaction");
  say("after_compaction");
  say("session_end", { reason: "reset" });
  say("session_end", { reason: "idle" });
  handlers.get("session_start")(null, undefined);
  assert.deepEqual(posts.map((p) => `${p.event} ${p.state}`), [
    "SessionStart idle",
    "UserPromptSubmit thinking",
    "PreToolUse working",
    "PostToolUse working",
    "PostToolUseFailure error",
    "Stop attention",
    "Stop attention",
    "StopFailure error",
    "PreCompact sweeping",
    "PostCompact attention",
    "SessionEnd sleeping",
    "SessionStart idle",
  ]);
  assert.equal(posts[2].tool_name, "bash");
  assert.equal(posts[0].folder, "demo-project");
  assert.equal(posts.at(-1).session_id, "openclaw:default");
  assert.ok(!JSON.stringify(posts).includes("secret"));
});
