#!/usr/bin/env node
// Tells the pet what an agent other than Claude Code is doing.
// Usage: node clawd-native-agent-hook.js <agent id> <event>
//
// One script for every agent that runs a command per event. Each agent is a row of AGENTS: how it
// names its sessions, what each of its events means, and what it must read on stdout to go on.
// Sends ids, states, tool names and the name of the folder; never what was written. Always ends
// with success, so it cannot change what the agent does. Permission requests are answered in
// `permission()`: a failure, a delay or a doubt prints the agent's own "no decision" answer.
//
// Adapted from hooks/*-hook.js of https://github.com/rullerzhou-afk/clawd-on-desk
// SPDX-License-Identifier: AGPL-3.0-only
"use strict";

const fs = require("fs");
const http = require("http");
const os = require("os");
const path = require("path");

const APP = "clawd-native";
const STDIN_TIMEOUT_MS = 4000;
const POST_TIMEOUT_MS = 100;
// The end of a session or a turn is rare and matters more.
const SLOW_POST_TIMEOUT_MS = 1500;
const MAX_ID = 256;
const MAX_TITLE = 80;

// What the gating events of some agents must print to go on. It is not an answer to a
// permission request: these agents ask for permissions elsewhere, or not at all.
const EMPTY = "{}";
const GO_ON = '{"decision":"allow"}';

// Per agent:
//   prefix   added to its session ids, as the original does (sessions of two agents never mix)
//   session  where the session id is; none means "default"
//   out      printed for every event, unless `outs` says otherwise
//   events   raw event -> state, or [event as the pet knows it, state]; PERMISSION asks the app
const PERMISSION = "permission";
const SESSION = ["session_id", "sessionId", "conversation_id", "conversationId"];
const CLAUDE_LIKE = {
  SessionStart: "idle",
  SessionEnd: "sleeping",
  UserPromptSubmit: "thinking",
  PreToolUse: "working",
  PostToolUse: "working",
  Stop: "attention",
  Notification: "notification",
  PreCompact: "sweeping",
};

