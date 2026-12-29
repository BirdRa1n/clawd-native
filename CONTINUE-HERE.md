# Continue here

**Last updated:** 2026-12-29

## Status

- [x] Stage 0: survey, plan and repository
- [x] Stage 1: native test pet (merged into `main`; three small checks by the owner remain)
- [x] Stage 2, Claude Code: core, server, hooks and app (the owner's real session worked; removing the hooks from the real `settings.json` is still to be checked)
- [ ] Stage 2b: Codex (done as part of stage 7; not tested in the real Codex, which the owner does not have)
- [x] Stage 3: themes and character (parts 1 to 4 merged into `main`; accessories came on 2026-12-29; the owner's checks of part 4 remain: a second display, the file chooser of *Import Theme…*)
- [x] Stage 4: permissions, bubbles and notifications (merged into `main`; the owner's check with a real Claude Code session remains)
- [ ] **Stage 5: screens** ([plan](docs/stages/stage-05.md); merged into `main` by the owner's decision; the memory after closing a window and the check with the keyboard and VoiceOver stay open)
- [ ] Stage 7: agents and Doctor ([notes and gaps](docs/stages/stage-07.md); merged into `main`)
- [ ] Stage 8: channels and phone ([notes and gaps](docs/stages/stage-08.md); merged into `main`)
- [ ] Stage 10: quotas, history and extras ([notes and gaps](docs/stages/stage-10.md); merged into `main`)
- [ ] Stage 12 on macOS: app and DMG are made ([notes](docs/stages/stage-12.md)); signing and notarization wait for the owner's Developer ID
- [ ] Stage 9 on macOS (SSH): built and merged into `main` ([notes and gaps](docs/stages/stage-09.md)); not tried with a real computer
- [x] Windows base: everything without windows builds and is tested on Windows ([notes](docs/stages/windows-base.md)); not run on a Mac since
- [ ] **Stage 6: Windows** ([notes and gaps](docs/stages/stage-06.md); built on branch `stage-06`, not merged; the owner's tests and a run of the whole suite on a Mac remain)
- [ ] **Garden UI** ([design and gaps](docs/stages/garden-ui.md)): built for macOS and merged into `main` on 2026-12-22 as the owner asked; built and looked at on Windows the same day. `garden::hills`, which macOS shares, changed there and was not compiled on a Mac
- [ ] **First beta, 0.1.1** ([releasing](docs/releasing.md)): updates built and tried on Windows with releases of a test, merged into `main`. 0.1.0 stayed a draft: it has the old icon. Tried on a Mac with an Apple chip on 2026-12-22, also with releases of a test: an update, and one that does not open and goes back
- [ ] **Installer for Windows** ([how it works](docs/stages/stage-06.md#the-package)): built and tried in a temporary account on 2026-12-22. In 0.1.2
- [ ] **Packages for the Mac** ([which is for what](docs/releasing.md#the-packages-for-the-mac)): a DMG with the garden, one for Apple silicon and one for Intel, in 0.1.2. Nobody opened the Intel one on an Intel Mac. The look by night of the DMG's window was not seen
- [ ] Stage 11 (Linux): not started
- [ ] **New documentation** ([design](docs/superpowers/specs/2026-12-22-documentation-redesign-design.md)): in `main` since 2026-12-22, at the owner's request. It covers 0.1.2

**Next action:** 0.1.4 is out; try the draft of 0.1.5 on Windows and on a Mac, and publish it. Wait until people have 0.1.4 or later before the repository gets its new name ([why](docs/releasing.md#the-two-addresses)). On a Mac with two displays, play a fullscreen video on the one without the pet. Also: the owner looks at the garden UI on Windows (`cargo run --release -p desktop`).

On macOS: the [parity audit](docs/parity-audit.md) of 2026-12-22 says what each area does on macOS, what is missing, what waits for a decision and everything only the owner can check. `main` has everything built for macOS so far, since 2026-12-22. Decisions: the memory a closed window leaves (25 to 28 MB for the Dashboard and the first tab of Settings, up to 32 for others, against a limit of 23), the exceptions of the audit, signing, the name. Linux (stage 11) starts when the owner asks.

Before that: stages 3 and 4 are merged into `main`. In [stage 4](docs/stages/stage-04.md) tasks 1 to 9 are done (permission bubble, questions and plans, stack, automation, HUD and badge, terminal focus, menus with meeting mode and keep-awake, global shortcuts) and tested with `curl` and unit tests. To try them with a real Claude Code session, the owner chooses *Repair Claude Code Hooks* in the pet's menu (it adds the original's blocking `PermissionRequest` HTTP hook, and the names the HUD shows), then runs something that needs permission; a click on the pet opens the HUD, and a click on one of its rows or on *Go to Terminal* brings that session's terminal forward. The menus are now grouped as the original's and in Portuguese; meeting mode follows the original (a timed hide with Do Not Disturb, not camera or microphone detection). Global shortcuts as the original: ⌘⇧⌥C shows or hides the pet, ⌘⇧Y and ⌘⇧N allow or deny the newest tool bubble while one is on screen. Left for the owner (stage 4, task 9, step 3): allow, deny, a question and a plan with a real Claude Code session, and the menus by hand; a Claude Code started from an agent session cannot sign in, so it cannot be done from here. [Stage 5](docs/stages/stage-05.md) (the screens) started on branch `stage-05`: the screens are native AppKit windows described by a new `ui` crate, and a new `settings` crate holds the original's schema. Task 1 (the settings engine) is done: the settings file now uses the original's 124 keys and rules, and a file of an earlier build is renamed once on load. Task 2 is done: the `ui` crate describes the eight tabs of this version with the original's words in English and pt-BR, and gives every other key a reason. On 2026-12-21 the owner asked to finish the project on macOS in one go, with full freedom: the order and the parallel sessions are in the [finishing plan](docs/finish-plan.md). The owner asked (2026-12-20) to carry on through stage 5, creating branches, committing, merging and pushing along the way. Still open: a second display was never tested here, and the file chooser of *Import Theme…* was not driven by hand. Still open from stage 2: when the owner removes the hooks, compare `settings.json` with the earlier copy ([stage 2](docs/stages/stage-02.md), task 6, step 5).

## Set up the computer

Requirements: Git, Node.js, Rust and, on a Mac, Xcode.

```bash
git clone https://github.com/BirdRa1n/clawd-native.git
git clone https://github.com/rullerzhou-afk/clawd-on-desk.git
git -C clawd-on-desk checkout e911c8b0c147fa92ca093ed2f65662915cd2d77a
cd clawd-native
node tools/extract-catalog.cjs ../clawd-on-desk
node tools/coverage.cjs ../clawd-on-desk
```

The last two commands must leave no Git differences.

To see the pet on a Mac or Windows:

```bash
cargo run --release -p desktop
```

Right-click it, or use its icon in the menu bar or notification area, to sleep, mute, change the theme, install or remove the Claude Code hooks, and quit.

To run every test:

```bash
cargo test --workspace
node --test hooks/test/*.test.js
```

To try it without touching your own settings, start it with another home folder that has a `.claude` folder inside, for example `HOME=/some/folder cargo run --release -p desktop`. On Windows Node.js reads `USERPROFILE` instead: set both.

## Message for a new agent

> Read `AGENTS.md` and `CONTINUE-HERE.md`. Continue from the next open task in the current stage plan. Work one task at a time, test before marking it done, make one commit per task and update `CONTINUE-HERE.md` when you stop.

## Working rules from the owner

- Talk to the owner in Brazilian Portuguese. Write commits and documents in English.
- No AI co-author or "generated with" lines in commits.
- Merging into `main` and pushing need the owner's OK each time (given on 2026-12-20 for the work through stage 5).
- The repository is public since 2026-12-22: commit nothing private, and copy no artwork or sounds from the original.
- Tests never touch the real `~/.claude` or `~/.clawd`.
- The owner runs the app from `target/release`. Build in `target/dev` with `CARGO_TARGET_DIR` while it is open, and in no other folder: on 2026-12-22 five of them, and three old worktrees, had 55 GB.

## When you stop

1. Tick the finished tasks in the stage plan.
2. Update **Status**, **Next action** and **Log**.
3. Write down what failed or was not tested.
4. Commit and push.

## Pending owner decisions

- Screens in the same process as the pet, or separate. See the stage 1 result in [03-architecture.md](docs/03-architecture.md).
- Final project name.
- Art: ask for permission, create our own character, or both.

## Not verified so far

- By the owner, on the pet: clicks beside the pet reach the window behind, typing in another app continues while clicking the pet, motion looks smooth and sharp (also on a display that is not Retina).
- Text input in GPUI with accents (dead keys) and IME.
- The original app was never run; the survey comes from code, tests and docs.
- The documentation's front page and guide were looked at in a local viewer, by day and by night, not on GitHub itself.
- The resource use of the full original app was not measured.

- Removing the hooks from the owner's real `settings.json`. It was tested in a temporary home.
- A real `/design` command in Claude Code, and a GIF theme on the owner's screen (not mentioned in their report).
- Codex: hooks, approvals and the log reader are built, but nothing was tried with the real Codex.
- The Windows base on a Mac, and any real agent on Windows. See [its notes](docs/stages/windows-base.md).
- `claude --version` from a terminal install: this Mac only has the version inside the desktop app.

## Log

| Date | What was done |
|---|---|
| 2026-12-19 | Survey of clawd-on-desk 1.7.0, architecture, plan and tools |
| 2026-12-19 | Documentation moved to English; stage 1 started |
| 2026-12-19 | Stage 1 finished: converter, pet, mouse, GPUI test, measurements and review |
| 2026-12-20 | The owner tested the pet on a Mac: real-mouse drag, right-click menu, second display, other workspace, over a fullscreen app, *Reduce Motion*, system sleep and wake. One problem: the right-click menu opened behind the pet |
| 2026-12-20 | Menu fixed: it now opens one level above the pet (`crates/platform/tests/menu.rs`) |
| 2026-12-20 | Simple menu bar icon added early at the owner's request, with the same menu as the pet. The full menus stay in stage 4 |
| 2026-12-20 | Stage 2 for Claude Code: 19 recordings of the original replayed by the core, local server, hooks with installer, 14 new drawings and the app |
| 2026-12-20 | The owner installed the hooks from the menu, ran a real Claude Code session and reported that everything worked |
| 2026-12-20 | Stage 2 merged into `main`. Codex (stage 2b) put on hold: the owner does not have it |
| 2026-12-20 | Stage 3 split into four parts; part 1 (light animation and themes) planned |
| 2026-12-20 | Stage 3 part 1 built: one clock at 12 changes per second, safer converter, themes with cache and menu, second theme *Pebble Dots*, independent review and fixes |
| 2026-12-20 | The owner ran part 1 and reported that it worked. Merged into `main` |
| 2026-12-20 | Stage 3 part 2 built: reactions, idle drawings, GIF/APNG/WebP/PNG/JPG themes, fades, display hints, own sounds, low power, independent review and fixes. Clicks and drags were checked in a copy of the app that sends mouse events to its own window. Part 3 planned |
| 2026-12-20 | Stage 3 part 2 merged into `main` |
| 2026-12-20 | The owner tried part 2 and reported that everything worked |
| 2026-12-20 | Part 3 reviewed with the owner (roam area picker now, in AppKit; movement items in the menu). Task 1: paths in `core`, a frame clock at 30 per second that only runs while the pet moves, measured |
| 2026-12-20 | Stage 3 part 3, task 2: mini mode, with Pebble's own side drawings, saved across starts. Resting in it costs 0% of our process and 5% of WindowServer |
| 2026-12-20 | Stage 3 part 3, task 3: mirrored drawings, by the original's rule (checked in 144 recorded situations), with text kept readable |
| 2026-12-20 | Stage 3 part 3, task 4: free roam, off by default, with Pebble's own walk. While on, it costs about 2.5% of our process and doubles WindowServer's share, from walking |
| 2026-12-20 | Stage 3 part 3, task 4b: the roam area, in the original's file format, chosen on a screen over the display. Nothing is left running after it closes |
| 2026-12-20 | Stage 3 part 3, task 5: gravity and throws, off by default, matching the original's paths in 24 recorded falls. Throwing costs what moving the window costs, only while the pet is in the air |
| 2026-12-20 | Stage 3 part 3, task 6: final measurements (0.04% standing, 0% in mini mode); part 4 drafted with questions for the owner |
| 2026-12-20 | The owner tried stage 3 part 3 and reported that it worked |
| 2026-12-20 | Stage 3 part 3 merged into `main` |
| 2026-12-20 | Stage 4, task 5: session HUD and attention badge, checked against recordings of the original. Pinned, the HUD costs 0.2% of our process |
| 2026-12-21 | Stage 4, task 6: terminal focus (app bundle, System Events fallback, iTerm2 tab, tmux pane), checked against 19 recorded scenes of the original. Not clicked by hand; iTerm2 and tmux not installed here |
| 2026-12-21 | Stage 4, task 7: menus grouped and translated as the original's, Hide Bubbles, Permission handling with its warning, Show/Hide Pet, meeting mode (16 recorded stories) and keep-awake while working (checked with `pmset`). Menus not clicked by hand |
| 2026-12-21 | Stage 4, task 8: global shortcuts (Carbon hot keys), the original's rules checked against 37 written combinations and 13 saved settings; Allow, Deny and the pet shortcut pressed for real on a test copy |
| 2026-12-21 | Stage 4 accepted and merged: measured with four bubbles open (23 MB, nothing above WindowServer's noise); bubbles close unanswered when the agent hangs up. The owner's real Claude Code check remains |
| 2026-12-21 | Stage 5 planned (native AppKit screens, `ui` and `settings` crates); task 1: the settings engine follows the original's schema, checked against `prefs.js` (124 keys, 71 probes, 28 normalizations, 7 rules) |
| 2026-12-21 | Stage 5 task 2: `ui` crate (tabs, controls, rules, 137 recorded words in two languages); every schema key has a control or a reason |
| 2026-12-21 | Stages 7, 8 and 10 merged into `stage-05`, one at a time. After the last merge: 623 Rust tests and 80 hook tests pass, fmt and clippy clean. The channels now name the agent that asks (stage 8 took a request without a known session for Claude Code's). The merged app ran in a temporary home: 14 MB, 0.03% of a core. Not tried in it: a permission request, any channel, any real agent or account |
| 2026-12-21 | Stage 5, task 3: the Settings window in AppKit, opened from the menus and applied to the live app; closing it does not free all the memory asked for |
| 2026-12-21 | Stage 5, task 4: the other settings take effect (one-axis walks, idle alerts per tool, Claude Code hooks kept in order, start with Claude Code, text size in bubbles and HUD), checked against the original's recorded effects; the AI tools tab shows one tool at a time. 633 Rust tests pass |
| 2026-12-21 | Stage 5, task 5: the Theme tab and *Animation & sound* (`themeOverrides`), checked against the original's recorded rules and driven in a temporary home. 645 Rust tests pass. File panels and the Trash not checked; *Animation & sound* leaves 32 MB after closing |
| 2026-12-21 | Stage 5, task 6: the Dashboard (rename, hide, terminal or folder) and quick select, checked against the original's recorded lists and names, and driven with key events in a temporary home. 658 Rust tests pass. Not used by hand |
| 2026-12-21 | Stage 5, tasks 7 and 8: the guide and the import of the original's settings, driven in a temporary home |
| 2026-12-21 | Stage 12 started: app bundle, DMG, icon, open at login, Dock icon, one copy at a time, *Disconnect from every tool…*. The packaged app ran from another folder. Not signed for other Macs |
| 2026-12-21 | Quota ring beside the pet, with its three settings. `frame_clock` could not pass: the display was off and locked, and without a display there are no frames; run it again with the display on |
| 2026-12-21 | Claude Code's status line installed from the settings, keeping the owner's; the Footprints summary per agent |
| 2026-12-21 | Installers for MiniMax Code, KiroCrew and OpenClaw, tested in temporary folders. Full check: 675 Rust tests pass, Node tests, clippy and fmt pass; `frame_clock` fails while the display is off |
| 2026-12-21 | Stage 9 built: SSH profiles, tunnel, guarded way in, hooks installed there, Settings tab. Tested against a temporary `sshd` on this Mac; not with another computer. Full check: 697 Rust tests pass, `frame_clock` too with the screen on |
| 2026-12-22 | Doctor tab with repairs, bubbles that say which tool and computer ask, permissions through Telegram and Feishu with bubbles off, reasons on remote cards, sessions of a lost SSH computer forgotten |
| 2026-12-22 | Extra pets: a window for each, with its theme, size and tools, and their Settings tab; the main pet leaves their tools alone. 12 MB with none, 14 with two. Full check: 705 Rust tests pass |
| 2026-12-22 | The Codex log reader follows subagents, questions, plans, context, titles and limits, replayed against the original's and driven with invented logs; not tried with the real Codex. Full check: 713 Rust tests pass |
| 2026-12-22 | Installer for Windows in the app's own style, with the folder, an icon on the desktop and opening with Windows; taking the app away disconnects every tool first; updates and installer share the lock, the change of files and the entry in *Installed apps*. The programs no longer need the C runtime of Visual C++. 843 Rust tests and 18 parts with windows pass on Windows, clippy clean; macOS was not compiled |
| 2026-12-22 | Updates: signed releases, a notice with the notes, *About*, and a new version that puts itself in place and goes back if it does not start. Tried on Windows with test builds: later, skip, cancel, update, a version that does not start, no answer, a changed package. The repository is public. See [releasing](docs/releasing.md) |
| 2026-12-22 | New documentation: front page, [guide](docs/README.md), gallery, architecture, events, security, themes and building, with recordings and pictures of the app and diagrams from `tools/docs-art.js`. By the owner's decision the pictures show Clawd Alive ([licensing](docs/06-licensing-and-art.md#pictures-of-the-documentation)). The example event, the answers of the server and the smallest theme were tried on an isolated copy of 0.1.1; 113 hook tests pass; no Rust changed, so its tests were not run |

## Known small problems

- A hook gives up on a post after 100 ms, as the original, so a very busy computer can lose an event.
- While the pet walks or falls, at 60 frames a second, WindowServer uses about 31% of a core and our process about 8%, above the 5% target. Moving a window costs that much on macOS; see [measurements](docs/measurements.md).

- A GIF theme that fills the window costs WindowServer about 10% of a core, above the target of 5%. See [measurements](docs/measurements.md).
- The smaller problems of part 2 are listed in [its plan](docs/stages/stage-03b.md).

- A `claude -p` run whose process ends within 2 s of its last event is not celebrated. The original, which checks processes every 10 s, usually does.
- Opening the app from a terminal and from the Finder can find different Node.js versions, and then the menu offers a repair that is not needed.
- If `settings.json` is a link, only has our hooks and the backup was deleted, removing the hooks deletes the linked file and leaves the link broken.
- While the hooks are installed, whole numbers beyond 64 bits in `settings.json` lose precision. Removing the hooks restores them if nothing else changed.
| 2026-12-22 | Focus of tabs and panes in five more terminals; the owner's own review command, tried in the app; sessions without a window decide by themselves; Doctor in Portuguese; keys in questions; the package can hold both kinds of Mac (the Intel half was not built); [parity audit](docs/parity-audit.md). 794 Rust tests and 110 hook tests pass, fmt and clippy clean |
| 2026-12-22 | SSH: our own program there while the connection lives (Codex's log without its text, and connections where forwarding is forbidden), settings of their own for a shared account, the status line, Hermes Agent, key file, port, Terminal and details. Tested with this Mac's own `ssh` and `sshd`, not with another computer |
| 2026-12-22 | The owner ran the release build and asked to merge `stage-05` into `main`: stages 5, 7, 8, 9, 10 and the package of stage 12, as far as macOS goes. The owner's checks of the parity audit are not recorded as done |
| 2026-12-22 | Motion as smooth as the original's after the owner compared both: loops at 24 changes a second, single motions and walks at 60, eyes that glide, `steps(1)` and fills during a delay, idle drawings that play between walks. [Comparison of memory and CPU](docs/comparison-with-original.md) with Clawd on Desk 1.8.0. 806 Rust tests and 113 hook tests pass, clippy clean |
| 2026-12-22 | Windows base: the workspace builds and its tests pass on Windows 11 (725 Rust tests, 113 hook tests, fmt and clippy clean but for unused dependencies of parts not built there). See [its notes](docs/stages/windows-base.md) |
| 2026-12-22 | Stage 6: the pet, every screen, terminal focus, SSH, sounds, notices, secrets and the package on Windows, at the owner's request in one go. 803 Rust tests and the hook tests pass on Windows. The macOS side was edited and not compiled. See [its notes](docs/stages/stage-06.md) |
| 2026-12-22 | The smoother motion on Windows too: its own player glides the eyes, fills during a delay and walks at 60 frames; the pet stays behind its open menu. At the owner's request `stage-06` went into `main`. 807 Rust tests and 113 hook tests pass on Windows, clippy clean; the macOS half was not compiled after the Windows work |
| 2026-12-22 | Garden UI, chosen by the owner from five proposals: a landscape, orange, the pet in the guide, the Settings and on the bubbles; Clawd Alive downloaded on the first run. 827 Rust tests and 113 hook tests pass on macOS; Windows was edited and not compiled. See [its notes](docs/stages/garden-ui.md) |
| 2026-12-22 | Performance tab: the computer, five profiles (Potato to NASA), frames a second and a switch for each animation. 836 Rust tests and 113 hook tests pass on macOS; the Linux part of `platform` compiles, Windows was edited and not compiled |
| 2026-12-22 | Screens move at 60 frames a second, with an opening for the guide; the desktop pet stays at 24. 828 Rust tests and 113 hook tests pass on macOS |
| 2026-12-22 | Garden UI on Windows from the owner's design pictures: the window's buttons at the top right over the landscape, the pet in the guide, the Settings and on the bubbles, moves, a scroll bar of ours. 829 Rust tests, 16 parts with windows and 113 hook tests pass on Windows. See [its notes](docs/stages/garden-ui.md) |
| 2026-12-22 | Packages for the Mac: a DMG with the garden, apart for Apple silicon and Intel, and a zip for both only for the updates of 0.1.1. An update and its way back tried on a Mac with test versions. 848 Rust tests and 113 hook tests pass on macOS |
| 2026-12-22 | 0.1.2 released at the owner's request: the installer for Windows and the two packages for the Mac |
| 2026-12-22 | At the owner's request: Clawd Alive comes in the packages and the installers show it ([the decision](docs/06-licensing-and-art.md#the-pet-of-the-first-run)); the end of the guide renews it; teased too much, it runs off with the cursor. Bugs reported by users: walks reach the whole area, only a fullscreen app on the pet's own display hides it, a pet left in the air falls, and windows open in front. 861 Rust tests and 113 hook tests pass on macOS; the packaged app was opened in a temporary home. **Windows was edited and not compiled.** Not tried: two displays, a real fullscreen app, real throws and clicks, the installer |
| 2026-12-22 | 0.1.3 prepared at the owner's request. On Windows, what was edited on the Mac compiles as it was: 857 Rust tests, 113 hook tests and clippy pass, and the real installer went through installing, updating, moving and taking away in a temporary account. The window that takes the app away starts on *Keep it*, as a key meant for another window had removed a test copy. Not tried on Windows: the tantrum by hand, two displays, a real fullscreen app |
| 2026-12-22 | 0.1.3 released at the owner's request, after they tried it. GitHub had no macOS machine free, so the Mac packages were built from the tag on the owner's Mac, joined with the Windows ones of the workflow and signed there. Signature, sizes and hashes were checked in the draft, and the public `update.json` is the signed one. Nobody opened the Intel package |
| 2026-12-22 | At the owner's request, after 0.1.3: Clawd Alive loses its temper again as easily as the first time (it ignored everything for a minute after each tantrum), *Settings › Pet › Patience* says how much it takes, and the Theme tab shows every pet moving in a row that scrolls sideways, in place of the list. 866 Rust tests and 113 hook tests pass on macOS, clippy clean; Settings on Theme used 39 MB with six pets, in a debug build. **Windows was edited and not compiled**: its new row (`crates/platform/src/windows/gallery.rs`) was only type-checked on a Mac against a stand-in. Not tried: a second tantrum by hand, the row by day |
| 2026-12-25 | *Throw across displays*, part of gravity and off until chosen (`gravityAcrossDisplays`, a key of our own): a thrown pet goes on into the next display, as the system arranges them (`crates/core/src/crossing.rs`). In Settings the Gravity row opens to show it (`Page::folds`), closed at first, and it is pale while gravity is off. 870 Rust tests pass on Windows, clippy clean; the macOS half was only type-checked; tried with two displays side by side of the same size, both ways. Not tried: other scales, one display over the other, macOS. Seen and left: on Windows a throw is sometimes lost, as `CursorMonitor` can see the button up before `WM_LBUTTONUP` and ends the drag as cancelled |
| 2026-12-26 | At the owner's request: the language is picked from a menu (`Input::Menu`), and Clawd Alive's tantrums grow (`Outburst` in `core`, `app/tantrum/moves.rs`): a warning with steam, stamping its feet, crashing a conjured car with the mouse in its boot (`app/tantrum/car.rs`; the drawings come from `tools/draw-car.py`), running off with the mouse, an explosion, and a sulk under a rain cloud. It starts over after that or after 2 minutes in peace. In a debug build `clawd-native tantrum stomp` plays one part, and with `CLAWD_HANDS_OFF=1` it leaves the mouse alone. **Windows was edited and not compiled** (the menu; the tantrums use what was there) |
| 2026-12-26 | 0.1.4 prepared at the owner's request. Updates come from `clawd-native` and from `ClawdNative`, its next name (`REPOSITORIES` in `crates/updates`); versions up to 0.1.3 know only the first. 889 Rust tests and 113 hook tests pass on macOS, clippy clean. Not tried: the change of name itself, which is only tested against a stand-in for GitHub |
| 2026-12-29 | At the owner's request: accessories (`crates/theme/src/wear.rs`). Eight hats and a cigarette with smoke, drawn for this project by `tools/draw-accessories.py`; the hats of Halloween, Christmas and New Year, off until chosen; and Clawd Alive's outlaw drawing, now and then with the western hat and the cigarette on. They are chosen in *Settings › Theme* and in the pet's menu, only for themes that say where they go: Clawd Alive does, the Pebbles do not. Themes are converted again once (`CONVERTER` 5; 3 s for Clawd Alive). 913 Rust tests pass on macOS, clippy clean. Seen on macOS: the hat and the cigarette on all the drawings, composed outside the app; the wizard hat, the cigarette and a colour in the app, and the rows of the Theme tab. **Windows was edited and not compiled**: its player leaves the colours of what is worn alone, the rest is shared. Not tried: clicking the new rows and menu items in the app, a real holiday, the outlaw drawing in the app, mini mode in the app |
| 2026-12-29 | Accessories tried on Windows, in a packaged copy with a temporary home driven by window messages: the eight hats and the cigarette in five states and mini mode, the menu, Settings, an old theme cache and a first run. 910 Rust tests and 113 hook tests pass, clippy clean; 1.5% of a core with the western hat and the cigarette, 0.8% without (one sample of 30 s each). Not tried: a real holiday, the outlaw drawing, a second display. 0.1.5 prepared at the owner's request |
