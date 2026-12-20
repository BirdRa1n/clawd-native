// Records the original's permission texts and answers for crates/core/tests/permission.rs.
// Usage: node tools/record-permission.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const { formatDetail, parseMcpToolName } = require(path.join(upstream, "src/bubble-format.js"));
const utils = require(path.join(upstream, "src/server-permission-utils.js"));

const long = "x".repeat(300);
const DETAILS = [
  ["Bash", { command: "rm -rf build && make", description: "Rebuild from scratch" }],
  ["Bash", { command: "ls -la" }],
  ["Bash", { command: `echo ${long}` }],
  ["Bash", { command: "   ", description: "   " }],
  ["Edit", { file_path: "/tmp/a.rs", old_string: "a", new_string: "b" }],
  ["Write", { file_path: "/tmp/notes.md", content: "hello" }],
  ["Read", { file_path: "/etc/hosts" }],
  ["Glob", { pattern: "**/*.rs" }],
  ["Grep", { pattern: "fn main", path: "src" }],
  ["WebFetch", { url: "https://example.com", prompt: "Summarise" }],
  ["mcp__github__list_issues", { repo: "a/b", state: "open" }],
  ["mcp__github__create_issue", { count: 3, nested: { b: 1, a: [1, 2] } }],
  ["ExitPlanMode", { plan: "  1. Do it\n2. Test it  " }],
  ["Unknown", {}],
  ["Unknown", { n: 5, flag: true }],
  ["Unknown", { text: "ação 🦀 rápida" }],
  ["bash", { command: "lower case name" }],
  ["shell", { cmd: "via cmd field" }],
  ["Read", { path: "/via/path" }],
  ["Bash", { command: 42 }],
];

const details = DETAILS.map(([tool, input]) => ({
  tool,
  input,
  summary: formatDetail(tool, input),
  detail: utils.preparePermissionDetail(tool, input).detailText,
  mcp: parseMcpToolName(tool),
}));

const SUGGESTIONS = [
  [],
  [{ type: "addRules", destination: "localSettings", behavior: "allow", rules: [{ toolName: "Bash", ruleContent: "npm test:*" }] }],
  [
    { type: "setMode", mode: "acceptEdits", destination: "session" },
    { type: "addRules", toolName: "Bash", ruleContent: "ls:*" },
    { type: "addRules", rules: [{ toolName: "Read", ruleContent: "/tmp/**" }] },
  ],
  ["bad", null, { type: "other", x: 1 }],
];
const suggestions = SUGGESTIONS.map((raw) => ({ raw, normalized: utils.normalizePermissionSuggestions(raw) }));

// The answer body, as `sendPermissionResponse` writes it.
const body = (decision) => JSON.stringify({ hookSpecificOutput: { hookEventName: "PermissionRequest", decision } });
const answers = [
  { choice: "allow", body: body({ behavior: "allow" }) },
  { choice: "deny", body: body({ behavior: "deny" }) },
  {
    choice: "suggestion",
    suggestion: { type: "addRules", toolName: "Bash", ruleContent: "ls:*" },
    body: body({
      behavior: "allow",
      updatedPermissions: [{ type: "addRules", destination: "localSettings", behavior: "allow", rules: [{ toolName: "Bash", ruleContent: "ls:*" }] }],
    }),
  },
  {
    choice: "suggestion",
    suggestion: { type: "setMode", mode: "acceptEdits" },
    body: body({ behavior: "allow", updatedPermissions: [{ type: "setMode", mode: "acceptEdits", destination: "localSettings" }] }),
  },
];

const out = { details, suggestions, answers, passthrough: ["TaskCreate", "TaskUpdate", "TaskGet", "TaskList", "TaskStop", "TaskOutput"] };
const target = path.resolve(__dirname, "../crates/core/tests/permission_cases.json");
fs.writeFileSync(target, JSON.stringify(out, null, 1) + "\n");
console.log(`${details.length} details, ${suggestions.length} suggestion lists, ${answers.length} answers`);
