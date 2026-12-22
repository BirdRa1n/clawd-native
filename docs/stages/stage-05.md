# Stage 5: screens Implementation Plan

> **For agentic workers:** work task by task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Status:** started on 2026-12-21. The owner asked to carry on through stage 5, with freedom to decide how. Decisions taken under that freedom:

- **The screens are native AppKit windows, not GPUI.** The architecture planned GPUI, but stage 4 already built bubbles, the HUD and the forms in AppKit, and native windows give for free what the acceptance asks: VoiceOver, the keyboard, dead keys and input methods, light and dark, and the system's controls (switches, pop-up menus, sliders). GPUI 0.3 has AccessKit but no ready controls, would have to own the application object (the whole main loop changes), and keeps about 11 MB. This retires the open decisions "screens in the same process" and "text input in GPUI" in [architecture](../03-architecture.md).
- **What a screen shows is described once, outside AppKit.** A new crate `ui` holds the tabs, their sections and controls, which setting each one changes, when it shows, and its words in English and Portuguese. It has no I/O and no AppKit, so it is tested like `core`, and Windows (stage 6) and Linux (stage 11) only add a renderer. `platform` draws it; `ui` and `platform` do not know each other, as the architecture asks; `apps/desktop` connects them.
- **One writer for the settings.** A new crate `settings` holds the original's schema (124 keys), its validation and its migrations, checked against the original's `prefs.js`; the app's `settings.rs` becomes a thin layer over it. Keys of later stages are kept exactly as they are and written back untouched.
- **Areas of later stages are hidden, not broken:** Telegram, Feishu, Slack and LAN approval (remote stage), SSH hosts, Discord Presence, Footprints, quotas, the phone page, updates and other agents than Claude Code.

**Goal:** the owner changes every setting this version uses from a Settings window, sees and picks sessions in a Dashboard, is greeted by a short guide on the first run, and can bring their preferences from the original.

