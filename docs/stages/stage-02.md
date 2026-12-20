# Stage 2: core, server and Claude Code Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Status:** done, except for the owner's check in task 6, step 5. What changed from the plan is at the end.

**Goal:** the native pet changes state when a real Claude Code session works, finishes, fails or ends.

**Architecture:** `core` is a pure state machine: it takes events and the current time and returns the state to show plus when to wake it up again. `server` listens on `127.0.0.1` and turns hook requests into events. The agent hooks stay in JavaScript. The original `state.js` runs in Node as the reference: the same events must give the same states.

**Tech Stack:** Rust 1.100.1, serde 1.0.230, serde_json 1.0.157, `std::net` with a small HTTP parser or `tiny_http` (decide in task 4), Node for hooks and recordings.

**Spec:** [STATE, SRV, AG-BASE and AG-CLAUDE features](../01-features.md), [architecture](../03-architecture.md), [state mapping](../../reference/upstream-docs/guides/state-mapping.md), upstream `src/state*.js`, `src/server*.js` and `hooks/` at commit `e911c8b0`.

**Codex** is the second half of the stage. Its hooks and log reader are another 5,000 upstream lines, so they get their own plan, `stage-02b.md`, written in the last task here.

## Global Constraints

- `core` does no I/O, reads no clock and depends on no other module.
- The server listens on `127.0.0.1` only and never decides a permission. A failure never approves or denies.
- Live alongside the original: folder `~/.clawd-native/`, app and header id `clawd-native`, ports 23433 to 23437, hook file `clawd-native-hook.js`. Never read or write `~/.clawd/`.
- Tests use a temporary home. No test touches the real `~/.claude`.
- Only our own hook entries may change in the user's `settings.json`.
- Keep the AGPL notice on every file taken from upstream.
- Resource targets of stage 1 still apply: no polling timers while nothing happens.

## Review Focus

1. The same event arrives twice or late, after the session ended: no ghost session.
2. `settings.json` is invalid JSON or has comments: leave it untouched and report the reason.
3. The app is closed: the hook returns quickly and Claude Code does not notice.
4. Both the original and this app are installed: neither removes the other's hooks or answers on its port.
5. A web page posts to the server: rejected because of `Origin`, host or duplicated headers.

---

### Task 1: record the original's behaviour

**Files:** create `tools/record-states.cjs`, `crates/core/tests/traces/*.json`.

The tool loads upstream `src/state.js` the way `test/state.test.js` does (`makeCtx`, default theme), with a fake clock. It feeds a list of `{ at_ms, session, state, event, options }` and writes every state sent to the renderer as `{ at_ms, state }`. The traces hold only event names and numbers that we invent; no artwork, no user data.

- [x] **Step 1:** record these traces: `one_turn` (prompt, two tools, stop), `two_and_three_sessions`, `subagents` (start twice, stop twice), `tool_failure`, `compaction`, `notification_then_tool`, `session_end`, `stale_session` (no event for 10 minutes), `sleep_and_wake`, `do_not_disturb`.
- [x] **Step 2:** run the tool twice. Expected: identical files.
- [x] **Step 3:** compare the timings with [01-features.md](../01-features.md) and correct the document where they differ. Already known: the default theme holds notification for 5 s and sweeping for 5.5 s, while the document says 4 s and 2 s.
- [x] **Step 4:** commit `test(core): record reference state traces`.

### Task 2: priorities, minimum display and automatic return

**Files:** create `crates/core/{Cargo.toml,src/lib.rs,src/state.rs,src/display.rs}`, `crates/core/tests/display.rs`.

**Interfaces (produces):**

```rust
pub enum State { Error, Notification, Sweeping, Attention, Carrying, Juggling, Executing, Working, Thinking, Idle, Yawning, Dozing, Collapsing, Sleeping, Waking }
impl State { pub fn priority(self) -> u8; pub fn is_one_shot(self) -> bool; }
pub struct Timings { /* min_display and auto_return per state, sleep times, in ms */ }
pub struct Shown { pub state: State, pub sessions: usize, pub subagents: usize }
pub struct Display;
impl Display {
    pub fn new(timings: Timings) -> Self;
    pub fn request(&mut self, state: State, now_ms: u64) -> Option<Shown>; // what changed on screen, if anything
    pub fn next_wake(&self) -> Option<u64>;                                 // the only timer the app needs
    pub fn tick(&mut self, now_ms: u64) -> Option<Shown>;
}
```

