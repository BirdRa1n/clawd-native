// Records the original's quota rules, for crates/extras/tests/{quota,alerts,ring}.rs.
// Buckets, Claude's statusline limits, the account store, the alerts and the ring's geometry,
// run on hand-written payloads and scripted stories with a fake clock.
// Usage: node tools/record-quota.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const os = require("os");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const need = (file) => require(path.join(upstream, file));
const { normalizeQuotaBucket, normalizeQuotaGroup, anchorRelativeResetAt } = need("hooks/quota-bucket.js");
const claude = need("hooks/claude-rate-limits.js");
const codex = need("hooks/codex-rate-limits.js");
const { isDrawableBalanceBucket } = need("src/quota-balance.js");
const { createAccountQuotaStore } = need("src/state-account-quota.js");
const { createQuotaAlerts, normalizeQuotaAlertThresholds } = need("src/quota-alerts.js");
const ring = need("src/quota-ring-geometry.js");

let seed = 7;
const random = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);

// ── Buckets ──
const BUCKETS = [
  null, 5, "x", {}, { usedPercent: "12" }, { usedPercent: 12.4 }, { usedPercent: 12.5 }, { usedPercent: -3 },
  { usedPercent: 130 }, { usedPercent: "NaN" }, { usedPercent: 40, windowMinutes: 300 }, { usedPercent: 40, windowMinutes: 0 },
  { usedPercent: 40, windowMinutes: -5 }, { usedPercent: 40, windowMinutes: 299.6 }, { usedPercent: 40, resetAt: 1700000000123.6 },
  { usedPercent: 40, resetAt: "1700000000000" }, { usedPercent: 40, capturedAt: 99.5 }, { usedPercent: 40, amount: 12.345, baseline: 50 },
  { usedPercent: 40, amount: -1, baseline: "5" }, { usedPercent: 40, amount: 3, currency: "CNY" }, { usedPercent: 40, currency: "EUR" },
  { usedPercent: 40, currency: "USD", amount: 0, baseline: 0 }, { usedPercent: null }, { usedPercent: true }, { usedPercent: [50] },
];
const buckets = BUCKETS.map((input) => ({ input, output: normalizeQuotaBucket(input) }));
const groups = [
  [{ claudeFiveHour: { usedPercent: 3 }, claudeWeekly: { usedPercent: 99.6 }, other: { usedPercent: 1 } }, ["claudeFiveHour", "claudeWeekly"]],
  [{ claudeFiveHour: { usedPercent: "x" } }, ["claudeFiveHour", "claudeWeekly"]],
  [null, ["claudeFiveHour"]],
  [{ kimiWeekly: { usedPercent: 50, windowMinutes: 10080 } }, ["kimiFiveHour", "kimiWeekly"]],
].map(([input, fields]) => ({ input, fields, output: normalizeQuotaGroup(input, fields) }));
const anchors = [[30, 1700000000000], [29.6, 1700000012345], [-30, 1700000000000], ["x", 5], [3600.4, 1700000029999]]
  .map(([seconds, now]) => ({ seconds, now, output: anchorRelativeResetAt(seconds, now) }));
const balances = [null, { amount: 1, baseline: 2, currency: "USD" }, { amount: 1, baseline: 2 }, { amount: -1, baseline: 2, currency: "CNY" },
  { amount: 1, baseline: NaN, currency: "CNY" }, { amount: 0, baseline: 0, currency: "CNY" }]
  .map((input) => ({ input, output: isDrawableBalanceBucket(input) }));

