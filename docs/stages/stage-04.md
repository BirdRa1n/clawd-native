# Stage 4: daily interaction Implementation Plan

> **For agentic workers:** work task by task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Status:** started on 2026-12-20; done on 2026-12-21 except the owner's check with a real Claude Code session (task 9, step 3). The owner asked to carry on through stage 5, with freedom to decide how. Decisions taken under that freedom:

- **Bubbles are native AppKit panels**, beside the pet, like the pet itself. They are small, need no web view and no GPUI, and cannot steal focus from the terminal (non-activating panels). GPUI stays for the screens of stage 5.
- **One process for the screens of stage 5** (the open question in [architecture](../03-architecture.md)): the 11 MB GPUI keeps does not grow, and one process needs no messages between two.
- **Claude Code first.** Codex is on hold (stage 2b), so its permission path waits with it; every rule here is written so Codex only adds an answer format.

**Goal:** the owner can allow or deny what Claude Code asks for from the pet, answer its questions and review its plans, without going back to the terminal; and nothing that fails, times out or is unclear ever becomes an answer.

**Architecture:** the rules live in `core` (`permission.rs`: which requests get a bubble, what each choice sends back, the queue and its order), with no I/O. The server holds a permission request's connection open until the app answers or the agent gives up, and only then writes. The app shows one bubble per waiting request, stacked above the pet.

**Spec:** PERM, REVIEW, HUD, FOCUS, SYS and SHORT in the [parity matrix](../05-parity.md); upstream `src/server-route-permission.js`, `src/permission.js`, `src/server-permission-utils.js`, `src/bubble-*.js`, `src/permission-automation-policy.js`, `src/session-hud-*.js`, `src/focus*.js`, `src/menu*.js`, `src/shortcut*.js`, all at commit `e911c8b0`.

## Global Constraints

- **No failure answers.** A request that cannot be shown, a closed connection, Do Not Disturb, an unknown agent, a body that cannot be read, a timeout or a crash leaves the decision to the agent: Claude Code then asks in the terminal. The only answers are the owner's clicks, and the rules the original also applies without asking (pure task-list tools are allowed; a non-interactive session is denied).
- The answer's wire format is the original's, byte for byte where it can be compared.
- A bubble never takes focus from the app in front, and closes when the agent stops waiting.
- Install no hook in the owner's real account during tests. The real check with Claude Code is the owner's.
- Strings in English and pt-BR.

## Review Focus

1. The connection closing while the bubble is open (the owner answered in the terminal).
2. Two sessions asking at once; the order of the stack.
3. Do Not Disturb and sleep while a request waits.
4. A huge or strange `tool_input`.

---

### Task 1: permission bubble

**Files:** create `crates/core/src/permission.rs`, `crates/server/src/permission.rs`, `crates/platform/src/macos/bubble.rs`, `apps/desktop/src/permissions.rs`; change `crates/server/src/{lib,http}.rs`, `crates/agents/src/claude.rs`, `apps/desktop/src/app.rs`.

`POST /permission` takes Claude Code's `PermissionRequest` (up to 512 KiB, as upstream). The tool's input is shown as one detail line per tool (the command for Bash, the path for edits, the URL for fetches), cut to a few lines. The bubble offers *Allow*, *Deny* and, when Claude Code suggests a rule, *Always Allow*, which sends that suggestion back as `updatedPermissions`. The hook is the original's HTTP hook, with our port and a 600-second wait.

- [x] **Step 1:** recorded with `tools/record-permission.cjs` the original's summary and detail texts for 20 inputs, its suggestion merging and its answers; wrote `texts_match_the_original`, `suggestions_match_the_original`, `answers_match_the_original`, `suggestion_labels`, `reads_claude_code_requests`, `failures_never_answer`, `task_tools_pass_through`, the server tests `holds_until_answered`, `letting_go_closes_without_an_answer`, `closed_connection_withdraws`, `unreadable_requests_get_no_answer`, `ids_differ`, the installer's expectations for the HTTP hook, the placement tests and the AppKit test `bubble` (shown without becoming key or activating the app; one choice only). They failed to build.
- [x] **Step 2:** implemented; every test passes. With `curl` sending what Claude Code's HTTP hook sends: the bubble showed above the pet in Portuguese with the suggestion as a third button; hanging up closed it; `TaskCreate` was allowed with the original's body; `AskUserQuestion` got no answer at all (Claude Code then asks in the terminal). 16 MB and 0% CPU with a bubble open. A click on the real bubble could not be driven from here (the test build is not an app bundle, so computer use cannot reach it); the AppKit test presses the real buttons, and the owner's check with Claude Code covers the rest.