Order of priority: error, notification, sweeping, attention, carrying and juggling (equal), executing, working, thinking, idle, sleeping. One-shot states are attention, error, sweeping, notification and carrying.

- [x] **Step 1:** write the tests: `higher_priority_interrupts`, `lower_priority_waits_for_the_minimum`, `one_shot_returns`, `no_wake_needed_when_idle`.
- [x] **Step 2:** run `cargo test -p core`. Expected: failure.
- [x] **Step 3:** implement.
- [x] **Step 4:** run `cargo test -p core`. Expected: all pass.
- [x] **Step 5:** commit `feat(core): show states by priority`.

### Task 3: sessions, subagents, cleanup and sleep

**Files:** create `crates/core/src/{sessions.rs,sleep.rs,machine.rs}`, `crates/core/tests/replay.rs`.

**Interfaces (produces):**

```rust
pub struct Event { pub session: String, pub agent: String, pub name: String, pub state: State, pub headless: bool, pub pid: Option<u32> }
pub struct Machine;
impl Machine {
    pub fn on_event(&mut self, event: Event, now_ms: u64) -> Option<Shown>;
    pub fn on_cursor(&mut self, now_ms: u64) -> Option<Shown>;
    pub fn on_process_gone(&mut self, pid: u32, now_ms: u64) -> Option<Shown>;
    pub fn set_do_not_disturb(&mut self, on: bool, now_ms: u64) -> Option<Shown>;
    pub fn next_wake(&self) -> Option<u64>;
    pub fn tick(&mut self, now_ms: u64) -> Option<Shown>;
    pub fn snapshot(&self) -> Snapshot; // versioned, immutable
}
```

Stale limits: 10 min for a session, 5 min for a working one, 30 s for a detached idle one. Headless sessions never change the pet.

- [x] **Step 1:** write `replay.rs`: each trace from task 1 goes through `Machine` and must give the same states at the same times, within 50 ms.
- [x] **Step 2:** write `late_event_after_end_is_ignored`, `duplicate_event_changes_nothing` and `headless_is_invisible`.
- [x] **Step 3:** run `cargo test -p core`. Expected: failure.
- [x] **Step 4:** implement. Where upstream's behaviour is a workaround for another agent, leave it out and list it in `docs/05-parity.md` notes for its stage.
- [x] **Step 5:** run `cargo test -p core`. Expected: all pass.
- [x] **Step 6:** commit `feat(core): track sessions and sleep`.

### Task 4: local server

**Files:** create `crates/server/{Cargo.toml,src/lib.rs,src/guard.rs,src/runtime.rs}`, `crates/server/tests/http.rs`.

**Interfaces (produces):**

```rust
pub struct Server;
impl Server {
    pub fn start(home: &Path, on_event: impl Fn(Event) + Send + 'static) -> io::Result<Self>;
    pub fn port(&self) -> u16;
} // Drop stops it and removes runtime.json only when its ownerPid is ours
```

Routes: `GET /state` answers `{"ok":true,"app":"clawd-native","port":N}`; `POST /state` takes at most 16 KiB and answers 200, 204 when the event is dropped on purpose, 400 for bad JSON and 413 when too large. Every answer carries `x-clawd-native-server: clawd-native`. `runtime.json` holds `app`, `port` and `ownerPid`, mode 0600, written to a temporary file and renamed.

- [x] **Step 1:** write the tests: `health`, `posts_an_event`, `rejects_origin`, `rejects_foreign_host`, `rejects_duplicate_host`, `too_large_is_413`, `busy_port_uses_the_next`, `keeps_another_owners_runtime_file`, `slow_client_does_not_block_others`.
- [x] **Step 2:** run `cargo test -p server`. Expected: failure.
- [x] **Step 3:** implement. Try `std::net` first; use `tiny_http` if the parser passes 150 lines. No async runtime.
- [x] **Step 4:** run `cargo test -p server`. Expected: all pass.
- [x] **Step 5:** commit `feat(server): receive agent events on localhost`.

### Task 5: Claude Code hooks

**Files:** create `hooks/` with `clawd-native-hook.js` and the helpers it requires, `crates/agents/{Cargo.toml,src/lib.rs,src/claude.rs}`, `crates/agents/tests/claude.rs`.

