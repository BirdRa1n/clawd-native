// Records what the original does with the owner's changes to a theme (`themeOverrides`), for
// crates/theme/tests/overrides.rs: how they patch theme.json, what each command saves, and
// the animations the Settings window offers to change.
// Usage: node tools/record-theme-overrides.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const os = require("os");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const load = (name) => require(path.join(upstream, "src", name));
const { applyUserOverridesPatch } = load("theme-variants.js");
const commands = load("settings-actions-theme-overrides.js");
const loader = load("theme-loader.js");
// It reads the length of the drawings with a package that may not be installed; not recorded here.
const cycles = path.join(upstream, "src/animation-cycle.js");
require.cache[cycles] = { id: cycles, filename: cycles, loaded: true, exports: {} };
const createMain = load("settings-animation-overrides-main.js");
console.warn = console.error = () => {};

const box = { x: 0, y: 0, width: 64, height: 64 };
const full = {
  schemaVersion: 1, name: "Blob", version: "1.0.0", viewBox: box,
  states: {
    idle: ["idle.svg"], thinking: ["think.svg"], working: ["work.svg"], sleeping: ["sleep.svg"],
    yawning: ["yawn.svg"], dozing: ["doze.svg"], collapsing: ["drop.svg"], waking: ["wake.svg"],
    error: { files: ["error.svg", "error-b.svg"] }, attention: ["happy.svg"],
    notification: { fallbackTo: "attention" }, executing: ["run.svg"],
  },
  workingTiers: [{ minSessions: 1, file: "work.svg" }, { minSessions: 3, files: ["many.svg", "crowd.svg"] }],
  jugglingTiers: [{ minSessions: 1, file: "dir/juggle.svg" }],
  timings: { autoReturn: { attention: 3000 }, yawnDuration: 2000 },
  transitions: { "happy.svg": { in: 100, out: 200 } },
  wideHitboxFiles: ["happy.svg", "dir/many.svg"],
  reactions: {
    drag: { file: "drag.svg" }, clickLeft: { file: "poke.svg", duration: 1500 },
    double: { files: ["jump.svg", "spin.svg"], duration: 3500 },
  },
  idleAnimations: [{ file: "look.svg", duration: 2000 }, { file: "hum.svg" }],
  miniMode: { supported: true, states: Object.fromEntries([
    "mini-idle", "mini-enter", "mini-enter-sleep", "mini-crabwalk", "mini-peek", "mini-alert",
    "mini-happy", "mini-sleep",
  ].map((name) => [name, ["mini.svg"]])) },
};
const tracked = {
  ...full,
  eyeTracking: { enabled: true, states: ["idle"] },
  layout: { contentBox: { x: 10, y: 10, width: 40, height: 40 } },
};
const small = {
  schemaVersion: 1, name: "Small", version: "1.0.0", viewBox: box,
  states: { idle: ["idle.svg"], thinking: ["idle.svg"], working: ["work.svg"], sleeping: ["sleep.svg"] },
  sleepSequence: { mode: "direct" },
};

const PATCHES = {
  nothing: {},
  "a state": { states: { attention: { file: "other.svg", transition: { in: 10 } } } },
  "the first of several": { states: { error: { file: "other.svg" } } },
  "a state that borrows": { states: { notification: { file: "bell.svg" } } },
  "a state the theme lacks": { states: { sweeping: { file: "broom.svg" }, roam: { file: "walk.svg" }, juggling: { file: "no.svg" }, dizzy: { file: "no.svg" } } },
  "only a fade": { states: { attention: { transition: { out: 5 } }, sweeping: { transition: { in: 5 } }, thinking: { transition: { in: 1, out: 2 } } } },
  "only switched off": { states: { attention: { disabled: true } } },
  "a mini state": { states: { "mini-happy": { file: "other.svg" }, "mini-peek-hold": { file: "no.svg" } } },
  tiers: { tiers: { workingTiers: { "work.svg": { file: "a.svg" }, "many.svg": { file: "b.svg", transition: { in: 3 } }, "gone.svg": { file: "c.svg" } }, jugglingTiers: { "juggle.svg": { transition: { out: 9 } } } } },
  timings: { timings: { autoReturn: { attention: 900, error: 800, sweeping: "x" } } },
  hitbox: { hitbox: { wide: { "happy.svg": false, "idle.svg": true, "many.svg": true } } },
  reactions: { reactions: { double: { file: "a.svg", durationMs: 700 }, clickLeft: { durationMs: 900, transition: { in: 4 } }, annoyed: { file: "a.svg" }, drag: { file: "b.svg" } } },
  "idle drawings": { idleAnimations: { "hum.svg": { file: "a.svg", durationMs: 700 }, "look.svg": { transition: { in: 1 } }, "gone.svg": { file: "a.svg" } } },
  "not objects": { states: [], tiers: 3, timings: null, hitbox: { wide: [] }, reactions: "x", idleAnimations: { "look.svg": 3 } },
};
const patches = [];
for (const [theme, raw] of Object.entries({ full, small })) {
  for (const [name, overrides] of Object.entries(PATCHES)) {
    // The original writes the fades into the theme it was given.
    const copy = JSON.parse(JSON.stringify(raw));
    const patched = applyUserOverridesPatch(copy, overrides);
    patches.push({ name: `${theme}: ${name}`, raw, overrides, patched });
  }
}

