// Records the original's Dashboard rules: the order of the sessions, their titles and which can
// be jumped to, the names the owner gives (aliases) and the words of a card. Written to
// crates/core/tests/dashboard_cases.json, crates/ui/tests/dashboard_words.json and
// crates/settings/tests/alias_cases.json.
// Usage: node tools/record-dashboard.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");
const vm = require("vm");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const Module = require("module");
const load = Module._load;
Module._load = function (request, ...rest) {
  if (request === "electron") return {};
  if (request === "htmlparser2") return {};
  return load.call(this, request, ...rest);
};
const src = (name) => path.join(upstream, "src", name);
const { i18n } = require(src("i18n.js"));
const { buildSessionSnapshot } = require(src("state-session-snapshot.js"));
const { orderedCandidates } = require(src("dashboard-quick-mode.js"));
const alias = require(src("session-alias.js"));
const { commandRegistry } = require(src("settings-actions.js"));

const NOW = 1_800_000_000_000;
const DAY = 24 * 60 * 60 * 1000;

// ── The list ──
const session = (id, more = {}) => ({ id, agentId: "claude-code", state: "idle", updatedAt: NOW, sourcePid: 10, ...more });
const ten = Array.from({ length: 11 }, (_, at) => session(`s${String(at).padStart(2, "0")}`, { updatedAt: NOW - at * 1000 }));
const LISTS = {
  "latest first, then by id": [session("b"), session("a"), session("c", { updatedAt: NOW + 5 }), session("d", { updatedAt: NOW - 5 })],
  "only nine digits": ten,
  "who can be jumped to": [
    session("window"), session("headless", { headless: true }), session("asleep", { state: "sleeping" }),
    session("no-terminal", { sourcePid: null }), session("busy", { state: "working" }), session("other", { agentId: "codex", state: "thinking" }),
  ],
  names: [
    session("titled-one", { sessionTitle: "  Fix \u0007 the\nbug " }), session("folder-one", { cwd: "/work/project" }),
    session("0123456789"), session("abc"),
    session("renamed", { sessionTitle: "Its own title", cwd: "/work/x" }), session("renamed-other", { agentId: "codex", sessionTitle: "Not renamed" }),
  ],
};
const aliases = {
  "local|claude-code|renamed": { title: "My name", updatedAt: NOW },
  "local|claude-code|renamed-other": { title: "For another agent", updatedAt: NOW },
};
const lists = Object.entries(LISTS).map(([name, sessions]) => {
  const map = new Map(sessions.map(({ id, ...rest }) => [id, { recentEvents: [], ...rest }]));
  const snapshot = buildSessionSnapshot(map, {
    sessionAliases: aliases, osPlatform: "darwin", platform: "darwin", readCodexThreadName: () => null,
  });
  return {
    name, sessions,
    order: snapshot.orderedIds,
    titles: Object.fromEntries(snapshot.sessions.map((entry) => [entry.id, entry.displayTitle])),
    focusable: snapshot.sessions.filter((entry) => entry.canFocus).map((entry) => entry.id).sort(),
    digits: orderedCandidates(snapshot).map((entry) => entry.id),
  };
});

// ── The words of a card: the renderer is a page script, so only its functions are run ──
const renderer = fs.readFileSync(src("dashboard-renderer.js"), "utf8");
const take = (name) => {
  const start = renderer.indexOf(`function ${name}(`);
  return renderer.slice(start, renderer.indexOf("\n}\n", start) + 3);
};
const words = ["en", "pt-BR"].map((lang) => {
  const page = vm.createContext({ Intl, i18nPayload: { lang, translations: i18n[lang] } });
  vm.runInContext(["t", "formatElapsed", "formatTokenCount", "contextUsageText"].map(take).join("\n"), page);
  const run = (name, value) => vm.runInContext(name, page)(value);
  return {
    lang,
    elapsed: [0, 4999, 5000, 59_999, 60_000, 299_000, 3_599_000, 3_600_000, 100 * 3_600_000].map((ms) => [ms, run("formatElapsed", ms)]),
    context: [
      { used: 0 }, { used: 999 }, { used: 12345 }, { used: 1234567, limit: 2000000, percent: 62 }, { used: 5, limit: 200000 }, { percent: 7 },
    ].map((usage) => [usage, run("contextUsageText", { contextUsage: usage })]),
  };
});

// ── Aliases ──
const texts = ["", "  ", " a  b ", "tab\there", "x".repeat(100), "Área 7", "\u007fdel\u0000", "new\nline"];
const sanitized = texts.map((text) => [text, alias.sanitizeSessionAlias(text)]);
const keys = [
  ["claude-code", "abc", null], ["claude-code", "default", "/w"], ["kiro-cli", "default", "/a b/ç"], ["kiro-cli", "default", null], ["kiro-cli", "x", "/w"],
  ["", " abc ", null], ["codex", "", null],
].map(([agent, id, cwd]) => ({ agent, id, cwd, key: alias.sessionAliasKey(null, agent, id, { cwd }) }));
const saved = {
  "local|claude-code|old": { title: "Old", updatedAt: NOW - 8 * DAY },
  "local|claude-code|old-live": { title: "Old but open", updatedAt: NOW - 8 * DAY },
  "local|claude-code|edge": { title: "Edge", updatedAt: NOW - 7 * DAY },
  "local|claude-code|here": { title: "Here", updatedAt: NOW - DAY },
};
const live = ["local|claude-code|old-live", "local|claude-code|here", "local|claude-code|new"];
const edits = [
  ["new", " New  name "], ["here", "Here"], ["here", "Changed"], ["here", ""], ["here", "   "], ["gone", ""], ["new", "x".repeat(90)],
].flatMap(([id, title]) => [saved, {}].map((before) => {
  const result = commandRegistry.setSessionAlias({ host: null, agentId: "claude-code", sessionId: id, alias: title }, {
    snapshot: { sessionAliases: before }, now: () => NOW, getActiveSessionAliasKeys: () => new Set(live),
  });
  if (result.status !== "ok") throw new Error(JSON.stringify(result));
  return { id, title, before, after: result.commit ? result.commit.sessionAliases : null };
}));
const odd = {
  " spaced ": { title: " a ", updatedAt: 5 }, "": { title: "x", updatedAt: 5 }, list: [], text: "x", "no title": { updatedAt: 5 },
  "blank title": { title: " ", updatedAt: 5 }, "bad time": { title: "x", updatedAt: "soon" }, "zero time": { title: "x", updatedAt: 0 },
  "text time": { title: "x", updatedAt: "12" }, extra: { title: "x", updatedAt: 5, more: 1 }, "no time": { title: "x" },
};
const normalized = [odd, [], null, "x"].map((value) => [value, alias.normalizeSessionAliases(value, { now: NOW })]);

const write = (file, value) => fs.writeFileSync(path.join(__dirname, "..", file), `${JSON.stringify(value, null, 1)}\n`);
write("crates/core/tests/dashboard_cases.json", { renamed: "My name", lists });
write("crates/ui/tests/dashboard_words.json", words);
write("crates/settings/tests/alias_cases.json", { now: NOW, sanitized, keys, live, edits, normalized });
console.log(`${lists.length} lists, ${edits.length} edits`);