Notes:
- No answer is "close the connection", as upstream does for Claude Code: a 204 or an error status would also leave the decision to Claude Code, but closing is what the original does.
- The hook is installed as part of the Claude Code hooks: for an owner who already has them, the menu shows *Repair Claude Code Hooks* until they choose it.
- Do Not Disturb sends every waiting request back to the terminal.
- Bubbles follow the pet when it is dropped or changes display; following it while it walks is task 3.
- Since 2026-12-22 a session without a window (`claude -p`) gets no bubble and no answer, so the agent decides; the original denies. The per-agent and subagent switches came with stage 5; the reminder on destructive commands came in task 4.

### Task 2: questions and plans

`AskUserQuestion` shows its questions with their options (and *Other* with a text field), and sends the answers back in `updatedInput`; `ExitPlanMode` shows the plan with *Approve* and *Keep Planning*. A shape the original would not answer goes back to the terminal.

- [x] **Step 1:** `tools/record-permission.cjs` now also records the original's reading of 18 question shapes (what it shows, or why it hands the question back), 7 answer sets and the plan answers; wrote `question_shapes_match_the_original`, `unsupported_question_goes_back`, `question_answers_match`, `plan_answers_match` and the AppKit test `form` (pages, options, Other, buttons that wait for an answer, one finish only). They failed to build.
- [x] **Step 2:** implemented; every test passes. A question shows one page per question, with *Other* and *Go to Terminal*, and sends the answers keyed by the exact question text; a plan shows the plan, scrolling when long, with *Approve* (the exact plan goes back), *Suggest changes* (a deny carrying the words, at most 4000) and *Go to Terminal*. Sent by `curl` to a test copy: both bubbles showed in Portuguese, and hanging up closed them. 22 MB and 0% CPU with a long plan open.

Notes:
- The bubble only takes the keyboard when the owner clicks into one of its fields, and even then the app is not brought forward.
- Turning permission bubbles off does not silence questions and plans, as upstream: Claude Code would wait on them.
- Beyond the original, which shows the plan as plain text: the plan's Markdown is styled (headings, lists, code, quotes, rules, bold and italic; tables stay as written in a fixed-width font), read by `clawd_core::markdown` (tests in `crates/core/tests/markdown.rs`). Asked by the owner after trying a real plan.
- The plan's feedback strings are written in the recorder from upstream's `permission.js` (the check is inline there, not a function).

### Task 3: stack and queue

Bubbles stack where the original puts them (a corner by default, or beside the pet), oldest highest, and move with the pet when they follow it; past the room on screen, the rest wait in a count (*+3 more*). A bubble whose request was answered elsewhere disappears.

- [x] **Step 1:** `tools/record-stack.cjs` records the original's `computeBubbleStackLayout` and `areBubbleBoundsSafe` for 26 placements (every corner, following the pet with each preference, too tall, places to avoid, mixed widths, no room) and `selectOverflowRepresentatives` for 6 queues; wrote `stack_matches_the_original` and `overflow_matches_the_original`. They failed to build.
- [x] **Step 2:** implemented in `clawd_core::bubble_stack`; both pass. On screen, with a test copy: seven requests stacked in the bottom-right corner of the main display, four shown and *3 more waiting* below them; hanging one up brought one forward and the count went to 2. With `bubbleFollowPet` on, the bubbles went beside the pet's body and followed it while it walked: 16 MB and 4.3% CPU walking with a bubble, against 3.1% walking without.

Notes:
- The task's first words were wrong about the original: by default it does not stack bubbles over the pet but in the bottom-right corner of the main display (`bubbleFollowPet` is off); following the pet puts them below it, or beside it when there is no room. This follows the original; the three placement settings are read from `settings.json` now and get their controls in stage 5.
- The original's queue opens a drawer to pick a waiting request; here the queue only counts them, and they come forward as the ones shown are answered. The drawer is left for later.
- The HUD's room (`hudReservedOffset`, avoid rects) is zero until task 5.