**Architecture:** `settings` (schema, validation, migration, atomic write) → `ui` (screen description, strings, visibility rules) → `platform::macos` (renders a description into a window, reports changes) → `apps/desktop` (applies each change to the live app: the effects the original's `settings-effect-router.js` runs).

**Spec:** SET, DASH, TUT, SHORT and PREF in the [parity matrix](../05-parity.md); [settings.md](../catalog/settings.md), [screen-strings.md](../catalog/screen-strings.md), [styles.md](../catalog/styles.md); upstream `src/prefs.js`, `src/settings-*.js`, `src/dashboard*.js`, `src/tutorial*.js`, all at commit `e911c8b0`.

## Global Constraints

- Every key in [settings.md](../catalog/settings.md) has a control or a written reason why not (a test checks the list).
- Never write to `~/.clawd/` or the original's preferences; the import only reads them.
- A setting that cannot be saved shows an error and goes back to its old value.
- VoiceOver reads every control with its label; every control works with the keyboard alone.
- Memory comes back within 10 MB of the earlier value after a screen closes.
- Strings in English and pt-BR.

## Tasks

### Task 1: the settings engine

Crate `settings`: the original's schema, defaults, `validate` and `migrate`, the per-key rules (ranges, choices, normalizers of the keys this version uses), load (a broken file is set aside; a newer version is read and never overwritten), and an atomic write. `apps/desktop/src/settings.rs` reads and writes through it.

- [x] **Step 1:** `tools/record-prefs.cjs` runs the original's `prefs.js` and records the 124 keys with their defaults, which of 71 probe values each plain key takes, 28 normalizations of the object keys this version uses and 7 rules between keys; it also writes `crates/settings/src/schema.json`, the table the crate reads. Wrote `crates/settings/tests/prefs.rs` and `store.rs`. They failed to build.
- [x] **Step 2:** implemented; every test passes. The app reads and writes through it. A test copy started with a copy of the owner's file (the earlier names): the pet came back with its theme, free roam, gravity and its 259-point size.

Notes:
- The file now uses the original's names. A file of an earlier build (no `version`) is renamed once: `roam` → `freeRoam`, `muted` → `soundMuted`, `alwaysOnTop` → `petAlwaysOnTop`, `hideInFullscreen` → `fullscreenAutoHide`, `keepSize` → `keepSizeAcrossDisplays`, `size: 18` → `"P:18"`.
- Only the keys that were chosen are written (with `version`); a missing key is its default, as the original reads it. So this app's own defaults stay where they differ on purpose: the size (18%, stage 3) and the built-in theme until one is chosen.
- As the original: a file that is not a settings object is copied to `settings.json.bak` and replaced on the next change; a file from a newer version, or one that cannot be read, is read (or not) and never written; *Auto-approve* is saved as *Question prompts only*.
- Kept as they are, with no normalizing yet: the object keys of later stages (channels, SSH, agents, quotas, accessories, `themeOverrides`, `sessionAliases`…); a value of the wrong kind is the default. Each stage adds the original's rules for its keys.
- This app's own keys outside the schema stay in the file: `keptSize` and `mini` (the place on the edge); mini mode also fills the original's `miniMode`, `miniEdge` and `preMini*`.
- The original's version migrations (`migrate`) come with the import (task 8), the only place that reads a file of the original.

### Task 2: screen description and strings

Crate `ui`: tabs, sections and controls (switch, choice, slider, number, text, button, list, shortcut), each bound to a key, with its words in both languages and its visibility rule; the hidden areas. The words come from the original's `settings-i18n.js` through a recorder.

- [x] **Step 1:** `tools/record-ui-strings.cjs` copies the original's words that `crates/ui/src` names (and each `…Desc` the original has), in English and pt-BR, into `crates/ui/src/strings.json`: 137 words. `crates/ui/tests/screens.rs`: every schema key is reached by a control or listed with a reason, never both; every word exists in both languages; each control reads the defaults, writes them back unchanged, and a value other than the default passes the schema and reads back the same; the conversions of the original (size slider 1–100 for `P:0.3`–`P:30`, percent, minutes and seconds, sound on = not muted, one shortcut entry at a time); rows that show or enable by another key. They failed to build.
- [x] **Step 2:** implemented; the 6 tests pass.

Notes:
- Eight tabs, in the original's order: General, Pet, Notifications, Sessions, Permissions & approval, AI Coding Tools (Claude Code), Shortcuts, About. Theme and *Animation & sound* come with task 5.
- 37 keys have a control and 87 a written reason instead: state the app keeps, other agents, quotas, remote approval, updates, Windows, Electron, and seven features not built yet (`idleActivities`, `lowPowerIdleMode`, `deepSleepAnimationOnAc`, `testReactionsEnabled`, `allowEdgePinning`, `fullscreenOverlay`, `sessionHudCleanupDetached`).
- The idle behaviour offers *None* and *Roam* (as `freeRoam`), since activities are not built. The permission bubble's seconds are a row of their own, with four words of this version (`OWN` in `ui`), where the original puts them beside the switch.
- `lang` offers English and Português (Brasil); a saved language this version does not speak follows the system's.
- Some original words name Codex or Kimi; they are kept as the original has them.

### Task 3: the Settings window

`platform::macos` renders a description: a sidebar of tabs, a scrolling column of sections, the system's controls, keyboard and VoiceOver, light and dark, the text scale; it reports each change and shows an error when the app refuses one. The window's frame is saved in `settingsWindowBounds`; the window is let go on close.

- [x] **Step 1:** AppKit test with a small description: controls exist with their labels, a change is reported, a refused change goes back.
- [x] **Step 2:** implement; *Settings…* in the menus opens it; measure open and 1 minute after closing.

Notes:
- `crates/platform/tests/settings_window.rs` drives a small description. In the app, a temporary driver (not kept) changed every switch, choice, slider and number of every tab but the phone's and *Permission handling*: none crashed. The tabs were looked at as images the window drew of itself, in light mode; nobody has clicked it by hand yet.
- `clawd-native settings [seconds]` opens the window at start, and closes it after that time, for measuring.
- What this version does not act on is greyed out with *Not available in this version yet*; a test in `apps/desktop/src/app/settings_window.rs` lists those rows. Other agents' flags than *enabled* and *permissions* are greyed out too.
- **Open: the memory limit is not met.** Release build: 13 MB before, 29 MB with the window open, 27 MB one minute after closing (the limit is 10 MB above the earlier value). The window's own objects are all freed; about 5 MB more is live (AppKit's one-time caches) and the rest is fragmentation. Opening it 12 times over the tabs (debug build) settled at 31 MB, then at 48 MB once the AI tools tab, by far the largest, had been shown, and did not grow after that. Building fewer controls at once in that tab is the first thing to try. Idle CPU is the same with and without having opened it.

### Task 4: the tabs of this version

General, Pet, Notifications, Sessions, Permissions & approval (*On this machine*), AI tools (Claude Code), Shortcuts (recording a new combination) and About, each change applied to the live app as the original does.

Done:

