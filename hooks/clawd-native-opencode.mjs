// Tells the pet what OpenCode or MiMo Code is doing, from inside it: a plugin core that maps
// OpenCode's events to the pet's states. Sends ids, states and tool names only, never what was
// written; a permission it asks for also goes, whole, to show it in the pet's bubble. The answer
// goes back to OpenCode, which asks by itself all the while.
//
// Adapted from hooks/opencode-family-plugin/core.mjs of https://github.com/rullerzhou-afk/clawd-on-desk
// SPDX-License-Identifier: AGPL-3.0-only
//
// The plugin itself is a folder with one `index.mjs` per agent, which has one export only:
// OpenCode's loader calls every export of a plugin module.
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";

const APP = "clawd-native";
const TIMEOUT_MS = 100;
const ASK_MS = 590_000;
const MAX_ASK = 400_000;

function text(value) {
  return typeof value === "string" && value.trim() ? value.trim().slice(0, 256) : "";
}

function sessionOf(event) {
  const props = event.properties || {};
  return text(props.sessionID) || text(props.info && props.info.id) || text(props.part && props.part.sessionID);
}

/** `{ state, event }` for an OpenCode event, or `null` to say nothing. */
export function translate(event, parents) {
  if (!event || typeof event.type !== "string") return null;
  const props = event.properties || {};
  switch (event.type) {
    case "session.created":
      return { state: "idle", event: "SessionStart" };
    case "session.status":
      return props.status && props.status.type === "busy" ? { state: "thinking", event: "UserPromptSubmit" } : null;
    case "message.part.updated": {
      const part = props.part;
      if (!part || typeof part !== "object") return null;
      if (part.type === "compaction") return { state: "sweeping", event: "PreCompact" };
      if (part.type !== "tool") return null;
      const status = part.state && part.state.status;
      if (status === "running") return { state: "working", event: "PreToolUse", tool: text(part.tool) };
      if (status === "completed") return { state: "working", event: "PostToolUse", tool: text(part.tool) };
      if (status === "error") return { state: "error", event: "PostToolUseFailure", tool: text(part.tool) };
      return null;
    }
    case "session.compacted":
      return { state: "sweeping", event: "PreCompact" };
    case "session.idle":
      // A subagent's session ends quietly.
      return parents.has(sessionOf(event)) ? { state: "sleeping", event: "SessionEnd" } : { state: "attention", event: "Stop" };
    case "session.error":
      return { state: "error", event: "StopFailure" };
    case "session.deleted":
    case "server.instance.disposed":
      return { state: "sleeping", event: "SessionEnd" };
    default:
      return null;
  }
}

function readPort() {
  try {
    const file = path.join(os.homedir(), ".clawd-native", "runtime.json");
    const { app, port, ownerPid } = JSON.parse(fs.readFileSync(file, "utf8"));
    if (app !== APP || !Number.isInteger(port) || port < 1 || port > 65535) return null;
    process.kill(ownerPid, 0);
    return port;
  } catch {
    return null;
  }
}

function post(body) {
  const port = readPort();
  if (!port) return;
  const request = http.request({ host: "127.0.0.1", port, path: "/state", method: "POST", timeout: TIMEOUT_MS,
    headers: { "Content-Type": "application/json" } }, (response) => response.resume());
  request.on("timeout", () => request.destroy());
  request.on("error", () => {});
  request.end(JSON.stringify(body));
}

/** `allow`, `deny`, or `null` for anything but a clear answer of the app. */
export function decisionFrom(text) {
  try {
    const output = JSON.parse(text).hookSpecificOutput;
    const behavior = output.hookEventName === "PermissionRequest" && output.decision.behavior;
    return behavior === "allow" || behavior === "deny" ? behavior : null;
  } catch {
    return null;
  }
}

