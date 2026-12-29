# Architecture

<picture><source media="(prefers-color-scheme: dark)" srcset="media/art/crates-dark.svg"><img src="media/art/crates-light.svg" width="100%" alt="The desktop app connects thirteen crates: some hear the tools, some decide, some show and some reach out"></picture>

Clawd Native is **one Rust program**. It hears what the coding agents do, decides what matters, and shows it with the windows and drawing of each system. The hooks that the agents run are small JavaScript files, because the tools already work with that format and they only run when called.

## The way of an event

<picture><source media="(prefers-color-scheme: dark)" srcset="media/art/flow-dark.svg"><img src="media/art/flow-light.svg" width="100%" alt="An event goes from the agent through a hook to the local server, the core and the pet; your answer goes back the same way"></picture>

1. The agent runs a **hook**, or writes to a log that the app reads (Codex).
2. The hook sends a small JSON to the **server** on `127.0.0.1`. It waits at most 100 ms, so the agent never waits for the pet.
3. The server checks it and gives the app an event.
4. The **core** receives the event and the current time, updates the sessions and returns *effects*: show this state, play this sound, wake me at this time.
5. The app carries them out: pet, list, Dashboard, phone, Discord.

A permission request goes the same way, but its connection stays open until there is an answer, or until there will not be one. [The format of it all](events.md).

## The crates

| Crate | What it is for |
|---|---|
| [`core`](../crates/core) | Sessions, priorities, timings, reactions, movement, permission rules. **Pure**: no files, network, clock or screens |
| [`settings`](../crates/settings) | The 124 settings: types, limits, migration. The only one that writes them |
| [`server`](../crates/server) | The local HTTP server, `runtime.json` and the separate entrance for SSH |
| [`agents`](../crates/agents) | The table of 29 tools, installers for their formats, log readers |
| [`remote`](../crates/remote) | SSH profiles, tunnels and installation on the other computer |
| [`theme`](../crates/theme) | `theme.json`: checks, fallbacks, import, tints, conversion |
| [`anim`](../crates/anim) | The animation format, and what it looks like at a given time |
| [`platform`](../crates/platform) | What is different in each system: windows, drawing, terminals, displays. Also the landscape of the screens |
| [`ui`](../crates/ui) | Describes every screen, in English and Brazilian Portuguese. Draws nothing |
| [`channels`](../crates/channels) | Telegram, Feishu, Slack, phone, Discord, ntfy, and the vault for secrets |
| [`extras`](../crates/extras) | Quotas, footprints, recent sessions, several pets, theme catalogue |
| [`doctor`](../crates/doctor) | Checks that never change anything, and the report |
| [`updates`](../crates/updates) | Signed versions: check, download, replace, go back |
| [`apps/desktop`](../apps/desktop) | The program, which connects the others |
| [`apps/setup`](../apps/setup) | The installer for Windows, with the package of the app in it |

Around them: [`hooks/`](../hooks) has the scripts that the tools run, [`tools/svg2anim`](../tools/svg2anim) turns SVG into the animation format, and `tools/record-*.cjs` record how the original behaves, for the tests.

**Rules of dependency:** `core` depends on no other crate. `ui` and `platform` do not know each other. Only the programs in `apps/` connect the parts.

### Why the core is pure

It takes the time as an argument. A test can make ten minutes go by in a microsecond, and replay what the original did, step by step.

## The pet

Each drawing is converted once into **layers** and **timelines** of position, opacity and visibility, and kept in a cache. Eyes, body and shadow are layers with names, so that they can follow the cursor.

| | macOS | Windows |
|---|---|---|
| Window | AppKit, transparent; clicks beside the drawing go through | A layered window, the same |
| Drawing | Core Animation, by WindowServer | By the program itself |
| Pace | In steps, up to 24 a second in the *Balanced* profile | The same |

**Playing in steps is what makes it light.** With smooth Core Animation, WindowServer used about 17% of a core in the first prototype. In steps, and only when something moves at least half a pixel, it was about 3%.

## The screens

Settings, Dashboard, guide and bubbles use the controls of the system: AppKit on macOS and Win32 on Windows. The `ui` crate says what a tab has, `platform` turns it into controls. They are made when they open and destroyed when they close.

The first plan was to use GPUI for them. It left more memory behind than wanted, and native controls bring text input and accessibility with them, so it was dropped in [stage 5](stages/stage-05.md).

## Why not something else

| Option | Why not |
|---|---|
| Electron | Two test windows already took 190 MB |
| Tauri | The browser of the system; in the test it used more processor than Electron |
| One program in Swift and another in C# | The best of each system, but everything written twice |

Measured on an M1 Mac with 8 GB, one run for each case. They were test windows, not the whole app.

| | Electron | Browser of the system |
|---|---|---|
| Memory, 2 windows | 190 MB | 74 MB |
| Memory, 4 windows | 224 MB | 99 MB |
| Processor, free animation | 24.6% | 28.9% |
| Processor, up to 24 frames a second | 15.8% | 21.0% |
| Processor, animation paused | 0.1% | 0.0% |

## Targets

Goals, not promises. They are measured in a release build. [Results](measurements.md).

| Situation | Target | |
|---|---|---|
| Pet only, animated | < 40 MB, < 5% of a core | Memory met. Processor: not settled |
| Pet only, asleep | < 0.5% of a core | Met |
| Whole app, no screens | < 80 MB | Met |
| Dashboard or Settings open | < 150 MB | Met |
| 10 minutes after closing them | within 10 MB of before | **Not met** on a Mac: 25 to 32 MB, for a limit of 23 |

## Rules that must not change

1. The server for hooks listens on `127.0.0.1` only. The phone's page is another server, off by default.
2. A channel that fails, stalls or drops never approves or denies a request.
3. Do Not Disturb does not decide for the user; it hands the question back to the agent.
4. We only change our own entries in the user's configuration.
5. Pausing an agent does not remove the integration.
6. The list of agents with automatic approval is explicit.
7. Footprints store no content, paths or names. "Not measured" is not zero.
8. Keys live in the system vault, never in preferences.
9. Hooks depend only on Node and registered helpers.

The original's full list is in [AGENTS-original.md](../reference/upstream-docs/AGENTS-original.md).

## Beside the original

Both apps can run at the same time. This one has its own folder (`~/.clawd-native/`), ports, server name and mark in the hooks. It never writes to `~/.clawd/`.

## What the pet wears

An accessory is layers added to the drawing (`crates/theme/src/wear.rs`), so neither player knows about it, except to leave its colours alone. `svg2anim` keeps, in `Clip::anchors`, the motion around each element a theme says accessories follow; the accessory goes inside a copy of those layers and moves with them, at no cost of ours.

## Open

| Question | |
|---|---|
| An editor extension of our own | Tabs of VS Code and Cursor need the original's |
| Scripts in the drawings of Cloudling themes | Shown as still pictures |
| Linux: position and click-through on Wayland | Stage 11, not started |

How each decision was reached is in the [plan](04-plan.md) and in the [notes of each stage](stages).

---

<div align="center">

[**Documentation**](README.md) · [Events and protocol](events.md) →

</div>