### Task 4: automation, review and session trust

The original's automation policy (`permission-automation-policy.js`) and per-session trust (*allow for this session*), with its confirmation; destructive commands are always asked about.

- [x] **Step 1:** port the original's policy tests. Run. Expected: failure.
- [x] **Step 2:** implement; commit `feat: permission automation`.

Notes:
- `tools/record-automation.cjs` records the original's classification and decision for 48 tool names in every mode, with and without a hold; `crates/core/src/automation.rs` matches all of them. *Everything* (`unattended`) lasts one run: saved, it comes back as *tools only*, as in the original. The mode is read from `permissionAutomationMode`; the menu items that change it come in task 7.
- The reminder (`crates/core/src/reminder.rs`) is the original's destructive-command reader: quote-aware splitting, `$( … )` and backticks, `sh -c`, wrappers, the same tags. `tools/record-reminder.cjs` records 186 verdicts, mostly from the original's own tests; the port holds every one the original holds. It leaves out the original's exceptions (`--dry-run`, `--force-with-lease`, disposable paths) and its reading of heredoc commit messages, so it can hold where the original would not, never the reverse.
- As in the original, the reminder pauses automation only when `destructiveActionReminder` is on (off by default). The plan's "always asked about" was not the original's behaviour; parity wins, and stage 5 exposes the switch.
- The bubble shows the original's badge: "Destructive action — may not be recoverable", or why automation paused. Checked live with a test copy: `ls` allowed with no bubble, `rm -rf` held with the badge.
- Session trust is not ported: the original never offers it for Claude Code (its identity table marks Claude Code sessions `identity-verification-required`; only local Codex qualifies). It came with stage 5's Dashboard on 2026-12-22, for Codex in the terminal. The external review command (`permissionReviewCommand`) came the same day (`crates/core/src/review.rs`): a program of the owner's that gets each request automation would allow. Only exit code 0 lets the allow through; anything else, a timeout included, leaves the bubble to the owner. It is stopped when the request goes away or on Do Not Disturb. Tried in the app in a temporary home with a script that allowed, refused and hung.

### Task 5: HUD and badge

The session HUD under the pet and the attention badge, as `session-hud-*.js`.

- [x] **Step 1:** record the original's rows, words, places, reveal and badge; port the rules to `core`.
- [x] **Step 2:** the hook sends the session's title, folder name and context use.
- [x] **Step 3:** the two panels and the app; try them live; commit `feat: session HUD and attention badge`.

Notes:
- `tools/record-hud.cjs` records places, widths, titles, words, the reveal and badge stories (`crates/core/tests/hud_cases.json`); `tools/record-states.cjs` now also records each session's badge and last event in every trace. `crates/core/src/hud.rs` matches them.
- Settings keep the original's names and defaults: HUD on, unpinned, no time shown; badge off (`sessionStatusBadgeEnabled`). Until stage 5 only the pin can be changed on screen, the rest in `settings.json`.
- A click on the pet opens the HUD until the cursor leaves. Bubbles keep clear of the HUD and the badge.
- Different on purpose: the hook never sends the first line of a prompt as a title, as the original does; it sends the folder's name, not its path. No agent icons (the art rule), and the dot does not pulse, to save power.
- For later: the quota ring (stage 10); a click on a row only marks it as read until task 6; the line that counts the other sessions does nothing, and the badge opens the HUD, until the dashboard exists (stage 5).
- Checked live with a temporary home and `curl`: three sessions, the badge in both forms, a bubble beside each. Clicks on the pet, the pin and a row were checked in a copy of the app that sends mouse events to its own windows. Not checked: a real mouse, light appearance on screen, the installed hook with a real session (it needs *Repair Claude Code Hooks*).

### Task 6: terminal focus

*Go to Terminal* in bubbles and a click on the pet bring the session's terminal or editor to the front, as `focus*.js` does on macOS.

