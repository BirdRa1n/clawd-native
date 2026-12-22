#!/usr/bin/env node
// Claude Code status line that tells the pet Claude's subscription limits. Usage, in Claude's
// settings: "statusLine": {"type": "command", "command": "node clawd-native-statusline.js"}
//
// Sends only the session id and the used share and reset time of the 5-hour and 7-day limits,
// and prints a short line for Claude to show. If the owner had a status line before this one,
// it runs with the same input and its line is the one shown. Always succeeds, so it cannot change what the
// agent does.
//
// Adapted from hooks/claude-statusline.js and hooks/claude-rate-limits.js of
// https://github.com/rullerzhou-afk/clawd-on-desk
// SPDX-License-Identifier: AGPL-3.0-only
"use strict";

const { spawn, spawnSync } = require("child_process");
const fs = require("fs");
const http = require("http");
const os = require("os");
const path = require("path");

const APP = "clawd-native";
const STDIN_TIMEOUT_MS = 2000;
const POST_TIMEOUT_MS = 300;
// Claude refreshes the line often: a stuck command must not pile up.
const CHAIN_TIMEOUT_MS = 3000;
const CHAINED = "CLAWD_NATIVE_STATUSLINE";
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

function commandBefore() {
  // Two programs that each run "the one before" would call each other for ever.
  if (process.env[CHAINED]) return null;
  try {
    const file = path.join(__dirname, "claude-statusline-before.json");
    const command = JSON.parse(fs.readFileSync(file, "utf8")).statusLine.command;
    const usable = typeof command === "string" && command.trim() && !command.includes(path.basename(__filename));
    return usable ? command : null;
  } catch {
    return null;
  }
}

const isFile = (file) => {
  try { return fs.statSync(file).isFile(); } catch { return false; }
};

/** What Claude Code runs a status line with: `sh` or, on Windows, Git's Bash or else PowerShell. */
function shellFor(command, env = process.env) {
  if (process.platform !== "win32") return ["sh", ["-c", command]];
  const get = (name) => env[Object.keys(env).find((key) => key.toLowerCase() === name.toLowerCase())] || "";
  // Only the Bash beside a Git: another one on `PATH` may be WSL's.
  const beside = get("PATH").split(";").map((folder) => folder.replace(/^"|"$/g, ""))
    .filter((folder) => folder && isFile(path.join(folder, "git.exe")))
    .flatMap((folder) => [path.join(folder, "bash.exe"), path.join(folder, "..", "bin", "bash.exe")]);
  const usual = [get("ProgramFiles"), get("ProgramFiles(x86)"), get("LOCALAPPDATA") && path.join(get("LOCALAPPDATA"), "Programs")]
    .filter(Boolean).map((folder) => path.join(folder, "Git", "bin", "bash.exe"));
  const bash = [get("CLAUDE_CODE_GIT_BASH_PATH"), ...beside, ...usual].find((file) => path.isAbsolute(file) && isFile(file));
  if (bash) return [bash, ["-c", command]];
  const powershell = path.join(get("SystemRoot") || "C:\\Windows", "System32", "WindowsPowerShell", "v1.0", "powershell.exe");
  return [powershell, ["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", command]];
}

/** Also what the shell started. */
function stopAll(child) {
  if (process.platform === "win32") {
    // Git's Bash leaves no trace for `taskkill` from itself to what it starts, but its own list
    // has the variable that we gave them all.
    if (path.basename(child.spawnfile).toLowerCase() === "bash.exe") {
      const mark = `${CHAINED}=${process.pid}`;
      const script = `for f in $(/usr/bin/grep -lzx '${mark}' /proc/[0-9]*/environ 2>/dev/null); do p=\${f#/proc/}; kill -9 \${p%/environ}; done`;
      spawnSync(child.spawnfile, ["-c", script], { stdio: "ignore", windowsHide: true, timeout: 3000 });
    }
    const taskkill = path.join(process.env.SystemRoot || "C:\\Windows", "System32", "taskkill.exe");
    spawnSync(taskkill, ["/PID", String(child.pid), "/T", "/F"], { stdio: "ignore", windowsHide: true, timeout: 1000 });
    child.kill();
  } else {
    // Its own group.
    process.kill(-child.pid, "SIGKILL");
  }
}

// Its line goes straight to Claude. Calls back once with whether it ran at all.
function runBefore(command, input, then) {
  let child;
  let finished = false;
  const finish = (ran) => {
    if (finished) return;
    finished = true;
    clearTimeout(limit);
    then(ran);
  };
  const limit = setTimeout(() => {
    try {
      stopAll(child);
    } catch {}
    finish(true);
  }, CHAIN_TIMEOUT_MS);
  try {
    const [program, args] = shellFor(command);
    child = spawn(program, args, {
      stdio: ["pipe", "inherit", "ignore"],
      // A group of its own, to stop it whole. On Windows this would open a console.
      detached: process.platform !== "win32",
      windowsHide: true,
      env: { ...process.env, [CHAINED]: String(process.pid) },
    });
  } catch {
    finish(false);
    return;
  }
  child.on("error", () => finish(false));
  child.on("exit", () => finish(true));
  child.stdin.on("error", () => {});
  child.stdin.end(input);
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
function readPort() {
  const remote = readRemote();
  if (remote) return remote;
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
  const waiting = setTimeout(done, STDIN_TIMEOUT_MS);
  const chunks = [];
  process.stdin.on("data", (chunk) => chunks.push(chunk));
  process.stdin.on("end", () => {
    clearTimeout(waiting);
    const input = Buffer.concat(chunks);
    const before = commandBefore();
    let left = before ? 2 : 1;
    const part = () => {
      left -= 1;
      if (left === 0) done();
    };
    let payload = null;
    let body = null;
    try {
      payload = JSON.parse(input.toString("utf8"));
      body = buildBody(payload);
    } catch {}
    const ownLine = () => process.stdout.write(lineOf(payload, body && body.claude_quota) + "\n");
    if (before) {
      runBefore(before, input, (ran) => {
        if (!ran) ownLine();
        part();
      });
    } else {
      ownLine();
    }
    const found = body && readPort();
    if (!found) return part();
    const { port, secret } = found.secret ? found : { port: found };
    let sent = false;
    const finish = () => {
      if (!sent) part();
      sent = true;
    };
    setTimeout(finish, POST_TIMEOUT_MS);
    const request = http.request(
      { host: "127.0.0.1", port, path: secret ? `/state/${secret}` : "/state", method: "POST", headers: { "Content-Type": "application/json" } },
      finish,
    );
    request.on("error", finish);
    request.end(JSON.stringify(body));
  });
}

if (require.main === module) main();
module.exports = { quotaOf, buildBody, lineOf };
