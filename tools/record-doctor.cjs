// Records the original's Doctor rules (src/doctor.js and src/doctor-detectors/*) that
// crates/doctor follows: the overall verdict, Codex's hooks feature and Codex's trust in our
// hooks. Usage: node tools/record-doctor.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
// The original's packages are not installed here; the rules recorded do not use this one.
const Module = require("module");
const load = Module._load;
Module._load = function (request, ...rest) {
  return request === "jsonc-parser" ? {} : load.call(this, request, ...rest);
};
const { computeOverall } = require(path.join(upstream, "src/doctor.js"));
const codex = require(path.join(upstream, "src/doctor-detectors/codex-features-check.js"));
const OUT = path.join(__dirname, "../crates/doctor/tests/cases.json");

const levels = [[], [null], ["info"], ["warning"], ["critical"], ["warning", "critical", null], ["warning", "warning", "info"]];
const overall = levels.map((list) => ({
  levels: list,
  overall: computeOverall(list.map((level) => ({ level }))),
}));

const features = [
  "", "[features]\nhooks = true\n", "[features]\nhooks = false # off\n", "[features]\nhooks = \"yes\"\n",
  "[features]\ncodex_hooks = true\n", "[features]\ncodex_hooks = true\nhooks = false\n",
  "[other]\nhooks = true\n", "# [features]\n[features] \nhooks=TRUE\n", "[features]\n# hooks = true\n",
  "[features]\nx = \"#\"\nhooks = true\n",
].map((text) => ({ text, result: codex.checkCodexHooksFeatureText(text) }));

const CMD = "'/opt/node/bin/node' '/home/u/.clawd-native/hooks/clawd-native-agent-hook.js' 'codex'";
const settings = {
  hooks: {
    SessionStart: [{ matcher: "startup|resume", hooks: [{ type: "command", command: `${CMD} 'SessionStart'`, timeout: 30 }] }],
    UserPromptSubmit: [{ hooks: [{ type: "command", command: `${CMD} 'UserPromptSubmit'`, timeout: 30 }] }],
    PreToolUse: [
      { matcher: "*", hooks: [{ type: "command", command: "theirs.sh" }] },
      { matcher: "*", hooks: [{ type: "command", command: `${CMD} 'PreToolUse'`, timeout: 30 }] },
    ],
    PermissionRequest: [{ matcher: "*", hooks: [{ type: "command", command: `${CMD} 'PermissionRequest'`, timeout: 600 }] }],
    Stop: [{ matcher: "ignored", hooks: [{ type: "command", command: `${CMD} 'Stop'`, timeout: 30, async: true, statusMessage: "ünï \"q\"" }] }],
    SessionEnd: [{ hooks: [{ type: "command", command: `${CMD} 'SessionEnd'`, timeout: 30 }] }],
  },
};
const hooksPath = "/home/u/.codex/hooks.json";
const marker = "clawd-native-agent-hook.js";
const positions = codex.findCodexHookTrustPositions(settings, marker, "darwin");
const hashes = positions.map((p) => ({
  event: p.eventName, entry: p.entryIndex, hook: p.hookIndex,
  hash: codex.computeCodexHookTrustedHash(p.eventName, p.group, p.hook, "darwin"),
}));
const trustLines = (list) => list.map((h) =>
  `[hooks.state."${hooksPath}:${h.event.replace(/([a-z0-9])([A-Z])/g, "$1_$2").toLowerCase()}:${h.entry}:${h.hook}"]\ntrusted_hash = "${h.hash}"\n`).join("\n");
const configs = {
  none: "",
  all: `[features]\nhooks = true\n\n${trustLines(hashes)}`,
  some: trustLines(hashes.slice(0, 2)),
  stale: trustLines(hashes.map((h, i) => (i === 0 ? { ...h, hash: "sha256:00" } : h))),
  quoted: trustLines(hashes).replace(/\[hooks\.state\."([^"]+)"\]/g, "[hooks.state.'$1'] # reviewed"),
};
const trust = Object.entries(configs).map(([name, text]) => ({
  name, text, result: codex.checkCodexHookTrustText(text, settings, hooksPath, { marker, platform: "darwin" }),
}));
trust.push({ name: "no_ours", text: "", settings: { hooks: {} },
  result: codex.checkCodexHookTrustText("", { hooks: {} }, hooksPath, { marker, platform: "darwin" }) });

fs.writeFileSync(OUT, JSON.stringify({ overall, features, settings, hooks_path: hooksPath, hashes, trust }, null, 2) + "\n");
console.log(JSON.stringify(trust.map((t) => [t.name, t.result.value, t.result.detail])));
