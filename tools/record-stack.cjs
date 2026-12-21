// Records the original's bubble stack layout and overflow choice for crates/core/tests/bubble_stack.rs.
// Usage: node tools/record-stack.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
// permission.js needs Electron only to open windows; its layout helpers do not.
const Module = require("module");
const load = Module._load;
Module._load = function (request, ...rest) {
  if (request === "electron") return { BrowserWindow: function () {}, globalShortcut: {}, app: { getPath: () => "/tmp" }, screen: {}, ipcMain: { on() {}, handle() {} } };
  return load.call(this, request, ...rest);
};
const { computeBubbleStackLayout, areBubbleBoundsSafe } = require(path.join(upstream, "src/permission.js")).__test;
const { selectOverflowRepresentatives } = require(path.join(upstream, "src/permission-overflow-model.js"));

const work = { x: 0, y: 25, width: 1440, height: 875 };
const small = { x: 1440, y: 0, width: 800, height: 400 };
const hit = (left, top, right, bottom) => ({ left, top, right, bottom });
const sizes = (...hs) => hs.map((h) => (Array.isArray(h) ? { width: h[0], height: h[1] } : { width: 340, height: h }));
const CASES = [
  { name: "corner default", sizes: sizes(160) },
  { name: "corner three", sizes: sizes(160, 276, 348) },
  { name: "corner top-left", fixedCorner: "top-left", sizes: sizes(160, 120) },
  { name: "corner top-right", fixedCorner: "top-right", sizes: sizes(160) },
  { name: "corner bottom-left", fixedCorner: "bottom-left", sizes: sizes(160, 200) },
  { name: "corner bad name", fixedCorner: "middle", sizes: sizes(160) },
  { name: "corner too tall", sizes: sizes(400, 400, 400) },
  { name: "corner small area", workArea: small, sizes: sizes(160, 300) },
  { name: "corner avoids a rect", sizes: sizes(160), avoidRects: [{ x: 1000, y: 700, width: 440, height: 200 }] },
  { name: "corner widths differ", sizes: sizes([340, 160], [500, 300]) },
  { name: "follow below", followPet: true, hitRect: hit(600, 400, 700, 500), sizes: sizes(160) },
  { name: "follow below two", followPet: true, hitRect: hit(600, 400, 700, 500), sizes: sizes(160, 120) },
  { name: "follow side when low", followPet: true, hitRect: hit(600, 700, 700, 800), sizes: sizes(160, 120) },
  { name: "follow left at the right edge", followPet: true, hitRect: hit(1300, 700, 1400, 800), sizes: sizes(160) },
  { name: "follow prefers left", followPet: true, followPreference: "left", hitRect: hit(600, 400, 700, 500), sizes: sizes(160) },
  { name: "follow prefers right", followPet: true, followPreference: "right", hitRect: hit(600, 400, 700, 500), sizes: sizes(160) },
  { name: "follow left preference without room", followPet: true, followPreference: "left", hitRect: hit(100, 400, 200, 500), sizes: sizes(160) },
  { name: "follow reserve", followPet: true, hitRect: hit(600, 400, 700, 500), hudReservedOffset: 30, sizes: sizes(160) },
  { name: "follow no room anywhere", followPet: true, hitRect: hit(0, 25, 1440, 900), sizes: sizes(160) },
  { name: "follow near the left edge", followPet: true, hitRect: hit(10, 400, 60, 450), sizes: sizes(160) },
  { name: "follow widths differ", followPet: true, hitRect: hit(600, 700, 700, 800), sizes: sizes([340, 160], [500, 300]) },
  { name: "follow widths differ below", followPet: true, hitRect: hit(600, 400, 700, 500), sizes: sizes([340, 160], [500, 300]) },
  { name: "follow avoids a rect", followPet: true, hitRect: hit(600, 400, 700, 500), avoidRects: [{ x: 500, y: 500, width: 400, height: 60 }], sizes: sizes(160) },
  { name: "follow without hit rect", followPet: true, hitRect: null, sizes: sizes(160) },
  { name: "follow fractional", followPet: true, hitRect: hit(600.4, 400.6, 700.5, 500.5), sizes: sizes(161) },
  { name: "none", sizes: [] },
];
const layouts = CASES.map((c) => {
  const args = {
    followPet: !!c.followPet,
    followPreference: c.followPreference || "auto",
    fixedCorner: c.fixedCorner || "bottom-right",
    bubbleHeights: c.sizes.map((s) => s.height),
    bubbleWidth: Math.max(1, ...c.sizes.map((s) => s.width)),
    bubbleSizes: c.sizes,
    margin: 8,
    gap: 6,
    workArea: c.workArea || work,
    hitRect: c.hitRect === undefined ? null : c.hitRect,
    hudReservedOffset: c.hudReservedOffset || 0,
    avoidRects: c.avoidRects || [],
  };
  const bounds = computeBubbleStackLayout(args);
  return { ...c, workArea: args.workArea, bounds, safe: areBubbleBoundsSafe(bounds, args.workArea, args.avoidRects) };
});

// Overflow: one per session, oldest first, as many as fit; something is always hidden.
const entry = (id, session) => ({ uiEntryId: id, uiOrdinal: id, sessionId: session, agentId: "claude-code" });
const OVERFLOW = [
  { entries: [entry(1, "a"), entry(2, "a"), entry(3, "b")], fit: 10 },
  { entries: [entry(1, "a"), entry(2, "b"), entry(3, "c"), entry(4, "d")], fit: 2 },
  { entries: [entry(1, "a"), entry(2, "b")], fit: 10 },
  { entries: [entry(1, "a"), entry(2, "a"), entry(3, "a")], fit: 10 },
  { entries: [entry(1, "a"), entry(2, ""), entry(3, "")], fit: 10 },
  { entries: [entry(1, "a")], fit: 0 },
];
const overflow = OVERFLOW.map(({ entries, fit }) => {
  const picked = selectOverflowRepresentatives(entries, { canFit: (candidate) => candidate.length <= fit });
  return {
    sessions: entries.map((e) => e.sessionId),
    fit,
    visible: picked.visibleEntries.map((e) => e.uiEntryId - 1),
    hidden: picked.hiddenEntries.map((e) => e.uiEntryId - 1),
  };
});

const target = path.resolve(__dirname, "../crates/core/tests/bubble_stack_cases.json");
fs.writeFileSync(target, JSON.stringify({ layouts, overflow }, null, 1) + "\n");
console.log(`${layouts.length} layouts, ${overflow.length} overflow cases`);