// ── Codex's limits, from its session log ──
const FIVE = { used_percent: 12, window_minutes: 300, resets_at: 1800000000 };
const WEEK = { used_percent: 40.6, window_minutes: 10080, resets_at: 1800500000 };
const SPARK = codex.CODEX_SPARK_QUOTA_PROVIDER;
const codexLimits = [
  [null], ["x"], [{}], [{ primary: FIVE, secondary: WEEK }], [{ limit_id: "codex", primary: FIVE }],
  [{ limit_id: "codex", primary: WEEK }], [{ primary: FIVE, secondary: { ...FIVE, used_percent: 90 } }],
  [{ primary: WEEK, secondary: { ...WEEK, used_percent: 90 } }], [{ primary: { used_percent: 5 }, secondary: { used_percent: 6 } }],
  [{ primary: { used_percent: 5, resets_in_seconds: 90 } }], [{ primary: { used_percent: "x" }, secondary: 5 }],
  [{ limit_id: "codex_bengalfox", primary: FIVE }], [{ limit_id: " Codex ", primary: FIVE }, SPARK], [{ limit_id: "another", primary: FIVE }],
  [{ limit_id: 5, primary: FIVE }], [{ limit_name: "gpt-5.3-codex-spark", primary: FIVE }], [{ primary: FIVE }, SPARK],
].map(([limits, hint]) => ({ limits, spark: hint === SPARK, output: codex.resolveCodexRateLimitReport({ rate_limits: limits },
  { nowMs: 1700000000000, capturedAt: 1700000000000, providerHint: hint }) }));

// ── Claude's statusline ──
const STATUSLINES = [
  null, {}, { rate_limits: null }, { rate_limits: "x" }, { rate_limits: {} },
  { rate_limits: { five_hour: { used_percentage: 23.5, resets_at: 1750000000 } } },
  { rate_limits: { five_hour: { used_percentage: 23.5 }, seven_day: { used_percentage: 61, resets_at: 1750500000 } } },
  { rate_limits: { five_hour: { used_percentage: "n/a", resets_at: 1 }, seven_day: { used_percentage: 101, resets_at: "1750500000" } } },
  { rate_limits: { five_hour: 5, seven_day: [] } },
  { rate_limits: { seven_day_opus: { used_percentage: 10 } } },
  { model: { display_name: "  Opus 4.1  ", id: "claude-opus-4-1" } }, { model: { display_name: " ", id: " claude-x " } },
  { model: { id: "a\nb" } }, { model: { id: "x".repeat(129) } }, { model: "opus" }, { model: { display_name: 5, id: 7 } },
];
const statuslines = STATUSLINES.map((input) => ({
  input,
  quota: claude.resolveClaudeRateLimitQuota(input),
  label: claude.resolveClaudeModelLabel(input),
  modelId: claude.resolveClaudeModelId(input),
}));

