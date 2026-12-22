#!/usr/bin/env node
// Runs on a computer that the app reaches through SSH, for as long as that connection lives.
// Usage: node clawd-native-relay.js <port> [sessions folder of Codex]
//
// With a port, it stands in for SSH's own port forwarding where the server forbids it: what
// connects to that port of 127.0.0.1 is carried over this program's input and output. With 0,
// the forwarding is SSH's. In both cases it tells the app what Codex adds to its session logs:
// states, counts, titles, limits and the questions it asks. No other text, no commands and no
// answers leave this computer.
//
// Both ways, one JSON object a line. Nothing is written to disk, and it ends with its input.
//
// The place of hooks/codex-remote-monitor.js and hooks/remote-ssh-stdio-bridge.js of
// https://github.com/rullerzhou-afk/clawd-on-desk
// SPDX-License-Identifier: AGPL-3.0-only
"use strict";

const fs = require("fs");
const net = require("net");
const os = require("os");
const path = require("path");

const READY = "clawd-native-ready";
const POLL_MS = 1500;
const ACTIVE_MS = 5 * 60 * 1000;
const MAX_READ = 1 << 20;
const MAX_BATCH = 256 * 1024;
const MAX_ARGUMENTS = 64 * 1024;
const MAX_CONNECTIONS = 64;
const INDEX_READ = 512 * 1024;
const MAX_LINE = 4 * 1024 * 1024;

const text = (value, max = 4096) => (typeof value === "string" && value.length <= max ? value : undefined);
const said = (value) => (typeof value === "string" && value.trim() ? "x" : undefined);

/** Of one record of a session log, what the app needs. `null` when that is nothing. */
function slim(record) {
  if (!record || typeof record !== "object") return null;
  const { type, timestamp } = record;
  const from = record.payload && typeof record.payload === "object" ? record.payload : {};
  const out = { type: text(from.type, 128), turn_id: text(from.turn_id, 256) };
  if (type === "session_meta") {
    const names = ["id", "cwd", "originator", "codex_session_role", "agent_role", "agent_type"];
    for (const name of [...names, "parent_session_id", "parent_thread_id"]) out[name] = text(from[name]);
    const source = from.source;
    if (typeof source === "string") out.source = text(source, 128);
    else if (source && JSON.stringify(source).length <= 4096) out.source = source;
  } else if (type === "turn_context") {
    out.model = text(from.model, 128);
    out.summary = text(from.summary, 512);
  } else if (type === "event_msg") {
    if (from.item) out.item = { type: text(from.item.type, 128) };
    if (from.type === "agent_message") out.message = said(from.message);
    if (from.type === "token_count") {
      out.info = from.info;
      out.rate_limits = from.rate_limits;
    }
  } else if (type === "response_item") {
    for (const name of ["call_id", "callId", "name", "role"]) out[name] = text(from[name], 256);
    if (/^(request_user_input|(functions\.)?update_plan)$/.test(from.name || "")) {
      const size = from.arguments === undefined ? 0 : JSON.stringify(from.arguments).length;
      if (size <= MAX_ARGUMENTS) out.arguments = from.arguments;
    }
    if (from.role === "assistant" && Array.isArray(from.content)) {
      out.content = from.content.some((part) => part && said(part.text)) ? [{ text: "x" }] : [];
    }
  } else {
    return null;
  }
  return { type, timestamp: text(timestamp, 64), payload: out };
}

/** The two newest day folders, by name. */
function recentDays(sessions) {
  const inside = (folder, digits) => {
    try {
      const names = fs.readdirSync(folder).filter((name) => new RegExp(`^\\d{${digits}}$`).test(name));
      return names.sort().reverse().map((name) => path.join(folder, name));
    } catch {
      return [];
    }
  };
  const days = [];
  for (const year of inside(sessions, 4)) {
    for (const month of inside(year, 2)) {
      for (const day of inside(month, 2)) {
        days.push(day);
        if (days.length === 2) return days;
      }
    }
  }
  return days;
}

function readPart(file, start, length) {
  const handle = fs.openSync(file, "r");
  try {
    const bytes = Buffer.alloc(length);
    return bytes.subarray(0, fs.readSync(handle, bytes, 0, length, start));
  } finally {
    fs.closeSync(handle);
  }
}

