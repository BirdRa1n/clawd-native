// Records how the original reads Kimi's quota and DeepSeek's balance, for
// crates/extras/tests/accounts.rs. No request is made: only answers written here are read.
// Usage: node tools/record-accounts.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const need = (file) => require(path.join(upstream, "src", file));
const kimi = need("kimi-quota-normalizer.js");
const kimiClient = need("kimi-quota-client.js");
const deepseek = need("deepseek-balance-normalizer.js");
const deepseekClient = need("deepseek-balance-client.js");
const NOW = 1_750_000_000_000;

const R = "2026-01-02T03:04:05Z";
const five = (detail, window = { duration: 300, timeUnit: "TIME_UNIT_MINUTE" }) => ({ window, detail });
const kimiAnswers = [
  null, [], {}, { usage: null }, { usage: { limit: "100", used: "40", resetTime: R } },
  { usage: { limit: 100, remaining: 25.5, resetTime: "2026-01-02T03:04:05.678901Z" } },
  { usage: { limit: 100, used: 40, remaining: 60, resetTime: "2026-01-02T05:04:05+02:00" } },
  { usage: { limit: 100, used: 40, remaining: 50, resetTime: R } }, { usage: { limit: 100, used: 140, resetTime: R } },
  { usage: { limit: 0, used: 0, resetTime: R } }, { usage: { limit: 100, used: -1, resetTime: R } },
  { usage: { limit: 100, remaining: 101, resetTime: R } }, { usage: { limit: 100, resetTime: R } },
  { usage: { used: 1, resetTime: R } }, { usage: { limit: 100, used: 1 } }, { usage: { limit: "1e2", used: 1, resetTime: R } },
  { usage: { limit: "010", used: 1, resetTime: R } }, { usage: { limit: 100, used: 1, resetTime: "soon" } },
  { usage: { limit: 100, used: 1, resetTime: 5 } }, { limits: 5 }, { limits: [] }, { limits: [5, {}] },
  { limits: [five({ limit: 50, used: 10, resetTime: R })] },
  { limits: [five({ limit: 50, used: 10, resetTime: R }, { duration: "5", timeUnit: " hour " })] },
  { limits: [five({ limit: 50, used: 10, resetTime: R }, { duration: 1, timeUnit: "DAY" })] },
  { limits: [five({ limit: 50, used: 10, resetTime: R }, { duration: 60, timeUnit: "MINUTE" })] },
  { limits: [five({ limit: 50, used: 10, resetTime: R }), five({ limit: 100, used: 20, resetTime: R })] },
  { limits: [five({ limit: 50, used: 10, resetTime: R }), five({ limit: 100, used: 30, resetTime: R })] },
  { limits: [{ window: { duration: 300, timeUnit: "MINUTE" } }] },
  { usage: { limit: 100, used: 1, resetTime: R }, limits: [five({ limit: 50, remaining: 50, resetTime: R })], other: 1 },
];
const attempt = (run) => { try { return run(); } catch { return null; } };
const kimiQuotas = kimiAnswers.map((input) => ({
  input, output: attempt(() => kimi.normalizeKimiQuotaResponse(input, { capturedAt: NOW })),
}));

const info = (currency, total_balance) => ({ currency, total_balance });
const balances = [
  null, {}, { is_available: true }, { is_available: 1, balance_infos: [info("CNY", "5")] },
  { is_available: true, balance_infos: [] }, { is_available: true, balance_infos: [info("CNY", "12.345")] },
  { is_available: false, balance_infos: [info("USD", "3.10"), info("CNY", "0")] },
  { is_available: true, balance_infos: [info("EUR", "3"), info("USD", "7")] },
  { is_available: true, balance_infos: [info("USD", 7)] }, { is_available: true, balance_infos: [info("USD", "-7")] },
  { is_available: true, balance_infos: [null, info("USD", "7.")] }, { is_available: true, balance_infos: [info("USD", "1e3")] },
].map((input) => ({ input, output: attempt(() => deepseek.normalizeDeepseekBalanceResponse(input)) }));

// Money spent, topped up by a cent, another currency, another key, and none left.
let record = null;
const spending = [[60, "CNY", "a"], [45, "CNY", "a"], [44.99, "CNY", "a"], [45, "CNY", "a"], [30, "CNY", "a"], [30, "USD", "a"],
  [10, "USD", "a"], [10, "USD", "b"], [0, "USD", "b"], [5, "USD", "b"]].map(([amount, currency, key], at) => {
  const made = deepseek.buildBalanceQuota({ amount, currency }, record, key, NOW + at);
  record = made.record;
  return { amount, currency, key, now: NOW + at, quota: made.quota };
});

const bodies = ["{}", "[]", "x", "", '{"code":"access_terminated"}', '{"error":{"code":"access_terminated"}}'];
const statuses = [200, 204, 302, 400, 401, 402, 403, 404, 418, 429, 500, 503].flatMap((status) => bodies.map((body) => ({
  status, body,
  kimi: kimiClient.classifyHttpResponse(status, {}, Buffer.from(body), NOW).kind,
  deepseek: deepseekClient.classifyHttpResponse(status, Buffer.from(body)).kind,
})));

const target = path.resolve(__dirname, "../crates/extras/tests/cases/accounts.json");
fs.writeFileSync(target, `${JSON.stringify({ now: NOW, kimiQuotas, balances, spending, statuses }, null, 1)}\n`);
console.log(`${kimiQuotas.length} Kimi answers, ${balances.length} balances, ${statuses.length} statuses`);
