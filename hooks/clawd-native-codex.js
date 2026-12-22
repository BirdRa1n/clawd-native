// What only Codex's hook needs: its helper threads, its subagents and whether a turn ended with
// an answer. Reads Codex's own log of the session for that, and sends only yes or no.
//
// Adapted from hooks/codex-hook.js, codex-internal-worker.js, codex-subagent-fields.js,
// codex-originator.js and codex-assistant-output.js of https://github.com/rullerzhou-afk/clawd-on-desk
// SPDX-License-Identifier: AGPL-3.0-only
"use strict";

const fs = require("fs");
const os = require("os");
const path = require("path");

const TAIL_BYTES = 256 * 1024;
const META_BYTES = 64 * 1024;
const CLI_ORIGINATORS = new Set(["codex-tui", "codex_cli_rs"]);
const ROOT_ROLES = new Set(["root", "main", "primary"]);
const SUBAGENT_ROLES = new Set(["subagent", "child", "delegate", "delegated", "explorer", "worker"]);
const TITLE_START = "Keep the current chat title ";
const TITLE_END = " if it still fits the conversation.\n"
  + "If the focus has changed, write a more useful title in the user's language, up to 24 characters.\n"
  + 'Reply only with JSON: {"title":"...","description":"a search summary, up to 100 characters"}. Do not use tools.';
const SUGGESTION_STARTS = [
  "# Overview\n\nGenerate 0 to 3 hyperpersonalized suggestions for what this user can do with Codex",
  "You are an expert at upholding safety and compliance standards for Codex ambient suggestions",
];
const SKIPPED_ITEMS = new Set([
  "function_call", "function_call_output", "custom_tool_call", "custom_tool_call_output", "web_search_call",
  "reasoning", "local_shell_call", "tool_call", "tool_result",
]);

const isObject = (value) => !!value && typeof value === "object" && !Array.isArray(value);
const hasText = (value) => typeof value === "string" && value.trim() !== "";
const lower = (value) => (typeof value === "string" ? value.trim().toLowerCase() : "");

function noTranscript(payload) {
  const file = payload.transcript_path;
  return file === undefined || file === null || (typeof file === "string" && !file.trim());
}

function codexHome(env, home = os.homedir()) {
  return hasText(env.CODEX_HOME) ? env.CODEX_HOME : path.join(home, ".codex");
}

/** Codex's memory worker runs in its own folder and writes no log. */
function isMemoryWorker(payload, env, home) {
  const cwd = payload.cwd;
  const windows = process.platform === "win32";
  const goesUp = (dir) => dir.split(windows ? /[\\/]/ : "/").includes("..");
  if (!hasText(cwd) || !noTranscript(payload) || goesUp(cwd)) return false;
  const root = codexHome(env, home);
  if (!path.isAbsolute(root) || goesUp(root)) return false;
  // Windows writes one folder in several ways: `C:\x`, `c:/x`, `\\?\C:\x`.
  const plain = (dir) => (windows
    ? path.normalize(dir.replace(/^\\\\\?\\(?!UNC\\)/i, "")).replace(/\\+$/, "").toLowerCase()
    : dir);
  const inside = (dir, base) => plain(dir) === plain(base) || plain(dir).startsWith(plain(base) + path.sep);
  const real = (dir) => {
    try { return fs.realpathSync(dir); } catch { return dir; }
  };
  return inside(cwd, root) || inside(real(cwd), real(root));
}

/** A thread of Codex Desktop's app server, which writes no log. */
function isEphemeral(payload, env) {
  const source = lower(payload.source);
  if (CLI_ORIGINATORS.has(lower(payload.originator)) || ["cli", "exec", "mcp"].includes(source)) return false;
  if (!noTranscript(payload)) return false;
  const originator = env.CODEX_INTERNAL_ORIGINATOR_OVERRIDE;
  return hasText(originator) && !CLI_ORIGINATORS.has(lower(originator));
}

function isTitleRefresh(prompt) {
  if (typeof prompt !== "string" || !prompt.startsWith(TITLE_START) || !prompt.endsWith(TITLE_END)) return false;
  const encoded = prompt.slice(TITLE_START.length, -TITLE_END.length);
  try {
    const title = JSON.parse(encoded);
    return typeof title === "string" && JSON.stringify(title) === encoded;
  } catch {
    return false;
  }
}

function isSuggestionPrompt(prompt) {
  return typeof prompt === "string" && SUGGESTION_STARTS.some((start) => prompt.replace(/^\s+/, "").startsWith(start));
}

function roleOf(value) {
  const role = lower(value);
  return ROOT_ROLES.has(role) ? "root" : SUBAGENT_ROLES.has(role) ? "subagent" : "unknown";
}

