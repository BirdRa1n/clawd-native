// Records what the original does at once when each setting changes, for the test in
// apps/desktop/src/app/settings_window.rs.
// Usage: node tools/record-setting-effects.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const folder = process.argv[2] && path.resolve(process.argv[2]);
if (!folder) throw new Error("usage: node tools/record-setting-effects.cjs <path to clawd-on-desk>");
const file = path.join(folder, "src", "settings-effect-router.js");
const createRouter = require(file);
const source = fs.readFileSync(file, "utf8");

// Every key the source looks for, so that a new one is not missed.
const keys = new Set(createRouter.MENU_AFFECTING_KEYS);
for (const [, key] of source.matchAll(/"(\w+)" in changes/g)) keys.add(key);
for (const [, key] of source.matchAll(/^ {2}"(\w+)",$/gm)) keys.add(key);
const names = [...source.matchAll(/options\.(\w+) \|\| noop/g)].map(([, name]) => name);

/** The calls that a change makes, but the ones every change makes. */
function effects(key, value) {
  const calls = [];
  const options = Object.fromEntries(names.map((name) => [name, () => { calls.push(name); }]));
  let listen;
  const router = createRouter({
    ...options,
    updateMirrors() {},
    getMiniMode: () => true,
    logWarn: (...words) => { throw new Error(words.join(" ")); },
    settingsController: {
      getSnapshot: () => ({ shortcuts: {}, [key]: value }),
      subscribe(run) { listen = run; return () => {}; },
      subscribeKey: () => () => {},
    },
  });
  router.start();
  listen({ changes: { [key]: value } });
  return [...new Set(calls)];
}

const NUMBERS = /Seconds$|Ms$|^textScale$/;
const TEXTS = /^(lang|theme|size|permissionAutomationMode|quotaRingDisplayMode|sessionHudStateLabelStyle|bubbleFollowPreference|bubbleFixedCorner|idleVisual)$/;
const OBJECTS = /^(agents|sessionAliases|petTint|petAccessory|petMouthAccessory|themeAppearance|textScaleByDisplay|quotaRing(Hidden|Shown)Providers)$/;
const values = (key) => (NUMBERS.test(key) ? [0, 30] : TEXTS.test(key) ? ["x"] : OBJECTS.test(key) ? [{}] : [false, true]);
// These need a theme, or belong to parts tested elsewhere.
const recorded = {};
for (const key of [...keys].sort()) {
  if (/^(petTint|petAccessory|petMouthAccessory|holidayAccessoryEnabled)$/.test(key)) continue;
  recorded[key] = values(key).map((value) => [value, effects(key, value)]);
}
const out = path.join(__dirname, "..", "apps", "desktop", "src", "app", "setting_effects.json");
const lines = Object.entries(recorded).map(([key, seen]) => `  ${JSON.stringify(key)}: ${JSON.stringify(seen)}`);
fs.writeFileSync(out, `{\n${lines.join(",\n")}\n}\n`);
console.log(`${lines.length} settings`);