const AGENTS = {
  "antigravity-cli": {
    prefix: "antigravity:", out: EMPTY, outs: { Stop: GO_ON },
    events: {
      PreInvocation: ["UserPromptSubmit", "thinking"],
      PostToolUse: "working",
      PostInvocation: ["AfterAgent", "idle"],
      Stop: "attention",
    },
  },
  codebuddy: {
    prefix: "", out: EMPTY,
    events: { ...CLAUDE_LIKE, PermissionRequest: null },
  },
  codewhale: {
    prefix: "codewhale:", env: "DEEPSEEK_SESSION_ID",
    events: {
      session_start: ["SessionStart", "idle"],
      session_end: ["SessionEnd", "sleeping"],
      message_submit: ["UserPromptSubmit", "thinking"],
      tool_call_before: ["PreToolUse", "working"],
      tool_call_after: ["PostToolUse", "working"],
      mode_change: ["PreCompact", "sweeping"],
      on_error: ["StopFailure", "error"],
    },
  },
  codex: {
    prefix: "codex:",
    events: {
      SessionStart: "idle",
      UserPromptSubmit: "thinking",
      PreToolUse: "working",
      PermissionRequest: PERMISSION,
      PostToolUse: "working",
      PreCompact: "sweeping",
      PostCompact: "sweeping",
      Interrupt: "idle",
      // The app decides from the turn whether it was finished work.
      Stop: "idle",
      SessionEnd: "sleeping",
    },
  },
  "copilot-cli": {
    prefix: "",
    events: {
      sessionStart: "idle",
      sessionEnd: "sleeping",
      userPromptSubmitted: "thinking",
      preToolUse: "working",
      postToolUse: "working",
      postToolUseFailure: "working",
      errorOccurred: "error",
      agentStop: "attention",
      subagentStart: "juggling",
      subagentStop: "working",
      preCompact: "sweeping",
      notification: ["Notification", "notification"],
      permissionRequest: PERMISSION,
    },
  },
  "cursor-agent": {
    prefix: "", out: EMPTY, outs: { beforeSubmitPrompt: '{"continue":true}' },
    events: {
      sessionStart: ["SessionStart", "idle"],
      sessionEnd: ["SessionEnd", "sleeping"],
      beforeSubmitPrompt: ["UserPromptSubmit", "thinking"],
      preToolUse: ["PreToolUse", "working"],
      postToolUse: ["PostToolUse", "working"],
      postToolUseFailure: ["PostToolUseFailure", "working"],
      stop: ["Stop", "attention"],
      subagentStart: ["SubagentStart", "juggling"],
      subagentStop: ["SubagentStop", "working"],
      preCompact: ["PreCompact", "sweeping"],
      afterAgentThought: ["AfterAgentThought", "thinking"],
    },
  },
  "gemini-cli": {
    prefix: "gemini:", out: EMPTY, outs: { BeforeTool: GO_ON, AfterTool: GO_ON },
    events: {
      SessionStart: "idle",
      SessionEnd: "sleeping",
      BeforeAgent: ["UserPromptSubmit", "thinking"],
      BeforeTool: ["PreToolUse", "working"],
      AfterTool: ["PostToolUse", "working"],
      AfterAgent: "idle",
      Notification: "notification",
      PreCompress: "idle",
    },
  },
  "grok-build": {
    prefix: "grok-build:", out: EMPTY,
    events: {
      SessionStart: "idle",
      SessionEnd: "sleeping",
      UserPromptSubmit: "thinking",
      PreToolUse: "working",
      PostToolUse: "working",
      PostToolUseFailure: "error",
      // Grok's stop says nothing the next prompt will not.
      Stop: null,
      StopFailure: "error",
      StopCancelled: "idle",
      Notification: "notification",
      PreCompact: "sweeping",
      PostCompact: "thinking",
      PermissionDenied: ["Notification", "notification"],
    },
  },
  "kimi-cli": {
    prefix: "kimi-cli:",
    events: {
      SessionStart: "idle",
      SessionEnd: "sleeping",
      UserPromptSubmit: "thinking",
      PreToolUse: "working",
      PostToolUse: "working",
      PostToolUseFailure: "error",
      Stop: "attention",
      StopFailure: "error",
      SubagentStart: "juggling",
      SubagentStop: "working",
      PreCompact: "sweeping",
      PostCompact: "attention",
      Notification: "notification",
      PermissionRequest: "notification",
      PermissionResult: "working",
      Interrupt: "idle",
    },
  },
  // Kiro CLI gives no session id.
  "kiro-cli": {
    prefix: "", session: [],
    events: {
      agentSpawn: "idle",
      userPromptSubmit: "thinking",
      preToolUse: "working",
      postToolUse: "working",
      stop: "attention",
    },
  },
  "kiro-desktop": {
    prefix: "",
    events: {
      SessionStart: "idle",
      UserPromptSubmit: "thinking",
      PreToolUse: "working",
      PostToolUse: "working",
      Stop: "attention",
    },
  },
  kirocrew: {
    prefix: "",
    session: ["session_key", "sessionKey", "parent_session_key", "parentSessionKey", "session_id", "sessionId"],
    // A subagent's events carry its parent's session.
    skip: ["subagent_id", "subagentId"],
    events: {
      AgentSpawn: "idle",
      UserPromptSubmit: "thinking",
      PostToolUse: "working",
      Stop: "attention",
    },
  },
  minimax: {
    prefix: "minimax:", out: EMPTY,
    events: {
      SessionStart: "idle",
      SessionEnd: "sleeping",
      UserPromptSubmit: "thinking",
      PreToolUse: "working",
      PostToolUse: "working",
      Stop: "attention",
      SubagentStart: "juggling",
      SubagentStop: "working",
      PreCompact: "sweeping",
      PostCompact: "thinking",
    },
  },
  qoder: {
    prefix: "qoder:", out: EMPTY,
    events: {
      SessionStart: "idle",
      UserPromptSubmit: "thinking",
      PreToolUse: "working",
      PostToolUse: "working",
      PostToolUseFailure: "working",
      Stop: "attention",
      Notification: "notification",
      PermissionRequest: ["Notification", "notification"],
      PermissionDenied: ["Notification", "notification"],
      SessionEnd: "sleeping",
    },
  },
  qoderwork: {
    prefix: "qoderwork:", out: EMPTY,
    events: {
      SessionStart: "idle",
      UserPromptSubmit: "thinking",
      PreToolUse: "working",
      PostToolUse: "working",
      PostToolUseFailure: "error",
      Stop: "attention",
      Notification: "notification",
      PermissionRequest: ["PreToolUse", "working"],
      PermissionDenied: ["PreToolUse", "working"],
      SessionEnd: "sleeping",
    },
  },
  "qwen-code": {
    prefix: "qwen-code:", out: EMPTY,
    events: {
      SessionStart: "idle",
      SessionEnd: "sleeping",
      UserPromptSubmit: "thinking",
      PreToolUse: "working",
      PostToolUse: "working",
      Stop: "attention",
      PermissionRequest: PERMISSION,
    },
  },
  qwenwork: {
    prefix: "qwenwork:", out: EMPTY,
    events: {
      SessionStart: "idle",
      UserPromptSubmit: "thinking",
      PreToolUse: "working",
      PostToolUse: "working",
      PostToolUseFailure: "error",
      Stop: "attention",
      Notification: "notification",
      PermissionRequest: ["PreToolUse", "working"],
      PermissionDenied: ["PreToolUse", "working"],
      SessionEnd: "sleeping",
    },
  },
  reasonix: {
    prefix: "reasonix:",
    events: {
      SessionStart: "idle",
      SessionEnd: "sleeping",
      UserPromptSubmit: "thinking",
      PreToolUse: "working",
      PostToolUse: "working",
      Stop: "attention",
      SubagentStop: "working",
      Notification: "notification",
      PreCompact: "sweeping",
    },
  },
  traecode: {
    prefix: "traecode:", out: EMPTY,
    events: {
      SessionStart: "idle",
      UserPromptSubmit: "thinking",
      PreToolUse: "working",
      PostToolUse: "working",
      Stop: "attention",
      Notification: "notification",
    },
  },
  workbuddy: { prefix: "", out: EMPTY, events: CLAUDE_LIKE },
  zcode: {
    prefix: "zcode:", out: EMPTY,
    events: {
      SessionStart: "idle",
      UserPromptSubmit: "thinking",
      PreToolUse: "working",
      PostToolUse: "working",
      PostToolUseFailure: "error",
      Stop: "attention",
      PermissionRequest: PERMISSION,
    },
  },
};