function roleOfSource(source) {
  if (isObject(source)) {
    if (Object.hasOwn(source, "subagent")) return source.subagent === false || source.subagent === null ? "root" : "subagent";
    return roleOf(source.role || source.type || source.kind);
  }
  const value = lower(source);
  if (value === "subagent" || value === "agent-subagent") return "subagent";
  if (["cli", "codex-cli", "codex-tui"].includes(value)) return "root";
  return "unknown";
}

function roleOfMeta(meta) {
  if (!isObject(meta)) return "unknown";
  for (const role of [roleOfSource(meta.source), roleOf(meta.codex_session_role), roleOf(meta.agent_role), roleOf(meta.agent_type)]) {
    if (role !== "unknown") return role;
  }
  return hasText(meta.parent_session_id) || hasText(meta.parent_thread_id) ? "subagent" : "unknown";
}

function readHead(file, bytes) {
  let handle;
  try {
    handle = fs.openSync(file, "r");
    const buffer = Buffer.alloc(bytes);
    const read = fs.readSync(handle, buffer, 0, bytes, 0);
    return buffer.subarray(0, read).toString("utf8");
  } catch {
    return "";
  } finally {
    if (handle !== undefined) fs.closeSync(handle);
  }
}

function readTail(file, bytes) {
  let handle;
  try {
    handle = fs.openSync(file, "r");
    const { size } = fs.fstatSync(handle);
    const buffer = Buffer.alloc(Math.min(size, bytes));
    fs.readSync(handle, buffer, 0, buffer.length, size - buffer.length);
    return buffer.toString("utf8");
  } catch {
    return "";
  } finally {
    if (handle !== undefined) fs.closeSync(handle);
  }
}

function records(text) {
  return text.split("\n").flatMap((line) => {
    try {
      const record = JSON.parse(line);
      return isObject(record) ? [record] : [];
    } catch {
      return [];
    }
  });
}

function isSubagent(payload) {
  for (const role of [roleOf(payload.codex_session_role), roleOfSource(payload.source)]) {
    if (role !== "unknown") return role === "subagent";
  }
  if (!hasText(payload.transcript_path)) return false;
  const meta = records(readHead(payload.transcript_path, META_BYTES)).find((record) => record.type === "session_meta");
  return roleOfMeta(meta && meta.payload) === "subagent";
}

function textOf(value) {
  if (typeof value === "string") return value;
  if (Array.isArray(value)) {
    return value.map((part) => {
      if (typeof part === "string") return part;
      if (!isObject(part) || SKIPPED_ITEMS.has(part.type)) return "";
      return ["text", "output_text", undefined, ""].includes(part.type) ? textOf(part.text) : "";
    }).join("");
  }
  if (isObject(value)) return ["content", "text", "output_text", "message", "delta"].map((key) => textOf(value[key])).join("");
  return "";
}

function answers(record) {
  const item = isObject(record.payload) ? record.payload : null;
  if (!item) return false;
  if (record.type === "event_msg" && item.type === "agent_message") return hasText(textOf(item));
  if (record.type !== "response_item" || SKIPPED_ITEMS.has(item.type)) return false;
  const role = lower(item.role);
  if (role && role !== "assistant") return false;
  const known = ["message", "agent_message", "assistant_message", "output_text", "text"].includes(item.type);
  return (known || role === "assistant") && hasText(textOf(item));
}

function startsTurn(record) {
  const item = isObject(record.payload) ? record.payload : null;
  if (!item) return false;
  if (record.type === "event_msg") return item.type === "task_started" || item.type === "user_message";
  return record.type === "response_item" && item.type === "message" && lower(item.role) === "user";
}

/** The current turn ended with something written by Codex. */
function hasAnswer(payload) {
  if (hasText(payload.last_assistant_message)) return true;
  if (!hasText(payload.transcript_path)) return false;
  const all = records(readTail(payload.transcript_path, TAIL_BYTES));
  for (let index = all.length - 1; index >= 0; index--) {
    if (answers(all[index])) return true;
    if (startsTurn(all[index])) return false;
  }
  return false;
}

/** Adds Codex's fields to `body`, or returns `null` for an event never to show. */
function shape(body, raw, payload, env, home) {
  if (isMemoryWorker(payload, env, home)) return null;
  const ephemeral = isEphemeral(payload, env);
  if (ephemeral && raw === "SessionStart") return null;
  if (ephemeral && raw === "UserPromptSubmit" && (isSuggestionPrompt(payload.prompt) || isTitleRefresh(payload.prompt))) {
    body.internal_thread = true;
  }
  if (ephemeral) body.temporary_chat = true;
  else if (hasText(payload.transcript_path)) body.temporary_chat = false;
  if (isSubagent(payload)) body.subagent_session = true;
  if (raw === "Stop") {
    if (payload.stop_hook_active === true) body.stop_hook_active = true;
    if (hasAnswer(payload)) body.final_text = true;
  }
  return body;
}

module.exports = { shape, isMemoryWorker, isEphemeral, isTitleRefresh, isSuggestionPrompt, hasAnswer, isSubagent };
