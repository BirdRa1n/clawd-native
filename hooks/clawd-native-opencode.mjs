// Tells the pet what OpenCode or MiMo Code is doing, from inside it: a plugin core that maps
// OpenCode's events to the pet's states. Sends ids, states and tool names only, never what was
// written.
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

/** The plugin for `agent`: what an `index.mjs` exports. */
export function createPlugin(agent) {
  return (ctx = {}, deliver = post) => plugin(agent, ctx, deliver);
}

function plugin(agent, ctx, deliver) {
  const parents = new Set();
  const last = new Map();
  const folder = text(ctx.directory) ? path.basename(ctx.directory).slice(0, 80) : undefined;
  let lastSession = "";
  return {
    event: async ({ event }) => {
      try {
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