const SLOW_EVENTS = new Set(["SessionEnd", "Stop", "StopFailure", "Interrupt"]);

function toId(value) {
  if (typeof value === "number" && Number.isFinite(value)) value = String(value);
  if (typeof value !== "string") return undefined;
  const id = value.trim();
  return id && id.length <= MAX_ID && !/\p{Cc}/u.test(id) ? id : undefined;
}

function toTitle(value) {
  if (typeof value !== "string") return undefined;
  const letters = Array.from(value.replace(/\p{Cc}+/gu, " ").replace(/\s+/g, " ").trim());
  if (letters.length > MAX_TITLE) return `${letters.slice(0, MAX_TITLE - 1).join("")}\u2026`;
  return letters.join("") || undefined;
}

function first(payload, keys) {
  for (const key of keys) {
    const id = toId(payload[key]);
    if (id) return id;
  }
  return undefined;
}

function folderOf(payload, env) {
  const roots = [payload.workspacePaths, payload.workspace_roots].find(Array.isArray) || [];
  const dir = [payload.cwd, roots[0], env.DEEPSEEK_WORKSPACE].find((value) => typeof value === "string" && value);
  return dir ? toTitle(path.basename(dir)) : undefined;
}

/** What Kimi wants to do, for its card. Only the terminal can allow it. */
function wanted(payload) {
  const text = [payload.display?.command, payload.action, payload.tool_input?.command]
    .find((value) => typeof value === "string" && value.trim());
  return text && Array.from(text.trim()).slice(0, 200).join("");
}

