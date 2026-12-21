// Records the original's permission texts and answers for crates/core/tests/permission.rs.
// Usage: node tools/record-permission.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const { formatDetail, parseMcpToolName } = require(path.join(upstream, "src/bubble-format.js"));
const utils = require(path.join(upstream, "src/server-permission-utils.js"));
// permission.js needs Electron only to open windows; its answer helpers do not.
const Module = require("module");
const load = Module._load;
Module._load = function (request, ...rest) {
  if (request === "electron") return { BrowserWindow: function () {}, globalShortcut: {}, app: { getPath: () => "/tmp" }, screen: {}, ipcMain: { on() {}, handle() {} } };
  return load.call(this, request, ...rest);
};
const permission = require(path.join(upstream, "src/permission.js")).__test;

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

// Questions: what the bubble shows, or why it hands the question back.
const q = (question, options, extra = {}) => ({ question, header: "Pick", options, ...extra });
const opt = (label, description) => (description === undefined ? { label } : { label, description });
const QUESTIONS = [
  { questions: [q("Which colour?", [opt("Red", "Warm"), opt("Blue")])] },
  { questions: [q("  Spaces around?  ", [opt("Yes")], { header: "  Head  ", multiSelect: true }), q("Second?", [])] },
  { questions: [q("Long " + "y".repeat(300), [opt("A", "d".repeat(200))], { header: "h".repeat(60) })] },
  { questions: [] },
  {},
  { questions: "nope" },
  { questions: Array.from({ length: 6 }, (_, i) => q(`Q${i}?`, [opt("A")])) },
  { questions: [null] },
  { questions: [q("   ", [opt("A")])] },
  { questions: [q("Same?", [opt("A")]), q("Same?", [opt("B")])] },
  { questions: [q("Many?", Array.from({ length: 6 }, (_, i) => opt(`O${i}`)))] },
  { questions: [q("Bad option?", ["A"])] },
  { questions: [q("Empty label?", [opt("  ")])] },
  { questions: [q("Padded label?", [opt(" A ")])] },
  { questions: [q("Long label?", [opt("L".repeat(81))])] },
  { questions: [q("Twice?", [opt("A"), opt("A")])] },
  { questions: [q("x".repeat(300) + "1", [opt("A")]), q("x".repeat(300) + "2", [opt("A")])] },
  { questions: [{ question: "No header?", options: [{ label: "A", description: 5 }] }] },
];
const questions = QUESTIONS.map((input) => {
  const prepared = utils.prepareElicitationToolInput(input);
  return {
    input,
    ok: prepared.canAnswer,
    reason: prepared.reason,
    shown: prepared.canAnswer ? prepared.displayInput.questions : null,
  };
});

// Answers by question index, and the body the original sends, or null for no answer.
const answerBody = (input, indexed) => {
  const checked = permission.validateAndRemapIndexedElicitationAnswers(input, indexed);
  if (!checked.ok) return null;
  return body({ behavior: "allow", updatedInput: permission.buildElicitationUpdatedInput(input, checked.answers) });
};
const two = { questions: [q("First?", [opt("A"), opt("B")]), q("Second?", [opt("C")], { multiSelect: true })], extra: 1 };
const preset = { answers: { old: "x" }, questions: [q("Only?", [opt("A")])], note: "kept" };
const ANSWERS = [
  [two, { 0: "A", 1: "C, mine" }],
  [two, { 0: "  A  ", 1: "C" }],
  [two, { 0: "A" }],
  [two, { 0: "A", 1: "  " }],
  [two, { 0: "A", 1: "C", 2: "D" }],
  [two, { 0: "A", 1: 5 }],
  [preset, { 0: "A" }],
];
const questionAnswers = ANSWERS.map(([input, indexed]) => ({ input, answers: indexed, body: answerBody(input, indexed) }));

// Plans: Approve sends the exact plan back; feedback is a deny that carries it.
const PLAN_FEEDBACK_MAX = 4000;
const plan = { plan: "1. Do it\n2. Test it", planFilePath: "/tmp/p.md" };
const plans = {
  input: plan,
  approve: body({ behavior: "allow", updatedInput: plan }),
  feedback: [
    ["  Use smaller steps  ", body({ behavior: "deny", message: "Use smaller steps" })],
    ["   ", null],
    ["z".repeat(PLAN_FEEDBACK_MAX), body({ behavior: "deny", message: "z".repeat(PLAN_FEEDBACK_MAX) })],
    ["z".repeat(PLAN_FEEDBACK_MAX + 1), null],
    ["🦀".repeat(2001), null],
  ].map(([text, answer]) => ({ text, body: answer })),
};

const out = { details, suggestions, answers, questions, question_answers: questionAnswers, plans, passthrough: ["TaskCreate", "TaskUpdate", "TaskGet", "TaskList", "TaskStop", "TaskOutput"] };
const target = path.resolve(__dirname, "../crates/core/tests/permission_cases.json");
fs.writeFileSync(target, JSON.stringify(out, null, 1) + "\n");
console.log(`${details.length} details, ${suggestions.length} suggestion lists, ${answers.length} answers, ${questions.length} questions, ${questionAnswers.length} question answers`);
