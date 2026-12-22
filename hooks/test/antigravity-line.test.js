"use strict";

const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const { test } = require("node:test");
const path = require("node:path");

const script = path.join(__dirname, "..", "clawd-native-antigravity-line.js");
const { buildBody, contextOf, lineOf, quotaOf } = require(script);

const payload = {
  conversation_id: "c1",
  cwd: "/secret/folder",
  agent_state: "working",
  model: { display_name: "Gemini 3 Pro" },
  context_window: { context_window_size: 1000, total_input_tokens: 200, total_output_tokens: 50 },
  quota: {
    "gemini-5h": { remaining_fraction: 0.75, reset_in_seconds: 90 },
    "3p-weekly": { remaining_fraction: 2 },
    "gemini-weekly": { remaining_fraction: "?" },
  },
};

test("sends the session, the model, the tokens and the limits, and no folder", () => {
  assert.deepEqual(buildBody(payload, 600_000), {
    state: "idle",
    event: "StatusLine",
    metadata_only: true,
    session_id: "antigravity:c1",
    agent_id: "antigravity-cli",
    model: "Gemini 3 Pro",
    context_usage: { used: 250, limit: 1000, percent: 25 },
    antigravity_quota: {
      geminiFiveHour: { usedPercent: 25, resetAt: 720_000 },
      thirdPartyWeekly: { usedPercent: 0 },
    },
  });
  assert.equal(buildBody({}), null);
  assert.equal(quotaOf({}, 0), undefined);
  assert.deepEqual(contextOf({ context_window: { used_percentage: 10, context_window_size: 200 } }), {
    used: 20, limit: 200, percent: 10,
  });
});

test("always prints a line, even without the app or with nonsense", () => {
  assert.equal(lineOf(payload), "Gemini 3 Pro · 25% ctx · working");
  const home = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-line-"));
  const run = (input) => spawnSync(process.execPath, [script], { input, env: { ...process.env, HOME: home, USERPROFILE: home }, encoding: "utf8" });
  assert.equal(run(JSON.stringify(payload)).stdout, "Gemini 3 Pro · 25% ctx · working\n");
  const bad = run("nonsense");
  assert.equal(bad.stdout, "\n");
  assert.equal(bad.status, 0);
  fs.rmSync(home, { recursive: true });
});
