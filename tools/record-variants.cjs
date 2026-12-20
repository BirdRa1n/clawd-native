// Records how the original applies a theme variant to theme.json, for crates/theme/tests/variants.rs.
// Usage: node tools/record-variants.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const { resolveVariant, applyVariantPatch } = require(path.join(upstream, "src/theme-variants.js"));
console.warn = () => {};

const base = {
  name: "Base",
  states: { idle: ["idle.svg"], working: ["work.svg"] },
  workingTiers: [{ minSessions: 2, file: "busy.svg" }, { minSessions: 1, file: "work.svg" }],
  timings: { yawnDuration: 3000, minDisplay: { attention: 4000, error: 5000 } },
  hitBoxes: { default: { x: 1, y: 2, w: 3, h: 4 } },
  fileHitBoxes: { "idle.svg": { x: 0, y: 0, w: 10, h: 10 }, "work.svg": { x: 1, y: 1, w: 5, h: 5 } },
  displayHintMap: { "read.svg": "reading.svg", "edit.svg": "typing.svg" },
  transitions: { "idle.svg": { in: 100, out: 200 } },
  objectScale: { widthRatio: 1.2, heightRatio: 1.1 },
  idleAnimations: [{ file: "look.svg", duration: 2000 }],
};
const variants = {
  default: { name: "Default", timings: { yawnDuration: 2500 } },
  chill: {
    name: "Chill",
    description: "slower",
    preview: "chill.png",
    timings: { minDisplay: { attention: 9000 } },
    workingTiers: [{ minSessions: 1, file: "calm.svg" }],
    displayHintMap: { "read.svg": "calm-read.svg" },
    states: { idle: ["hacked.svg"] },
    miniMode: { supported: false },
    fileHitBoxes: { "work.svg": { x: 9, y: 9, w: 9, h: 9 }, "dir/new.svg": { x: 2, y: 2, w: 2, h: 2 }, "bad.svg": { x: 1 } },
    hitBoxes: { sleeping: { x: 5, y: 5, w: 5, h: 5 } },
    transitions: { "idle.svg": { out: 50 }, "calm.svg": { in: 10 } },
    objectScale: 2,
    idleAnimations: [],
    sleepingHitboxFiles: ["calm.svg"],
  },
  odd: { timings: "fast", hitBoxes: null, completionVisualMap: { "x.svg": "y.svg" }, wideHitboxFiles: "x.svg" },
  broken: "not an object",
};

const cases = [];
const record = (raw, requested) => {
  const { resolvedId, spec } = resolveVariant(raw, requested);
  const patched = spec ? applyVariantPatch(raw, spec, "test", resolvedId) : raw;
  cases.push({ raw, requested: requested ?? null, resolved: resolvedId, patched });
};
const withVariants = { ...base, variants };
for (const requested of [null, "default", "chill", "odd", "broken", "missing"]) record(withVariants, requested);
const noDefault = { ...base, variants: { chill: variants.chill } };
for (const requested of [null, "chill", "missing"]) record(noDefault, requested);
record(base, "chill");
record({ ...base, variants: "nope" }, "chill");

const target = path.resolve(__dirname, "../crates/theme/tests/variant_cases.json");
fs.writeFileSync(target, JSON.stringify(cases, null, 1) + "\n");
console.log(`${cases.length} variants -> ${target}`);
