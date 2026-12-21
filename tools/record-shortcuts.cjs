// Records the original's shortcut rules (src/shortcut-actions.js) on macOS, for
// crates/core/tests/shortcuts.rs: the defaults, how a written combination is read, and how
// saved shortcuts are cleaned up.
// Usage: node tools/record-shortcuts.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const actions = require(path.join(upstream, "src/shortcut-actions.js"));
const mac = { isMac: true, platform: "darwin" };

const WRITTEN = [
  "CommandOrControl+Shift+Alt+C", "cmd+shift+y", "Ctrl+Shift+N", "Control+Shift+N",
  "Option+Shift+F5", "Shift+Alt+CmdOrCtrl+Space", "Cmd+Return", "Cmd+esc", "Alt+ArrowUp",
  "Cmd+PageDown", "Cmd+Del", "Cmd+F24", "Cmd+F25", "Cmd+f1", "Cmd+Shift", "C", "Cmd+C+D",
  "Cmd+Cmd+C", "Cmd+Command+C", "", "+", "Cmd++", "Cmd+é", "Cmd + Shift + k", "Shift+Tab",
  "Control+Alt+Insert", "Cmd+Home", "Cmd+Backspace", "Cmd+0", "cmd+shift+alt+control+z",
  "Cmd+Q", "ctrl+c", "Control+C", "Control+W", "Cmd+Shift+Q", "Alt+F4", "Cmd+R",
];

const SAVED = {
  "missing": undefined,
  "empty object": {},
  "not an object": "x",
  "unbound": { togglePet: "", permissionAllow: null },
  "rewritten": { togglePet: "cmd+alt+p", permissionDeny: "Shift+Cmd+D" },
  "unreadable falls back": { togglePet: "nonsense", permissionAllow: 42 },
  "dangerous falls back": { togglePet: "Cmd+Q", permissionAllow: "Ctrl+C", permissionDeny: "Control+W" },
  "same as another": { togglePet: "Cmd+Shift+Y" },
  "both take one": { permissionAllow: "Cmd+Shift+K", permissionDeny: "Cmd+Shift+K" },
  "taking a default": { quickSelectSession: "Cmd+Shift+N" },
  "control is its own key": { permissionAllow: "Control+Shift+Y" },
  "swap": { permissionAllow: "Cmd+Shift+N", permissionDeny: "Cmd+Shift+Y" },
  "quick select": { quickSelectSession: "Cmd+Shift+Alt+S" },
};

const parse = (written) => {
  const parsed = actions.parseAccelerator(written);
  return parsed ? parsed.accelerator : null;
};

const out = {
  upstream: "src/shortcut-actions.js",
  defaults: actions.getDefaultShortcuts(),
  persistent: actions.SHORTCUT_ACTION_IDS.filter((id) => actions.SHORTCUT_ACTIONS[id].persistent),
  parsed: WRITTEN.map((written) => ({
    written,
    accelerator: parse(written),
    dangerous: parse(written) ? actions.isDangerousAccelerator(parse(written), mac) : false,
  })),
  normalized: Object.entries(SAVED).map(([name, saved]) => ({
    name,
    saved: saved === undefined ? null : saved,
    shortcuts: actions.normalizeShortcuts(saved, undefined, mac),
  })),
};

const target = path.join(__dirname, "../crates/core/tests/shortcuts_cases.json");
fs.writeFileSync(target, JSON.stringify(out, null, 2) + "\n");
console.log(`${out.parsed.length} written, ${out.normalized.length} saved -> ${target}`);
