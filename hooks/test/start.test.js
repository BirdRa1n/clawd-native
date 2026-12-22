"use strict";

const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { afterEach, beforeEach, test } = require("node:test");

const HOOK = path.join(__dirname, "..", "clawd-native-start.js");

let home;
let program;
let opened;
let options = {};

beforeEach(() => {
  home = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-start-"));
  fs.mkdirSync(path.join(home, ".clawd-native"));
  opened = path.join(home, "opened");
  program = path.join(home, "the pet");
  if (process.platform === "win32") {
    // Only an `.exe` starts by itself there: Node.js, which writes when it gets no script.
    program = process.execPath;
    const note = path.join(home, "note.js");
    fs.writeFileSync(note, `if (process.argv.length < 2) require("fs").appendFileSync(${JSON.stringify(opened)}, "open\\n");`);
    options = { NODE_OPTIONS: `--require ${JSON.stringify(note)}` };
  } else {
    fs.writeFileSync(program, `#!/bin/sh\necho open >> "${opened}"\n`, { mode: 0o755 });
  }
});

afterEach(() => fs.rmSync(home, { recursive: true, force: true }));

function start(...args) {
  const run = spawnSync(process.execPath, [HOOK, ...args], {
    env: { ...process.env, ...options, HOME: home, USERPROFILE: home },
    input: "{}",
    encoding: "utf8",
  });
  assert.deepEqual([run.status, run.stdout, run.stderr], [0, "", ""]);
}

async function times() {
  await new Promise((resolve) => setTimeout(resolve, 500));
  return fs.existsSync(opened) ? fs.readFileSync(opened, "utf8").trim().split("\n").length : 0;
}

function runtime(ownerPid) {
  const text = JSON.stringify({ app: "clawd-native", port: 23433, ownerPid });
  fs.writeFileSync(path.join(home, ".clawd-native", "runtime.json"), text);
}

test("opens the pet once for sessions that start together", async () => {
  start(program);
  start(program);
  assert.equal(await times(), 1);
});

test("does nothing while the pet is open", async () => {
  runtime(process.pid);
  start(program);
  assert.equal(await times(), 0);
});

test("a crash does not leave it closed", async () => {
  const gone = spawnSync(process.execPath, ["-e", ""]).pid;
  runtime(gone);
  const claim = path.join(home, ".clawd-native", "starting");
  fs.writeFileSync(claim, "");
  fs.utimesSync(claim, new Date(0), new Date(0));
  start(program);
  assert.equal(await times(), 1);
});

test("a program that is not there is no error", async () => {
  start(path.join(home, "moved"));
  start("relative");
  start();
  assert.equal(await times(), 0);
});

test("Codex opens it only where the app left its program", async () => {
  const hook = path.join(__dirname, "..", "clawd-native-agent-hook.js");
  const codex = (event) => {
    const env = { ...process.env, ...options, HOME: home, USERPROFILE: home };
    delete env.CODEX_HOME;
    const input = JSON.stringify({ session_id: "s", cwd: home, source: "startup" });
    const run = spawnSync(process.execPath, [hook, "codex", event], { env, input, encoding: "utf8" });
    assert.equal(run.status, 0);
  };
  codex("SessionStart");
  assert.equal(await times(), 0);
  fs.writeFileSync(path.join(home, ".clawd-native", "codex-start"), program);
  codex("Stop");
  assert.equal(await times(), 0);
  codex("SessionStart");
  assert.equal(await times(), 1);
});
