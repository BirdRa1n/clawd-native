# Stage 7: remaining agents and Doctor Implementation Plan

> **For agentic workers:** work task by task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Status:** started on 2026-12-21 on branch `stage-07`, from the tip of `stage-05`, in its own session ([finishing plan](../finish-plan.md), wave B1). Includes the old [stage 2b](stage-02b.md) (Codex), which comes first. The owner has none of these tools, so every agent is **not tested in the real tool** unless a note says otherwise.

**Goal:** the pet follows the other 28 agents of the original next to Claude Code; each one can be installed, repaired and removed from the app without touching anything that is not ours; custom applications report over HTTP; Doctor tells what is wrong and how to repair it.

**Architecture:**

- **One table of agents, data only.** `agents::registry` holds the original's 29 agents (`agents/*.js`): id, name, process names, event → state map, capabilities and where their configuration lives. A recorder dumps the original's registry and a test compares the two, so a missing or changed agent fails.
- **One hook script for every command-hook agent.** `hooks/clawd-native-agent-hook.js <agent> <event>` reads the agent's stdin, maps the event with the agent's table and posts the same body as `clawd-native-hook.js`. Per-agent quirks (session id prefixes, fields, what to print for gating events, which events are dropped) are rows of a table, not code paths. It is checked against recordings of the **original's hook scripts**, run as programs against a fake server in a temporary home.
- **Installers by format, not by agent.** Most agents keep Claude Code's `{"hooks": {Event: [{matcher, hooks: [...]}]}}` shape in their own file; the rest use a flat `hooks.json`, a TOML file or a plugin file. Each format is written once (`agents::format::*`) and an agent is a row: file, format, events, timeouts. The rules of stage 2 hold for all: only our entries change, a backup on the first install, the original file comes back when nothing else changed, an unreadable file is left alone.
- **The core stays generic.** Other agents' events go through the same `Machine`; only Codex has turn rules of its own (`core::codex`). The server accepts an event from a registered agent or a registered custom application, and drops others, as the original's `server-agent-id.js` does.
- **Doctor is a crate of checks.** `doctor` runs pure checks over what the app and the files report (integrations, local server, settings file, theme, Codex features, permission policy, hook activity) and builds the original's report text. The window shows its result as a list with *Repair* buttons; the checks never change anything on their own.

**Spec:** AG-CODEX, AG-OTHER, AG-BASE and DOC in the [parity matrix](../05-parity.md); upstream `agents/`, `hooks/*-hook.js`, `hooks/*-install.js`, `src/server-agent-id.js`, `src/custom-applications.js`, `src/doctor*.js`, all at commit `e911c8b0`.

## Global Constraints

- Tests use a temporary home. Never the real `~/.claude`, `~/.codex`, `~/.clawd` or any agent's folder; nothing is installed in the owner's account.
- A failure, a timeout or a doubt in a permission hook never becomes an allow or a deny: the hook prints the agent's own *no decision* answer and the agent asks in its terminal.
- Hooks send ids, states and counts; never what was written.
- New code in its own modules. `apps/desktop/src/app.rs` changes stay small.
- Strings in English and pt-BR.

## Review Focus

1. An agent's file has entries of the user next to ours: install, repair and remove change only ours (every format).
2. The agent's file is not valid (JSON, JSONC or TOML): left alone, reported as unreadable.
3. A Codex turn reported by the hook and by the log is celebrated once; Codex's own helper threads never show.
4. A permission request when the app is closed or slow: the agent asks in its terminal.
5. An event with an unknown `agent_id` or an unregistered `custom-…` id is dropped.

---

### Task 1: the agents table

**Files:** create `tools/record-agents.cjs`, `crates/agents/tests/traces/registry.json`, `crates/agents/src/registry.rs`, `crates/agents/tests/registry.rs`.

- [x] **Step 1:** the recorder loads the original's `agents/registry.js` and writes every agent's id, name, macOS process names, event source, event map, log event map and capabilities. The test compares the Rust table with it. Fails to build.
- [x] **Step 2:** implement; passes.

### Task 2: the shared hook, checked against the original's hooks

**Files:** create `tools/record-agent-hooks.cjs`, `hooks/test/traces/*.json`, `hooks/clawd-native-agent-hook.js`, `hooks/test/agent-hook.test.js`.

- [x] **Step 1:** the recorder starts a fake server, writes the original's `~/.clawd/runtime.json` in a temporary home, runs each original hook script with invented stdin for every event it knows, and records the body it posts (or that it posts nothing) and what it prints. The node test replays each case through our script, which posts to a fake server of ours, and compares event, state, session, agent, tool and folder. Fails.
- [x] **Step 2:** implement; passes.

### Task 3: other agents reach the pet

**Files:** change `crates/server/src/report.rs`, `crates/core/src/event.rs`, `crates/platform/src/process.rs`; create `crates/server/tests/agents.rs`.