// Set by terminals and multiplexers. One started from a pane inherits the pane's variables
// without living there.
const INNER_TERMINALS = [
  "WT_SESSION", "ALACRITTY_WINDOW_ID", "WEZTERM_PANE", "KITTY_WINDOW_ID", "KONSOLE_VERSION",
  "GNOME_TERMINAL_SCREEN", "ConEmuPID", "TMUX", "STY", "ZELLIJ",
];

/** Where the session runs, to bring its pane to the front. The same in both hook scripts. */
function terminalIn(env) {
  const plain = (value) => typeof value === "string" && value.length <= 4096 && !/[\0\r\n]/.test(value);
  const found = {};
  // Inside tmux the processes end at its server, so the app asks tmux for the terminal.
  if (plain(env.TMUX)) {
    found.tmux = env.TMUX;
    if (/^%\d{1,9}$/.test(env.TMUX_PANE || "")) found.tmux_pane = env.TMUX_PANE;
  }
  if (INNER_TERMINALS.some((name) => env[name])) return found;
  const pane = (kind, id, socket) => {
    if (typeof id === "string" && id.length <= 256) {
      found.pane = { kind, id, socket: plain(socket) ? socket : undefined };
    }
    return found;
  };
  if (env.HERDR_ENV === "1") return pane("herdr", env.HERDR_PANE_ID, env.HERDR_SOCKET_PATH);
  // Its wrappers for the agents say they are Ghostty.
  const wrapped = env.CMUX_TUI_CLAUDE_WRAPPER_ACTIVE || env.CMUX_TUI_CODEX_WRAPPER_ACTIVE;
  if (env.TERM_PROGRAM === "cmux" || (env.TERM_PROGRAM === "ghostty" && wrapped)) {
    return pane("cmux", env.CMUX_TUI_TERMINAL_ID, env.CMUX_TUI_SOCKET);
  }
  if (env.TERM_PROGRAM === "Orca") return pane("orca", env.ORCA_PANE_KEY);
  return found;
}

/** The body to post, `null` to post nothing, or `PERMISSION`. */
function buildBody(agentId, raw, payload, env) {
  const agent = AGENTS[agentId];
  if (!agent || !Object.hasOwn(agent.events, raw)) return null;
  const mapped = agent.events[raw];
  if (mapped === null) return null;
  if (agent.skip && first(payload, agent.skip)) return null;
  if (mapped === PERMISSION) return PERMISSION;
  const [event, state] = Array.isArray(mapped) ? mapped : [raw, mapped];
  // Its failure was told already; nothing runs now.
  if (agentId === "kimi-cli" && raw === "PermissionResult" && payload.decision === "rejected") return null;
  const session = (agent.env && toId(env[agent.env])) || first(payload, agent.session || SESSION) || "default";
  return {
    event,
    state,
    session_id: `${agent.prefix}${session}`,
    agent_id: agentId,
    hook_pid: process.ppid,
    tool_name: toId(payload.tool_name ?? payload.toolName ?? env.DEEPSEEK_TOOL_NAME),
    prompt_id: toId(payload.prompt_id ?? payload.promptId),
    turn_id: toId(payload.turn_id),
    folder: folderOf(payload, env),
    model: toId(payload.model_id) || toId(payload.model) || toId(env.DEEPSEEK_MODEL),
    asks_for: agentId === "kimi-cli" && raw === "PermissionRequest" ? wanted(payload) : undefined,
    ...terminalIn(env),
  };
}

function stdoutFor(agentId, raw) {
  const agent = AGENTS[agentId];
  if (!agent) return undefined;
  return (agent.outs && agent.outs[raw]) || agent.out;
}

