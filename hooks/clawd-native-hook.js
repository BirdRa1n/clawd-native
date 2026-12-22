#!/usr/bin/env node
// Tells the pet what Claude Code is doing. Usage: node clawd-native-hook.js <event>
//
// Sends ids, counts and states and, to name the session on screen, its title and the name of its
// folder. Never what was written in it, not even as a title. Prints nothing and always succeeds, so it cannot
// change what the agent does.
//
// Adapted from hooks/clawd-hook.js of https://github.com/rullerzhou-afk/clawd-on-desk
// SPDX-License-Identifier: AGPL-3.0-only
"use strict";

const fs = require("fs");
const http = require("http");
const os = require("os");
const path = require("path");

const APP = "clawd-native";
// Below the 5 s that Claude Code gives us.
const STDIN_TIMEOUT_MS = 4500;
const POST_TIMEOUT_MS = 100;
// The end of a turn is rare and matters more.
const STOP_TIMEOUT_MS = 1500;
const TRANSCRIPT_TAIL_BYTES = 256 * 1024;
const MAX_ID = 256;
const MAX_BATCH = 64;
const MAX_TITLE = 80;

const DEFAULT_CONTEXT = 200_000;
const LARGE_CONTEXT = 1_000_000;
const MODEL_SUFFIX = "(?:-\\d{8}(?:-v\\d+(?::\\d+)?)?|(?:-v\\d+)?@\\d{8}|-v\\d+(?::\\d+)?)?$";
const LARGE_MODEL = new RegExp(
  `(?:^|[^a-z0-9])claude-(?:opus-4-[678]|opus-5|sonnet-4-6|sonnet-5|fable-5|mythos-5|mythos-preview)${MODEL_SUFFIX}`, "i");
const DEFAULT_MODEL = new RegExp(
  `(?:^|[^a-z0-9])claude-(?:3-5-sonnet|3-5-haiku|3-7-sonnet|3-opus|3-sonnet|3-haiku|opus-4(?:-[015])?|sonnet-4(?:-[05])?|haiku-4-5)${MODEL_SUFFIX}`, "i");

// WorktreeCreate is missing on purpose: that hook has to create the worktree.
const STATES = {
  SessionStart: "idle",
  SessionEnd: "sleeping",
  UserPromptSubmit: "thinking",
  UserPromptExpansion: "thinking",
  PreToolUse: "working",
  PostToolUse: "working",
  PostToolBatch: "thinking",
  PostToolUseFailure: "error",
  Stop: "attention",
  StopFailure: "error",
  SubagentStart: "juggling",
  SubagentStop: "working",
  PreCompact: "sweeping",
  PostCompact: "thinking",
  Notification: "notification",
  Elicitation: "notification",
};

