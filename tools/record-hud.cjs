// Records the original's session HUD and attention badge rules for crates/core/tests/hud.rs.
// Usage: node tools/record-hud.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");
const vm = require("vm");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const Module = require("module");
const load = Module._load;
Module._load = function (request, ...rest) {
  if (request === "electron") return { BrowserWindow: function () {}, screen: {} };
  return load.call(this, request, ...rest);
};
const src = (name) => path.join(upstream, "src", name);
const hud = require(src("session-hud.js")).__test;
const badge = require(src("session-status-badge-geometry.js"));
const { createAttentionTracker } = require(src("session-status-summary.js"));
const { sessionDisplayTitle } = require(src("state-session-snapshot.js"));
const { i18n } = require(src("i18n.js"));

// The renderer is a page script: run it in a context with just enough of a page.
const page = vm.createContext({
  console, setTimeout, clearTimeout, setInterval() {},
  document: { getElementById: () => ({ replaceChildren() {}, classList: { add() {} } }), querySelectorAll: () => [] },
  window: { sessionHudAPI: { onLangChange() {}, onSessionSnapshot() {}, getI18n: async () => null } },
});
vm.runInContext("globalThis.ClawdSessionFocusUnavailable = {}; globalThis.ClawdSessionHudTaggedFallback = {};", page);
vm.runInContext(fs.readFileSync(src("session-hud-renderer.js"), "utf8"), page);
const inPage = (code, values = {}) => {
  Object.assign(page, { $: values });
  return JSON.parse(vm.runInContext(`JSON.stringify((${code}) ?? null)`, page));
};
const speak = (lang) => vm.runInContext("i18nPayload = $", Object.assign(page, { $: { translations: i18n[lang] } }));

const work = { x: 0, y: 25, width: 1440, height: 875 };
const second = { x: -800, y: 100, width: 800, height: 400 };
const rect = (left, top, right, bottom) => ({ left, top, right, bottom });
const PLACES = [
  { name: "middle", rect: rect(600, 400, 700, 500), work },
  { name: "low", rect: rect(600, 800, 700, 890), work },
  { name: "just fits below", rect: rect(600, 700, 700, 858), work },
  { name: "left edge", rect: rect(0, 400, 60, 500), work },
  { name: "right edge", rect: rect(1380, 400, 1440, 500), work },
  { name: "top right", rect: rect(1380, 26, 1440, 80), work },
  { name: "fractions", rect: rect(600.4, 400.6, 700.5, 500.5), work },
  { name: "second display", rect: rect(-500.5, 200.5, -420.5, 270.5), work: second },
  { name: "whole display", rect: rect(0, 25, 1440, 900), work },
];
const places = PLACES.map((place) => {
  const huds = [0.8, 1, 1.25, 1.6].flatMap((scale) => [1, 3, 6].map((rows) => {
    const height = hud.computeHudHeight(rows);
    const { bounds, contentBounds, flippedAbove } = hud.computeSessionHudBounds({
      hitRect: place.rect, workArea: place.work, width: 356, height, scale, widthScale: hud.getHudWidthScale(scale),
    });
    return { rows, scale, height, bounds, content: contentBounds, above: flippedAbove };
  }));
  const { bounds, contentBounds } = badge.computeStatusBadgeBounds({ hitRect: place.rect, workArea: place.work });
  return { ...place, huds, badge: { bounds, content: contentBounds } };
});

const both = [false, true];
const widths = both.flatMap((elapsed) => both.flatMap((labels) => both.map((context) =>
  ({ elapsed, labels, context, width: hud.getHudWidth(elapsed, labels, context) }))));

const snapshot = { sessions: [{ id: "a", state: "idle" }] };
const reveals = both.flatMap((sessions) => both.flatMap((pinned) => both.flatMap((clicked) =>
  both.flatMap((inside) => [0, 900, 1000, 1200].map((hold) => {
    const { show, nextHoldUntil } = hud.evaluateShouldShow({
      snapshot: sessions ? snapshot : { sessions: [] }, sessionHudPinned: pinned, clickRevealed: clicked,
      inHotZone: inside, now: 1000, visibleHoldUntil: hold, hideGraceMs: hud.constants.HIDE_GRACE_MS,
    });
    return { sessions, pinned, clicked, inside, hold, show, next: nextHoldUntil };
  })))));

const zone = hud.computeAutoHideHotZone({
  petHitRect: rect(100, 100, 200, 200),
  expectedHudContentBounds: { x: 50, y: 210, width: 300, height: 30 },
  pad: hud.constants.HOT_ZONE_PAD,
});
const points = [[150, 150], [76, 100], [75, 100], [224, 224], [350, 200], [374, 264], [375, 264], [26, 210], [25, 210], [400, 400]]
  .map(([x, y]) => ({ at: [x, y], inside: hud.pointInHotZone({ x, y }, zone) }));

const titles = [
  "", "short", "exactly fifteen", "fix the login page redirect", "supercalifragilistic", "ab cdefghijklmnopqrstuv",
  "  spaced \n out   title here ", "Correção do cálculo de frete", "修复登录页面的重定向", "clawd-native / stage four", "a b c d e f g h i j k l m n",
].map((title) => ({ title, short: inPage("shortenHudTitle($)", title) }));

const names = [
  { id: "0123456789", title: "  My\u0007 title ", folder: "/work/project" },
  { id: "0123456789", title: "x".repeat(100) },
  { id: "0123456789", folder: "/work/project/" },
  { id: "0123456789" }, { id: "short" },
].map((s) => ({ ...s, shown: sessionDisplayTitle(s.id, { agentId: "claude-code", sessionTitle: s.title, cwd: s.folder }) }));