/**
 * On a computer that the app reaches through SSH, `{ port, secret }` of the tunnel's end here.
 * It is beside the scripts, which may have a folder of their own. Only the owner can read it.
 */
function readRemote(home = os.homedir()) {
  for (const folder of [path.dirname(__dirname), path.join(home, ".clawd-native")]) {
    try {
      const { app, port, secret } = JSON.parse(fs.readFileSync(path.join(folder, "remote.json"), "utf8"));
      const fine = app === APP && Number.isInteger(port) && port > 0 && port <= 65535 && /^[0-9a-f]{32}$/.test(secret);
      if (fine) return { port, secret };
    } catch {}
  }
  return null;
}

/** A port, or what `readRemote` gives. */
function readPort(home = os.homedir()) {
  const remote = readRemote(home);
  if (remote) return remote;
  try {
    const file = path.join(home, ".clawd-native", "runtime.json");
    const { app, port, ownerPid } = JSON.parse(fs.readFileSync(file, "utf8"));
    if (app !== APP || !Number.isInteger(port) || port < 1 || port > 65535) return null;
    // After a crash the port may belong to someone else.
    process.kill(ownerPid, 0);
    return port;
  } catch {
    return null;
  }
}

function post(target, route, body, timeoutMs, done) {
  const port = target.port || target;
  const address = target.secret ? `${route}/${target.secret}` : route;
  let finished = false;
  const finish = (answer) => {
    if (finished) return;
    finished = true;
    done(answer);
  };
  const timer = setTimeout(() => {
    request.destroy();
    finish(null);
  }, timeoutMs);
  const request = http.request(
    { host: "127.0.0.1", port, path: address, method: "POST", headers: { "Content-Type": "application/json" } },
    (response) => {
      let text = "";
      response.on("data", (chunk) => {
        if (text.length < 65536) text += chunk;
      });
      response.on("end", () => {
        clearTimeout(timer);
        finish(response.statusCode === 200 ? text : null);
      });
    },
  );
  request.on("error", () => {
    clearTimeout(timer);
    finish(null);
  });
  request.end(JSON.stringify(body));
}

function main() {
  const [agentId, raw] = process.argv.slice(2);
  const exit = () => process.exit(0);
  process.on("uncaughtException", exit);
  if (!AGENTS[agentId]) exit();
  const reading = setTimeout(() => {
    // Some agents never close stdin, and wait for this all the same.
    const out = stdoutFor(agentId, raw);
    if (out === undefined) exit();
    else process.stdout.write(`${out}\n`, exit);
  }, STDIN_TIMEOUT_MS);
  const chunks = [];
  process.stdin.on("data", (chunk) => chunks.push(chunk));
  process.stdin.on("end", () => {
    let payload = {};
    try {
      const parsed = JSON.parse(Buffer.concat(chunks).toString("utf8") || "{}");
      if (parsed && typeof parsed === "object") payload = parsed;
    } catch {}
    let body = buildBody(agentId, raw, payload, process.env);
    if (agentId === "codex" && body && body !== PERMISSION) {
      body = require("./clawd-native-codex.js").shape(body, raw, payload, process.env);
    }
    if (body === PERMISSION) {
      clearTimeout(reading);
      require("./clawd-native-permission.js").ask(agentId, raw, payload, process.env, readPort(), exit);
      return;
    }
    const out = stdoutFor(agentId, raw);
    if (out !== undefined) process.stdout.write(`${out}\n`);
    const port = body && readPort();
    if (!port) {
      if (agentId === "codex" && raw === "SessionStart" && body && !body.subagent_session && !body.internal_thread) {
        require("./clawd-native-start.js").openForCodex();
      }
      exit();
    }
    const slow = SLOW_EVENTS.has(body.event);
    post(port, "/state", body, slow ? SLOW_POST_TIMEOUT_MS : POST_TIMEOUT_MS, exit);
  });
}

if (require.main === module) main();

module.exports = { AGENTS, PERMISSION, buildBody, terminalIn, stdoutFor, readPort, post };