const some = {
  blob: {
    states: { error: { disabled: true, file: "a.svg", sourceThemeId: "x" }, attention: { disabled: true } },
    tiers: { workingTiers: { "work.svg": { file: "a.svg" } } },
    timings: { autoReturn: { error: 900 } },
    idleAnimations: { "look.svg": { durationMs: 900 } },
    reactions: { double: { file: "a.svg", durationMs: 700 } },
    hitbox: { wide: { "idle.svg": true } },
    sounds: { complete: { file: "complete.mp3", originalName: "Ding.mp3" } },
  },
  other: { states: { error: { disabled: true } } },
};
const slot = (fields) => ["setAnimationOverride", { themeId: "blob", ...fields }];
const state = (stateKey, fields) => slot({ slotType: "state", stateKey, ...fields });
const tier = (tierGroup, originalFile, fields) => slot({ slotType: "tier", tierGroup, originalFile, ...fields });
const idle = (originalFile, fields) => slot({ slotType: "idleAnimation", originalFile, ...fields });
const reaction = (reactionKey, fields) => slot({ slotType: "reaction", reactionKey, ...fields });
const off = (stateKey, disabled) => ["setThemeOverrideDisabled", { themeId: "blob", stateKey, disabled }];
const wide = (file, enabled) => ["setWideHitboxOverride", { themeId: "blob", file, enabled }];
const sound = (soundName, file, originalName) => ["setSoundOverride", { themeId: "blob", soundName, file, originalName }];
const fade = { transitionThemeDefault: { in: 100, out: 200 } };
const COMMANDS = [
  off("error", true), off("error", false), off("attention", false), off("sweeping", true), off("sweeping", false),
  off("working", true),
  state("error", { file: "b.svg" }), state("error", { file: null }), state("attention", { file: null }),
  state("thinking", { file: "b.svg" }),
  state("error", { transition: { in: 5, out: 6 } }), state("error", { transition: null }),
  state("error", { transition: { in: 100, out: 200 }, ...fade }), state("error", { transition: { in: 100, out: 0 }, ...fade }),
  state("error", { transition: { in: -5 } }),
  state("error", { autoReturnMs: null }), state("error", { autoReturnMs: 500 }), state("error", { autoReturnMs: 499 }),
  state("error", { autoReturnMs: 60000 }), state("error", { autoReturnMs: 60001 }), state("error", { durationMs: 900 }),
  state("error", { file: null, transition: null, autoReturnMs: null }),
  tier("workingTiers", "work.svg", { file: null }), tier("workingTiers", "work.svg", { file: "c.svg" }),
  tier("jugglingTiers", "juggle.svg", { file: "c.svg" }), tier("workingTiers", "work.svg", { autoReturnMs: 900 }),
  tier("jugglingTiers", "juggle.svg", { transition: { in: 1, out: 2 } }),
  idle("look.svg", { durationMs: null }), idle("look.svg", { durationMs: 2000 }), idle("hum.svg", { file: "c.svg" }),
  idle("look.svg", { autoReturnMs: 900 }), idle("look.svg", { durationMs: 10 }),
  reaction("double", { file: null }), reaction("double", { file: null, transition: null, durationMs: null }),
  reaction("drag", { file: "c.svg" }), reaction("drag", { durationMs: 900 }), reaction("clickLeft", { durationMs: 900 }),
  wide("idle.svg", null), wide("idle.svg", false), wide("work.svg", true), wide("gone.svg", null),
  sound("complete", null), sound("complete", "complete.wav", "Boo.wav"), sound("confirm", "confirm.wav"), sound("confirm", null),
  ["resetThemeOverrides", { themeId: "blob" }], ["resetThemeOverrides", { themeId: "nobody" }],
  ["importAnimationOverrides", { version: 1, mode: "merge", themes: { blob: { error: { disabled: true } }, third: { states: { error: { file: "a.svg" } } } } }],
  ["importAnimationOverrides", { version: 2, mode: "merge", themes: { blob: { error: { disabled: true } } } }],
  ["importAnimationOverrides", { version: 1, mode: "merge", themes: { blob: { error: { disabled: "yes" } } } }],
  ["importAnimationOverrides", { version: 1, mode: "merge", themes: [] }],
];
const edits = [];
for (const before of [some, {}]) {
  for (const [command, payload] of COMMANDS) {
    const result = commands[command](payload, { snapshot: { themeOverrides: before, theme: "none" } });
    const after = result.status !== "ok" ? null : result.commit ? result.commit.themeOverrides : before;
    edits.push({ command, payload, before, after });
  }
}

