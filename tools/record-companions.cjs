// Records the original's multiple pets (catalog store, the state each pet shows, hit margins),
// for crates/extras/tests/companions.rs. Runs in a temporary folder.
// Usage: node tools/record-companions.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const os = require("os");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const need = (file) => require(path.join(upstream, file));
const { createCompanionPetsStore } = need("src/companion-pets-store.js");
const { projectCompanionState, displayedCompanionId } = need("src/companion-pet-state.js");
const hit = need("src/companion-pet-hit.js");

const attempt = (fn) => { try { return { ok: fn() }; } catch (error) { return { error: error.message }; } };

// ── Store stories. Ids are random: the test maps them by order of creation. ──
function storeStory(name, steps, files = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-pets-"));
  for (const [file, text] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(dir, file)), { recursive: true });
    fs.writeFileSync(path.join(dir, file), typeof text === "string" ? text : JSON.stringify(text));
  }
  const opened = attempt(() => createCompanionPetsStore(dir, { S: { width: 100 }, M: { width: 200 }, L: { width: 300 } }));
  const out = [];
  if (opened.ok) {
    const store = opened.ok;
    out.push({ op: { op: "open" }, result: { ok: structuredClone(store.snapshot()) } });
    for (const op of steps) {
      const resolved = { ...op };
      const pets = store.snapshot().pets;
      if (typeof op.id === "number") resolved.id = pets[op.id] ? pets[op.id].id : "ffffffff";
      out.push({ op, result: attempt(() => structuredClone(store.update(resolved))) });
    }
  }
  let saved = null;
  try { saved = JSON.parse(fs.readFileSync(path.join(dir, "companion-pets.json"), "utf8")); } catch {}
  fs.rmSync(dir, { recursive: true, force: true });
  return { name, files, steps: out, saved };
}
const display = { bounds: { x: 0, y: 0, width: 1440, height: 900 } };
const stores = [
  storeStory("create, assign, rename, size and delete", [
    { op: "create", name: "Nope" },
    { op: "enable", enabled: true },
    { op: "create", name: "  Bolt  " },
    { op: "create", name: "Pixel" },
    { op: "assign", agentId: "claude-code", id: 0 },
    { op: "assign", agentId: "codex", id: 1 },
    { op: "assign", agentId: "Bad Agent", id: 0 },
    { op: "assign", agentId: "codex", id: "primary" },
    { op: "rename", id: 0, name: "Bolt II" },
    { op: "rename", id: 0, name: "a\u0001b" },
    { op: "rename", id: 0, name: "x".repeat(65) },
    { op: "size", id: 1, size: "L" },
    { op: "size", id: 1, size: "P:31" },
    { op: "size", id: 1, size: "P:12.5" },
    { op: "theme", id: 1, theme: "pebble" },
    { op: "theme", id: 1, theme: "../x" },
    { op: "visibility", id: 1, visible: false },
    { op: "position", id: 0, position: { x: 10, y: 20, positionDisplay: display } },
    { op: "delete", id: 0 },
    { op: "delete", id: 5 },
    { op: "dance", id: 0 },
    { op: "enable", enabled: false },
    { op: "create", name: "Off" },
  ]),
  storeStory("a broken file locks the catalog", [{ op: "enable", enabled: true }], { "companion-pets.json": "{broken" }),
  storeStory("a newer version locks the catalog", [{ op: "enable", enabled: true }], { "companion-pets.json": { version: 2, enabled: true, pets: [], assignments: {} } }),
  storeStory("the backup is used", [], { "companion-pets.json.bak": { version: 1, enabled: true, pets: [
    { id: "0123abcd", name: "Kept", visible: true, theme: "clawd", variant: "default", size: "M", x: 1, y: 2, positionSaved: true, positionDisplay: null },
  ], assignments: { "claude-code": "0123abcd", ghost: "99999999" } } }),
];