/** What was added to the logs since the last look, given to `send` in parts. */
function createLogReader(sessions, send) {
  const offsets = new Map();
  let indexSeen = "";

  function readNames() {
    const file = path.join(path.dirname(sessions), "session_index.jsonl");
    let stat;
    try {
      stat = fs.statSync(file);
    } catch {
      return;
    }
    const seen = `${stat.size}:${stat.mtimeMs}`;
    if (seen === indexSeen) return;
    indexSeen = seen;
    const names = {};
    const length = Math.min(stat.size, INDEX_READ);
    for (const line of readPart(file, stat.size - length, length).toString("utf8").split("\n")) {
      try {
        const { id, thread_name: name } = JSON.parse(line);
        if (text(id, 128) && text(name, 512) && name.trim()) names[id] = name.trim();
      } catch {}
    }
    send({ names });
  }

  function readFile(file, size) {
    const known = offsets.has(file) && offsets.get(file) <= size;
    let at = known ? offsets.get(file) : Math.max(0, size - MAX_READ);
    const skip = !known && at > 0;
    const bytes = readPart(file, at, Math.min(size - at, MAX_READ));
    const end = bytes.lastIndexOf(10);
    if (end < 0) {
      // A line longer than a look has nothing that the app needs.
      offsets.set(file, bytes.length === MAX_READ ? at + bytes.length : at);
      return;
    }
    offsets.set(file, at + end + 1);
    const lines = bytes.subarray(0, end).toString("utf8").split("\n");
    if (skip) {
      lines.shift();
      // Whose session it is stands at the start.
      const head = readPart(file, 0, MAX_READ);
      const first = head.indexOf(10);
      if (first > 0) lines.unshift(head.subarray(0, first).toString("utf8"));
    }
    const name = path.basename(file);
    let batch = [];
    let length = 0;
    let first = !known;
    const flush = (last) => {
      if (batch.length || (first && last)) send({ log: name, first, last, now: Date.now(), lines: batch });
      first = false;
      batch = [];
      length = 0;
    };
    for (const line of lines) {
      let record = null;
      try {
        record = slim(JSON.parse(line));
      } catch {}
      if (!record) continue;
      const small = JSON.stringify(record);
      batch.push(small);
      length += small.length;
      if (length > MAX_BATCH) flush(false);
    }
    flush(true);
  }

  return function poll() {
    try {
      readNames();
    } catch {}
    for (const day of recentDays(sessions)) {
      let names = [];
      try {
        names = fs.readdirSync(day);
      } catch {}
      for (const name of names) {
        if (!name.startsWith("rollout-") || !name.endsWith(".jsonl")) continue;
        const file = path.join(day, name);
        try {
          const stat = fs.statSync(file);
          if (Date.now() - stat.mtimeMs <= ACTIVE_MS && offsets.get(file) !== stat.size) readFile(file, stat.size);
        } catch {}
      }
    }
  };
}

/** Carries connections over `send`. `take` gets what comes back. */
function createCarrier(send) {
  const open = new Map();
  let next = 1;
  const server = net.createServer({ allowHalfOpen: true }, (socket) => {
    if (open.size >= MAX_CONNECTIONS) return socket.destroy();
    const id = next++;
    open.set(id, socket);
    send({ open: id });
    socket.on("data", (bytes) => {
      if (send({ data: id, hex: bytes.toString("hex") })) return;
      socket.pause();
      process.stdout.once("drain", () => socket.resume());
    });
    socket.on("error", () => {});
    socket.on("close", () => {
      if (open.delete(id)) send({ end: id });
    });
  });
  const take = (message) => {
    const socket = open.get(message.data || message.end);
    if (!socket) return;
    if (message.data) {
      socket.write(Buffer.from(String(message.hex), "hex"));
    } else {
      open.delete(message.end);
      socket.end(() => socket.destroy());
    }
  };
  return { server, take };
}

function main() {
  const port = Number(process.argv[2]);
  const codex = process.env.CODEX_HOME ? process.env.CODEX_HOME.trim() : "";
  const sessions = process.argv[3] || path.join(codex || path.join(os.homedir(), ".codex"), "sessions");
  const send = (message) => process.stdout.write(`${JSON.stringify(message)}\n`);
  const quit = () => process.exit(0);
  process.stdout.on("error", quit);
  process.stdin.on("error", quit);
  process.stdin.on("end", quit);
  process.stdin.on("close", quit);

  const start = () => {
    // On a line of its own, whatever a login there said before.
    process.stdout.write(`\n${READY}\n`);
    send({ hello: 1, now: Date.now() });
    const poll = createLogReader(sessions, send);
    poll();
    setInterval(poll, POLL_MS);
  };
  if (!port) {
    process.stdin.resume();
    return start();
  }
  const { server, take } = createCarrier(send);
  server.on("error", (error) => {
    // In the words `ssh` has for it.
    if (error.code === "EADDRINUSE") process.stderr.write("remote port forwarding failed for listen port\n");
    else process.stderr.write(`${error.message}\n`);
    process.exit(1);
  });
  let left = "";
  process.stdin.setEncoding("utf8");
  process.stdin.on("data", (chunk) => {
    const lines = (left + chunk).split("\n");
    left = lines.pop();
    if (left.length > MAX_LINE) return process.exit(1);
    for (const line of lines) {
      try {
        take(JSON.parse(line));
      } catch {}
    }
  });
  server.listen(port, "127.0.0.1", start);
}

if (require.main === module) main();
module.exports = { slim, recentDays, createLogReader, createCarrier };