function toId(value) {
  if (typeof value !== "string") return undefined;
  const id = value.trim();
  return id && id.length <= MAX_ID && !/\p{Cc}/u.test(id) ? id : undefined;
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

function buildBody(event, payload, env) {
  const session = toId(payload.session_id);
  if (!session) return null;
  const body = {
    event,
    state: STATES[event],
    session_id: session,
    agent_id: "claude-code",
    hook_pid: process.ppid,
    prompt_id: toId(payload.prompt_id),
    tool_name: toId(payload.tool_name),
    tool_use_id: toId(payload.tool_use_id),
    subagent_id: payload.agent_id === "claude-code" ? undefined : toId(payload.agent_id),
  };
  const entries = readTranscriptTail(payload.transcript_path, session);
  body.session_title = toTitle(payload.session_title) || titleIn(entries);
  body.folder = toTitle(typeof payload.cwd === "string" ? path.basename(payload.cwd) : undefined);
  // For the session history's resume command; never the folder's contents.
  if (typeof payload.cwd === "string" && payload.cwd.length <= 4096 && !/[\0-\x1f]/.test(payload.cwd)) {
    body.cwd = payload.cwd;
  }
  body.context_usage = contextIn(entries);
  body.model = toId(payload.model);
  if (env.CLAUDE_CODE_ENTRYPOINT === "claude-desktop") body.claude_entrypoint = "claude-desktop";
  Object.assign(body, terminalIn(env));

  switch (event) {
    case "SessionStart":
      body.session_start_source = toId(payload.source);
      break;
    case "SessionEnd":
      if (payload.reason === "clear") body.state = "sweeping";
      break;
    case "UserPromptSubmit":
      // Says that the work is something else, but never what.
      if (typeof payload.prompt === "string" && !/^\s*\/design(?:\s|$)/.test(payload.prompt)) {
        body.display_hint = null;
      }
      break;
    case "UserPromptExpansion":
      // Only for `/design`, typed by the user.
      if (payload.expansion_type !== "slash_command" || payload.command_name !== "design") return null;
      body.display_hint = "claude-design";
      break;
    case "PreToolUse":
      // Some versions do not report the start of a subagent.
      if (payload.tool_name === "Task" || payload.tool_name === "Agent") {
        body.event = "SubagentStart";
        body.state = "juggling";
        body.subagent_lifecycle_source = "synthetic-tool";
      }
      body.claude_turn_ask = turnAsk(payload);
      break;
    case "PostToolUse":
    case "PostToolUseFailure":
      body.test_result = testResult(event, payload);
      break;
    case "PostCompact":
      if (payload.trigger === "manual") body.state = "idle";
      break;
    case "PostToolBatch":
      body.tool_use_ids = batchIds(payload.tool_calls);
      if (!body.prompt_id || !body.tool_use_ids || body.subagent_id) return null;
      break;
    case "Stop":
      addStop(body, payload, entries);
      break;
    case "SubagentStop":
      addBackground(body, payload);
      break;
  }
  return body;
}

/**
 * The question in Claude Desktop's box at the end of a turn, and the labels of its buttons. No
 * other hook tells of it. Without one, the box asks nothing any more.
 */
function turnAsk({ tool_name: tool, tool_input: input }) {
  if (tool !== "mcp__ccd_turn__wrap_up" || typeof input?.ask !== "string" || !input.ask.trim()) return undefined;
  const actions = Array.isArray(input.actions) ? input.actions.slice(0, 4) : [];
  const cut = (text, most) => Array.from(text.trim()).slice(0, most).join("");
  return {
    ask: cut(input.ask, 300),
    actions: actions.filter((action) => typeof action?.label === "string").map((action) => cut(action.label, 60)),
  };
}

// A command that starts with a program that runs tests, after any variables and package runner.
const RUNNER = new RegExp(`^(?:(?:env\\s+)?(?:[A-Za-z_]\\w*=\\S+\\s+)*)?(?:(?:npx|bunx|(?:pnpm|yarn)\\s+(?:exec|dlx)|npm\\s+exec)\\s+)?(?:${[
  "(?:npm|pnpm|yarn|bun)\\s+(?:run\\s+)?test(?::[\\w.-]+)?", "npm\\s+t", "jest", "vitest", "mocha", "ava", "tap",
  "node\\s+--test", "pytest", "py\\.test", "python(?:3(?:\\.\\d+)?)?\\s+-m\\s+pytest", "uv\\s+run\\s+pytest",
  "(?:go|cargo|dotnet|deno|rake|mix|swift|make)\\s+test", "(?:bundle\\s+exec\\s+)?rspec", "(?:\\./vendor/bin/)?phpunit",
  "(?:\\./)?gradlew?\\s+test", "\\./mvnw\\s+test", "mvn(?:\\s+\\S+)*\\s+test", "ctest",
].join("|")})(?:\\s|$)`, "i");

/** The commands of a line, each with the operator after it. What is in quotes is left alone. */
function commandsIn(line) {
  const parts = [];
  let start = 0;
  let quote = null;
  for (let i = 0; i < line.length; i++) {
    const char = line[i];
    if (char === "\\" && quote !== "'") i++;
    else if (quote) quote = char === quote ? null : quote;
    else if (char === "'" || char === '"') quote = char;
    else {
      const operator = /^(?:&&|\|\||[|;\n])/.exec(line.slice(i, i + 2))?.[0];
      if (!operator) continue;
      parts.push({ text: line.slice(start, i).trim(), operator });
      i += operator.length - 1;
      start = i + 1;
    }
  }
  parts.push({ text: line.slice(start).trim() });
  return parts.filter((part) => part.text);
}

function outputOf(response) {
  if (typeof response === "string") return response;
  const content = Array.isArray(response?.content) ? response.content.map((item) => item?.text) : [response?.content];
  return [response?.stdout, response?.stderr, response?.output, response?.text, ...content]
    .filter((text) => typeof text === "string").join("\n");
}

/** "pass" or "fail" when the command ran tests and says how they went. Nothing else of it is sent. */
function testResult(event, payload) {
  const line = payload.tool_name === "Bash" ? payload.tool_input?.command : undefined;
  if (typeof line !== "string") return undefined;
  const commands = commandsIn(line);
  if (!commands.some((command) => RUNNER.test(command.text))) return undefined;
  const failed = event === "PostToolUseFailure";
  // Another command of the line may be the one that failed, except `cd` before the tests.
  const last = commands.pop();
  const isAlone = commands.every(({ text, operator }) => operator === "&&" && /^cd(?:\s|$)/i.test(text));
  if (failed && isAlone && RUNNER.test(last.text)) return "fail";
  const text = outputOf(payload.tool_response).slice(-8000);
  if (/[1-9]\d*\s+(?:failed|failing)\b|(?:^|\n)[#\s]*fail(?:ed|ures)?[:\s]+[1-9]\d*|\bfailures?[:=]\s*[1-9]\d*/i.test(text)
    || /test result:\s*FAILED|\btests? failed\b/.test(text)) return "fail";
  if (failed) return undefined;
  if (/(?:^|\n)\s*(?:FAIL|FAILED|✗|✖|✘)\b|AssertionError|Traceback \(most recent|panic:|\bBUILD FAIL(?:ED|URE)\b|\bexit (?:code|status) [1-9]/.test(text)
    || /[1-9]\d*\s+errors?\b/i.test(text)) return "fail";
  if (/[1-9]\d*\s+pass(?:ed|ing)\b|(?:^|\n)[#\s]*pass(?:ed)?[:\s]+[1-9]\d*|\b(?:all tests passed|test result:\s*ok|tests? passed)\b|(?:^|\n)ok\s+\S/i.test(text)
    || /(?:^|\n)\s*PASS\b|\bBUILD SUCCESS(?:FUL)?\b|(?:^|\n)\s*Passed!\s*(?:\n|$)|✓|✔/.test(text)) return "pass";
  return undefined;
}

function toTitle(value) {
  if (typeof value !== "string") return undefined;
  const letters = Array.from(value.replace(/\p{Cc}+/gu, " ").replace(/\s+/g, " ").trim());
  if (letters.length > MAX_TITLE) return `${letters.slice(0, MAX_TITLE - 1).join("")}\u2026`;
  return letters.join("") || undefined;
}

/** The name the user gave wins over the one Claude Code made up, whatever came last. */
function titleIn(entries) {
  let given;
  let made;
  for (const entry of entries) {
    if (entry.type === "custom-title" || entry.type === "agent-name") {
      const names = [entry.customTitle, entry.title, entry.custom_title, entry.agentName, entry.agent_name];
      given = names.map(toTitle).find(Boolean) || given;
    } else if (entry.type === "ai-title") {
      made = toTitle(entry.aiTitle) || made;
    }
  }
  return given || made;
}

/** How full the context was at the main agent's last answer. */
function contextIn(entries) {
  for (const entry of [...entries].reverse()) {
    if (entry.type !== "assistant" || entry.isApiErrorMessage === true || entry.isSidechain === true) continue;
    const usage = entry.message?.usage;
    const count = (name) => (Number.isFinite(usage?.[name]) && usage[name] >= 0 ? usage[name] : 0);
    const used = count("input_tokens") + count("cache_read_input_tokens") + count("cache_creation_input_tokens");
    if (!used) continue;
    const model = String(entry.message.model ?? "").trim();
    const limit = /\[1m\]/i.test(model) || LARGE_MODEL.test(model) ? LARGE_CONTEXT
      : DEFAULT_MODEL.test(model) ? DEFAULT_CONTEXT : undefined;
    return { used, limit, percent: limit && Math.min(100, Math.round((used / limit) * 100)) };
  }
  return undefined;
}

function batchIds(calls) {
  if (!Array.isArray(calls) || !calls.length || calls.length > MAX_BATCH) return undefined;
  const ids = calls.map((call) => toId(call?.tool_use_id));
  return ids.every(Boolean) ? ids : undefined;
}

function addBackground(body, payload) {
  if (!Array.isArray(payload.background_tasks)) return;
  const isSubagent = (task) => String(task?.type).trim().toLowerCase() === "subagent";
  body.background_subagents_count = payload.background_tasks.filter(isSubagent).length;
}

function addStop(body, payload, entries) {
  if (endsInApiError(entries)) {
    // Claude Code reports these as a normal stop.
    body.event = "ApiError";
    body.state = "error";
    return;
  }
  addBackground(body, payload);
  body.background_tasks_count = payload.background_tasks?.length;
  body.session_crons_count = payload.session_crons?.length;
  if (payload.stop_hook_active === true) body.stop_hook_active = true;
  if (hasText(payload.last_assistant_message) || hasAnswer(entries)) body.final_text = true;
}

function readTranscriptTail(file, session) {
  if (typeof file !== "string" || !file) return [];
  let handle;
  try {
    handle = fs.openSync(file, "r");
    const { size } = fs.fstatSync(handle);
    const buffer = Buffer.alloc(Math.min(size, TRANSCRIPT_TAIL_BYTES));
    fs.readSync(handle, buffer, 0, buffer.length, size - buffer.length);
    // A first line cut in half is not JSON and is skipped like any other bad line.
    return buffer.toString("utf8").split("\n").flatMap((line) => {
      try {
        const entry = JSON.parse(line);
        return entry && typeof entry === "object" && (entry.sessionId || session) === session ? [entry] : [];
      } catch {
        return [];
      }
    });
  } catch {
    return [];
  } finally {
    if (handle !== undefined) fs.closeSync(handle);
  }
}

function endsInApiError(entries) {
  const last = entries.findLast((entry) => entry.type === "user" || entry.type === "assistant");
  return last?.isApiErrorMessage === true;
}

/** The current turn has a written answer by the main agent. */
function hasAnswer(entries) {
  const turn = entries.slice(entries.findLastIndex((entry) => entry.type === "user") + 1);
  return turn.some((entry) => {
    if (entry.type !== "assistant" || entry.isApiErrorMessage || entry.isSidechain) return false;
    const content = entry.message?.content;
    return hasText(content)
      || (Array.isArray(content) && content.some((part) => part?.type === "text" && hasText(part.text)));
  });
}

function hasText(value) {
  return typeof value === "string" && value.trim() !== "";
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

function readPort() {
  try {
    const file = path.join(os.homedir(), ".clawd-native", "runtime.json");
    const { app, port, ownerPid } = JSON.parse(fs.readFileSync(file, "utf8"));
    if (app !== APP || !Number.isInteger(port) || port < 1 || port > 65535) return null;
    // After a crash the port may belong to someone else.
    process.kill(ownerPid, 0);
    return port;
  } catch {
    return null;
  }
}

function main() {
  const event = process.argv[2];
  const done = () => process.exit(0);
  process.on("uncaughtException", done);
  // Grok also runs the hooks in Claude's settings.
  if (!Object.hasOwn(STATES, event) || process.env.GROK_HOOK_EVENT) done();

  setTimeout(done, STDIN_TIMEOUT_MS);
  const chunks = [];
  process.stdin.on("data", (chunk) => chunks.push(chunk));
  process.stdin.on("end", () => {
    const payload = JSON.parse(Buffer.concat(chunks).toString("utf8"));
    // So does Cursor.
    if (payload.cursor_version) done();
    const remote = readRemote();
    const port = remote ? remote.port : readPort();
    const body = port && buildBody(event, payload, process.env);
    if (!body) done();
    setTimeout(done, event === "Stop" ? STOP_TIMEOUT_MS : POST_TIMEOUT_MS);
    const request = http.request(
      { host: "127.0.0.1", port, path: remote ? `/state/${remote.secret}` : "/state", method: "POST", headers: { "Content-Type": "application/json" } },
      done,
    );
    request.on("error", done);
    request.end(JSON.stringify(body));
  });
}

main();
