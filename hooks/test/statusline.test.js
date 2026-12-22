"use strict";

const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const { test } = require("node:test");
const path = require("node:path");
const { buildBody, lineOf } = require(path.join(__dirname, "..", "clawd-native-statusline.js"));

const payload = {
  session_id: "s1",
  model: { display_name: "Opus" },
  workspace: { current_dir: "/secret/folder" },
  transcript_path: "/secret/transcript.jsonl",
  context_window: { used_percentage: 41.6 },
  rate_limits: {
    five_hour: { used_percentage: 12.5, resets_at: 1_800_000_000 },
    seven_day: { used_percentage: 60 },
  },
};

test("sends only the session and the limits", () => {
  const body = buildBody(payload);
  assert.deepEqual(body, {
    state: "idle",
    event: "StatusLine",
    metadata_only: true,
    session_id: "s1",
    agent_id: "claude-code",
    claude_quota: {
      claudeFiveHour: { usedPercent: 12.5, resetAt: 1_800_000_000_000 },
      claudeWeekly: { usedPercent: 60 },
    },
  });
  assert.equal(JSON.stringify(body).includes("secret"), false);
});

test("sends nothing without limits or with a strange session", () => {
  assert.equal(buildBody({ session_id: "s1" }), null);
  assert.equal(buildBody({ ...payload, session_id: "a\nb" }), null);
  assert.equal(buildBody({ session_id: "s1", rate_limits: { five_hour: { used_percentage: "x" } } }), null);
});

test("prints a short line", () => {
  assert.equal(lineOf(payload, buildBody(payload).claude_quota), "Opus · 42% ctx · 60% weekly");
});

/// Runs a copy of the script with `command` as the status line that was there before.
function run(command, input = JSON.stringify(payload)) {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-line-"));
  try {
    const script = path.join(home, "clawd-native-statusline.js");
    fs.copyFileSync(path.join(__dirname, "..", "clawd-native-statusline.js"), script);
    if (command) {
      const kept = JSON.stringify({ statusLine: { type: "command", command } });
      fs.writeFileSync(path.join(home, "claude-statusline-before.json"), kept);
    }
    const env = { ...process.env, HOME: home, USERPROFILE: home };
    const started = Date.now();
    const { status, stdout } = spawnSync(process.execPath, [script], { input, env, encoding: "utf8" });
    return { status, stdout, took: Date.now() - started };
  } finally {
    fs.rmSync(home, { recursive: true, force: true });
  }
}

test("the line that was there before is the one shown, with the same input", () => {
  assert.equal(run(null).stdout, "Opus · 42% ctx · 60% weekly\n");
  const { status, stdout } = run("echo \"mine $(wc -c | tr -d ' ')\"");
  assert.equal(status, 0);
  assert.equal(stdout, `mine ${Buffer.byteLength(JSON.stringify(payload))}\n`);
  assert.equal(run("cat", "not json").stdout, "not json");
});

test("a stuck line is stopped, and ours never runs itself", () => {
  const stuck = run("sleep 20 | cat");
  assert.equal(stuck.status, 0);
  assert.ok(stuck.took < 6000, `${stuck.took} ms`);
  // Also a program of the system itself, after a pipe.
  const beat = path.join(fs.mkdtempSync(path.join(os.tmpdir(), "clawd-beat-")), "beat");
  try {
    const script = path.join(path.dirname(beat), "beat.js");
    fs.writeFileSync(script, `setInterval(() => require("fs").appendFileSync(${JSON.stringify(beat)}, "x"), 50)`);
    const other = run(`node "${script.replaceAll("\\", "/")}" | cat`);
    assert.ok(other.took < 6000, `${other.took} ms`);
    const size = fs.statSync(beat).size;
    assert.ok(size > 0);
    spawnSync(process.execPath, ["-e", "setTimeout(() => {}, 500)"]);
    assert.equal(fs.statSync(beat).size, size, "it still runs");
  } finally {
    fs.rmSync(path.dirname(beat), { recursive: true, force: true });
  }
  assert.equal(run("node /x/clawd-native-statusline.js").stdout, "Opus · 42% ctx · 60% weekly\n");
});
