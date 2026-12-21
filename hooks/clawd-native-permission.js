// Asks the pet whether an agent may use a tool, and prints the answer the way the agent reads it.
// Used by clawd-native-agent-hook.js for Codex, Qwen Code and ZCode, which share one shape.
//
// Anything but a clear allow or deny from the app (the app closed, slow, an odd answer) prints
// the agent's "no decision" answer, so the agent asks in its terminal as it would without us.
//
// Adapted from hooks/codex-hook.js, hooks/qwen-code-hook.js and hooks/zcode-hook.js of
// https://github.com/rullerzhou-afk/clawd-on-desk
// SPDX-License-Identifier: AGPL-3.0-only
"use strict";

const NO_DECISION = "{}";
// Under the 600 s the installer gives the hook, so the hook always answers first.
const WAIT_MS = 590_000;
const MAX_ID = 256;
const MAX_MESSAGE = 2000;

const PREFIX = { codex: "codex:", "qwen-code": "qwen-code:", zcode: "zcode:" };

function toId(value) {
  if (typeof value !== "string") return undefined;
  const id = value.trim();
  return id && id.length <= MAX_ID && !/\p{Cc}/u.test(id) ? id : undefined;
}

/** What the app gets, or `null` when there is nothing to ask. */
function buildPermissionBody(agentId, payload) {
  const prefix = PREFIX[agentId];
  const tool = toId(payload.tool_name);
  if (prefix === undefined || !tool || /^unknown$/i.test(tool)) return null;
  const input = payload.tool_input && typeof payload.tool_input === "object" && !Array.isArray(payload.tool_input)
    ? payload.tool_input
    : {};
  return {
    hook_event_name: "PermissionRequest",
    agent_id: agentId,
    session_id: `${prefix}${toId(payload.session_id) || "default"}`,
    tool_name: tool,
    tool_input: input,
    tool_use_id: toId(payload.tool_use_id),
    turn_id: toId(payload.turn_id),
  };
}

/** The app's answer as the agent reads it. Only `allow` and `deny` pass. */
function outputFor(answer) {
  let parsed;
  try {
    parsed = JSON.parse(answer);
  } catch {
    return NO_DECISION;
  }
  const output = parsed && parsed.hookSpecificOutput;
  const decision = output && output.hookEventName === "PermissionRequest" ? output.decision : null;
  const behavior = decision && (decision.behavior === "allow" || decision.behavior === "deny") ? decision.behavior : null;
  if (!behavior) return NO_DECISION;
  const safe = { behavior };
  if (behavior === "deny" && typeof decision.message === "string" && decision.message) {
    safe.message = decision.message.slice(0, MAX_MESSAGE);
  }
  return JSON.stringify({ hookSpecificOutput: { hookEventName: "PermissionRequest", decision: safe } });
}

function ask(agentId, raw, payload, env, port, exit, waitMs = WAIT_MS) {
  const print = (text) => process.stdout.write(`${text}\n`, exit);
  const body = buildPermissionBody(agentId, payload);
  if (!body || !port) {
    print(NO_DECISION);
    return;
  }
  const { post } = require("./clawd-native-agent-hook.js");
  post(port, "/permission", body, waitMs, (answer) => print(answer === null ? NO_DECISION : outputFor(answer)));
}

module.exports = { NO_DECISION, buildPermissionBody, outputFor, ask };