const root = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-record-overrides-"));
loader.init(path.join(upstream, "src"), root);
const SLOTS = {
  full: [full, {}],
  changed: [full, some.blob],
  borrowed: [full, { states: { notification: { file: "bell.svg", transition: { in: 7 } }, roam: { file: "walk.svg" } }, hitbox: { wide: { "happy.svg": false } } }],
  tracked: [tracked, {}],
  small: [small, {}],
};
const slots = [];
for (const [name, [raw, overrides]] of Object.entries(SLOTS)) {
  const folder = path.join(root, "themes", "blob");
  fs.rmSync(folder, { recursive: true, force: true });
  fs.mkdirSync(path.join(folder, "assets"), { recursive: true });
  fs.writeFileSync(path.join(folder, "theme.json"), JSON.stringify(raw));
  const eyes = '<g id="eyes-js"/><g id="body-js"/><g id="shadow-js"/>';
  const names = new Set([...JSON.stringify([raw, overrides]).matchAll(/([a-z-]+\.svg)/g)].map((m) => m[1]));
  for (const file of names) {
    fs.writeFileSync(path.join(folder, "assets", file), `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">${eyes}</svg>`);
  }
  const theme = loader.loadTheme("blob", { strict: true, overrides });
  const snapshot = { theme: "blob", themeOverrides: { blob: overrides } };
  const main = createMain({
    BrowserWindow: class {}, app: {}, dialog: {}, shell: {}, themeLoader: loader,
    settingsController: { getSnapshot: () => snapshot }, getActiveTheme: () => theme,
    animationCycle: { probeAssetCycle: () => ({ ms: null, status: "unavailable", source: null }) },
  });
  const cards = main.buildAnimationOverrideData().cards;
  slots.push({ name, raw, overrides, cards: cards.map((card) => ({
    section: card.sectionId, id: card.id, trigger: card.triggerKind, file: card.currentFile,
    // The window says 150 ms where nothing fades; this is what is drawn.
    fade: ["in", "out"].map((side) => theme.transitions?.[card.currentFile]?.[side] || 0),
    autoReturn: card.supportsAutoReturn ? card.autoReturnMs : null,
    duration: card.supportsDuration ? card.durationMs : null, times: card.supportsDuration,
    wide: card.wideHitboxEnabled ?? null, borrows: card.fallbackTargetState ?? null,
    sessions: card.minSessions === undefined ? null : [card.minSessions, card.maxSessions],
  })) });
  main.cleanup();
}
fs.rmSync(root, { recursive: true, force: true });

const target = path.join(__dirname, "../crates/theme/tests/override_cases.json");
fs.writeFileSync(target, `${JSON.stringify({ patches, edits, slots }, null, 1)}\n`);
console.log(`${patches.length} patches, ${edits.length} edits, ${slots.map((s) => s.cards.length)} slots -> ${target}`);
