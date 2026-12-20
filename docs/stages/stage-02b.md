# Stage 2b: Codex Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Status:** on hold since 2026-12-20, because the owner does not have Codex to test it. Still a draft: review it with the owner before task 1.

**Goal:** the pet follows Codex sessions next to Claude Code ones.

**Architecture:** Codex has official hooks, so they are the main source, as in the original. A small reader of `~/.codex/sessions` covers what the hooks do not report. Both feed the same `Machine` through events with the agent `codex`.

**Tech Stack:** as in stage 2. File changes come from the system (FSEvents), not from a timer. The original reads the folder every 1.5 s.

**Spec:** [AG-CODEX features](../01-features.md), [state mapping](../../reference/upstream-docs/guides/state-mapping.md), upstream `agents/codex*.js`, `hooks/codex-*.js`, `src/server-codex-official-turns.js` and `src/codex-turn-fence.js` at commit `e911c8b0`.

## Global Constraints

- Everything in [stage 2](stage-02.md), with `~/.codex` and `CODEX_HOME` in place of `~/.claude`.
- Only our own entries may change in `hooks.json`. In `config.toml`, only the `hooks` feature flag, and only when the user installs.
- No permission hook: `PermissionRequest` belongs to stage 4. Do not register it.
- No content leaves the files: ids, states and counts only.
- Profiles, quotas, desktop thread titles, archives, queue and auto-start belong to later stages.

## Review Focus

1. A turn is reported by the hook and by the log: celebrated once.
2. Codex's own helper threads (title, memory, ambient suggestions) and temporary chats: no session, no celebration.
3. The app starts when the folder already has thousands of old logs: nothing old is replayed, and start-up stays fast.
4. A log line is half written, larger than 64 KB or not JSON: skipped, and reading goes on.
5. `config.toml` has `hooks = false` set by the user: ask, do not flip it silently.

---

### Task 1: record the original's behaviour

**Files:** change `tools/record-states.cjs`; create `crates/core/tests/traces/codex_*.json`.

- [ ] **Step 1:** record `codex_turn` (prompt, tool, stop), `codex_turn_without_tools` (stop with and without an answer), `codex_interrupt`, `codex_compaction`, `codex_subagent`, `codex_and_claude`. Feed `resolveCodexOfficialHookState` first, as `src/server-route-state.js` does.
- [ ] **Step 2:** run it twice. Expected: identical files, and no change in the Claude Code ones.
- [ ] **Step 3:** commit `test(core): record Codex traces`.

### Task 2: turns in the core

**Files:** create `crates/core/src/codex.rs`; change `crates/core/src/{machine,event}.rs`, `crates/core/tests/{replay,sessions}.rs`.

Rules, from `src/server-codex-official-turns.js`: a `Stop` is *attention* if the turn used a tool or has an answer, otherwise *idle*; `Stop` with `stop_hook_active` is dropped; `Interrupt` ends the turn without celebrating; a subagent's session never celebrates. Remember at most 200 turns.

- [ ] **Step 1:** add the tests `codex_stop_without_work_is_quiet`, `codex_turn_is_celebrated_once`, `codex_interrupt_is_quiet`. Run `cargo test -p clawd-core`. Expected: failure.
- [ ] **Step 2:** implement, with the turn id in the existing `Event::prompt`.
- [ ] **Step 3:** run again. Expected: all traces match. Commit `feat(core): follow Codex turns`.

### Task 3: hook and installer

**Files:** create `hooks/clawd-native-codex-hook.js`, `hooks/test/codex-hook.test.js`, `crates/agents/src/codex.rs`, `crates/agents/tests/codex.rs`; move what both installers share out of `claude.rs`; accept `codex` in `crates/server/src/report.rs`; know the process `codex` in `crates/platform/src/process.rs`.

**Interfaces (produces):** the same functions as `agents::claude`, in `agents::codex`.

Events: SessionStart, UserPromptSubmit, PreToolUse, PostToolUse, PreCompact, PostCompact, Stop, Interrupt and SessionEnd, with the event name in `hook_event_name`. Time limits: 3 s for SessionEnd and Interrupt, 30 s for the rest. Codex waits for its hooks, so ours must end in 100 ms when the app does not answer.

- [ ] **Step 1:** write the same installer tests as for Claude Code, plus `keeps_comments_in_config_toml` and `asks_before_enabling_a_disabled_feature`.
- [ ] **Step 2:** write the hook tests: state per event, `skips_internal_threads`, `ends_quickly_without_the_app`.
- [ ] **Step 3:** run `cargo test -p agents` and `node --test hooks/test/*.test.js`. Expected: failure. Implement, run again, commit `feat(agents): install Codex hooks`.

### Task 4: log reader

**Files:** create `crates/agents/src/codex_log.rs`, `crates/agents/tests/codex_log.rs`, `crates/platform/src/macos/folder.rs`.

**Interfaces (produces):** a pure `LogReader` that takes the bytes added to a file and returns events, and `FolderMonitor::new(mtm, path, on_change)`.

Map from `agents/codex.js` (`logEventMap`). Start at the end of files older than the app. Keep at most 50 open files and 64 KB of an unfinished line.

- [ ] **Step 1:** write tests with invented lines: `one_turn`, `half_a_line_waits`, `skips_bad_and_huge_lines`, `ignores_old_files`, `drops_what_the_hook_already_said`.
- [ ] **Step 2:** run. Expected: failure. Implement, run again, commit `feat(agents): read Codex logs`.

### Task 5: connect and accept

- [ ] **Step 1:** add Codex to the menu with install, repair and remove.
- [ ] **Step 2:** measure with a log that grows 10 times per second, and idle. Record in `docs/measurements.md`. Expected: 0% while idle.
- [ ] **Step 3 (owner):** run a real Codex session with one tool, one interruption and one subagent.
- [ ] **Step 4:** update `CONTINUE-HERE.md` and commit `feat(desktop): react to Codex`.
