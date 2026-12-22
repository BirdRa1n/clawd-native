"use strict";

const assert = require("node:assert/strict");
const { spawn } = require("node:child_process");
const fs = require("node:fs");
const http = require("node:http");
const net = require("node:net");
const os = require("node:os");
const path = require("node:path");
const test = require("node:test");
const { slim, createLogReader } = require("../clawd-native-relay.js");

const SCRIPT = path.join(__dirname, "..", "clawd-native-relay.js");
const THREAD = "0199a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b";

function folder(t) {
  const made = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-relay-"));
  t.after(() => fs.rmSync(made, { recursive: true, force: true }));
  return made;
}

test("nothing that was said or run leaves the computer", () => {
  const records = [
    { type: "event_msg", payload: { type: "user_message", message: "SECRET" } },
    { type: "event_msg", payload: { type: "agent_message", message: "SECRET" } },
    { type: "event_msg", payload: { type: "exec_command_end", stdout: "SECRET", command: ["SECRET"] } },
    { type: "response_item", payload: { type: "message", role: "assistant", content: [{ text: "SECRET" }] } },
    { type: "response_item", payload: { type: "function_call", name: "shell", call_id: "c", arguments: "SECRET" } },
    { type: "response_item", payload: { type: "function_call_output", call_id: "c", output: "SECRET" } },
    { type: "session_meta", payload: { id: THREAD, cwd: "/w", instructions: "SECRET", git: "SECRET" } },
    { type: "compacted", payload: { message: "SECRET" } },
  ];
  for (const record of records) assert.ok(!JSON.stringify(slim(record)).includes("SECRET"), JSON.stringify(slim(record)));
  assert.equal(slim(records[1]).payload.message, "x");
  assert.equal(slim(records[4]).payload.name, "shell");
  const plan = { type: "response_item", payload: { type: "function_call", name: "update_plan", arguments: '{"plan":[]}' } };
  assert.equal(slim(plan).payload.arguments, '{"plan":[]}');
});

test("tells what is added to a log, once, and the names", (t) => {
  const home = folder(t);
  const day = path.join(home, "sessions", "2026", "12", "22");
  fs.mkdirSync(day, { recursive: true });
  const file = path.join(day, `rollout-2026-12-22T10-00-00-${THREAD}.jsonl`);
  const line = (type, payload) => `${JSON.stringify({ type, timestamp: "2026-12-22T10:00:00Z", payload })}\n`;
  // Longer than one look: its first line still comes.
  fs.writeFileSync(file, line("session_meta", { id: THREAD, cwd: "/w/demo" }) + "x".repeat(1200000) + "\n");
  fs.appendFileSync(file, line("event_msg", { type: "task_started" }));
  fs.writeFileSync(path.join(home, "session_index.jsonl"), JSON.stringify({ id: THREAD, thread_name: "Fix it" }) + "\n");
  const sent = [];
  const poll = createLogReader(path.join(home, "sessions"), (message) => sent.push(message));
  poll();
  assert.deepEqual(sent[0], { names: { [THREAD]: "Fix it" } });
  assert.equal(sent[1].first, true);
  assert.deepEqual(sent[1].lines.map((it) => JSON.parse(it).type), ["session_meta", "event_msg"]);
  poll();
  assert.equal(sent.length, 2);
  const whole = line("event_msg", { type: "task_complete" });
  fs.appendFileSync(file, whole.slice(0, 20));
  poll();
  assert.equal(sent.length, 2, "half a line waits");
  fs.appendFileSync(file, whole.slice(20));
  poll();
  assert.equal(sent[2].first, false);
  assert.equal(sent[2].lines.length, 1);
});

test("carries a request and its answer, and ends with its input", async (t) => {
  const home = folder(t);
  const probe = net.createServer().listen(0, "127.0.0.1");
  await new Promise((done) => probe.on("listening", done));
  const { port } = probe.address();
  await new Promise((done) => probe.close(done));
  const child = spawn(process.execPath, [SCRIPT, String(port)], { env: { ...process.env, HOME: home, USERPROFILE: home, CODEX_HOME: "" } });
  t.after(() => child.kill());
  const answer = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";
  let request = "";
  let left = "";
  let ready;
  const isReady = new Promise((done) => (ready = done));
  child.stdout.on("data", (chunk) => {
    const lines = (left + chunk).split("\n");
    left = lines.pop();
    for (const line of lines) {
      if (line === "clawd-native-ready") ready();
      if (!line.startsWith("{")) continue;
      const message = JSON.parse(line);
      if (!message.data) continue;
      request += Buffer.from(message.hex, "hex").toString();
      if (!request.endsWith("{}")) continue;
      child.stdin.write(`${JSON.stringify({ data: message.data, hex: Buffer.from(answer).toString("hex") })}\n`);
      child.stdin.write(`${JSON.stringify({ end: message.data })}\n`);
    }
  });
  await isReady;
  const body = await new Promise((done, fail) => {
    const sent = http.request({ host: "127.0.0.1", port, path: "/state/x", method: "POST" }, (response) => {
      let all = "";
      response.on("data", (chunk) => (all += chunk));
      response.on("end", () => done(all));
    });
    sent.on("error", fail);
    sent.end("{}");
  });
  assert.equal(body, "ok");
  assert.match(request, /^POST \/state\/x HTTP\/1\.1/);

  const second = spawn(process.execPath, [SCRIPT, String(port)], { env: { ...process.env, HOME: home, USERPROFILE: home } });
  let errors = "";
  second.stderr.on("data", (chunk) => (errors += chunk));
  await new Promise((done) => second.on("exit", done));
  assert.match(errors, /remote port forwarding failed/);

  const ended = new Promise((done) => child.on("exit", done));
  child.stdin.end();
  assert.equal(await ended, 0);
});