const languages = {};
const EVENTS = ["Stop", "StopFailure", "PreToolUse", "PreCompact", "Notification", "Elicitation", "WorktreeCreate", "PermissionRequest", "SessionStart"];
for (const lang of ["en", "pt-BR"]) {
  speak(lang);
  const elapsed = [0, 4999, 5000, 59_999, 60_000, 61_000, 299_000, 300_000, 3_599_000, 3_600_000, 90_000_000]
    .map((ms) => ({ ms, text: inPage("formatElapsed($)", ms) }));
  const chips = [];
  for (const [labels, style] of [[true, "classic"], [true, "text"], [true, "dot-text"], [false, "text"]]) {
    vm.runInContext(`snapshot = { ...snapshot, hudShowStateLabels: ${labels}, hudStateLabelStyle: "${style}" }`, page);
    for (const status of ["running", "done", "interrupted", "idle"]) {
      const states = status === "running" ? ["thinking", "working", "executing", "juggling", "sweeping"] : ["idle"];
      for (const state of states) for (const event of EVENTS) {
        chips.push({ labels, style, badge: status, state, event,
          chip: inPage("stateChipInfo($)", { badge: status, state, lastEvent: { rawEvent: event } }) });
      }
    }
  }
  const usage = [
    { used: 0 }, { used: 999 }, { used: 1000 }, { used: 1234 }, { used: 45_678 }, { used: 1_000_000 }, { used: 12_345_678 },
    { used: 50_000, limit: 200_000, percent: 25 }, { used: 150_000, limit: 200_000, percent: 75 },
    { used: 180_000, limit: 200_000, percent: 90 }, { percent: 12 }, { used: 9_960, limit: 1_000_000, percent: 1 },
  ].map((contextUsage) => ({ ...contextUsage, chip: inPage("usageChipInfo($)", { contextUsage }) }));
  const words = Object.fromEntries(["sessionHudOtherActive", "sessionHudPinTooltip", "sessionHudUnpinTooltip",
    "sessionHudStatusAttention", "sessionStatusBadgeDoneTooltip"].map((key) => [key, i18n[lang][key]]));
  languages[lang] = { elapsed, chips, usage, words };
}

// What the badge remembers. Each step is a snapshot, or the sessions that were seen.
const row = (id, status, event, at, waiting) => ({ id, badge: status, event, at, ...(waiting ? { waiting } : {}) });
const STORIES = {
  completion: [[row("a", "running", "PreToolUse", 1)], [row("a", "done", "Stop", 2)], { seen: ["a"] }, [row("a", "done", "Stop", 2)], [row("a", "done", "Stop", 9)]],
  completion_then_notification: [[row("a", "running", "PreToolUse", 1)], [row("a", "done", "Stop", 2)], [row("a", "idle", "Notification", 3)], [row("a", "running", "UserPromptSubmit", 4)]],
  seen_then_notification: [[row("a", "done", "Stop", 2)], { seen: ["a"] }, [row("a", "idle", "Notification", 3)]],
  request: [[row("a", "running", "PreToolUse", 1, 1)], { seen: ["a"] }, [row("a", "running", "PreToolUse", 1, 1)], [row("a", "running", "PreToolUse", 1, 2)], [row("a", "running", "PostToolUse", 3)]],
  request_over_completion: [[row("a", "done", "Stop", 1), row("b", "running", "PreToolUse", 1, 1)], { seen: ["b"] }, []],
  elicitation: [[row("a", "idle", "Elicitation", 1)], [row("a", "running", "PostToolUse", 2)]],
  interrupted: [[row("a", "interrupted", "StopFailure", 1, 1)]],
  permission_event: [[row("a", "running", "PermissionRequest", 1)]],
  old_completion: [{ now: 100_000 }, [row("a", "done", "Stop", 1)], [row("a", "done", "Stop", 2)]],
  other_seen: [[row("a", "done", "Stop", 1), row("b", "done", "Stop", 1)], { seen: ["a"] }, { seen: ["b", "c"] }],
};
const stories = Object.entries(STORIES).map(([name, steps]) => {
  const tracker = createAttentionTracker();
  let now = 100;
  const shown = steps.map((step) => {
    if (step.now) now = step.now;
    else if (step.seen) tracker.markSeen(step.seen.map((id) => ({ id })));
    else tracker.update({ sessions: step.map((s) => ({
      id: s.id, badge: s.badge, state: s.badge === "running" ? "working" : "idle", lastEvent: { rawEvent: s.event, at: s.at },
      ...(s.waiting ? { waitingForInput: true, waitingForInputKey: `permission:${s.waiting}` } : {}),
    })) }, now);
    return tracker.current();
  });
  return { name, steps, shown };
});

const out = path.join(__dirname, "../crates/core/tests/hud_cases.json");
const lines = (list) => `[\n${list.map((entry) => `  ${JSON.stringify(entry)}`).join(",\n")}\n ]`;
fs.writeFileSync(out, `{
 "places": ${lines(places)},
 "widths": ${lines(widths)},
 "reveals": ${lines(reveals)},
 "points": ${lines(points)},
 "titles": ${lines(titles)},
 "names": ${lines(names)},
 "languages": {${Object.entries(languages).map(([lang, l]) => `
  "${lang}": {"words": ${JSON.stringify(l.words)}, "elapsed": ${lines(l.elapsed)}, "usage": ${lines(l.usage)}, "chips": ${lines(l.chips)}}`).join(",")}
 },
 "stories": ${lines(stories)}
}
`);
JSON.parse(fs.readFileSync(out, "utf8"));
console.log("recorded", places.length, widths.length, reveals.length, stories.length);
process.exit(0);
