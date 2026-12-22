// OpenClaw plugin that tells the pet what OpenClaw is doing. Sends event names, tool names, the
// folder's name and the agent's own name; never what was written, nor a tool's input.
//
// Adapted from hooks/openclaw-plugin/index.js of
// https://github.com/rullerzhou-afk/clawd-on-desk
// SPDX-License-Identifier: AGPL-3.0-only
import { readFileSync } from "node:fs";
import { request } from "node:http";
import { homedir } from "node:os";
import { basename, join } from "node:path";

const APP = "clawd-native";
/// A model call that ends may be followed by a tool: only silence means the turn is over.
export const STOP_DEBOUNCE_MS = 1500;
const POST_TIMEOUT_MS = 1000;
const MAX_TEXT = 256;
const HOOKS = [
  "session_start",
  "model_call_started",
  "model_call_ended",
  "before_tool_call",
  "after_tool_call",
  "before_compaction",
  "after_compaction",
  "session_end",
];

function first(...values) {
  const found = values.find((value) => typeof value === "string" && value.trim());
  return found ? found.replace(/\p{Cc}+/gu, " ").trim().slice(0, MAX_TEXT) : undefined;
}

/** What a hook means: `[event, state]`, `"later"` for a turn that may be over, or `null`. */
export function translate(hook, event = {}) {
  switch (hook) {
    case "session_start":
      return ["SessionStart", "idle"];
    case "model_call_started":
      return ["UserPromptSubmit", "thinking"];
    case "before_tool_call":
      return ["PreToolUse", "working"];
    case "after_tool_call":
      return event.error ? ["PostToolUseFailure", "error"] : ["PostToolUse", "working"];
    case "before_compaction":
      return ["PreCompact", "sweeping"];
    case "after_compaction":
      return ["PostCompact", "attention"];
    case "model_call_ended":
      if (event.outcome !== "error") return "later";
      // The owner stopped it: not a failure.
      return ["aborted", "terminated"].includes(event.failureKind) ? ["Stop", "attention"] : ["StopFailure", "error"];
    case "session_end":
      // The conversation goes on under another id.
      return ["new", "reset", "compaction"].includes(event.reason) ? null : ["SessionEnd", "sleeping"];
    default:
      return null;
  }
}

export function attach(api, send = post, wait = STOP_DEBOUNCE_MS) {
  const waiting = new Map();
  for (const hook of HOOKS) {
    const handler = (event, ctx) => {
      try {
        handle(hook, event || {}, ctx || {});
      } catch {
        // Never OpenClaw's problem.
      }
    };
    api.on(hook, handler, { priority: -100, timeoutMs: 1000 });
  }

  function handle(hook, event, ctx) {
    const session = first(event.sessionId, ctx.sessionId, event.sessionKey, ctx.sessionKey, event.runId, ctx.runId)
      || "openclaw:default";
    const turn = first(event.runId, ctx.runId) || session;
    if (["model_call_started", "before_tool_call", "before_compaction", "session_end"].includes(hook)) {
      clearTimeout(waiting.get(turn));
      waiting.delete(turn);
    }
    const found = translate(hook, event);
    if (!found) return;
    const folder = first(ctx.workspaceDir, event.cwd, event.workspaceDir);
    const say = ([name, state]) => send({
      event: name,
      state,
      session_id: session,
      agent_id: "openclaw",
      tool_name: first(event.toolName, ctx.toolName),
      folder: folder && basename(folder),
    });
    if (found !== "later") return say(found);
    clearTimeout(waiting.get(turn));
    const timer = setTimeout(() => {
      waiting.delete(turn);
      say(["Stop", "attention"]);
    }, wait);
    timer.unref();
    waiting.set(turn, timer);
  }
}

function readPort() {
  try {
    const { app, port, ownerPid } = JSON.parse(readFileSync(join(homedir(), ".clawd-native", "runtime.json"), "utf8"));
    if (app !== APP || !Number.isInteger(port) || port < 1 || port > 65535) return null;
    // After a crash the port may belong to someone else.
    process.kill(ownerPid, 0);
    return port;
  } catch {
    return null;
  }
}

function post(body) {
  const port = readPort();
  if (!port) return;
  const call = request(
    { host: "127.0.0.1", port, path: "/state", method: "POST", timeout: POST_TIMEOUT_MS, headers: { "Content-Type": "application/json" } },
    (response) => response.resume(),
  );
  call.on("timeout", () => call.destroy());
  call.on("error", () => {});
  call.end(JSON.stringify(body));
}

export default {
  id: APP,
  name: "Clawd Native",
  register(api) {
    if (api && typeof api.on === "function") attach(api);
  },
};
