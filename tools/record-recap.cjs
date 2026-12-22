// Records the original's Recap (footprints) rules, for crates/extras/tests/recap.rs, and its
// per-agent metric policies, for crates/extras/src/recap_policies.json.
// Usage: node tools/record-recap.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const os = require("os");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const need = (file) => require(path.join(upstream, file));
const { createCanonicalRecapEvent } = need("src/recap-event.js");
const { AGENT_METRIC_POLICIES, getMetricSupport, mapRecapMetrics } = need("src/recap-metrics.js");
const time = need("src/recap-time.js");
const { createRecapStore } = need("src/recap-store.js");
const { createRecapJournal } = need("src/recap-journal.js");
const { createRecapDayProjection } = need("src/recap-aggregate.js");

const attempt = (fn) => { try { return { ok: fn() }; } catch (error) { return { error: error.constructor.name }; } };

// ── Policies ──
const policies = {};
for (const [agentId, policy] of Object.entries(AGENT_METRIC_POLICIES)) policies[agentId] = policy;

// ── Metrics ──
const metrics = [];
for (const agentId of ["claude-code", "codex", "kimi-cli", "hermes", "copilot-cli", "kirocrew", "nobody"]) {
  for (const event of ["SessionStart", "Stop", "PreToolUse", "PostToolUse", "PermissionRequest", "preToolUse", "event_msg:task_complete", "response_item:function_call", ""]) {
    for (const [source, completionAccepted, subagent, boundary, raw] of [
      ["startup", true, false, undefined, "abc"], ["clear", false, false, undefined, "abc"], ["resume", true, false, undefined, "abc"],
      ["startup", true, true, undefined, "abc"], ["startup", true, false, "permission", "default"], ["startup", true, false, "tool-call", "x:default"],
      ["startup", true, false, "tool-call", null],
    ]) {
      const input = { agentId, event, sessionStartSource: source, completionAccepted, rawSessionId: raw };
      if (subagent) input.subagentId = "sub-1";
      if (boundary) input.recapBoundary = boundary;
      metrics.push({ input, output: mapRecapMetrics(input) });
    }
  }
}
const support = Object.keys(policies).concat(["nobody"]).map((agentId) => ({ agentId, output: getMetricSupport(agentId) }));

// ── Canonical events ──
const events = [
  { occurredAt: 1, agentId: "claude-code", scope: "local", metrics: ["activity"] },
  { occurredAt: 1, agentId: " claude-code ", scope: "wsl", metrics: ["tool-call", "activity", "tool-call"], prompt: "secret" },
  { occurredAt: -1, agentId: "x", scope: "local", metrics: ["activity"] },
  { occurredAt: 1.5, agentId: "x", scope: "local", metrics: ["activity"] },
  { occurredAt: 1, agentId: "", scope: "local", metrics: ["activity"] },
  { occurredAt: 1, agentId: "a\nb", scope: "local", metrics: ["activity"] },
  { occurredAt: 1, agentId: "x".repeat(81), scope: "local", metrics: ["activity"] },
  { occurredAt: 1, agentId: "x", scope: "cloud", metrics: ["activity"] },
  { occurredAt: 1, agentId: "x", scope: "remote", metrics: ["session-start"] },
  { occurredAt: 1, agentId: "x", scope: "remote", metrics: ["activity", "bogus"] },
  { occurredAt: 1, agentId: "x", scope: "remote", metrics: "activity" },
  null, [],
].map((input) => ({ input, output: attempt(() => createCanonicalRecapEvent(input)) }));

// ── Time ──
const ZONES = ["UTC", "America/Sao_Paulo", "Europe/Berlin"];
const instants = [0, 1711846799000, 1711846800000, 1711850400000, 1729990799000, 1729990800000, 1729994400000, 1750000000000, 1767225599999, 1767225600000];
for (let i = 0; i < 40; i += 1) instants.push(1700000000000 + i * 7_777_777_777 % 63_000_000_000);
const frozen = [];
for (const zone of ZONES) for (const at of instants) frozen.push({ zone, at, output: time.freezeLocalTime(at, zone) });
const days = [];
for (const zone of ZONES) for (const date of ["2024-03-31", "2024-10-27", "2025-06-15", "2024-02-29"]) {
  days.push({ zone, date, output: time.describeLocalDay(date, zone) });
}
const addDays = [["2024-02-28", 1], ["2024-02-28", 2], ["2023-12-31", 1], ["2024-01-01", -1], ["2024-03-01", -366], ["2025-12-31", 400]]
  .map(([date, amount]) => ({ date, amount, output: time.addLocalDays(date, amount) }));
const badDates = ["2024-02-30", "2024-13-01", "24-01-01", "2024-1-01", "", "2023-02-29"].map((date) => ({ date, output: attempt(() => time.parseLocalDate(date)) }));

