// Records the original's session history (write, load, resume target and the macOS resume
// command), for crates/extras/tests/history.rs. Runs in a temporary folder.
// Usage: node tools/record-history.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const os = require("os");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const need = (file) => require(path.join(upstream, file));
const history = need("hooks/session-history.js");
const loader = need("src/session-history-loader.js");
const launch = need("src/launch-claude.js");

const T = 1_750_000_000_000;
const UPTIME = 3600; // seconds: booted an hour before T
const base = { agent_id: "claude-code", session_id: "s-1", cwd: "/work/app" };
const env = {};

function story(name, steps) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-history-"));
  const historyDir = path.join(dir, "session-history-v1");
  const out = [];
  for (const step of steps) {
    if (step.load) {
      const rows = history.loadSessionHistory({ historyDir, now: step.at, uptime: () => step.uptime ?? UPTIME + (step.at - T) / 1000 });
      out.push({ ...step, rows: rows.map(({ profile, ...row }) => row) });
      continue;
    }
    const result = history.recordSessionHistoryFromStateBody(step.body, {
      historyDir, eventAt: step.at, uptime: () => UPTIME + (step.at - T) / 1000, env,
    });
    out.push({ ...step, written: result.written, reason: result.reason || null, record: result.record || null });
  }
  fs.rmSync(dir, { recursive: true, force: true });
  return { name, steps: out };
}

const b = (extra) => ({ ...base, ...extra });
const stories = [
  story("a turn and its end", [
    { at: T, body: b({ event: "SessionStart", state: "idle" }) },
    { at: T + 1000, body: b({ event: "UserPromptSubmit", state: "thinking", session_title: "  Fix\tthe build  " }) },
    { at: T + 2000, body: b({ event: "PreToolUse", state: "working" }) },
    { at: T + 40_000, body: b({ event: "PostToolUse", state: "working" }) },
    { at: T + 50_000, body: b({ event: "Stop", state: "attention" }) },
    { at: T + 60_000, load: true },
  ]),
  story("stops that hold and settle", [
    { at: T, body: b({ event: "UserPromptSubmit", state: "thinking" }) },
    { at: T + 1000, body: b({ event: "Stop", state: "attention", background_subagents_count: 2 }) },
    { at: T + 2000, body: b({ event: "Stop", state: "attention", stop_hook_active: true }) },
    { at: T + 3000, body: b({ event: "Stop", state: "attention", background_tasks_count: 1 }) },
    { at: T + 4000, body: b({ event: "SubagentStop", state: "working" }) },
    { at: T + 5000, body: b({ event: "Stop", state: "attention", background_tasks_count: 1, assistant_last_output: "done" }) },
    { at: T + 6000, body: b({ event: "SubagentStop", state: "working" }) },
  ]),
  story("refused bodies", [
    { at: T, body: b({ event: "UserPromptSubmit", state: "thinking", headless: true }) },
    { at: T, body: b({ event: "UserPromptSubmit", state: "thinking", agent_id: "codex" }) },
    { at: T, body: b({ event: "UserPromptSubmit", state: "thinking", session_id: "bad id" }) },
    { at: T, body: b({ event: "UserPromptSubmit", state: "thinking", session_id: "default" }) },
    { at: T, body: b({ event: "PostToolBatch", state: "working" }) },
    { at: T, body: b({ event: "Notification", state: "notification" }) },
    { at: T, body: b({ event: "SubagentStop", state: "working" }) },
    { at: T, body: b({ event: "UserPromptSubmit", state: "thinking", wsl_distro: "Ubuntu" }) },
  ]),
  story("older events and title from a prompt", [
    { at: T + 5000, body: b({ event: "UserPromptSubmit", state: "thinking", session_title: "Real title" }) },
    { at: T + 1000, body: b({ event: "PreToolUse", state: "working" }) },
    { at: T + 6000, body: b({ event: "PreToolUse", state: "working", session_title: "typed words", session_title_from_prompt: true }) },
    { at: T + 7000, body: b({ event: "Stop", state: "attention", cwd: "bad\u0001cwd" }) },
    { at: T + 8000, body: b({ event: "UserPromptSubmit", state: "thinking", session_title: "x".repeat(200) }) },
  ]),
  story("interrupted sessions come first", [
    { at: T, body: b({ session_id: "ended", event: "UserPromptSubmit", state: "thinking" }) },
    { at: T + 1000, body: b({ session_id: "ended", event: "Stop", state: "attention" }) },
    { at: T + 2000, body: b({ session_id: "crashed", event: "UserPromptSubmit", state: "thinking" }) },
    { at: T + 3000, body: b({ session_id: "newer", event: "SessionEnd", state: "sleeping" }) },
    { at: T + 4000, load: true },
    { at: T + 3_600_000, load: true, uptime: 60 },
    { at: T + 31 * 24 * 3_600_000, load: true, uptime: 60 },
  ]),
];

const transcript = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-projects-"));
const encoded = ["/Users/me/my app", "/a/b_c.d", "", "C:\\x"].map((cwd) => ({ cwd, output: loader.encodeClaudeProjectDir(cwd) }));
fs.rmSync(transcript, { recursive: true, force: true });

const commands = [
  ["resume", "abc-123", "/Users/me/my app", { kind: "default", configDir: null }],
  ["resume", "abc", "/tmp/it's \"here\"", { kind: "custom", configDir: "/Users/me/.claude-work" }],
  ["resume", "abc", "-dash", { kind: "default", configDir: null }],
].map(([mode, id, cwd, profile]) => ({
  mode, id, cwd, profile,
  args: launch.buildClaudeArgs(mode, id),
  candidates: launch.buildTerminalCandidates("/usr/local/bin/claude", launch.buildClaudeArgs(mode, id), "darwin", cwd, profile),
}));

const target = path.resolve(__dirname, "../crates/extras/tests/cases/history.json");
fs.writeFileSync(target, JSON.stringify({ T, uptime: UPTIME, stories, encoded, commands }, null, 1) + "\n");
console.log(`${stories.length} stories, ${commands.length} commands`);