- The original's immediate effects are recorded by `tools/record-setting-effects.cjs` (52 settings). A test asks that every one of them whose row works here is applied at once here too; `effect_of` in `settings_window.rs` says how.
- **One axis at a time** (`roamConstrainAxis`): same places as the original in 120 recorded walks (`tools/record-roam-axis.cjs`).
- **Idle alerts of each tool** (`notificationHookEnabled`): off, a `Notification` is still kept with its session, but the pet does not react.
- **Keep the Claude Code hooks in order** (`manageClaudeHooksAutomatically`): looks when the app starts and every 5 minutes, repairs at most 3 times in a run. It only repairs what the owner had installed and never installs. *Different on purpose:* on by default in the original, off here until the owner turns it on.
- **Start with Claude Code** (`autoStartWithClaude`): a second `SessionStart` hook, `hooks/clawd-native-start.js`, opens this program if it is not open. It is saved only after Claude Code's file is changed, and needs the hooks installed first.
- **Text size** also in the permission bubbles, questions, plans and the HUD, whose size and place follow the original at 0.8, 1, 1.25 and 1.6. A bubble already open keeps its size.
- The AI tools tab shows one tool at a time, picked from a list.
- Found on the way and fixed: the text of a request was cut after one line, instead of using up to four.

Tried in a temporary home with the real app: turning the two hook settings on and off, and the repair of a hook that another program removed. Looked at as images: bubbles, questions, plans and the HUD at 0.8, 1 and 1.6.

Not tested: the start hook inside a real Claude Code session; the new settings by hand in the window; the text size on a second display (`textScaleByDisplay` is not in this version); recording a shortcut, saving a secret, a bubble closing by itself.

Memory, release build: 30 MB with the AI tools tab open and 28 MB about 30 s after closing, close to the other tabs (26 to 29 MB). **The limit of 23 MB is still not met**: what is left does not depend on the tab.

- [x] **Step 1:** record the original's effects for each key; tests for the effects.
- [x] **Step 2:** implement.

### Task 5: Theme, animation and sound

The Theme tab (list, detail with appearance, colour and variant, import) and *Animation & sound* (`themeOverrides`: which file plays for each state, sounds on or off).

- [x] **Step 1:** tests from the original's override rules.
- [x] **Step 2:** implement.

Done:

- `tools/record-theme-overrides.cjs` records the original's rules: 28 changed themes, 102 edits and the list of animations of 5 themes. `tools/record-prefs.cjs` and `tools/record-states.cjs` gained `themeOverrides` and two stories with states switched off.
- **Theme tab:** the theme (one that cannot be used is marked, and explained when picked), its variant, light or dark, and colour, each only if the theme offers it; import, open the folder, refresh, and delete a theme of the owner's (asks first; its folder goes to the Trash).
- **Animation & sound tab:** one animation at a time, picked from a list: drawing, fades, time, wide click area, preview and reset. Five states can be switched off. The two sounds can be changed, played and reset. All changes can be exported, imported and undone.
- A change is saved only if the theme can be shown with it. If a picked drawing disappears later, the theme's own is used and the change stays saved.

Different from the original:

- An undeclared fade shows as 0 ms, which is what is drawn; the original's window says 150.
- `.ogg` sounds cannot be picked: the macOS player does not read them.
- The deleted theme goes to the Trash instead of being erased.

Measured (release, about 5 s open and 7 s after closing): Theme 28 and 27 MB, *Animation & sound* 36 and 32 MB, General 29 and 27 MB. The limit of 23 MB after closing is still **not met**, and *Animation & sound* is the worst tab.

