#!/usr/bin/env node
// Antigravity's status line, which tells the pet how full the context is and the account's
// limits. Put in ~/.gemini/antigravity-cli/settings.json with the hooks, only when the owner has
// no status line there. Always prints a line and never fails: Antigravity shows what it prints.
//
// Sends only the session id, the model's name, the tokens and the shares with their reset times.
//
// Adapted from hooks/antigravity-statusline.js, antigravity-context-usage.js and quota-bucket.js
// of https://github.com/rullerzhou-afk/clawd-on-desk
// SPDX-License-Identifier: AGPL-3.0-only
"use strict";

const fs = require("fs");
const http = require("http");
const os = require("os");
const path = require("path");

const APP = "clawd-native";
const STDIN_TIMEOUT_MS = 2000;
const POST_TIMEOUT_MS = 150;
const MAX_ID = 256;
const BUCKETS = {
  "gemini-5h": "geminiFiveHour",
  "gemini-weekly": "geminiWeekly",
  "3p-5h": "thirdPartyFiveHour",
  "3p-weekly": "thirdPartyWeekly",
};

const amount = (value) => {
  const n = Number(value);
  return Number.isFinite(n) && n >= 0 ? n : null;
};
const percent = (value) => Math.max(0, Math.min(100, Math.round(value)));

function contextOf(payload) {
  const window = payload && typeof payload.context_window === "object" ? payload.context_window : null;
  if (!window) return undefined;
  const limit = amount(window.context_window_size);
  const input = amount(window.total_input_tokens);
  const output = amount(window.total_output_tokens);
  const share = amount(window.used_percentage);
  let used = null;
  if (input !== null || output !== null) used = (input || 0) + (output || 0);
  else if (share !== null && limit !== null) used = Math.round((share / 100) * limit);
  if (used === null) return undefined;
  if (!limit) return { used };
  return { used, limit, percent: percent(share !== null ? share : (used / limit) * 100) };
}

/** What is left, turned into what was used; the time until the reset, into when it is. */
function quotaOf(payload, now) {
  const quota = payload && typeof payload.quota === "object" ? payload.quota : null;
  const out = {};
  for (const [key, field] of Object.entries(BUCKETS)) {
    const bucket = quota && quota[key];
    if (!bucket || typeof bucket !== "object") continue;
    const left = Number(bucket.remaining_fraction);
    if (!Number.isFinite(left)) continue;
    out[field] = { usedPercent: (1 - Math.max(0, Math.min(1, left))) * 100 };
    const seconds = Number(bucket.reset_in_seconds);
    // To the minute, or it would move a little each time.
    if (Number.isFinite(seconds)) out[field].resetAt = Math.round((now + seconds * 1000) / 60000) * 60000;
  }
  return Object.keys(out).length ? out : undefined;
}

function modelOf(payload) {
  const model = payload && typeof payload.model === "object" ? payload.model : null;
  const name = model && [model.display_name, model.id].find((text) => typeof text === "string" && text.trim());
  return name ? name.replace(/\p{Cc}+/gu, " ").trim().slice(0, 128) : undefined;
}

function buildBody(payload, now = Date.now()) {
  const id = payload && payload.conversation_id;
  if (id === undefined || id === null || id === "") return null;
  const session = String(id);
  if (session.length > MAX_ID || /\p{Cc}/u.test(session)) return null;
  return {
    state: "idle",
    event: "StatusLine",
    metadata_only: true,
    session_id: session.startsWith("antigravity:") ? session : `antigravity:${session}`,
    agent_id: "antigravity-cli",
    model: modelOf(payload),
    context_usage: contextOf(payload),
    antigravity_quota: quotaOf(payload, now),
  };
}

function lineOf(payload) {
  const context = contextOf(payload);
  const parts = [modelOf(payload)];
  if (context && context.percent !== undefined) parts.push(`${context.percent}% ctx`);
  if (payload && typeof payload.agent_state === "string") parts.push(payload.agent_state);
  return parts.filter(Boolean).join(" · ");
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

function main() {
  const done = () => process.exit(0);
  process.on("uncaughtException", done);
  const print = (line, then) => process.stdout.write(`${line}\n`, then);
  const waiting = setTimeout(() => print("", done), STDIN_TIMEOUT_MS);
  const chunks = [];
  process.stdin.on("data", (chunk) => chunks.push(chunk));
  process.stdin.on("end", () => {
    clearTimeout(waiting);
    let line = "";
    let body = null;
    try {
      const payload = JSON.parse(Buffer.concat(chunks).toString("utf8"));
      line = lineOf(payload);
      body = buildBody(payload);
    } catch {}
    const port = body && readPort();
    if (!port) {
      print(line, done);
      return;
    }
    print(line);
    setTimeout(done, POST_TIMEOUT_MS);
    const request = http.request(
      { host: "127.0.0.1", port, path: "/state", method: "POST", headers: { "Content-Type": "application/json" } },
      done,
    );
    request.on("error", done);
    request.end(JSON.stringify(body));
  });
}

if (require.main === module) main();
module.exports = { buildBody, contextOf, lineOf, quotaOf };
