#!/usr/bin/env node
// Records what the original state machine shows for invented events, with a simulated clock.
// Usage: node tools/record-states.cjs <path to clawd-on-desk>
//
// The sleep trigger lives in the original's window loop, which needs Electron, so `tick()` below
// repeats its rule: yawn 60 s after the cursor stopped or the pet became idle, plus 250 ms.
"use strict";

const fs = require("node:fs");
const path = require("node:path");
const { mock } = require("node:test");

const STEP_MS = 10;
const SWEEP_MS = 10_000;
// The original looks at the cursor every 200 ms and acts on what it saw the time before.
const CURSOR_DELAY_MS = 400;

const DESIGN = "claude-design";

const at = (ms, fields) => ({ at: ms, ...fields });
const event = (ms, name, state, fields = {}) =>
  at(ms, { op: "event", event: { session: "a", name, state, ...fields } });
const start = (ms, fields) => event(ms, "SessionStart", "idle", { start_source: "startup", ...fields });
const prompt = (ms, fields) => event(ms, "UserPromptSubmit", "thinking", fields);
const design = (ms, fields) => event(ms, "UserPromptExpansion", "thinking", { hint: DESIGN, ...fields });
const pre = (ms, fields) => event(ms, "PreToolUse", "working", { tool: "Bash", ...fields });
const post = (ms, fields) => event(ms, "PostToolUse", "working", { tool: "Bash", ...fields });
const stop = (ms, fields) => event(ms, "Stop", "attention", { final_text: true, ...fields });
const end = (ms, fields) => event(ms, "SessionEnd", "sleeping", fields);

