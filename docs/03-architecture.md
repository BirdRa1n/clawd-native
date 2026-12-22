# 03. Architecture

**Status:** pet part accepted after stage 1; process for the screens awaits the owner. **Date:** 2026-12-19.

## Decision

One Rust application with three parts:

1. **Rust core**, no UI: local server, states, sessions, permissions, agents, settings and remote channels.
2. **Native pet per system**, because it is always on screen and sets the idle cost.
3. **Screens in GPUI** (bubbles, HUD, dashboard, settings), created on open and destroyed on close.

Agent hooks stay in JavaScript: they only run when called and the format already works with the tools.

## Why not the alternatives

| Option | Reason |
|---|---|
| Keep Electron | Two windows already took 190 MB in the test below |
| Tauri | Still uses a system browser; in the test it used more CPU than Electron |
| Everything in GPUI | No click-through window support found in the public docs |
| Separate Swift + C# | Best native result, but every screen is written twice |
| Slint, egui, iced | Fallbacks for the screens if GPUI fails in stage 1; core and pet do not change |

### Reference test

Measured on an 8 GB M1 Mac, one run per scenario. These are test windows, **not the full application**, with Electron 45.8.2 (upstream uses 41.10.4).

| Scenario | Electron | System browser |
|---|---|---|
| RAM, 2 windows | 190 MB | 74 MB |
| RAM, 4 windows | 224 MB | 99 MB |
| CPU, free-running animation | 24.6% | 28.9% |
| CPU, capped at 24 fps | 15.8% | 21.0% |
| CPU, paused animation | 0.1% | 0.0% |

A simple native window with a GIF used 10 MB and 5.2% CPU.

**Conclusion:** capping frames and pausing animation matters as much as changing technology.

## Resource targets

These are project targets, not forecasts. Measure on the same machine, in a release build.

| Situation | Target |
|---|---|
| Pet only, animating (prototype) | < 40 MB and < 5% of one core |
| Pet only, sleeping | < 0.5% of one core |
| Full app, no screens open | < 80 MB |
| Dashboard or Settings open | < 150 MB |
| 10 min after closing screens | within 10 MB of the earlier value |

### Stage 1 result

Details in [measurements.md](measurements.md).

- **Pet targets met:** 9.2 MB and about 3.3% of one core while animating, all of it in WindowServer. Asleep, our process uses 0.00% and the WindowServer increase is below what we can measure.
- **Animation is played as steps**, at most 24 per second, only when something moves half a pixel. Smooth Core Animation cost about 17% of a core in WindowServer.
- **GPUI coexists with the pet**, but it has to own the application object: its main loop runs and the pet starts inside it.
- **GPUI keeps about 11 MB** after the first screen closes. The limit was 10 MB, so the stage 1 rule points to a separate process for the screens.

**Open for the owner, before stage 4:** follow that rule, or accept one process. One process is recommended: the extra 11 MB does not grow, the total of 21 MB is far below the 80 MB target, and a separate process needs its own messages, start-up and failure handling for every screen. Its drawback: a GPUI crash also takes the pet down. Repeat the measurement with a real screen either way.

## Modules

```text
crates/
  core/            states, sessions, priorities, timings (no I/O)
  settings/        schema, migration, writing and validation
  server/          local HTTP and runtime.json
  agents/          registry, installers, log readers
  permissions/     queue, decision, automation and review
  remote/          Telegram, Feishu, Slack, phone, Discord
  ssh/             profiles, tunnel, remote install and WSL
  insights/        quotas, footprints and history
  anim/            animation format and sampling over time
  theme/           theme.json, validation and sanitising
  platform/        interfaces + macOS, Windows and Linux
  ui/              GPUI screens and en/pt-BR strings
apps/desktop/      executable that wires everything
apps/setup/        installer for Windows, with the package of the app in it
tools/svg2anim/    converts SVG into the animation format
hooks/             agent JavaScript scripts
```

Create each module only in the stage that needs it.

**Dependency rules:** `core` depends on no other module. `ui` and `platform` do not know each other. Only the programs in `apps/` connect the parts.

## Flow

```text
hook/log → server or agents → core → session snapshot → pet, HUD, dashboard, phone, Discord
permission request → server → permissions → bubble and remote channels → first valid decision → agent
```

- `core` takes events and the current time and returns effects, so timings are tested without waiting.
- The session snapshot is immutable and versioned.
- Only `settings` writes preferences.

## Animation

- The converter turns each SVG into **layers** and **timelines** (`transform`, `opacity`, `visibility`).
- macOS uses Core Animation, in steps (see the stage 1 result). Windows draws layered windows by itself ([stage 6](stages/stage-06.md)). Both read the same format.
- 47 SVGs animate only those properties. The 27 Cloudling ones carry script and must be redone or turned into frames. Calico uses APNG. Details in [assets.md](catalog/assets.md).
- Eyes, body and shadow are named layers moved by the cursor.
- User themes go through the same converter. Anything unsupported becomes a still image with a warning; never script.

## Open decisions

| Question | How to decide | Stage |
|---|---|---|
| Screens in the same process as the pet? | **Decided in stage 5:** native AppKit windows in the same process; see [stage 5](stages/stage-05.md) | before 4 |
| Text input with dead keys and IME in GPUI | **Retired in stage 5:** the screens use the system's text fields | 4 |
| GPUI is not at version 1.0 | Pin the exact version and isolate it in `ui` | 1 |
| Pet layers on Windows | **Decided in stage 6:** a layered window drawn by the program; see [stage 6](stages/stage-06.md) | 6 |
| Wayland: position and click-through | Test per environment; XWayland as fallback | 11 |
| Scripts in Cloudling themes | Layers or frames, after measuring | 3 |

## Rules that must not change

1. The hook server listens on `127.0.0.1` only. The phone page is another server, off by default.
2. A channel failing, stalling or dropping never approves or denies a request.
3. Do Not Disturb does not decide for the user; it hands the question back to the agent.
4. We only change our own entries in the user's configuration.
5. Pausing an agent does not remove the integration.
6. The list of agents with automatic approval is explicit.
7. Footprints store no content, paths or names. "Not measured" is not zero.
8. Keys live in the system vault, never in preferences.
9. Hooks depend only on Node and registered helpers.

The full list is in [AGENTS-original.md](../reference/upstream-docs/AGENTS-original.md).

## Living alongside the original

During development use the folder `~/.clawd-native/`, another server name and another hook marker. Never write to `~/.clawd/`. Preference import comes in stage 5.
