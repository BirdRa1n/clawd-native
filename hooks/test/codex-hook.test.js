"use strict";

// Codex's own rules, from the original's test/codex-internal-worker.test.js,
// codex-subagent-fields.test.js and codex-hook.test.js.

const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { after, test } = require("node:test");
const codex = require("../clawd-native-codex.js");

const home = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-codex-hook-"));
after(() => fs.rmSync(home, { recursive: true, force: true }));

function transcript(name, lines) {
  const file = path.join(home, name);
  fs.writeFileSync(file, lines.map((line) => JSON.stringify(line)).join("\n") + "\n");
  return file;
}

const TITLE = 'Keep the current chat title "Fix tests" if it still fits the conversation.\n'
  + "If the focus has changed, write a more useful title in the user's language, up to 24 characters.\n"
  + 'Reply only with JSON: {"title":"...","description":"a search summary, up to 100 characters"}. Do not use tools.';
const DESKTOP = { CODEX_INTERNAL_ORIGINATOR_OVERRIDE: "Codex Desktop" };

test("the memory worker is never shown", () => {
  const memories = path.join(home, ".codex", "memories");
  fs.mkdirSync(memories, { recursive: true });
  assert.equal(codex.isMemoryWorker({ cwd: memories }, {}, home), true);
  assert.equal(codex.isMemoryWorker({ cwd: memories, transcript_path: "" }, {}, home), true);
  if (process.platform === "win32") {
    for (const same of [memories.toUpperCase(), memories.replaceAll("\\", "/"), `\\\\?\\${memories}`]) {
      assert.equal(codex.isMemoryWorker({ cwd: same }, {}, home), true, same);
    }
  }
  // With a log it is a real session.
  assert.equal(codex.isMemoryWorker({ cwd: memories, transcript_path: "/x.jsonl" }, {}, home), false);
  assert.equal(codex.isMemoryWorker({ cwd: "/work/project" }, {}, home), false);
  assert.equal(codex.isMemoryWorker({ cwd: `${memories}/../../x` }, {}, home), false);
  assert.equal(codex.isMemoryWorker({ cwd: "/elsewhere/memories" }, { CODEX_HOME: "/elsewhere" }, home), true);
  assert.equal(codex.shape({}, "Stop", { cwd: memories }, {}, home), null);
});

test("Codex Desktop's threads without a log are ephemeral, the CLI's never", () => {
  assert.equal(codex.isEphemeral({ transcript_path: "" }, DESKTOP), true);
  assert.equal(codex.isEphemeral({}, {}), false);
  assert.equal(codex.isEphemeral({ transcript_path: "/x.jsonl" }, DESKTOP), false);
  assert.equal(codex.isEphemeral({ source: "exec" }, DESKTOP), false);
  assert.equal(codex.isEphemeral({ originator: "codex-tui" }, DESKTOP), false);
  assert.equal(codex.isEphemeral({}, { CODEX_INTERNAL_ORIGINATOR_OVERRIDE: "codex_cli_rs" }), false);
  assert.equal(codex.shape({}, "SessionStart", {}, DESKTOP, home), null);
});

test("only the exact helper prompts mark a helper thread", () => {
  assert.equal(codex.isTitleRefresh(TITLE), true);
  assert.equal(codex.isTitleRefresh(TITLE.replace('"Fix tests"', "Fix tests")), false);
  assert.equal(codex.isTitleRefresh("Keep the current chat title please"), false);
  assert.equal(codex.isSuggestionPrompt("  # Overview\n\nGenerate 0 to 3 hyperpersonalized suggestions for what this user can do with Codex now"), true);
  assert.equal(codex.isSuggestionPrompt("Generate suggestions"), false);
  const marked = codex.shape({}, "UserPromptSubmit", { prompt: TITLE }, DESKTOP, home);
  assert.equal(marked.internal_thread, true);
  // A side chat with the same fields stays visible.
  assert.equal(codex.shape({}, "UserPromptSubmit", { prompt: "hello" }, DESKTOP, home).internal_thread, undefined);
  // The CLI is never a helper.
  assert.equal(codex.shape({}, "UserPromptSubmit", { prompt: TITLE, transcript_path: "/x" }, {}, home).internal_thread, undefined);
});

test("subagents from the hook's fields or the log's first record", () => {
  assert.equal(codex.isSubagent({ codex_session_role: "worker" }), true);
  assert.equal(codex.isSubagent({ codex_session_role: "main" }), false);
  assert.equal(codex.isSubagent({ source: { subagent: { parent: "x" } } }), true);
  assert.equal(codex.isSubagent({ source: { subagent: null } }), false);
  const child = transcript("child.jsonl", [{ type: "session_meta", payload: { parent_thread_id: "p" } }]);
  const root = transcript("root.jsonl", [{ type: "session_meta", payload: { source: "cli" } }]);
  assert.equal(codex.isSubagent({ transcript_path: child }), true);
  assert.equal(codex.isSubagent({ transcript_path: root }), false);
  assert.equal(codex.isSubagent({ transcript_path: path.join(home, "missing") }), false);
});

test("a stop knows whether the turn ended with an answer, never what it said", () => {
  const answered = transcript("answered.jsonl", [
    { type: "event_msg", payload: { type: "task_started" } },
    { type: "response_item", payload: { type: "function_call", name: "shell" } },
    { type: "response_item", payload: { type: "message", role: "assistant", content: [{ type: "output_text", text: "Done." }] } },
  ]);
  const silent = transcript("silent.jsonl", [
    { type: "response_item", payload: { type: "message", role: "assistant", content: [{ type: "output_text", text: "Old." }] } },
    { type: "event_msg", payload: { type: "user_message", message: "next" } },
    { type: "response_item", payload: { type: "reasoning", summary: [] } },
  ]);
  assert.equal(codex.hasAnswer({ transcript_path: answered }), true);
  assert.equal(codex.hasAnswer({ transcript_path: silent }), false, "an answer of an earlier turn");
  assert.equal(codex.hasAnswer({ last_assistant_message: "ok" }), true);
  assert.equal(codex.hasAnswer({ last_assistant_message: "  " }), false);
  const body = codex.shape({}, "Stop", { transcript_path: answered, stop_hook_active: true }, {}, home);
  assert.deepEqual(body, { temporary_chat: false, stop_hook_active: true, final_text: true });
  assert.ok(!JSON.stringify(body).includes("Done"));
});