// ── Journal records and the daily summary ──
const root = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-recap-"));
const SALT = "Q2xhd2RSZWNhcFRlc3RTYWx0Rm9yUmVjb3JkaW5nczAx";
fs.mkdirSync(path.join(root, "events"), { recursive: true, mode: 0o700 });
fs.writeFileSync(path.join(root, "meta.json"), JSON.stringify({
  schemaVersion: 1, createdAt: 1749990000000,
  createdLocalTime: { timeZoneId: "America/Sao_Paulo", localDate: "2025-06-15", localHour: 9 },
  hmacSalt: SALT, retention: { eventDays: 14, dailyDays: 400 },
}));
let zone = "America/Sao_Paulo";
const store = createRecapStore({ root, now: () => 1750000000000, getTimeZone: () => zone });
store.initialize();
const journal = createRecapJournal({ store, now: () => 1750000000000, getTimeZone: () => zone, logWarn: () => {} });
const records = [];
const built = [];
const recordInputs = [
  [{ occurredAt: 1750000000000, agentId: "claude-code", scope: "local", metrics: ["activity", "session-start"] }, { sessionId: "s1", dedupeId: "d1" }],
  [{ occurredAt: 1750000060000, agentId: "claude-code", scope: "local", metrics: ["activity", "tool-call"] }, { sessionId: "s1" }],
  [{ occurredAt: 1750000120000, agentId: "claude-code", scope: "local", metrics: ["activity", "turn-complete"] }, { sessionId: "s1", sessionStartPartial: true }],
  [{ occurredAt: 1750003600000, agentId: "claude-code", scope: "remote", metrics: ["activity", "tool-call"] }, { scopeId: "remote:box", sessionId: "s2" }],
  [{ occurredAt: 1750010000000, agentId: "codex", scope: "local", metrics: ["activity", "turn-complete"] }, { scopeId: "codex-profile:work", sessionId: "c1" }],
  [{ occurredAt: 1750020000000, agentId: "copilot-cli", scope: "wsl", metrics: ["activity", "tool-call"] }, {}],
  [{ occurredAt: 1750030000000, agentId: "hermes", scope: "local", metrics: ["activity"] }, { sessionId: "h" }],
];
for (const [event, identity] of recordInputs) {
  const record = journal.buildRecord(event, identity);
  built.push({ event, identity, record });
  records.push(record);
}
zone = "Europe/Berlin";
for (const at of [1711846799000, 1711846800000, 1711850400000]) {
  const record = journal.buildRecord({ occurredAt: at, agentId: "claude-code", scope: "local", metrics: ["activity"] }, {});
  built.push({ event: { occurredAt: at, agentId: "claude-code", scope: "local", metrics: ["activity"] }, identity: {}, zone, record });
  records.push(record);
}
const projection = createRecapDayProjection();
for (const record of records) projection.apply(record);
const summaries = [...new Set(records.map((r) => r.localDate))].sort().map((date) => ({ date, day: projection.getDay(date) }));
const hmacs = [["scope", "local", "local"], ["session", "claude-code", "local", "local", "s1"], ["dedupe", "a", "", null, 0]]
  .map((values) => ({ values, output: store.hmac(...values) }));
fs.rmSync(root, { recursive: true, force: true });

const ranges = [];
for (const period of ["today", "week", "month", "year"]) for (const anchor of ["2025-06-15", "2025-06-16", "2024-02-29", "2026-01-01"]) {
  // rangeForPeriod is private: rebuild it from the runtime's module text, unchanged.
  ranges.push({ period, anchor });
}
const runtimeText = fs.readFileSync(path.join(upstream, "src/recap-runtime.js"), "utf8");
const rangeSource = runtimeText.slice(runtimeText.indexOf("function rangeForPeriod"), runtimeText.indexOf("function nextLocalMidnightDelay"));
const rangeForPeriod = new Function("PERIODS", "parseLocalDate", "addLocalDays", `${rangeSource}; return rangeForPeriod;`)(
  new Set(["today", "week", "month", "year"]), time.parseLocalDate, time.addLocalDays);
for (const range of ranges) range.output = rangeForPeriod(range.period, range.anchor);

fs.writeFileSync(path.resolve(__dirname, "../crates/extras/src/recap_policies.json"), JSON.stringify({ upstream: "e911c8b0", policies }, null, 1) + "\n");
const target = path.resolve(__dirname, "../crates/extras/tests/cases/recap.json");
fs.writeFileSync(target, JSON.stringify({ salt: SALT, metrics, support, events, frozen, days, addDays, badDates, built, summaries, hmacs, ranges }, null, 1) + "\n");
console.log(`${metrics.length} metric cases, ${events.length} events, ${frozen.length} instants, ${built.length} records, ${summaries.length} days`);
