// Records what each of the original's installers writes, for crates/agents/tests/install.rs.
// Each runs as a program in a temporary home whose agent folder exists; every file it leaves is
// kept, with the path of the original's checkout as <UPSTREAM>, the home as <HOME> and Node.js
// as <NODE>.
// Usage: node tools/record-agent-installs.cjs ../clawd-on-desk [installer ...]
"use strict";
const fs = require("fs");
const os = require("os");
const path = require("path");
const { spawnSync } = require("child_process");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const only = new Set(process.argv.slice(3));
const OUT = path.join(__dirname, "../crates/agents/tests/installs");

// Installer -> the agent folders that must exist (relative to home), and its arguments.
const INSTALLERS = {
  "antigravity-install.js": { dirs: [".gemini/antigravity-cli", ".gemini/config"] },
  "codebuddy-install.js": { dirs: [".codebuddy"] },
  "codewhale-install.js": { dirs: [".codewhale"] },
  "codex-install.js": { dirs: [".codex"] },
  "copilot-install.js": { dirs: [".copilot"] },
  "cursor-install.js": { dirs: [".cursor"] },
  "gemini-install.js": { dirs: [".gemini"] },
  "grok-install.js": { dirs: [".grok"] },
  "kimi-install.js": { dirs: [".kimi"] },
  "kiro-install.js": { dirs: [".kiro/agents"] },
  "kiro-desktop-install.js": { dirs: [".kiro"] },
  "qoder-install.js": { dirs: [".qoder"] },
  "qoderwork-install.js": { dirs: [".qoderwork"] },
  "qwen-code-install.js": { dirs: [".qwen"] },
  "qwenwork-install.js": { dirs: [".QwenWorkCN"] },
  "reasonix-install.js": { dirs: [".reasonix"] },
  "traecode-install.js": { dirs: [".trae-cn"] },
  "workbuddy-install.js": { dirs: [".workbuddy-ai"] },
  "zcode-install.js": { dirs: [".zcode"] },
  "minimax-install.js": { dirs: [".minimax"] },
  "opencode-install.js": { dirs: [".config/opencode"] },
  "pi-install.js": { dirs: [".pi/agent"] },
  "omp-install.js": { dirs: [".omp/agent"] },
};

function walk(dir, base = dir, out = {}) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(full, base, out);
    else if (entry.isFile()) out[path.relative(base, full)] = fs.readFileSync(full, "utf8");
  }
  return out;
}

fs.mkdirSync(OUT, { recursive: true });
for (const [installer, spec] of Object.entries(INSTALLERS)) {
  if (only.size && !only.has(installer)) continue;
  const home = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), "clawd-record-install-")));
  try {
    for (const dir of spec.dirs) fs.mkdirSync(path.join(home, dir), { recursive: true });
    const result = spawnSync(process.execPath, [path.join(upstream, "hooks", installer), ...(spec.args || [])], {
      env: { HOME: home, PATH: "/usr/bin:/bin", TMPDIR: home },
      encoding: "utf8",
      timeout: 20_000,
    });
    const files = {};
    for (const [file, text] of Object.entries(walk(home))) {
      if (file.startsWith(".clawd/")) continue;
      files[file] = text.split(upstream).join("<UPSTREAM>").split(home).join("<HOME>")
        .split(process.execPath).join("<NODE>");
    }
    const name = installer.replace(/-install\.js$/, "");
    fs.writeFileSync(path.join(OUT, `${name}.json`), JSON.stringify({
      upstream: `hooks/${installer}`, status: result.status, files,
    }, null, 2) + "\n");
    console.log(`${name}: exit ${result.status}, ${Object.keys(files).length} files${result.status ? " " + (result.stderr || "").split("\n")[0] : ""}`);
  } finally {
    fs.rmSync(home, { recursive: true, force: true });
  }
}