// ── The account store ──
function storeStory(name, steps, options = {}) {
  let clock = 1_750_000_000_000;
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-quota-"));
  const persistPath = path.join(dir, "account-quota.json");
  if (options.file !== undefined) fs.writeFileSync(persistPath, typeof options.file === "string" ? options.file : JSON.stringify(options.file));
  if (options.startAt) clock = options.startAt;
  const store = createAccountQuotaStore({ now: () => clock, persistPath });
  const out = [];
  for (const step of steps) {
    if (step.at !== undefined) clock = step.at;
    if (step.advance) clock += step.advance;
    let result;
    if (step.update) result = store.updateDetailed(step.update[0], step.update[1]);
    else if (step.clear) result = store.clearProvider(step.clear);
    else if (step.flush) { store.flush(); result = JSON.parse(fs.readFileSync(persistPath, "utf8")); }
    else result = store.snapshot({ mergeSources: step.merge === true });
    out.push({ ...step, now: clock, result });
  }
  fs.rmSync(dir, { recursive: true, force: true });
  return { name, startAt: options.startAt || 1_750_000_000_000, file: options.file, steps: out };
}
const T = 1_750_000_000_000;
const H = 3600_000;
const cq = (five, week, extra = {}) => ({
  claudeQuota: {
    ...(five === undefined ? {} : { claudeFiveHour: { usedPercent: five, resetAt: T + 3 * H, ...extra } }),
    ...(week === undefined ? {} : { claudeWeekly: { usedPercent: week, resetAt: T + 100 * H, ...extra } }),
  },
});
const stories = [
  storeStory("local updates and snapshot", [
    { update: [null, cq(10, 40)] }, {}, { advance: 30_000, update: [null, cq(10, 40)] },
    { advance: 60_000, update: [null, cq(12, 40)] }, {}, { flush: true },
  ]),
  storeStory("older capture is refused", [
    { update: [null, cq(10, undefined, { capturedAt: T + 5000 })] },
    { advance: 1000, update: [null, cq(30, undefined, { capturedAt: T + 1000 })] }, {},
  ]),
  storeStory("reset in the past or too far ahead is refused", [
    { update: [null, { claudeQuota: { claudeFiveHour: { usedPercent: 5, resetAt: T - 1 } } }] },
    { update: [null, { claudeQuota: { claudeFiveHour: { usedPercent: 5, resetAt: T + 46 * 24 * H } } }] }, {},
  ]),
  storeStory("expiry, drop after 48h and 14 days", [
    { update: [null, cq(70, 20)] }, { advance: 4 * H }, { advance: 48 * H }, { advance: 15 * 24 * H },
  ]),
  storeStory("remote sources sorted and merged", [
    { update: ["zeta", cq(10, 20)] }, { advance: 60_000, update: ["alpha", cq(50, undefined)] },
    { advance: 60_000, update: [null, cq(undefined, 90)] }, {}, { merge: true },
    { advance: 4 * H, merge: true },
  ]),
  storeStory("source cap and host cleaning", [
    ...Array.from({ length: 13 }, (_, i) => ({ update: [`host-${i}\u0001`, cq(i, undefined)] })), {},
  ]),
  storeStory("clear a provider", [
    { update: [null, { ...cq(10, 20), kimiQuota: { kimiWeekly: { usedPercent: 5, resetAt: T + H } } }] },
    { clear: "claudeQuota" }, {}, { clear: "kimiQuota" }, {},
  ]),
  storeStory("codex window-aware replaces the group", [
    { update: [null, { codexQuota: { codexFiveHour: { usedPercent: 10, windowMinutes: 300, resetAt: T + H, capturedAt: T } } }] },
    { advance: 1000, update: [null, { codexQuota: { codexWeekly: { usedPercent: 3, windowMinutes: 10080, resetAt: T + 50 * H, capturedAt: T + 900 } } }] },
    { advance: 1000, update: [null, { codexQuota: { codexWeekly: { usedPercent: 9, windowMinutes: 10080, resetAt: T + 50 * H, capturedAt: T + 100 } } }] },
    {},
  ]),
  storeStory("load a saved file", [{}, { advance: 60_000 }], {
    startAt: T + 60_000,
    file: { version: 6, sources: [
      { sourceKey: "", host: null, claudeQuota: { group: { claudeFiveHour: { usedPercent: 33, resetAt: T + H, seenAt: T - 120_000 } }, updatedAt: T - 200_000, lastSeenAt: T - 120_000 } },
      { sourceKey: "box", host: "box", claudeQuota: { group: { claudeWeekly: { usedPercent: 3, resetAt: T + 50 * H } }, updatedAt: T - 5000 } },
      { host: "old-style", kimiQuota: { group: { kimiWeekly: { usedPercent: 300 } } } },
      null, 5,
    ] },
  }),
  storeStory("old file drops codex", [{}], {
    startAt: T,
    file: { version: 5, sources: [{ sourceKey: "", codexQuota: { group: { codexWeekly: { usedPercent: 1, resetAt: T + H } }, updatedAt: T } }] },
  }),
  storeStory("corrupt file", [{}], { startAt: T, file: "{nope" }),
];