// ── Projected states ──
const catalog = { version: 1, enabled: true, pets: [
  { id: "aaaaaaaa", visible: true }, { id: "bbbbbbbb", visible: false },
], assignments: { "claude-code": "aaaaaaaa", codex: "bbbbbbbb", "gemini-cli": "aaaaaaaa" } };
const T = 1_750_000_000_000;
const session = (agentId, state, extra = {}) => ({ agentId, state, recentEvents: [], ...extra });
const scenes = [
  ["nothing", {}],
  ["quiet", { quiet: true, sessions: [["a", session("claude-code", "working")]] }],
  ["working", { sessions: [["a", session("claude-code", "working")], ["b", session("claude-code", "thinking")]] }],
  ["juggling wins", { sessions: [["a", session("claude-code", "juggling")], ["b", session("claude-code", "working")]] }],
  ["other pet's agent", { sessions: [["a", session("codex", "working")]] }],
  ["headless ignored", { sessions: [["a", session("claude-code", "working", { headless: true })]] }],
  ["waiting permission", { pendingPermissions: [{ agentId: "claude-code" }], sessions: [] }],
  ["codex permission not blocking", { pendingPermissions: [{ agentId: "codex" }], sessions: [] }],
  ["notification state", { sessions: [["a", session("gemini-cli", "notification")]] }],
  ["just finished", { now: T + 1000, sessions: [["a", session("claude-code", "idle", { recentEvents: [{ event: "Stop", state: "attention", at: T }] })]] }],
  ["finished long ago", { now: T + 6000, sessions: [["a", session("claude-code", "idle", { recentEvents: [{ event: "Stop", state: "attention", at: T }] })]] }],
  ["awaiting input", { now: T + 100, sessions: [["a", session("claude-code", "idle", { awaitingInputSinceStop: true, lastStopAt: T })]] }],
  ["notification event", { sessions: [["a", session("claude-code", "idle", { recentEvents: [{ event: "Notification", state: "notification", at: T }] })]] }],
  ["notification muted", { isNotificationEnabled: () => false, sessions: [["a", session("claude-code", "idle", { recentEvents: [{ event: "Notification", state: "notification", at: T }] })]] }],
  ["main sleeping", { mainSleeping: true, sessions: [] }],
  ["working beats finished", { now: T + 1000, sessions: [["a", session("claude-code", "idle", { recentEvents: [{ event: "Stop", at: T }] })], ["b", session("claude-code", "working")]] }],
];
const states = [];
for (const [name, scene] of scenes) {
  for (const petId of ["aaaaaaaa", "bbbbbbbb", "cccccccc"]) {
    const facts = { ...scene, sessions: new Map(scene.sessions || []) };
    const output = projectCompanionState(petId, catalog, facts, scene.now || T);
    const { isNotificationEnabled, ...plain } = scene;
    states.push({ name, petId, scene: { ...plain, notificationsMuted: !!isNotificationEnabled }, output });
  }
}
const displayed = ["claude-code", "codex", "kimi-cli"].map((agentId) => ({ agentId, output: displayedCompanionId(catalog, agentId) }));

// ── Hit margins ──
const hits = [];
const rect = hit.bodyRectInPage({ left: 0.25, top: 0.1, right: 0.75, bottom: 0.9 }, 200, 100);
for (const [x, y] of [[40, 50], [41, 50], [37, 50], [36, 50], [150, 50], [160, 50], [164, 50], [165, 50], [100, 0], [100, 99]]) {
  for (const inside of [false, true]) hits.push({ x, y, inside, output: hit.pointerOnBody(rect, x, y, inside) });
}

const target = path.resolve(__dirname, "../crates/extras/tests/cases/companions.json");
fs.writeFileSync(target, JSON.stringify({ stores, catalog, states, displayed, rect, hits }, null, 1) + "\n");
console.log(`${stores.length} store stories, ${states.length} states, ${hits.length} hits`);