// `pids` are the processes alive at the start; `gone` ends one. `off` are the drawings the
// owner switched off.
const SCENARIOS = {
  one_turn: { until: 20_000, steps: [
    start(0), prompt(1_000),
    pre(3_000, { prompt: "p1", tool_use: "t1" }), post(4_500, { prompt: "p1", tool_use: "t1" }),
    pre(5_000, { prompt: "p1", tool_use: "t2" }), post(5_300, { prompt: "p1", tool_use: "t2" }),
    stop(9_000, { prompt: "p1" }),
  ] },
  identified_turn: { until: 20_000, steps: [
    start(0), prompt(1_000, { prompt: "p1" }),
    pre(3_000, { prompt: "p1", tool_use: "t1" }), post(4_500, { prompt: "p1", tool_use: "t1" }),
    event(4_600, "PostToolBatch", "thinking", { prompt: "p1", batch: ["t1"] }),
    pre(7_000, { prompt: "p1", tool_use: "t2" }), pre(7_100, { prompt: "p1", tool_use: "t3" }),
    post(8_500, { prompt: "p1", tool_use: "t2" }), post(8_900, { prompt: "p1", tool_use: "t3" }),
    event(9_000, "PostToolBatch", "thinking", { prompt: "p1", batch: ["t2", "t3"] }),
    stop(12_000, { prompt: "p1" }),
  ] },
  late_events: { until: 25_000, steps: [
    start(0), prompt(1_000, { prompt: "p1" }),
    pre(2_000, { prompt: "p1", tool_use: "t1" }),
    stop(5_000, { prompt: "p1" }), post(6_000, { prompt: "p1", tool_use: "t1" }),
    prompt(12_000, { prompt: "p2" }), post(13_000, { prompt: "p1", tool_use: "t1" }),
    end(15_000, { prompt: "p2" }), post(16_000, { prompt: "p1", tool_use: "t1" }),
  ] },
  two_and_three_sessions: { until: 40_000, steps: [
    prompt(0), pre(2_000), prompt(4_000, { session: "b" }), pre(6_000, { session: "b" }),
    prompt(8_000, { session: "c" }), pre(10_000, { session: "c" }),
    stop(14_000), stop(20_000, { session: "b" }), stop(26_000, { session: "c" }),
  ] },
  subagents: { until: 30_000, steps: [
    prompt(0), pre(2_000),
    event(4_000, "SubagentStart", "juggling", { subagent: "s1" }),
    event(6_000, "SubagentStart", "juggling", { subagent: "s2" }),
    pre(7_000), event(9_000, "SubagentStop", "working", { subagent: "s1" }),
    event(12_000, "SubagentStop", "working", { subagent: "s2" }),
    stop(16_000),
  ] },
  synthetic_subagent: { until: 25_000, steps: [
    prompt(0),
    event(2_000, "SubagentStart", "juggling", { tool: "Agent", synthetic: true }),
    post(5_000, { tool: "Agent" }), pre(6_000), stop(10_000),
  ] },
  tool_failure: { until: 25_000, steps: [
    prompt(0), pre(2_000),
    event(4_000, "PostToolUseFailure", "error", { tool: "Bash" }), pre(5_000), post(6_000),
    stop(14_000),
  ] },
  turn_failure: { until: 20_000, steps: [
    prompt(0), event(3_000, "StopFailure", "error"), prompt(12_000),
  ] },
  compaction: { until: 60_000, steps: [
    prompt(0), pre(2_000), event(4_000, "PreCompact", "sweeping"),
    event(6_000, "PostCompact", "thinking"), pre(14_000), stop(18_000),
    event(30_000, "PreCompact", "sweeping"), event(45_000, "PostCompact", "idle"),
  ] },
  notification_then_tool: { until: 25_000, steps: [
    prompt(0), pre(2_000), event(4_000, "Notification", "notification"), pre(6_000),
    stop(12_000), event(13_000, "Notification", "notification"),
  ] },
  worktree: { until: 15_000, steps: [
    prompt(0), event(2_000, "WorktreeCreate", "carrying"), pre(3_000),
  ] },
  session_end: { until: 30_000, steps: [
    start(0), prompt(1_000), end(4_000), prompt(8_000), prompt(8_000, { session: "b" }),
    end(12_000), event(14_000, "SessionEnd", "sweeping", { session: "b", start_source: "clear" }),
    start(14_200, { session: "c", start_source: "clear" }),
  ] },
  background_work: { until: 40_000, steps: [
    prompt(0), pre(2_000),
    stop(5_000, { background_tasks: 1, final_text: false }), pre(8_000),
    stop(10_000, { background_tasks: 1 }), stop(20_000, { hook_active: true }),
    stop(25_000, { background_tasks: 1, background_subagents: 1 }),
    event(28_000, "SubagentStop", "working", { subagent: "s1", background_subagents: 0 }),
    stop(30_000, { background_subagents: 0 }),
  ] },
  duplicate_stop: { until: 25_000, steps: [
    prompt(0), stop(3_000), stop(4_000), stop(12_000), prompt(15_000), stop(18_000),
  ] },
  switched_off: { until: 60_000, off: ["notification", "attention"], steps: [
    prompt(0), pre(2_000), event(4_000, "Notification", "notification"), pre(6_000),
    event(6_300, "Notification", "notification"), stop(12_000),
    prompt(20_000), event(22_000, "PostToolUseFailure", "error", { tool: "Bash" }),
    event(23_000, "Notification", "notification"), pre(30_000), stop(30_500),
  ] },
  switched_off_asleep: { until: 200_000, tolerance_ms: CURSOR_DELAY_MS + 50, off: ["attention", "sweeping"], steps: [
    prompt(0), stop(5_000), stop(150_000), event(170_000, "PreCompact", "sweeping"),
  ] },
  design_turn: { until: 60_000, steps: [
    prompt(0), design(100), pre(2_000), post(3_500),
    event(5_000, "PostToolUseFailure", "error", { tool: "Bash" }), pre(12_000),
    event(14_000, "Notification", "notification"), pre(20_000),
    stop(24_000), prompt(32_000, { hint: null }), pre(34_000), stop(36_000),
  ] },
  design_given_up: { until: 20_000, steps: [
    design(0), pre(2_000), prompt(5_000, { hint: null }), pre(7_000), stop(9_000),
  ] },
  design_with_others: { until: 60_000, steps: [
    prompt(0, { session: "b" }), design(2_000), pre(5_000, { session: "b" }), pre(8_000),
    pre(11_000, { session: "b" }), event(14_000, "SubagentStart", "juggling", { subagent: "s1" }),
    event(17_000, "SubagentStop", "working", { subagent: "s1" }),
    stop(20_000, { background_tasks: 1 }), stop(30_000, { session: "b" }),
  ] },
  unknown_hint: { until: 10_000, steps: [prompt(0, { hint: "nothing" }), pre(2_000, { hint: "nothing" })] },
  headless: { until: 20_000, steps: [
    prompt(0, { headless: true }), pre(2_000, { headless: true }), stop(5_000, { headless: true }),
    prompt(12_000, { session: "b" }),
  ] },
  do_not_disturb: { until: 40_000, steps: [
    prompt(0), at(3_000, { op: "dnd", on: true }), pre(5_000), stop(8_000), prompt(12_000),
    at(20_000, { op: "dnd", on: false }), stop(25_000),
  ] },
  sleep_and_wake: { until: 1_500_000, tolerance_ms: CURSOR_DELAY_MS + 50, steps: [
    at(30_000, { op: "cursor" }), at(120_000, { op: "cursor" }), at(1_000_000, { op: "cursor" }),
    prompt(1_100_000), stop(1_105_000), prompt(1_200_000), stop(1_205_000),
  ] },
  stale_session: { until: 1_500_000, tolerance_ms: SWEEP_MS + CURSOR_DELAY_MS + 50, steps: [
    prompt(0), pre(2_000), prompt(700_000, { session: "b" }),
  ] },
  process_exit: { until: 1_500_000, tolerance_ms: SWEEP_MS + CURSOR_DELAY_MS + 50, pids: [11, 12, 21, 31, 32], steps: [
    prompt(0, { agent_pid: 11, source_pid: 12 }), at(20_000, { op: "gone", pid: 11 }),
    prompt(40_000, { session: "b", source_pid: 21 }), stop(45_000, { session: "b", source_pid: 21 }),
    at(50_000, { op: "gone", pid: 21 }),
    prompt(100_000, { session: "c", agent_pid: 31, source_pid: 32 }),
    at(150_000, { op: "gone", pid: 32 }),
  ] },
};