/** Asks the app, until `signal` says that nobody waits any more. */
function askApp(body, signal) {
  return new Promise((resolve) => {
    const port = readPort();
    const data = JSON.stringify(body);
    // What would be cut could hide what is allowed: OpenCode asks instead.
    if (!port || signal.aborted || Buffer.byteLength(data) > MAX_ASK) return resolve(null);
    const request = http.request({ host: "127.0.0.1", port, path: "/permission", method: "POST", signal,
      headers: { "Content-Type": "application/json" } }, (response) => {
      let text = "";
      response.on("data", (chunk) => { if (text.length < 65536) text += chunk; });
      response.on("end", () => resolve(response.statusCode === 200 ? decisionFrom(text) : null));
      response.on("error", () => resolve(null));
    });
    const timer = setTimeout(() => request.destroy(), ASK_MS);
    request.on("error", () => resolve(null));
    request.on("close", () => { clearTimeout(timer); resolve(null); });
    request.end(data);
  });
}

function question(agent, session, tool, input) {
  return { hook_event_name: "PermissionRequest", agent_id: agent, session_id: `${agent}:${session || "default"}`,
    tool_name: tool || "unknown", tool_input: input };
}

/** The plugin for `agent`: what an `index.mjs` exports. */
export function createPlugin(agent) {
  return (ctx = {}, deliver = post, ask = askApp) => plugin(agent, ctx, deliver, ask);
}

/** `{ state, event }` for an event of OpenCode 2, or `null` to say nothing. */
export function translateV2(type, data) {
  switch (type) {
    case "session.created":
      return { state: "idle", event: "SessionStart" };
    case "session.status": {
      const status = data && data.status && data.status.type;
      if (status === "idle") return { state: "attention", event: "Stop" };
      return status === "busy" ? { state: "thinking", event: "UserPromptSubmit" } : null;
    }
    case "session.step.started":
    case "session.reasoning.started":
    case "session.text.started":
      return { state: "thinking", event: "UserPromptSubmit" };
    case "session.tool.called":
      return { state: "working", event: "PreToolUse" };
    case "session.tool.success":
      return { state: "working", event: "PostToolUse" };
    case "session.tool.failed":
    case "session.tool.error":
      return { state: "error", event: "PostToolUseFailure" };
    case "session.step.ended":
      return data && data.finish === "stop" ? { state: "attention", event: "Stop" } : null;
    case "session.execution.succeeded":
      return { state: "attention", event: "Stop" };
    case "session.execution.interrupted":
    case "session.execution.failed":
    case "session.error":
      return { state: "error", event: "StopFailure" };
    case "session.deleted":
      return { state: "sleeping", event: "SessionEnd" };
    default:
      return null;
  }
}

/** The plugin for OpenCode 2, which wants `{ id, setup }` and runs in a service of its own. */
export function createPluginV2(agent, deliver = post, ask = askApp) {
  let stop = null;
  return {
    id: `clawd-native-${agent}`,
    async setup(ctx) {
      // Loaded again: the one before goes quiet.
      if (stop) stop();
      const life = new AbortController();
      stop = () => life.abort();
      const parents = new Set();
      const last = new Map();
      const asked = new Map();
      const handle = (envelope) => {
        const type = envelope && envelope.type;
        const data = (envelope && (envelope.data || envelope.properties)) || {};
        const session = text(data.sessionID) || text(data.info && data.info.id);
        if (type === "session.created" && text(data.parentID)) parents.add(session);
        let mapped = translateV2(type, data);
        if (!mapped || !session) return;
        const ended = mapped.event === "Stop" || mapped.event === "StopFailure" || mapped.event === "SessionEnd";
        if (ended && asked.has(session)) asked.get(session).abort();
        // A subagent's session ends quietly.
        if (parents.has(session) && mapped.event === "Stop") mapped = { state: "sleeping", event: "SessionEnd" };
        const key = `${mapped.event}/${mapped.state}/${text(data.id)}`;
        if (last.get(session) === key) return;
        last.set(session, key);
        if (mapped.event === "SessionEnd") last.delete(session);
        const place = text(envelope.location && envelope.location.directory);
        // No process: this one is the service, which has no window.
        deliver({ agent_id: agent, event: mapped.event, state: mapped.state, session_id: `${agent}:${session}`,
          tool_name: text(data.tool) || text(data.name) || undefined, cwd: place || undefined,
          folder: place ? path.basename(place).slice(0, 80) : undefined, subagent_session: parents.has(session) });
      };
      if (ctx && ctx.event && typeof ctx.event.subscribe === "function") {
        (async () => {
          for await (const envelope of ctx.event.subscribe({ signal: life.signal })) {
            if (life.signal.aborted) return;
            try { handle(envelope); } catch {}
          }
        })().catch(() => {});
      }
      let registered = null;
      if (ctx && ctx.permission && typeof ctx.permission.hook === "function") {
        const evaluate = async (event) => {
          if (life.signal.aborted || !event || event.effect !== "ask") return;
          const session = text(event.sessionID);
          const turn = asked.get(session) || new AbortController();
          if (turn.signal.aborted) asked.delete(session);
          const wait = turn.signal.aborted ? new AbortController() : turn;
          asked.set(session, wait);
          try {
            const answer = await ask(question(agent, session, text(event.action),
              { resources: Array.isArray(event.resources) ? event.resources : [] }), AbortSignal.any([life.signal, wait.signal]));
            // Without a clear answer the effect stays: OpenCode asks.
            if (answer && !life.signal.aborted && !wait.signal.aborted && event.effect === "ask") event.effect = answer;
          } catch {}
        };
        // Not awaited: the events must not wait for it.
        registered = Promise.resolve().then(() => ctx.permission.hook("evaluate", evaluate)).catch(() => null);
      }
      return async () => {
        life.abort();
        const hook = await registered;
        try {
          if (typeof hook === "function") await hook();
          else if (hook && typeof hook.dispose === "function") await hook.dispose();
        } catch {}
      };
    },
  };
}