- [x] **Step 1:** `tools/record-focus.cjs` runs the original's `focus.js` with a fake `child_process` and records 14 bundle paths, 6 `ps` tty outputs, the tmux socket and client rules, `$TMUX` parsing, 19 whole scenes (what it asks `ps`, what it opens, its System Events and iTerm2 scripts, its tmux commands) and 5 throttle stories; wrote `crates/core/tests/focus.rs`, the tmux bridge tests in `crates/platform/tests/process.rs`, the server's `tmux_for_terminal_focus`, the hook's `tmux is named for terminal focus`, `a_session_knows_where_to_focus` and the runner tests in `crates/platform/tests/focus.rs`. They failed to build.
- [x] **Step 2:** implemented; every test passes. `cargo run -p platform --example focus -- <pid>` finds a process's terminal and brings it forward: run from a shell inside the Claude desktop app, it opened `/Applications/Claude.app`.

Notes:
- `clawd_core::focus` decides every command (the raise with `open <bundle>`, System Events when there is no bundle or `open` fails, the iTerm2 tab by tty, the tmux pane by the shell before its server) and a runner in `platform::macos::focus` runs them off the main thread, with the original's timeouts and its 400 ms wait before tabs and panes. One focus at a time, the newest waiting, the same session not twice within 1.5 s (`Gate`), as the original.
- The hook sends `$TMUX` and `$TMUX_PANE`. Inside tmux the walk ends at the tmux server, so the app asks `tmux list-clients` for the client and walks on from it to the terminal (`Owner::through_tmux`), as the original's hook does. It is asked on each event while inside tmux; no cache yet.
- Different on purpose: a tty that is not a plain device name never goes into the iTerm2 script (the original puts in whatever `ps` printed).
- As in the original, a click on the pet opens the HUD and does not focus; a row of the HUD and *Go to Terminal* do.
- Since 2026-12-22 the tab or pane is also reached in Ghostty, cmux, Superset, Orca and herdr (`crates/core/src/focus/panes.rs`, 19 more recorded scenes), and in VS Code and Cursor when the original's extension is installed; this app ships none. Not here: Ghostty's terminal id kept from the session's start, and Orca's pane over SSH. None of these programs was tried on screen.
- Not checked: a real click on a HUD row or on *Go to Terminal* (the test build cannot be clicked from here), iTerm2 and tmux on screen (neither is installed on this Mac), and the Automation consent dialog of the System Events fallback. No cost while idle: nothing runs until a click.

### Task 7: menus, tray, meeting mode and power

The rest of the original's pet and tray menus, meeting mode (no bubbles while the camera or microphone is in use) and the power rules.

- [x] **Step 1:** `tools/record-meeting.cjs` runs the original's meeting mode controller with a fake clock, timers and world and records 16 stories (start, end, expiry, waking after sleep, the owner showing the pet or waking it, a busy mini mode, starting again while on); wrote `crates/core/tests/meeting.rs`, `work_in_progress_keeps_the_mac_awake`, `holds_until_dropped` (`pmset -g assertions`), `automation_bubbles_and_power` and the menu tests. They failed to build.
- [x] **Step 2:** implemented; every test passes. On a test copy with `keepAwakeWhileWorking` on, a `working` event from `curl` put *"Clawd Native: an agent is working"* in `pmset -g assertions` and an `idle` one took it away. 12 MB (`footprint`) and 0% CPU.

Notes:
- **Different from this plan, as the original:** the original's meeting mode does not watch the camera or the microphone. It is chosen from the menu for 30 minutes, 1 hour or 2 hours; it hides the pet and turns on Do Not Disturb, and at the end it undoes only what it did itself. Showing the pet or waking it ends it early. It is timed by the wall clock and checked when the Mac wakes, since timers wait while it sleeps; the status item's tooltip says until when. `clawd_core::meeting` follows the original's controller.
- The menus are grouped as the original's, with a line between groups: Sleep/Wake, Meeting Mode, Mini Mode; Hide Bubbles, Sound Effects; Permission handling (*Ask every time*, *Question prompts only*, *Auto-approve*, with the original's warning and its *don't remind me* box, saved for each mode); the pet's own items; Theme; the hooks; Show/Hide Pet; Quit. Every item is in English and Portuguese, as the system's language.
- *Hide Bubbles* (`hideBubbles`) and `permissionBubblesEnabled` decide whether permission bubbles show, as the original; turning it on lets go of the waiting ones without an answer. Questions and plans still show.
- *Hide Pet* is not saved, as the original. The pet is hidden while the owner, meeting mode or a fullscreen app hides it.
- Power: `keepAwakeWhileWorking` (off until chosen) holds a `PreventUserIdleSystemSleep` assertion while a session with a window is not idle or sleeping, as the original's `prevent-app-suspension`. It has no menu item in the original either; it waits for the settings window (stage 5).
- *Start on Login* and *Show in Dock* came with stage 12, *Dashboard* and *Settings…* with stage 5.
- Not checked: the menus and the warning dialog on screen, by hand (the test build cannot be clicked from here), and a meeting that ends while the Mac sleeps.

