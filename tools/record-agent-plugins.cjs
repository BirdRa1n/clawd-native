// Records what the original's in-agent plugins report for invented host events, for
// hooks/test/agent-plugins.test.js: Pi's and OMP's extension cores, and OpenCode's event map.
// Usage: node tools/record-agent-plugins.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const OUT = path.join(__dirname, "../hooks/test/plugins/traces.json");

const ctx = (id, hasUI = true) => ({ hasUI, cwd: "/work/demo-project", sessionManager: { getSessionId: () => id } });

const EXTENSION_STORIES = {
  one_turn: [
    ["session_start", {}], ["before_agent_start", {}], ["tool_call", { toolName: "bash", toolCallId: "c1" }],
    ["tool_result", { toolName: "bash", toolCallId: "c1" }], ["tool_call", { toolName: "edit" }],
    ["tool_result", { toolName: "edit", isError: true }], ["session_stop", {}], ["agent_end", {}],
    ["session_before_compact", {}], ["session_compact", {}], ["session_shutdown", {}],
  ],
  continued: [["before_agent_start", {}], ["session_stop", {}], ["agent_end", { willContinue: true }], ["agent_end", {}]],
  switched: [["session_switch", {}], ["session_branch", {}], ["agent_end", {}]],
  print_mode: [["session_start", {}, false], ["before_agent_start", {}, false], ["agent_end", {}, false]],
};

async function extension(file) {
  const core = require(path.join(upstream, "hooks", file));
  const out = {};
  for (const [name, story] of Object.entries(EXTENSION_STORIES)) {
    const handlers = new Map();
    const api = { on: (event, handler) => handlers.set(event, handler) };
    const posts = [];
    core.attach(api, {
      shouldReport: (c) => core.shouldReport(c),
      buildPayload: (options) => {
        const body = core.buildPayload(options);
        return { event: body.event, state: body.state, session_id: body.session_id, tool_name: body.tool_name };
      },
      postState: (payload) => { posts.push(payload); return Promise.resolve(true); },
    });
    out[name] = [];
    for (const [event, native, hasUI] of story) {
      const before = posts.length;
      const handler = handlers.get(event);
      if (handler) await handler(native, ctx("s1", hasUI !== false));
      await new Promise((resolve) => setImmediate(resolve));
      out[name].push({ event, native, has_ui: hasUI !== false, posts: posts.slice(before) });
    }
  }
  return out;
}

const OPENCODE_EVENTS = [
  { type: "session.created", properties: { info: { id: "ses_1" } } },
  { type: "session.status", properties: { sessionID: "ses_1", status: { type: "busy" } } },
  { type: "session.status", properties: { sessionID: "ses_1", status: { type: "idle" } } },
  { type: "message.part.updated", properties: { part: { sessionID: "ses_1", type: "tool", tool: "bash", callID: "c1", state: { status: "pending" } } } },
  { type: "message.part.updated", properties: { part: { sessionID: "ses_1", type: "tool", tool: "bash", callID: "c1", state: { status: "running" } } } },
  { type: "message.part.updated", properties: { part: { sessionID: "ses_1", type: "tool", tool: "bash", callID: "c1", state: { status: "completed" } } } },
  { type: "message.part.updated", properties: { part: { sessionID: "ses_1", type: "tool", tool: "bash", callID: "c2", state: { status: "error" } } } },
  { type: "message.part.updated", properties: { part: { sessionID: "ses_1", type: "compaction" } } },
  { type: "message.part.updated", properties: { part: { sessionID: "ses_1", type: "text", text: "secret" } } },
  { type: "session.compacted", properties: { sessionID: "ses_1" } },
  { type: "session.idle", properties: { sessionID: "ses_1" } },
  { type: "session.idle", properties: { sessionID: "ses_child" } },
  { type: "session.error", properties: { sessionID: "ses_1" } },
  { type: "session.deleted", properties: { info: { id: "ses_1" } } },
  { type: "server.instance.disposed", properties: {} },
  { type: "tui.toast.show", properties: {} },
];

async function opencode() {
  const { createOpencodeFamilyPlugin } = await import(path.join(upstream, "hooks/opencode-family-plugin/core.mjs"));
  const plugin = createOpencodeFamilyPlugin({
    agentId: "opencode", hookSource: "opencode-plugin", logFileName: "x.log", sessionIdPrefix: "opencode:",
  });
  const t = plugin.__test;
  t._sessionParentById.set("ses_child", "ses_1");
  return OPENCODE_EVENTS.map((event) => {
    const mapped = t.translateEvent(event);
    return { event, mapped: mapped ? { state: mapped.state, event: mapped.event } : null };
  });
}

(async () => {
  const out = {
    upstream: "hooks/pi-extension-core.js, hooks/omp-extension-core.js, hooks/opencode-family-plugin/core.mjs",
    pi: await extension("pi-extension-core.js"),
    omp: await extension("omp-extension-core.js"),
    opencode: await opencode(),
  };
  fs.writeFileSync(OUT, JSON.stringify(out, null, 2) + "\n");
  console.log(`-> ${path.relative(process.cwd(), OUT)}`);
  process.exit(0);
})();
