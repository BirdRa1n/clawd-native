# Continue here

**Last updated:** 2026-12-20

## Status

- [x] Stage 0: survey, plan and repository
- [x] Stage 1: native test pet (merged into `main`; three small checks by the owner remain)
- [x] Stage 2, Claude Code: core, server, hooks and app (the owner's real session worked; removing the hooks from the real `settings.json` is still to be checked)
- [ ] Stage 2b: Codex (**on hold**: the owner does not have Codex to test it)
- [ ] **Stage 3: themes and character (next)**
- [ ] Stages 4 to 12

**Next action:** review [docs/stages/stage-03.md](docs/stages/stage-03.md) with the owner, then start its task 1. Stage 3 has four parts, and this file plans the first. Do not start [stage 2b](docs/stages/stage-02b.md) until the owner asks for it. Still open from stage 2: when the owner removes the hooks, compare `settings.json` with the earlier copy ([stage 2](docs/stages/stage-02.md), task 6, step 5).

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

Right-click it, or use its icon in the menu bar, to sleep, install or remove the Claude Code hooks, and quit.

To run every test:

```bash
cargo test --workspace
node --test hooks/test/*.test.js
```

To try it without touching your own settings, start it with another home folder that has a `.claude` folder inside, for example `HOME=/some/folder cargo run --release -p desktop`.

## Message for a new agent

> Read `AGENTS.md` and `CONTINUE-HERE.md`. Continue from the next open task in the current stage plan. Work one task at a time, test before marking it done, make one commit per task and update `CONTINUE-HERE.md` when you stop.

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

## Known small problems

Found in the stage 1 review and left for stage 3, before other themes are accepted:

- Converter: artwork far outside the viewBox makes the file fail; about 20,000 nested groups overflow the stack; `rotate(720deg) translateX()` becomes spinning in place; `visibility: visible` ignores the element's own opacity; `url('#id')` with single quotes is dropped; `!important` has no priority.
- Playback: very short finite tracks can get steps out of order; a fade can stop at 3% instead of 0; a viewBox that is not square is stretched.
- **The working animation costs about 7.5% of a core in WindowServer**, over the 5% target. Cause found: the parts of a drawing change at different moments, up to 60 times per second with many sessions. Fixed in task 1 of [stage 3](docs/stages/stage-03.md). See [measurements](docs/measurements.md).
- A `claude -p` run whose process ends within 2 s of its last event is not celebrated. The original, which checks processes every 10 s, usually does.
- Opening the app from a terminal and from the Finder can find different Node.js versions, and then the menu offers a repair that is not needed.
- If `settings.json` is a link, only has our hooks and the backup was deleted, removing the hooks deletes the linked file and leaves the link broken.
- While the hooks are installed, whole numbers beyond 64 bits in `settings.json` lose precision. Removing the hooks restores them if nothing else changed.
- Starting the app twice gives two pets, and only the last one gets the events. A single instance comes with the settings.
- The drawings are read from the build folder, so the program only runs on the computer that built it, until packaging (stage 12).
