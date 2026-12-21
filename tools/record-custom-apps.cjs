// Records the original's rules for registered custom applications (src/custom-applications.js),
// for crates/agents/tests/custom.rs: names, ids, which program a folder stands for, and which
// saved entries are kept. Folders are made in a temporary folder.
// Usage: node tools/record-custom-apps.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const os = require("os");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
// The name and id rules are not exported: the module is loaded with two more exports.
const Module = require("module");
const file = path.join(upstream, "src/custom-applications.js");
const loaded = new Module(file, module);
loaded.filename = file;
loaded.paths = Module._nodeModulePaths(path.dirname(file));
loaded._compile(fs.readFileSync(file, "utf8")
  + "\nmodule.exports.applicationId = applicationId; module.exports.applicationName = applicationName;\n", file);
const custom = loaded.exports;
const OUT = path.join(__dirname, "../crates/agents/tests/custom_cases.json");

const PATHS = [
  "/Applications/My Tool.app/Contents/MacOS/my-tool",
  "/usr/local/bin/super_agent",
  "/opt/x/Ünïcode Tööl",
  "/opt/x/.hidden",
  "/opt/x/---",
  "/opt/x/a-very-long-name-for-a-program-that-goes-on-and-on-forever",
];

// Folders: [name, [file, executable]...] and which one the original picks.
const TREES = {
  "Tool.app": [["Contents/MacOS/Tool", true], ["Contents/MacOS/Tool Helper", true], ["Contents/Info.plist", false]],
  "mytool": [["mytool-updater", true], ["mytool", true], ["README", false]],
  "agent": [["run", true], ["uninstall", true]],
  "only-helpers": [["crash-reporter", true], ["setup", true]],
  "nothing": [["notes.txt", false]],
  "close": [["close-cli", true], ["zz", true]],
};

const home = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-custom-"));
const trees = {};
for (const [name, files] of Object.entries(TREES)) {
  const root = path.join(home, name);
  for (const [file, exec] of files) {
    const full = path.join(root, file);
    fs.mkdirSync(path.dirname(full), { recursive: true });
    fs.writeFileSync(full, "#!/bin/sh\n");
    fs.chmodSync(full, exec ? 0o755 : 0o644);
  }
  const found = custom.identifyCustomApplication(root, { platform: "darwin" });
  trees[name] = {
    files,
    picked: found ? path.relative(root, found.executablePath) : null,
    name: found ? found.name : null,
    process_name: found ? found.processName : null,
  };
}
fs.rmSync(home, { recursive: true, force: true });

const id = (p) => custom.applicationId(p, custom.applicationName(p), "darwin");
const good = { id: id(PATHS[0]), name: "My Tool", sourcePath: "/Applications/My Tool.app", executablePath: PATHS[0], processName: "my-tool" };
const saved = [
  good,
  { ...good },
  { ...good, id: "custom-UPPER-0123456789ab" },
  { ...good, id: id(PATHS[1]), name: "" },
  { ...good, id: id(PATHS[1]), category: "work" },
  "not an object",
  ...Array.from({ length: 40 }, (_, i) => ({ ...good, id: id(`/opt/many/tool${i}`) })),
];
const out = {
  ids: PATHS.map((p) => ({ path: p, name: custom.applicationName(p), id: id(p) })),
  trees,
  saved,
  kept: custom.normalizeCustomApplications(saved),
  is_id: ["custom-a-0123456789ab", "custom-a-0123456789AB", "custom--0123456789ab", "custom-a-b-0123456789ab", "codex", "custom-a-0123456789a"]
    .map((value) => [value, custom.isCustomApplicationId(value)]),
};
fs.writeFileSync(OUT, JSON.stringify(out, null, 2) + "\n");
console.log(JSON.stringify(out.ids, null, 1), JSON.stringify(trees), out.kept.length, JSON.stringify(out.is_id));