function plugin(agent, ctx, deliver, ask) {
  const asks = new Map();
  const answer = async (props) => {
    const id = text(props.id);
    const client = ctx.client && ctx.client._client;
    if (!id || asks.has(id) || !client || typeof client.post !== "function") return;
    const wait = new AbortController();
    asks.set(id, wait);
    try {
      const input = { ...(props.metadata && typeof props.metadata === "object" ? props.metadata : {}) };
      if (Array.isArray(props.patterns) && props.patterns.length) input.patterns = props.patterns;
      const decision = await ask(question(agent, text(props.sessionID), text(props.permission), input), wait.signal);
      if (!decision || wait.signal.aborted) return;
      await client.post({
        url: `/permission/${encodeURIComponent(id)}/reply`,
        query: ctx.directory ? { directory: ctx.directory } : undefined,
        body: { reply: decision === "allow" ? "once" : "reject" },
        headers: { "Content-Type": "application/json" },
      });
    } finally {
      // Kept a while: the same question arrives once for each folder.
      setTimeout(() => asks.delete(id), 60_000).unref();
    }
  };
  const parents = new Set();
  const last = new Map();
  const folder = text(ctx.directory) ? path.basename(ctx.directory).slice(0, 80) : undefined;
  let lastSession = "";
  return {
    event: async ({ event }) => {
      try {
        if (event && event.type === "permission.asked") {
          answer(event.properties || {}).catch(() => {});
          return;
        }
        if (event && event.type === "permission.replied") {
          // Answered in OpenCode: the bubble goes.
          const wait = asks.get(text(event.properties && event.properties.requestID));
          if (wait) wait.abort();
          return;
        }
        if (event && event.type === "session.created" && event.properties && event.properties.info
          && text(event.properties.info.parentID)) {
          parents.add(text(event.properties.info.id));
        }
        const mapped = translate(event, parents);
        if (!mapped) return;
        const session = sessionOf(event) || lastSession || "default";
        lastSession = session;
        const id = `${agent}:${session}`;
        // A tool's states arrive back to back; the same state twice says nothing new.
        const key = `${mapped.event}/${mapped.state}`;
        if (last.get(id) === key && mapped.event !== "Stop") return;
        last.set(id, key);
        if (mapped.event === "SessionEnd") last.delete(id);
        deliver({ agent_id: agent, event: mapped.event, state: mapped.state, session_id: id,
          tool_name: mapped.tool || undefined, folder, hook_pid: process.pid });
      } catch {}
    },
  };
}