// ── Alerts ──
function alertStory(name, config, steps, options = {}) {
  let clock = T;
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-alerts-"));
  const historyPath = path.join(dir, "quota-alert-history.json");
  if (options.history) fs.writeFileSync(historyPath, typeof options.history === "string" ? options.history : JSON.stringify(options.history));
  let answer = true;
  const asked = [];
  const alerts = createQuotaAlerts({
    now: () => clock, historyPath,
    notify: (event) => { asked.push(event); return answer; },
  });
  const out = [];
  for (const step of steps) {
    if (step.advance) clock += step.advance;
    if (step.answer !== undefined) answer = step.answer;
    asked.length = 0;
    const delivered = alerts.observe(step.snapshot, { ...config, ...(step.config || {}) });
    out.push({ ...step, now: clock, delivered, asked: asked.slice() });
  }
  alerts.flush();
  let saved = null;
  try { saved = JSON.parse(fs.readFileSync(historyPath, "utf8")); } catch {}
  fs.rmSync(dir, { recursive: true, force: true });
  return { name, config, history: options.history, steps: out, saved };
}
const seen = (at) => Math.floor(at / 60_000) * 60_000;
const snap = (used, at, extra = {}, source = {}) => [{
  sourceKey: "", host: null, ...source,
  claudeQuota: { group: { claudeFiveHour: { usedPercent: used, resetAt: T + 5 * H, lastSeenAt: seen(at), ...extra } }, updatedAt: at, lastSeenAt: seen(at) },
}];
const on = { enabled: true, thresholds: [20, 10], recoveryEnabled: true };
const alerts = [
  alertStory("falls through 20 then 10", on, [
    { advance: 61_000, snapshot: snap(70, T + 61_000) }, { advance: 60_000, snapshot: snap(81, T + 121_000) },
    { advance: 60_000, snapshot: snap(85, T + 181_000) }, { advance: 60_000, snapshot: snap(91, T + 241_000) },
    { advance: 60_000, snapshot: snap(95, T + 301_000) },
  ]),
  alertStory("jump straight to 5 takes both", on, [
    { advance: 61_000, snapshot: snap(95, T + 61_000) }, { advance: 60_000, snapshot: snap(96, T + 121_000) },
  ]),
  alertStory("seen before the start is ignored", on, [
    { advance: 10_000, snapshot: snap(95, T) }, { advance: 60_000, snapshot: snap(95, T + 70_000) },
  ]),
  alertStory("cached, expired and stale are ignored", on, [
    { advance: 61_000, snapshot: snap(95, T + 61_000, { cached: true }) },
    { advance: 0, snapshot: snap(95, T + 61_000, { expired: true }) },
    { advance: 11 * 60_000, snapshot: snap(95, T + 61_000) },
  ]),
  alertStory("disabled, suppressed and odd thresholds", on, [
    { advance: 61_000, snapshot: snap(95, T + 61_000), config: { enabled: false } },
    { advance: 0, snapshot: snap(95, T + 61_000), config: { suppressed: true } },
    { advance: 60_000, snapshot: snap(60, T + 121_000), config: { thresholds: [50, 50, 0, 100, 45.5, 30] } },
  ]),
  alertStory("recovery after the window resets", on, [
    { advance: 61_000, snapshot: snap(95, T + 61_000) },
    { advance: 5 * H, snapshot: [{ sourceKey: "", host: null, claudeQuota: { group: { claudeFiveHour: { usedPercent: 2, resetAt: T + 10 * H, lastSeenAt: seen(T + 5 * H + 61_000) } } } }] },
    { advance: 60_000, snapshot: [{ sourceKey: "", host: null, claudeQuota: { group: { claudeFiveHour: { usedPercent: 3, resetAt: T + 10 * H, lastSeenAt: seen(T + 5 * H + 121_000) } } } }] },
  ]),
  alertStory("no recovery when turned off", { ...on, recoveryEnabled: false }, [
    { advance: 61_000, snapshot: snap(95, T + 61_000) },
    { advance: 5 * H, snapshot: [{ sourceKey: "", host: null, claudeQuota: { group: { claudeFiveHour: { usedPercent: 2, resetAt: T + 10 * H, lastSeenAt: seen(T + 5 * H + 61_000) } } } }] },
  ]),
  alertStory("failed notice backs off", on, [
    { advance: 61_000, answer: false, snapshot: snap(95, T + 61_000) },
    { advance: 10_000, snapshot: snap(95, T + 61_000) },
    { advance: 25_000, snapshot: snap(95, T + 61_000) },
    { advance: 59_000, answer: false, snapshot: snap(95, T + 121_000 + 34_000) },
    { advance: 61_000, answer: true, snapshot: snap(95, T + 216_000) },
  ]),
  alertStory("remote source names the host", on, [
    { advance: 61_000, snapshot: snap(95, T + 61_000, {}, { sourceKey: "remote:box", host: "box\u0007name" }) },
  ]),
  alertStory("history file remembers a notice", on, [
    { advance: 61_000, snapshot: snap(95, T + 61_000) },
  ], { history: "{\"version\":1,\"records\":[]}" }),
];

