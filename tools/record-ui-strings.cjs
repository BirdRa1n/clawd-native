// Records the original's words (src/settings-i18n.js and src/i18n.js) that crates/ui names, in English and
// Brazilian Portuguese, into crates/ui/src/strings.json. A key `x` named in crates/ui/src also
// brings `xDesc` when the original has one. Run it again after naming new words.
// Usage: node tools/record-ui-strings.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");
const { execSync } = require("child_process");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
require(path.join(upstream, "src/settings-i18n.js"));
const STRINGS = globalThis.ClawdSettingsI18n.STRINGS;
// The Dashboard's words are with those of the menus.
const { i18n } = require(path.join(upstream, "src/i18n.js"));
const en = { ...i18n.en, ...STRINGS.en };
const pt = { ...i18n["pt-BR"], ...STRINGS["pt-BR"] };

const root = path.join(__dirname, "..");
const folder = path.join(root, "crates/ui/src");
const named = new Set(["settingsWindowTitle"]);
for (const file of fs.readdirSync(folder).filter((f) => f.endsWith(".rs"))) {
  const source = fs.readFileSync(path.join(folder, file), "utf8");
  for (const match of source.matchAll(/"([a-zA-Z][a-zA-Z0-9_]*)"/g)) named.add(match[1]);
}
const keys = [...named]
  .flatMap((key) => [key, `${key}Desc`])
  .filter((key) => typeof en[key] === "string")
  .sort();

const missing = keys.filter((key) => typeof pt[key] !== "string");
if (missing.length) throw new Error(`no Portuguese for ${missing.join(", ")}`);

const pick = (strings) => Object.fromEntries(keys.map((key) => [key, strings[key]]));
const commit = execSync("git rev-parse --short=8 HEAD", { cwd: upstream }).toString().trim();
const out = { upstream: commit, en: pick(en), "pt-BR": pick(pt) };
fs.writeFileSync(path.join(folder, "strings.json"), `${JSON.stringify(out, null, 2)}\n`);
console.log(`${keys.length} words`);