Not done: official theme downloads, accessories, Codex pets (the import row's words still mention them), pictures of the drawings, the default idle drawing (`idleVisual`).

Not tested: the two tabs by hand (a temporary driver, not kept, used most of their rows in the debug app and drew the pages); the file panels to pick a sound, export and import; the two questions asked before deleting a theme and restoring its defaults; that the deleted theme reached the Trash (it left the themes folder, but this session may not read the Trash).

### Task 6: Dashboard and quick select

The Dashboard window: sessions with state, agent, title and time; rename (`sessionAliases`), focus the terminal; the quick select shortcut.

- [x] **Step 1:** tests for the list and its order, as the original's dashboard model.
- [x] **Step 2:** implement; *Dashboard* in the menus opens it.

Done:

- `tools/record-dashboard.cjs` records the original's order, titles, digits, names and words (4 lists, 14 renames).
- **The window:** one card for each session, latest first: title, agent, state, times, folder, last event and context use. A card goes to the terminal, or opens the folder when there is no terminal; it can be renamed (double-click or ✎) and hidden until its next event. It opens where it was left, and it is refreshed each second only while it is open.
- **Names** are used everywhere: Dashboard, HUD and channels. They are kept for 7 days, or while the session is open.
- **Quick select:** the shortcut (none until the owner records one) opens the window with the digits 1 to 9 on the sessions. The jump happens 120 ms after the key is up. Escape and Tab give the keyboard back to the app in front.
- **Opened by** *Open Dashboard* in the menus, the badge, the HUD's line of other sessions, ⌘-click on the pet, and the button in Settings.

Different from the original:

- Agents show two letters instead of their icons, which are not copied.
- A card without a terminal shows only *Open Folder*, not also a greyed out *Go to Terminal* with its reason.
- A folder whose name has an extension is shown in the Finder, not opened, so an app never starts.
- From Settings it opens in its own place, not over the Settings window.
- A click on the pet still opens the HUD, also with several sessions.

Measured (release, 6 sessions): 26 MB open and 25 MB about 20 s after closing; the whole app used 0.9% of a core while open. The limit of 23 MB after closing is still **not met**.

Added on 2026-12-22:

- **Quotas** at the top, a card for each account in words (used, reset, how old), not bars; Kimi's has *Refresh*.
- **Groups by computer**, this one first; *Mark read* on any session whose end was not seen (the original shows it only for remote ones); the **model** in a line, when the agent's hook, status line or both name it.
- **Recent sessions** of Claude Code at the bottom, with *Resume* in Terminal (`claude --resume`). Rows whose transcript or folder is gone are folded behind a button. The history is read on another thread every 30 seconds, only while the window is open. A session not heard 30 seconds after *Resume* says so.
- **One session's permission rule**, only for a Codex conversation started in the terminal on this Mac, as in the original: follow the global rule, ask every time, or approve its tools after a warning. It is also the last button of such a session's bubble. It is kept in memory for 64 sessions; trust ends when the session leaves the list. A request that cannot be tied to its session can only be made stricter by that rule.

Different from the original: granting trust does not answer other requests already waiting; there is no list of rules of sessions out of sight, because only *ask every time* outlives them; a session that cannot have a rule shows nothing instead of *Unavailable*; the phone and the channels do not offer trust.

Not tested: *Resume* with the real Terminal and Claude Code (macOS asks permission the first time), a real Codex session's rule. The new cards were drawn to images, wide and narrow, dark, and looked at.

Not tested: the window by hand and with VoiceOver; the recorded shortcut pressed for real; a jump to a real terminal from the Dashboard; *Open Folder*. A temporary driver, not kept, sent the keys inside the real app (jump, Escape, Tab) and drew the window in both themes and at 1.4, in Portuguese only.

### Task 7: the guide

The first run's steps and language choice, shown once (`tutorialSeen`), and again from General.

- [x] Done: five pages (welcome and language, AI tools, shortcuts, more, done) in a window of the same kind as Settings, so it has the same keyboard and VoiceOver support. Closing it in any way counts as seen. Nothing is connected without a click.

Different from the original: each tool has its own *Connect* button instead of a list to tick; there is no list of connections to clean up. Buttons are in the page, not in a bar at the bottom. Not used by hand; *Connect* was not pressed from here.

### Task 8: import from the original

Read the original's `clawd-prefs.json` (never write it), migrate and validate it, and offer to bring the keys this version knows.

- [x] Done: *Import from Clawd on Desk…* in General, and on the guide's first page when the file exists. It asks first, reads `~/Library/Application Support/clawd-on-desk/clawd-prefs.json` and applies what it brings at once. Files older than version 16 keep the meaning of their shortcuts.

Never brought: automatic approval, channels, connections, themes, Footprints and quota collection. Tried with a made-up file in a temporary home; the question before it was not clicked, and no real file of the original was available.

### Task 9: accept

Every key has a control or a reason; VoiceOver and keyboard pass through every tab; measure with Settings and Dashboard open and 1 minute after closing; update `CONTINUE-HERE.md`; commit `docs: record stage 5`.

- [x] Every key has a control or a reason (`crates/ui/tests/screens.rs`).
- [x] Measured: 26 to 36 MB with a window open, 25 to 32 MB after closing. **The limit of 23 MB after closing is not met**; it needs the owner's exception. It does not grow each time a window opens.
- [ ] **(owner)** the keyboard and VoiceOver through every tab, the guide and the Dashboard.

## Out of scope

Channels, SSH, Discord, Footprints, quotas, the phone page, updates and other agents (their stages). Start on Login and the Dock icon need the app bundle (stage 12).