// ── Thresholds ──
const thresholds = [undefined, [], [10, 20], [20, 20, 10], [0, 100, 50.5, 99, 1], [1, 2, 3, 4, 5, 6, 7], "20", [-5]]
  .map((input) => ({ input: input === undefined ? null : input, output: normalizeQuotaAlertThresholds(input) }));

// ── The ring ──
const sources = [
  { sourceKey: "", host: null, claudeQuota: { group: { claudeFiveHour: { usedPercent: 40 } } }, kimiQuota: { group: { kimiWeekly: { usedPercent: 5 } } } },
  { sourceKey: "remote:a", host: "a", claudeQuota: { group: { claudeWeekly: { usedPercent: 4 } } }, deepseekQuota: { group: { deepseekBalance: { usedPercent: 0, amount: 1, baseline: 2, currency: "USD" } } } },
  { sourceKey: "remote:b", host: "b", codexQuota: { group: {} }, deepseekQuota: { group: { deepseekBalance: { usedPercent: 0 } } } },
];
const coinChoices = [[null, null], [["claudeQuota"], null], [[], ["kimiQuota"]], [["deepseekQuota"], ["kimiQuota"]], [["unknownProvider", "claudeQuota"], null]];
const coins = coinChoices.map(([hidden, shown]) => {
  const snapshot = { accountQuota: sources };
  return {
    hidden, shown,
    coins: ring.collectQuotaCoins(snapshot, hidden, shown).map(({ source, def }) => [source.sourceKey, def.key]),
    count: ring.countQuotaCoins(snapshot, true, hidden, shown),
    list: ring.listQuotaRingProviders(snapshot, hidden, shown),
  };
});
const labels = [[300, "5h"], [10080, "7d"], [90, "x"], [0, "fb"], [null, "fb"], [59.6, "fb"], [1440, "fb"]]
  .map(([minutes, fallback]) => ({ minutes, fallback, output: ring.formatWindowLabel(minutes, fallback) }));
const severities = [null, 0, 59, 59.9, 60, 85, 85.1, 100, "70"].map((input) => ({ input, output: ring.quotaSeverity(input) }));
const bounds = [];
for (let i = 0; i < 120; i += 1) {
  const workArea = { x: Math.round(random() * 100), y: Math.round(random() * 50), width: 800 + Math.round(random() * 1200), height: 600 + Math.round(random() * 600) };
  const left = workArea.x + Math.round(random() * workArea.width) - 40;
  const top = workArea.y + Math.round(random() * workArea.height) - 40;
  const input = {
    hitRect: i % 17 === 0 ? null : { left, top, right: left + 60 + Math.round(random() * 100), bottom: top + 60 + Math.round(random() * 100) },
    anchorRect: { left: left - 10, top: top - 10, right: left + 100, bottom: top + 100 },
    workArea, coinCount: i % 5, scale: [1, 1.25, 2, 0, -1][i % 5],
    sidePreference: [undefined, "left", "right", "up"][i % 4],
    avoidRects: i % 3 === 0 ? [{ x: left - 120, y: top, width: 100, height: 80 }, { left: 0, top: 0, right: 10, bottom: 10 }] : [],
  };
  bounds.push({ input, output: ring.computeQuotaRingBounds(input) });
}

const target = path.resolve(__dirname, "../crates/extras/tests/cases/quota.json");
fs.mkdirSync(path.dirname(target), { recursive: true });
fs.writeFileSync(target, JSON.stringify({
  buckets, groups, anchors, balances, codexLimits, statuslines, stories, alerts, thresholds, coins, labels, severities, bounds,
}, null, 1) + "\n");
console.log(`${buckets.length} buckets, ${statuslines.length} statuslines, ${stories.length} store stories, ${alerts.length} alert stories, ${bounds.length} ring bounds`);
