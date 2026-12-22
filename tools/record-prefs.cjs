// Records the original's preference rules (src/prefs.js), for crates/settings/tests/prefs.rs:
// the schema and its defaults, which values each plain key accepts, what the normalizers of
// the keys this version uses return, and the rules between keys.
// Usage: node tools/record-prefs.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const prefs = require(path.join(upstream, "src/prefs.js"));
const { SCHEMA } = prefs;

// Object and array keys whose normalizer this version follows; the rest are kept as they are.
const NORMALIZED = [
  "shortcuts", "petTint", "themeAppearance", "themeVariant", "themeOverrides", "textScaleByDisplay",
  "settingsWindowBounds", "dashboardWindowBounds",
];

const PROBES = [
  true, false, 0, 1, -1, 0.5, 1.5, 2, 5, 6, 9, 59, 120, 121, 199, 200, 250, 2000, 2001, 3600, 3601,
  4999, 5000, 29_999, 30_000, 59_999, 60_000, 60_001, 299_999, 300_000, 300_001, 600_000,
  1_200_000, 86_400_000, 86_400_001, 1e20, "", "x", "P:9", "P:12.5", "P:", "S", "M", "L", "XL",
  "left", "right", "top-left", "bottom-right", "auto", "classic", "text", "dot-text", "used",
  "remaining", "off", "auto-tools", "unattended", "low", "medium", "high", "en", "pt-BR", "fr",
  "zh-TW", null, [], {}, [1], { a: 1 },
];

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

const schema = Object.entries(SCHEMA).map(([key, field]) => ({
  key,
  type: field.type,
  default: prefs.getDefaults()[key],
  enum: field.enum || null,
  ephemeral: !!field.ephemeral,
  normalized: typeof field.normalize === "function",
}));

const accepts = {};
for (const [key, field] of Object.entries(SCHEMA)) {
  if (field.type === "object" || field.type === "array") continue;
  accepts[key] = PROBES.filter((value) => same(prefs.validate({ [key]: value })[key], value)
    && !same(prefs.getDefaults()[key], value) || (same(prefs.getDefaults()[key], value)
    && same(prefs.validate({ [key]: value })[key], value)));
}

const OBJECT_INPUTS = {
  petTint: ["gold", "none", "bogus", { clawd: "gold", pebble: "none", "bad id!": "gold", x: "bogus" }, [], null, 3],
  themeAppearance: [{ clawd: "dark", pebble: "light", x: "dim", "": "dark", ".x": "dark" }, "dark", []],
  themeVariant: [{ clawd: "chill", x: "", y: 3 }, [], "a"],
  themeOverrides: [
    { clawd: {
      error: { disabled: true }, attention: { disabled: false }, sweeping: { disabled: true, file: "a.svg" },
      states: { sweeping: { file: "b.svg", junk: 1 }, "": { file: "c.svg" }, carrying: "x", thinking: { transition: { in: 1, out: "2" }, durationMs: 5 } },
      tiers: { workingTiers: { "a.svg": { file: "b.svg", disabled: true }, "c.svg": {} }, jugglingTiers: [], other: { "a.svg": { file: "b.svg" } } },
      timings: { autoReturn: { error: 500, attention: "x" }, minDisplay: { error: 1 } },
      idleAnimations: { "a.svg": { durationMs: 900, transition: {} } },
      reactions: { drag: { file: "a.svg", durationMs: 900 }, double: { durationMs: 900 }, other: { file: "a.svg" } },
      hitbox: { wide: { "a.svg": true, "b.svg": 1, "c.svg": false }, tall: { "a.svg": true } },
      sounds: { complete: { file: "../x/complete.mp3", originalName: "C:\\music\\Ding.mp3" }, "bad name": { file: "a.mp3" },
        confirm: { file: ".." }, long: { file: "a.mp3", originalName: "n".repeat(300) }, plain: { file: "a.mp3", originalName: "" } },
    }, empty: {}, list: [], drag: { reactions: { drag: { durationMs: 900 } } } },
    [], "x", null, {},
  ],
  textScaleByDisplay: [{ "1": 1.2, "2": 0.5, "3": 1.6, " ": 1, "4": "1" }, [], 2,
    Object.fromEntries(Array.from({ length: 20 }, (_, i) => [String(i), 1]))],
  settingsWindowBounds: [{ x: 10.4, y: -20.6, width: 800, height: 600 }, { x: 1, y: 1, width: 0, height: 5 },
    { x: 1, y: 1, width: 5 }, null, [], { x: "1", y: 1, width: 5, height: 5 }],
  dashboardWindowBounds: [{ x: 0, y: 0, width: 1.6, height: 2.4 }, {}],
  shortcuts: [{ togglePet: "cmd+alt+p" }, "x", null],
};
const normalized = [];
for (const key of NORMALIZED) {
  for (const input of OBJECT_INPUTS[key] || []) {
    normalized.push({ key, input, output: prefs.validate({ [key]: input })[key] });
  }
}

const RULES = {
  "unattended is not kept": { permissionAutomationMode: "unattended" },
  "working never outlasts the session": { sessionStaleMs: 120_000, workingStaleMs: 600_000 },
  "a session that never goes stale": { sessionStaleMs: 0, workingStaleMs: 600_000 },
  "free roam wins over idle activities": { freeRoam: true, idleActivities: true },
  "idle activities alone": { idleActivities: true },
  "ephemeral is dropped": { autoApproveAllPermissions: true },
  "not an object": "settings",
};
const rules = Object.entries(RULES).map(([name, input]) => {
  const out = prefs.validate(input);
  const changed = {};
  for (const key of Object.keys(out)) {
    if (!same(out[key], prefs.getDefaults()[key])) changed[key] = out[key];
  }
  return { name, input, changed };
});

const out = { upstream: "src/prefs.js", version: prefs.CURRENT_VERSION ?? SCHEMA.version.default, schema, probes: PROBES, accepts, normalized, rules };
// The schema itself, which the crate reads: names, types, defaults and choices.
const schemaFile = path.join(__dirname, "../crates/settings/src/schema.json");
const table = schema.map(({ key, type, enum: choices, ephemeral }) => ({
  key, type, default: prefs.getDefaults()[key], choices, ephemeral,
}));
fs.writeFileSync(schemaFile, JSON.stringify({ upstream: "src/prefs.js", fields: table }, null, 2) + "\n");

const target = path.join(__dirname, "../crates/settings/tests/prefs_cases.json");
fs.writeFileSync(target, JSON.stringify(out, null, 2) + "\n");
console.log(`${schema.length} keys, ${normalized.length} normalized, ${rules.length} rules -> ${target}`);