function isDesign(theme, file) {
  return [theme.displayHintMap[DESIGN], theme.completionVisualMap[DESIGN]].includes(file);
}

function tierOf(theme, state, file) {
  const tiers = state === "juggling" ? theme.jugglingTiers
    : state === "working" || state === "executing" ? theme.workingTiers : [];
  const tier = tiers.find((entry) => entry.file === file);
  return tier ? tier.minSessions : 1;
}

function record(source, theme, { until, steps, pids = [], off = [] }) {
  const alive = new Set(pids);
  const shown = [];
  // What the HUD says about each session, latest first, when it changes.
  const listed = [];
  const list = () => {
    const { sessions, orderedIds } = api.buildSessionSnapshot();
    const visible = orderedIds.map((id) => sessions.find((s) => s.id === id)).filter((s) => !s.headless && !s.hiddenFromHud);
    const text = visible.map((s) => `${s.id}:${s.badge}:${s.lastEvent.rawEvent}`).join(" ");
    if (text !== (listed.at(-1)?.sessions ?? "")) listed.push({ at: now, sessions: text });
  };
  let cursor = { x: 0, y: 0 };
  let now = 0;
  let idle = true;
  let yawned = false;
  const origin = 1_700_000_000_000;
  mock.timers.enable({ apis: ["setTimeout", "setInterval", "Date"], now: origin });
  const nothing = () => {};
  const ctx = {
    lang: "en", t: (key) => key, theme, doNotDisturb: false, miniTransitioning: false,
    miniMode: false, mouseOverPet: false, idlePaused: false, forceEyeResend: false,
    eyePauseUntil: 0, mouseStillSince: origin, miniSleepPeeked: false, pendingPermissions: [],
    sessionHudCleanupDetached: true, focusHostPlatform: "darwin",
    isOneshotDisabled: (state) => off.includes(state),
    playSound: nothing, syncHitWin: nothing, sendToHitWin: nothing, miniPeekIn: nothing,
    miniPeekOut: nothing, buildContextMenu: nothing, buildTrayMenu: nothing,
    resolvePermissionEntry: nothing, dismissPermissionsForDnd: nothing, focusTerminalWindow: nothing,
    processKill: (pid) => {
      if (!alive.has(pid)) throw Object.assign(new Error("ESRCH"), { code: "ESRCH" });
    },
    getCursorScreenPoint: () => cursor,
    sendToRenderer: (channel, state, file) => {
      if (channel !== "state-change") return;
      const entry = { at: now, state, tier: tierOf(theme, state, file) };
      if (isDesign(theme, file)) entry.hint = true;
      const last = shown.at(-1) || { state: "idle", tier: 1 };
      // The same picture again only restarts the animation.
      if (last.state !== state || last.tier !== entry.tier || last.hint !== entry.hint) shown.push(entry);
    },
  };
  const api = require(path.join(source, "src", "state.js"))(ctx);
  api.startStaleCleanup();

  const apply = (step) => {
    if (step.op === "cursor") cursor = { x: cursor.x + 1, y: 0 };
    else if (step.op === "gone") alive.delete(step.pid);
    else if (step.op === "dnd") step.on ? api.enableDoNotDisturb() : api.disableDoNotDisturb();
    else {
      const e = step.event;
      api.updateSession(e.session, e.state, e.name, {
        agentId: "claude-code",
        sourcePid: e.source_pid || null,
        agentPid: e.agent_pid || null,
        headless: e.headless === true,
        sessionStartSource: e.start_source || null,
        subagentId: e.subagent || null,
        subagentLifecycleSource: e.synthetic ? "synthetic-tool" : e.subagent ? "native" : null,
        toolName: e.tool || null,
        toolUseId: e.tool_use || null,
        claudePromptId: e.prompt || null,
        batchToolUseIds: e.batch || null,
        assistantLastOutput: e.final_text ? "done" : null,
        backgroundTasksCount: e.background_tasks || 0,
        ...(e.background_subagents === undefined ? {} : { backgroundSubagentsCount: e.background_subagents }),
        stopHookActive: e.hook_active === true,
        displayHint: e.hint,
      });
    }
  };
  const tick = (cursorMoved) => {
    const isIdle = api.getCurrentState() === "idle";
    if (isIdle && (!idle || cursorMoved)) {
      ctx.mouseStillSince = Date.now();
      yawned = false;
    }
    idle = isIdle;
    if (isIdle && !yawned && Date.now() - ctx.mouseStillSince >= theme.timings.mouseSleepTimeout) {
      yawned = true;
      setTimeout(() => { if (api.getCurrentState() === "idle") api.setState("yawning"); }, 250);
    }
  };

  const queue = [...steps].sort((a, b) => a.at - b.at);
  for (; now <= until; now += STEP_MS) {
    let cursorMoved = false;
    while (queue.length && queue[0].at === now) {
      const step = queue.shift();
      cursorMoved ||= step.op === "cursor";
      apply(step);
    }
    tick(cursorMoved);
    mock.timers.tick(STEP_MS);
    if (until <= 60_000 || now % 1_000 === 0) list();
  }
  if (queue.length) throw new Error("a step is not on the time grid or is after the end");
  api.cleanup();
  mock.timers.reset();
  return { shown, listed };
}