The hook starts from upstream `hooks/clawd-hook.js` and the helpers it needs, with the ids, folder and ports from Global Constraints. Leave out remote, WSL and quota code; they belong to stages 9 and 10. The installer is Rust and follows `hooks/install.js`.

**Interfaces (produces):**

```rust
pub enum HookStatus { Missing, Partial, Installed, Unreadable(String) }
pub fn status(claude_home: &Path) -> HookStatus;
pub fn install(claude_home: &Path, node: &Path, hook: &Path) -> io::Result<()>; // also repairs
pub fn uninstall(claude_home: &Path) -> io::Result<()>;
```

Events: SessionStart, SessionEnd, UserPromptSubmit, PreToolUse, PostToolUse, PostToolUseFailure, Stop, StopFailure, SubagentStart, SubagentStop, PreCompact, PostCompact, Notification, Elicitation and WorktreeCreate. PostToolBatch only for Claude Code 2.1.280 or later. No permission hook in this stage.

- [x] **Step 1:** write the tests with a temporary home: `install_then_uninstall_restores_the_file` (same bytes), `install_twice_changes_nothing`, `keeps_the_users_hooks`, `keeps_the_originals_hooks`, `invalid_json_is_untouched`, `repairs_a_moved_hook_path`.
- [x] **Step 2:** write `hooks/test/hook.test.js`: the hook posts the right state for each event and ends within 1 s when no server is running.
- [x] **Step 3:** run `cargo test -p agents` and `node --test hooks/test`. Expected: failure.
- [x] **Step 4:** implement.
- [x] **Step 5:** run both again. Expected: all pass.
- [x] **Step 6:** commit `feat(agents): install Claude Code hooks`.

### Task 6: connect to the pet and accept

**Files:** create `apps/desktop`; move the reusable parts out of `apps/prototype`, then delete it. Draw the missing states of the test character in `assets/test-pet/`.

- [x] **Step 1:** draw thinking, working (one, two and three or more sessions), juggling (one and two or more), attention, error, notification, sweeping, carrying, yawning, dozing and waking. Own drawings only. `svg2anim` must give no warnings.
- [x] **Step 2:** one main-thread timer follows `Machine::next_wake`. Server events reach the main thread through the main queue.
- [x] **Step 3:** add the menu item *Claude Code hooks* with install and remove. Installing is always the user's click, never automatic.
- [x] **Step 4:** measure as in stage 1: working, idle and asleep. Record in `docs/measurements.md`.
- [ ] **Step 5 (owner):** install the hooks, run a real Claude Code session and check each state; remove the hooks and compare `settings.json` with the earlier copy. *2026-12-20: the owner ran the real session and reported that everything worked. The hooks are still installed, so removing them from the real `settings.json` is not checked yet; it was checked in a temporary home.*
- [x] **Step 6:** update `CONTINUE-HERE.md`, write `docs/stages/stage-02b.md` for Codex and commit `feat(desktop): react to Claude Code`.

## Out of scope

Permissions and questions (stage 4), themes (stage 3), settings screens (stage 5), other agents (stage 7), remote and WSL (stage 9), quotas (stage 10).

## Changes from the plan

- The core's package is `clawd-core`, as `core` is Rust's own crate. Sleep lives in `display.rs`, and `turns.rs` sorts out late events.
- `WorktreeCreate` is **not** installed: that hook has to create the worktree, so listening to it breaks `claude -w` (upstream issue 127).
- PreCompact and PostCompact need Claude Code 2.1.76, and StopFailure 2.1.78. Without a known version, these and PostToolBatch are left out.
- The hook sends the process that ran it, and the app finds the agent and the terminal while the hook waits. The original runs `ps` in the hook.
- The hook is one file, copied to `~/.clawd-native/hooks/` on install, and only contacts the port in `runtime.json`.
- The end of a process is reported by the system, not polled. Deadlines are exact, so some states come up to 10 s earlier than in the original, which checks on a timer.
- Forgetting an old session does not wake a sleeping pet.
- Headless sessions (`claude -p`) are invisible while they work but celebrate at the end, as in the original, if the process lives 2 s longer.
- Left out: guessing the end of a turn from the transcript after a question (stage 4), and restoring sessions after the app restarts.
- The GPUI test screen was removed. It is at commit `d915ca6`, in `apps/prototype/src/screen.rs`.
- After `SessionEnd`, only `SessionStart` or a new prompt brings the session back. The original lets a late `Stop` or notification do it.