- [x] **Step 1:** tests: an event of each registered agent is accepted with its own agent id; an unknown id, and a `custom-…` id that is not registered, are dropped; the original's `server-agent-id` cases. Fail.
- [x] **Step 2:** implement; passes.

### Task 4: Codex turns in the core (stage 2b, task 2)

**Files:** extend `tools/record-states.cjs`; create `crates/core/src/codex.rs`, Codex traces in `crates/core/tests/traces/`.

- [x] **Step 1:** record the original's state machine for Codex: a turn with a tool, a turn with an answer only, a quiet stop, an interruption, a compaction, a subagent, Codex next to Claude Code. Replay. Fails.
- [x] **Step 2:** implement the `codex-turn-end` rule; passes.

### Task 5: Codex hooks and installer, with approvals (stage 2b, task 3)

**Files:** create `crates/agents/src/codex.rs`, `crates/agents/tests/codex.rs`; Codex rows of the shared hook.

- [x] **Step 1:** installer tests from `test/codex-install.test.js`: `~/.codex/hooks.json` gets only our entries, `CODEX_HOME` is honoured, `config.toml` keeps its comments and gets `[features] codex_hooks = true` only on install, a feature the user turned off is reported and not flipped, remove gives the files back. Hook tests: `PermissionRequest` asks the app and prints Codex's decision; with the app closed or slow, Codex's *no decision* answer. Fail.
- [x] **Step 2:** implement; passes.

### Task 6: Codex log reader (stage 2b, task 4)

**Files:** create `crates/agents/src/codex_log.rs`, `crates/agents/tests/codex_log.rs`, `tools/record-codex-log.cjs`.

> Done without FSEvents: the reader looks every 1.5 s, as the original does (`logConfig.pollIntervalMs`), so `platform/src/macos/folder.rs` was not needed.

- [x] **Step 1:** tests from `test/codex-log-monitor.test.js` with invented lines: a turn, half a line waits, bad and huge lines are skipped, old files are read from their end, what the hook already said is not repeated, helper threads are ignored. Fail.
- [x] **Step 2:** implement; passes.

### Task 7: installers by format, and the agents in the plan's groups

**Files:** create `crates/agents/src/install.rs`, `crates/agents/src/toml_hooks.rs`, `crates/agents/src/file.rs`, `crates/agents/src/plugins.rs`, `crates/agents/tests/install.rs`, `crates/agents/tests/plugins.rs`; `hooks/clawd-native-pi.js`, `hooks/clawd-native-opencode.mjs`, `hooks/test/agent-plugins.test.js`, `tools/record-agent-plugins.cjs`.

