"use strict";

const assert = require("node:assert/strict");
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