### Task 8: shortcuts

Global shortcuts for Allow and Deny of the newest bubble, and the original's other shortcuts, registered only while they are useful.

- [x] **Step 1:** `tools/record-shortcuts.cjs` runs the original's `shortcut-actions.js` as on macOS and records its defaults, 37 written combinations (read or refused, and which are dangerous) and 13 saved settings as it cleans them; wrote `crates/core/tests/shortcuts.rs` (with the hotkey target), `a_hotkey_denies_with_the_originals_words`, the `shortcuts` part of `automation_bubbles_and_power` and `crates/platform/tests/hot_keys.rs`. They failed to build.
- [x] **Step 2:** implemented; every test passes. On a test copy, with the shortcuts set to ⌘⌃⇧⌥ and a letter and the Calculator in front: Deny answered a waiting `curl` request with `{"behavior": "deny", "message": "Denied via hotkey"}`, Allow answered the next with `allow`, and the pet shortcut hid the pet (no window on screen) and showed it again. 17 MB and 0% CPU.

Notes:
- As the original: *Show or hide the pet* (⌘⇧⌥C) is held while the app runs; *Allow* (⌘⇧Y) and *Deny* (⌘⇧N) only while a tool bubble is on screen and bubbles are on, so the rest of the time those keys belong to other apps. They answer the newest tool bubble on screen; questions and plans need their own answer. The app in front keeps the keyboard.
- The `shortcuts` setting is read and cleaned as the original: an empty value unbinds, anything unreadable or dangerous (⌘Q, ⌘C…) is the default, and two actions never share a combination. A combination another app holds is reported in the log and left off. Changing them waits for the settings window (stage 5), as do the original's recording of a new combination and its failure messages.
- Carbon hot keys, which need no Accessibility permission. Keys are read at their place on a US keyboard, as Electron does; F21 to F24 do not exist on a Mac and stay off.
- *Show Pet* from the menu or the shortcut now also shows the pet over a fullscreen app until that app leaves, as the original.
- Different: in the original, while some bubbles wait behind the count, the shortcuts answer the bubble lowest on screen; here, the newest on screen.
- *Quick select session* came with stage 5. In a question, since 2026-12-22: picking *Other* puts the cursor in its field, Up from the start of the field goes back to the last option, and Escape goes to the page before; Return already pressed the main button. The keys are tested through the form's own code, not with a real keyboard.

### Task 9: accept

Measure with bubbles open; the owner tries allow, deny, a question and a plan with a real Claude Code session; update `CONTINUE-HERE.md`; commit `docs: record stage 4`.

- [x] **Step 1:** measured with four bubbles open (two tools, a question, a long plan): 23 MB, 0 to 3.9% of our process, nothing above WindowServer's noise ([measurements](../measurements.md)). When the four requests gave up, every bubble closed and none was answered.
- [x] **Step 2:** the Allow and Deny shortcuts answered real waiting requests (task 8).
- [ ] **Step 3 (the owner):** with a real Claude Code session: allow, deny, answer a question, approve a plan and suggest changes to another; a click on *Go to Terminal*; the menus and the *Permission handling* warning by hand. A Claude Code started from here cannot sign in (the desktop app's sign-in is not shared with programs it starts), so this cannot be done from a session.

Review focus, as checked: (1) the agent hanging up closes the bubble with no answer (above, and task 1); (2) two sessions asking at once stack oldest first, the oldest of each session kept on screen (task 3); (3) Do Not Disturb, *Hide Bubbles* and sleep leave every waiting request to the terminal (tasks 1 and 7); (4) a huge or strange `tool_input` is cut for the bubble and sent back unchanged (task 1).

**Stage 4 is done** except the owner's step 3. Merged into `main` on 2026-12-21.