Groups, from the plan: OpenCode family; Kiro; Qwen and Qoder; Pi and OMP; Copilot, Cursor, Gemini and Antigravity; the rest. For each format, the stage 2 installer tests (fresh file, file with the user's entries, repair, remove gives the file back, unreadable file left alone, link kept) and, for each agent, its file, events and timeouts as the original's installer writes them (recorded by running the original's installer in a temporary home).

- [x] **Step 1:** `tools/record-agent-installs.cjs` runs each original installer against a temporary home and records the file it writes. Tests compare our entries with the original's (paths of the script aside). Fail.
- [x] **Step 2:** implement format by format; passes.

### Task 8: custom applications

**Files:** create `crates/agents/src/custom.rs`, `crates/agents/tests/custom.rs`.

- [x] **Step 1:** tests from `test/custom-applications.test.js`: id from the path, name from the file, `.app` bundles, at most 32, only executables. Fail.
- [x] **Step 2:** implement; the server accepts their events.

### Task 9: Doctor

**Files:** create `crates/doctor/`.

- [x] **Step 1:** tests from `test/doctor*.test.js` that apply: each check's result for invented inputs, the report text, and that a check never writes. Fail.
- [x] **Step 2:** implement; passes.

### Task 10: the screens and the menu

**Files:** create `crates/ui/src/agents.rs`, `apps/desktop/src/tools.rs`, `apps/desktop/src/app/tools_menu.rs`; one line in the agents tab; `agents` out of `not_shown()`.

> The app's module is `tools`, not `agents`: a module of that name would hide the `agents` crate. The AI Coding Tools tab already was in `TABS` (Claude Code's section), so its cards are added by one line there instead. The Settings window is not drawn on this branch: the rows are described, and the menu offers the same actions.

- [x] **Step 1:** the AI Coding Tools tab gets a section per agent (enabled, permission bubbles, notifications, install, repair, remove) and a Doctor tab; `crates/ui/tests/screens.rs` still passes with the moved keys.
- [x] **Step 2:** the menu offers install, repair and remove for every agent; the app follows the Codex log folder.

### Task 11: acceptance

- [x] **Step 1:** workspace tests, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `node --test hooks/test/*.test.js`.
- [x] **Step 2:** measure with the app running, idle and with a Codex log growing 10 times a second; record in `docs/measurements.md`.
- [ ] **Step 3 (owner):** run the agents they have.

---

## Notes

**Done on branch `stage-07`.** Every agent below is **not tested in the real tool**: the owner has none of them, Codex included. What is checked is that each piece does what the original's code does, by recordings of that code run in temporary folders.

### What the pet follows, and how

| Agents | How | Install from the menu |
|---|---|---|
| Codex | hooks (`~/.codex/hooks.json`, `[features] hooks = true`) and its session logs | yes |
| CodeBuddy, Copilot CLI, Cursor Agent, Gemini CLI, Grok Build, Kimi Code, Kiro CLI, Kiro IDE, Qoder, QoderWork, Qwen Code, QwenWork, Reasonix, TraeCode, WorkBuddy, ZCode, CodeWhale | the shared hook | yes |
| Pi, Oh My Pi | an extension folder of ours | yes |
| OpenCode, MiMo Code | a plugin folder listed in their configuration | yes |
| MiniMax Code | a plugin folder of ours that runs the shared hook | yes |
| KiroCrew | the shared hook in its `hooks.json`, only while its gateway is stopped | yes |
| OpenClaw | a plugin of ours listed in `openclaw.json`; one with comments or `$include` is left alone | yes |
| Antigravity | the shared hook, in a group of our own in `~/.gemini/config/hooks.json` | yes |
| Hermes Agent | a Python plugin, turned on by `hermes plugins enable`, in every profile | yes, needs its command |
| DeepSeek Harness | a bridge package, added by `dsh plugin add` to the web and desktop profiles | yes, needs its command and a version the original was tried with |
| Registered custom applications | they post to `/state` themselves | registered in `customApplications` |

Permission bubbles: Codex, Qwen Code and ZCode ask the app; CodeBuddy's permission entry is the original's HTTP one. Anything but a clear allow or deny is the agent's *no decision*.

MiniMax Code, KiroCrew and OpenClaw got their installers on 2026-12-21, tested in temporary folders only: none of the three programs was run. `MINIMAX_DATA_DIR`, `KIROCREW_HOME` and `OPENCLAW_STATE_DIR` are not followed, and OpenClaw's own command is not used when its file cannot be changed.

### Gaps

- **Antigravity**'s status line (2026-12-22, `hooks/clawd-native-antigravity-line.js`) gives the model, the context and the quotas of Gemini and of the other models. It is put in `~/.gemini/antigravity-cli/settings.json` with the hooks, only when that file exists and has no other status line, and is taken out with them. Antigravity asks for permission by itself; nothing can take its place. Not tested with the real program.
- **OpenCode 2.x** reads a `plugins` list with another plugin form. The version of the `opencode` command decides which list has us; without an answer we stay where we are. A configuration with comments (JSONC) is left alone and reported, never rewritten.
- **Copilot CLI**'s permission hook is registered only when no other permission hook is in its files, and steps aside for a project's own: Copilot joins them all, and a later allow undoes an earlier deny.
- **Hermes Agent, DeepSeek Harness, OpenCode (both forms), Copilot CLI and Antigravity were tested only against stand-ins**: none is on this Mac.
- **Kiro CLI**: our agent file is `clawd-native.json`; the user may have to pick that agent in Kiro.
- The **Codex log reader** also follows, since 2026-12-22, subagent threads, `request_user_input` questions, plan progress, context, limits and titles (`session_index.jsonl` too), replayed against recordings of the original's reader. Notes:
  - A session with subagents at work juggles, and is celebrated when the last one ends. A subagent quiet for 20 minutes stops counting. The state shown in the HUD and Dashboard stays the session's own.
  - A question shows a bubble to read; the answer is given in Codex, and nothing done in the bubble is sent. *Go to Codex* shows only when the hooks have told which window it is. Not shown in Do Not Disturb or with *Hide Bubbles*.
  - The plan is a thin line under the HUD row, with the steps in its tooltip, and a line in the Dashboard. The limits go to the quota store, for the ring and the reminders.
  - History before the app started is not replayed, as in the original, except questions still open and less than a day old.
  - Driven in a temporary home with invented logs, never with the real Codex. The HUD line and the Dashboard line were not looked at on screen.
- **Doctor** covers the settings file, the local address, each agent's connection, Codex's feature and its trust in our hooks (`/hooks` review), and the permission bubbles. Since 2026-12-22 it also covers the theme and the SSH computers, and has its own Settings tab with *Repair* buttons; the details are in English only. Not ported: hook activity, Feishu, WSL.
- `autoStartWithCodex`, `codexHookHealthNotify*`, `codexWorkingStaleMs`, the Codex ephemeral HUD keys, `customToolDiscoveryPaths` and the install/cleanup hints stay in `not_shown()`.
- Custom applications are followed when registered in the settings file; there is no picker to register one yet (`agents::custom::identify` is ready for it).

### Checks for the owner

1. Settings file untouched, the menu shows *AI Coding Tools* with *Doctor…*; Doctor says all is well.
2. With any of the agents installed: *Connect*, start a session, the pet follows it; *Disconnect* gives the agent's file back as it was.
3. With Codex: after *Connect*, run `/hooks` in Codex and trust the hooks; Doctor reports them trusted.
