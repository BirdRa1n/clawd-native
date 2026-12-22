#!/usr/bin/env node
// Claude Code status line that tells the pet Claude's subscription limits. Usage, in Claude's
// settings: "statusLine": {"type": "command", "command": "node clawd-native-statusline.js"}
//
// Sends only the session id and the used share and reset time of the 5-hour and 7-day limits,
// and prints a short line for Claude to show. Always succeeds, so it cannot change what the
// agent does.
//
// Adapted from hooks/claude-statusline.js and hooks/claude-rate-limits.js of
// https://github.com/rullerzhou-afk/clawd-on-desk
// SPDX-License-Identifier: AGPL-3.0-only
"use strict";

const fs = require("fs");
const http = require("http");
const os = require("os");
const path = require("path");

const APP = "clawd-native";
const STDIN_TIMEOUT_MS = 2000;
const POST_TIMEOUT_MS = 300;
const MAX_ID = 256;
const RATE_LIMIT_KEYS = { five_hour: "claudeFiveHour", seven_day: "claudeWeekly" };

function quotaOf(payload) {
  const limits = payload && typeof payload.rate_limits === "object" ? payload.rate_limits : null;
  if (!limits) return null;
  const out = {};
  for (const [key, field] of Object.entries(RATE_LIMIT_KEYS)) {
    const bucket = limits[key];
    if (!bucket || typeof bucket !== "object") continue;
    const usedPercent = Number(bucket.used_percentage);
    if (!Number.isFinite(usedPercent) || usedPercent < 0 || usedPercent > 100) continue;
    const entry = { usedPercent };
    const resetsAt = Number(bucket.resets_at);
    if (Number.isFinite(resetsAt) && resetsAt > 0) entry.resetAt = resetsAt * 1000;
    out[field] = entry;
  }
  return Object.keys(out).length ? out : null;
}

function buildBody(payload) {
  const session = payload && payload.session_id;
  const quota = quotaOf(payload);
  if (typeof session !== "string" || !session || session.length > MAX_ID || /[\0-\x1f]/.test(session)) return null;
  if (!quota) return null;
  return {
    state: "idle",
    event: "StatusLine",
    metadata_only: true,
    session_id: session,
    agent_id: "claude-code",
    claude_quota: quota,
  };
}

function lineOf(payload, quota) {
  const parts = [];
  const model = payload && payload.model && payload.model.display_name;
  if (typeof model === "string" && model && model.length <= 64) parts.push(model.replace(/[\0-\x1f]/g, ""));
  const context = payload && payload.context_window && Number(payload.context_window.used_percentage);
  if (Number.isFinite(context)) parts.push(`${Math.round(context)}% ctx`);
  if (quota && quota.claudeWeekly) parts.push(`${Math.round(quota.claudeWeekly.usedPercent)}% weekly`);
  return parts.join(" · ");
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
  setTimeout(done, STDIN_TIMEOUT_MS);
  const chunks = [];
  process.stdin.on("data", (chunk) => chunks.push(chunk));
  process.stdin.on("end", () => {
    const payload = JSON.parse(Buffer.concat(chunks).toString("utf8"));
    const body = buildBody(payload);
    process.stdout.write(lineOf(payload, body && body.claude_quota) + "\n");
    const port = body && readPort();
    if (!port) done();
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
module.exports = { quotaOf, buildBody, lineOf };
