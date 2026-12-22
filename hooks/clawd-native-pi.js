// Tells the pet what Pi or Oh My Pi (OMP) is doing, from inside the agent: an extension core
// that maps the agent's events to the pet's states. Sends ids, states and tool names only.
//
// Adapted from hooks/pi-extension-core.js and hooks/omp-extension-core.js of
// https://github.com/rullerzhou-afk/clawd-on-desk
// SPDX-License-Identifier: AGPL-3.0-only
"use strict";

const fs = require("fs");
const http = require("http");
const os = require("os");
const path = require("path");

const APP = "clawd-native";
const TIMEOUT_MS = 100;
const SLOW_TIMEOUT_MS = 1500;

const BINDINGS = {
  pi: [
    ["session_start", "SessionStart", "idle"],
    ["before_agent_start", "UserPromptSubmit", "thinking"],
    ["agent_end", "Stop", "attention"],
    ["session_before_compact", "PreCompact", "sweeping"],
    ["session_compact", "PostCompact", "attention"],
    ["session_shutdown", "SessionEnd", "sleeping"],
  ],
  // OMP reports a stop in two steps (below), and moves sessions without ending them.
  omp: [
    ["session_start", "SessionStart", "idle"],
    ["session_switch", "SessionStart", "idle"],
    ["session_branch", "SessionStart", "idle"],
    ["before_agent_start", "UserPromptSubmit", "thinking"],
    ["session_before_compact", "PreCompact", "sweeping"],
    ["session_compact", "PostCompact", "attention"],
    ["session_shutdown", "SessionEnd", "sleeping"],
  ],
};

function text(value) {
  return typeof value === "string" && value.trim() ? value.trim().slice(0, 256) : "";
}

function sessionOf(ctx) {
  const manager = ctx && ctx.sessionManager;
  for (const read of ["getSessionId", "getSessionFile"]) {
    try {
      const value = manager && typeof manager[read] === "function" ? text(manager[read]()) : "";
      if (value) return value;
    } catch {}
  }
  return "default";
}

/** Only sessions with a screen: `-p`, JSON and RPC runs are not shown. */
function shows(ctx) {
  if (ctx && typeof ctx.hasUI === "boolean") return ctx.hasUI;
  const args = process.argv.slice(2);
  const quiet = args.some((arg, i) => arg === "-p" || arg === "--print" || arg.startsWith("--mode=")
    || (arg === "--mode" && args[i + 1] !== "interactive"));
  return !quiet && !!(process.stdin.isTTY && process.stdout.isTTY);
}

function body(agent, state, event, native, ctx) {
  const out = { agent_id: agent, event, state, session_id: `${agent}:${sessionOf(ctx)}`, hook_pid: process.pid };
  const tool = text(native && native.toolName);
  if (tool) out.tool_name = tool;
  const cwd = text(ctx && ctx.cwd);
  if (cwd) out.folder = path.basename(cwd).slice(0, 80);
  return out;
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

/** Posts the body; resolves when it is delivered or given up. Never throws. */
function post(payload, slow) {
  return new Promise((resolve) => {
    const port = readPort();
    if (!port) return resolve(false);
    const request = http.request(
      { host: "127.0.0.1", port, path: "/state", method: "POST", timeout: slow ? SLOW_TIMEOUT_MS : TIMEOUT_MS,
        headers: { "Content-Type": "application/json" } },
      (response) => {
        response.resume();
        response.on("end", () => resolve(true));
      },
    );
    request.on("timeout", () => request.destroy());
    request.on("error", () => resolve(false));
    request.end(JSON.stringify(payload));
  });
}

/** Listens to the agent. `deliver` is for tests. */
function attach(api, agent, deliver = post) {
  if (!api || typeof api.on !== "function" || !BINDINGS[agent]) return;
  const send = (state, event, native, ctx, slow = false) => {
    if (!shows(ctx)) return undefined;
    const delivered = Promise.resolve(deliver(body(agent, state, event, native, ctx), slow)).catch(() => false);
    // The agent waits for the end of a turn or a session, so they are not lost on exit.
    return slow ? delivered.then(() => undefined) : undefined;
  };
  for (const [name, event, state] of BINDINGS[agent]) {
    const slow = name === "agent_end" || name === "session_shutdown";
    api.on(name, (native, ctx) => send(state, event, native, ctx, slow));
  }
  api.on("tool_call", (native, ctx) => {
    send("working", "PreToolUse", native, ctx);
    return undefined;
  });
  api.on("tool_result", (native, ctx) => {
    const failed = !!(native && native.isError);
    return send(failed ? "error" : "working", failed ? "PostToolUseFailure" : "PostToolUse", native, ctx, failed);
  });
  if (agent !== "omp") return;
  // OMP: a main session's stop is only a candidate until the next `agent_end` says nothing
  // will continue it.
  const pending = new Map();
  api.on("session_stop", (native, ctx) => {
    if (shows(ctx)) pending.set(sessionOf(ctx), true);
    return undefined;
  });
  api.on("agent_end", (native, ctx) => {
    const id = sessionOf(ctx);
    if (!pending.delete(id) || (native && native.willContinue === true)) return undefined;
    return send("attention", "Stop", native, ctx, true);
  });
}

module.exports = { attach, body, shows, BINDINGS };
module.exports.default = module.exports;