function main() {
  const source = process.argv[2] && path.resolve(process.argv[2]);
  if (!source) throw new Error("usage: node tools/record-states.cjs <path to clawd-on-desk>");
  const loader = require(path.join(source, "src", "theme-loader"));
  loader.init(path.join(source, "src"));
  const theme = loader.loadTheme("clawd");
  const out = path.join(__dirname, "..", "crates", "core", "tests", "traces");
  fs.mkdirSync(out, { recursive: true });
  for (const [name, scenario] of Object.entries(SCENARIOS)) {
    const { until, steps, off, tolerance_ms = 50 } = scenario;
    const { shown, listed } = record(source, theme, scenario);
    const line = (entry) => `    ${JSON.stringify(entry)}`;
    const list = (entries) => `[\n${entries.map(line).join(",\n")}\n  ]`;
    fs.writeFileSync(path.join(out, `${name}.json`),
      `{\n  "until": ${until},\n  "tolerance_ms": ${tolerance_ms},\n${off ? `  "off": ${JSON.stringify(off)},\n` : ""}  "steps": ${list(steps)},\n  "shown": ${list(shown)},\n  "listed": ${list(listed)}\n}\n`);
    console.log(name.padEnd(24), shown.map((s) => `${s.at}:${s.state}${s.tier > 1 ? `x${s.tier}` : ""}${s.hint ? "*" : ""}`).join(" "));
  }
}

main();
