// Asks the pet whether an agent may use a tool, and prints the answer the way the agent reads it.
// Used by clawd-native-agent-hook.js for Codex, Qwen Code and ZCode, which share one shape, and
// for Copilot CLI, which has names of its own.
//
// Anything but a clear allow or deny from the app (the app closed, slow, an odd answer) prints
// the agent's "no decision" answer, so the agent asks in its terminal as it would without us.
//
// Adapted from hooks/codex-hook.js, hooks/qwen-code-hook.js and hooks/zcode-hook.js of
// https://github.com/rullerzhou-afk/clawd-on-desk
// SPDX-License-Identifier: AGPL-3.0-only
"use strict";

const fs = require("node:fs");
const path = require("node:path");

const NO_DECISION = "{}";
// Under the 600 s the installer gives the hook, so the hook always answers first.
const WAIT_MS = 590_000;
// Copilot's prompt hangs if it has to stop the hook, so this leaves it a minute, as the original.
const COPILOT_WAIT_MS = 540_000;
const MAX_COPILOT = 400_000;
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

/**
 * Copilot joins the hooks of every file, and a later allow undoes an earlier deny: where the
 * project has a permission hook of its own, only that one answers.
 */
function projectDecides(cwd) {
  const declares = (file) => {
    try {
      const { hooks } = JSON.parse(fs.readFileSync(file, "utf8").replace(/^\uFEFF/, ""));
      return Array.isArray(hooks.permissionRequest) && hooks.permissionRequest.length > 0;
    } catch {
      return false;
    }
  };
  for (let level = cwd, i = 0; i < 64; i += 1) {
    const github = path.join(level, ".github");
    const files = [path.join(github, "copilot"), path.join(level, ".claude")]
      .flatMap((folder) => [path.join(folder, "settings.json"), path.join(folder, "settings.local.json")]);
    try {
      const hooks = path.join(github, "hooks");
      files.push(...fs.readdirSync(hooks).filter((name) => name.endsWith(".json")).map((name) => path.join(hooks, name)));
    } catch {}
    if (files.some(declares)) return true;
    const parent = path.dirname(level);
    if (parent === level) return false;
    level = parent;
  }
  return false;
}

/** Copilot's request, or `null` when a part is missing: nobody can allow what is not shown. */
function buildCopilotBody(payload) {
  const session = toId(payload.sessionId ?? payload.session_id);
  const tool = toId(payload.toolName ?? payload.tool_name);
  const input = payload.toolInput ?? payload.tool_input;
  if (!session || !tool || !input || typeof input !== "object" || Array.isArray(input)) return null;
  const cwd = typeof payload.cwd === "string" && path.isAbsolute(payload.cwd) ? payload.cwd : null;
  if (cwd && projectDecides(cwd)) return null;
  const body = { hook_event_name: "PermissionRequest", agent_id: "copilot-cli", session_id: session,
    tool_name: tool, tool_input: input };
  return Buffer.byteLength(JSON.stringify(body)) > MAX_COPILOT ? null : body;
}

/** Copilot reads the decision alone, and nothing at all as no decision. */
function copilotOutput(answer) {
  const output = JSON.parse(outputFor(answer)).hookSpecificOutput;
  return output ? JSON.stringify(output.decision) : "";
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
  const isCopilot = agentId === "copilot-cli";
  const nothing = isCopilot ? "" : NO_DECISION;
  const print = (text) => (text ? process.stdout.write(`${text}\n`, exit) : exit());
  const body = isCopilot ? buildCopilotBody(payload) : buildPermissionBody(agentId, payload);
  if (!body || !port) {
    print(nothing);
    return;
  }
  const { post } = require("./clawd-native-agent-hook.js");
  const wait = isCopilot ? Math.min(waitMs, COPILOT_WAIT_MS) : waitMs;
  const read = isCopilot ? copilotOutput : outputFor;
  post(port, "/permission", body, wait, (answer) => print(answer === null ? nothing : read(answer)));
}

module.exports = { NO_DECISION, buildPermissionBody, buildCopilotBody, copilotOutput, outputFor, ask };
