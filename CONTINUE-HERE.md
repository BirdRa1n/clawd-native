# Continue here

**Last updated:** 2026-12-20

## Status

- [x] Stage 0: survey, plan and repository
- [x] Stage 1: native test pet (merged into `main`; three small checks by the owner remain)
- [x] Stage 2, Claude Code: core, server, hooks and app (the owner's real session worked; removing the hooks from the real `settings.json` is still to be checked)
- [ ] Stage 2b: Codex (**on hold**: the owner does not have Codex to test it)
- [ ] **Stage 3: themes and character** (parts 1 and 2 are merged into `main`; part 3, movement, is built on `stage-03c` and checked by the owner)
- [ ] Stages 4 to 12

**Next action:** the owner tried [part 3](docs/stages/stage-03c.md) and reported that it worked. It is built on the branch `stage-03c`, not pushed or merged: merging into `main` needs the owner's OK. Then the owner answers [part 4](docs/stages/stage-03d.md) starts; its questions are answered (no accessories yet, a Size submenu, fullscreen with SkyLight, art only made replaceable). The cut at a border between two displays was only tested in `core`, since this machine has one display. The owner answered its questions: *Mini Mode*, *Free Roam* and *Gravity* are menu items, with roam and gravity off by default. Task 1 (the mover) is done: moving the window costs about 6% of our process and 22% of WindowServer at 30 frames per second, but only while the pet moves ([measurements](docs/measurements.md)). Still open from [part 1](docs/stages/stage-03.md): the comparison of 12 and 24 changes per second (task 1, step 5). Do not start [stage 2b](docs/stages/stage-02b.md) until the owner asks for it. Still open from stage 2: when the owner removes the hooks, compare `settings.json` with the earlier copy ([stage 2](docs/stages/stage-02.md), task 6, step 5).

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

To see the pet on a Mac:

```bash
cargo run --release -p desktop
```

Right-click it, or use its icon in the menu bar, to sleep, mute, change the theme, install or remove the Claude Code hooks, and quit.

To run every test:

```bash
cargo test --workspace
node --test hooks/test/*.test.js
```

To try it without touching your own settings, start it with another home folder that has a `.claude` folder inside, for example `HOME=/some/folder cargo run --release -p desktop`.

## Message for a new agent

> Read `AGENTS.md` and `CONTINUE-HERE.md`. Continue from the next open task in the current stage plan. Work one task at a time, test before marking it done, make one commit per task and update `CONTINUE-HERE.md` when you stop.

## Working rules from the owner

- Talk to the owner in Brazilian Portuguese. Write commits and documents in English.
- No AI co-author or "generated with" lines in commits.
- Merging into `main` and pushing need the owner's OK each time.
- Keep the repository private, and copy no artwork or sounds from the original.
- Tests never touch the real `~/.claude` or `~/.clawd`.
- The owner runs the app from `target/release`. Build elsewhere with `CARGO_TARGET_DIR` while it is open.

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
- There are no screenshots.
- The resource use of the full original app was not measured.

- Removing the hooks from the owner's real `settings.json`. It was tested in a temporary home.
- A real `/design` command in Claude Code, and a GIF theme on the owner's screen (not mentioned in their report).
- Codex: nothing is built yet (stage 2b, on hold).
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

## Known small problems

- While the pet moves, WindowServer uses about 22% of a core and our process about 6%, above the 5% target. Moving a window costs that much on macOS; see [measurements](docs/measurements.md).

- A GIF theme that fills the window costs WindowServer about 10% of a core, above the target of 5%. See [measurements](docs/measurements.md).
- The smaller problems of part 2 are listed in [its plan](docs/stages/stage-03b.md).

- A `claude -p` run whose process ends within 2 s of its last event is not celebrated. The original, which checks processes every 10 s, usually does.
- Opening the app from a terminal and from the Finder can find different Node.js versions, and then the menu offers a repair that is not needed.
- If `settings.json` is a link, only has our hooks and the backup was deleted, removing the hooks deletes the linked file and leaves the link broken.
- While the hooks are installed, whole numbers beyond 64 bits in `settings.json` lose precision. Removing the hooks restores them if nothing else changed.
- Starting the app twice gives two pets, and only the last one gets the events. A single instance comes with the settings.
- The drawings are read from the build folder, so the program only runs on the computer that built it, until packaging (stage 12).
