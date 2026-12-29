# Measurements

Record results here with the date, machine and exact command.

## SVG converter coverage (2026-12-19)

`svg2anim --check ../clawd-on-desk/assets/svg`, in memory only, upstream commit `e911c8b0`.

| Result | Files |
|---|---|
| No warnings | 36 |
| Plays, with one approximated blend | 2 |
| Loses something (SMIL, `var()`, `fill`, clip around moving parts, turn after uneven scale, `:hover`) | 12 |
| Failed | 0 |

This counts warnings. It does not compare the motion with a browser frame by frame.

## Cost of playing an animation in WindowServer (2026-12-19)

MacBook with M1, 8 GB, macOS 27.2.1, built-in display, other apps open. One 128-point pet breathing and blinking. Each line is 3 to 5 alternating 12 s windows with and without the pet. Numbers are the WindowServer increase in % of one core; our own process stayed at 0%.

| Playback | Increase |
|---|---|
| Paused | 0 |
| Smooth Core Animation, with or without `preferredFrameRateRange` 12–24 | about 17 |
| Fixed steps, 24 per second | about 7 |
| Fixed steps, 12 per second | about 4 |
| Fixed steps, 6 per second | about 3 |
| **Chosen: 24 fps grid, only steps that move half a pixel** | **about 3** |

Lessons: the frame rate range is not enforced on this display, and looking only at our own process hides the real cost.

## Stage 1 prototype (2026-12-19)

Same machine, release build, one 128-point pet. `tools/measure.sh <pid> 60`, 30 s after launch, three rounds; median shown. CPU is in % of one core.

| State | Memory | Our process |
|---|---|---|
| Animating | 9.2 MB | 0.00% |
| Asleep | 9.3 MB | 0.00% |
| Hidden | 9.6 MB | 0.00% |

WindowServer increase, seven alternating 12 s windows with and without the pet:

| State | Median | Range |
|---|---|---|
| Animating | 3.3% | 1.6 to 5.8% |
| Asleep | 0.8% | -0.9 to 1.7% |

One measuring step is about 0.8%, so the asleep result cannot be told apart from zero, nor can it prove the 0.5% target for WindowServer. The machine was in use during the rounds. In round 2 someone clicked the pet, and our process reached 0.53%.

### GPUI next to the pet

`prototype cycle 60 60 1` and `prototype cycle 3 4 10`, one run each, with a 100-row list and a text field.

| Moment | Memory |
|---|---|
| Before the first screen | 9.8 MB |
| Screen open | 28 MB |
| 1 min after closing | 21 MB |
| 10 min after closing | 21 MB |
| During 10 open and close cycles | 28 to 32 MB |
| 30 s after the 10 cycles | 21 MB |

About 11 MB stays after the first screen closes. It does not grow with more screens, so it looks like a cache, not a leak. The pet kept animating and the app in front kept the focus. The executable grows from 0.7 to 8.8 MB.

Not measured: several pets, other displays, battery use, energy impact, CPU while the cursor moves.

## Stage 2 app (2026-12-20)

Same machine, on battery and in use, release build of commit `54ca70a`, `HOME` set to a temporary folder. `tools/measure.sh <pid> 45`, 20 s or more after launch, three rounds; median shown, range in brackets. "Working" is one session running a tool, reported through the real hook.

| State | Memory | Our process |
|---|---|---|
| Working | 11 MB | 0.67% (0.00 to 0.87) |
| Idle, right after a turn | 11 MB (one round 18) | 0.67% (0.60 to 1.98) |
| Asleep (`clawd-native asleep`) | 11 MB | 0.00% (0.00 to 0.04) |

Asleep is 0%. Awake, the pet's eyes follow the cursor, which probably explains the rest; it was not measured apart.

WindowServer increase while working, seven alternating 12 s windows with and without the pet: **median 7.5%, range -0.9 to 8.3%**. That misses the target of 5%. The idle animation cost 3.3% in stage 1. The working drawing moves more parts at once, and has not been tuned.

## Stage 3, part 1 (2026-12-20)

Same machine, in use. `tools/measure.sh compare 4 8 clawd-native show <state>`: WindowServer increase in % of one core, four rounds with and without the pet. "Before" is commit `f0cfc4d` (24 steps per second, each part on its own), "after" is `5032fb0` (one clock at 12).

| Drawing | Before: median (range) | After: median (range) |
|---|---|---|
| idle | 1.9 (1.2 to 7.5) | 1.2 (-1.2 to 5.0) |
| working, 1 session | 3.1 (1.2 to 3.8) | 1.2 (-1.2 to 3.8) |
| working, 3 sessions | 3.8 (2.5 to 5.0) | 3.1 (2.5 to 3.8) |
| juggling, 2 subagents | 4.4 (3.8 to 7.5) | 1.2 (0.0 to 2.5) |
| error | 3.1 (0.0 to 7.5) | 2.5 (0.0 to 2.5) |

Every median is below the target of 5%. One measuring step is about 1.2%, and with four rounds most ranges overlap, so only *juggling* is clearly lighter. The old version also measured lower than the 7.5% of stage 2, so days and other apps change the numbers: compare only within this table.

The app itself, release build, `tools/measure.sh <pid> 20`, three rounds:

| State | Memory | Our process |
|---|---|---|
| Idle | 11 MB | 0.00% (one round 0.15) |
| Working | 11 MB | 0.00% (one round 0.05) |
| Asleep | 11 MB | 0.00% (one round 0.05) |
| Right after converting an outside theme | 12 MB | 0.00% |

The cursor hardly moved during these rounds, so the cost of the eyes is not in them.

## Stage 3, part 2 (2026-12-20)

Same machine, in use, release build of the branch `stage-03b`. `tools/measure.sh <pid> 10` three times from 12 s after the start, and `tools/measure.sh compare 5 8` for WindowServer (median and range, in % of one core). The GIF themes come from `cargo run --release -p theme --example gif_theme -- <folder> <frames>`: 480 by 480 pixels that fill the window, the worst case.

| Idle pet | Memory | Our process | WindowServer increase |
|---|---|---|---|
| Pebble | 11 MB | 0.00 to 0.10% | 3.8 (2.5 to 5.0) |
| GIF, 120 frames | 46 MB | 0.00% | 10.0 (8.8 to 10.0) |
| GIF, 12 frames | 22 MB | 0.00% | 7.5 (0.0 to 13.8) |
| Asleep, Pebble, includes the first 5 s of motion | not measured alone | 0.00% (with the 12-frame theme) | 1.2 (0.0 to 2.5) |

Memory meets the target of 60 MB at rest. **A GIF that fills the window misses the 5% target for WindowServer**: every change redraws the whole window. The area seems to cost more than the number of frames, but the 12-frame result is noisy. Pets in GIFs are usually smaller than the window.

With an earlier limit of 32 MiB of pixels per file instead of 28, the 120-frame theme took 63 MB after several changes of state, with a peak of 95 MB while two drawings faded into each other. This was not repeated with the final limit.

Converting a theme of three 600-frame GIFs takes 7.4 s and at most 219 MB, in the second process, which then ends.

## Stage 3, part 3: moving the window (2026-12-20)

Same machine, in use, release build of the branch `stage-03c` with a temporary loop that walks the Pebble pet 400 points back and forth at 80 points per second, without pause. `HOME` set to a temporary folder. `tools/measure.sh <pid> 10` three times from 4 s after the start, and `tools/measure.sh compare 4 8` for WindowServer (median and range, in % of one core).

| Frames per second while moving | Memory | Our process | WindowServer increase |
|---|---|---|---|
| 60 (the display's own rate) | 11 to 12 MB | 7.7 to 8.4% | 31.2 (30.0 to 32.5) |
| **30 (chosen)** | 11 to 12 MB | 6.2 to 6.5% | 22.5 (21.2 to 25.0) |
| 30, without moving the click window | 11 to 12 MB | 5.6 to 5.7% | not measured |

Almost all of it is the cost of moving a window: our process spends it in Core Animation commits and in calls to the window server, not in our code. The click window is a small part. **Both numbers are above the 5% target, but only while the pet walks**: the frame clock stops with the movement, and free roam is off by default and pauses 4 s between walks. A layer that moves inside a window the size of the display would avoid moving windows, but would keep a large transparent window over the desktop; not tried.

### Mini mode (2026-12-20)

Release build, `HOME` set to a temporary folder whose settings put the Pebble pet in mini mode at the right edge. `tools/measure.sh <pid> 20` from 6 s after the start, and `tools/measure.sh compare 3 10`.

| Pet resting in mini mode | Memory | Our process | WindowServer increase |
|---|---|---|---|
| Pebble, right edge | 11 MB | 0.00% | 5.0 (5.0 to 6.0) |

The cursor is watched while in mini mode, also during Do Not Disturb, so the pet can peek. Walking in and peeking cost what moving the window costs, measured above, for at most a few seconds.

Mirrored at the left edge, same method: 11 MB, 0.00% of our process, WindowServer increase 5.0 (4.0 to 13.0). Turning the drawing costs nothing while it rests.

### Free roam (2026-12-20)

Release build, Pebble, `tools/measure.sh <pid> 30` from 2 s after the start, one round each. With roam on, the pet walked for about half of the time.

| | Memory | Our process | WindowServer, total |
|---|---|---|---|
| Free roam on | 12 MB | 2.50% | 15.3% |
| Free roam off | 11 MB | 0.03% | 7.7% |

The cost is that of moving the window, measured above, while the pet walks. Free roam is off by default.

### Roam area picker (2026-12-20)

Release build, Pebble, `tools/measure.sh <pid> 10`, one round each: from 2.5 s after the picker opened, then from 2 s after it closed.

| | Memory | Our process | WindowServer, total |
|---|---|---|---|
| Picker open | 25 MB | 1.70% | 20.0% |
| 10 s after it closed | 21 MB | 0.00% | 7.0% |

The picker draws only when the selection or the cursor's grip changes. The memory it took is partly kept after closing.

### Gravity (2026-12-20)

Release build, Pebble, gravity on, `tools/measure.sh <pid> 20`, one round each.

| | Memory | Our process | WindowServer, total |
|---|---|---|---|
| A throw every 2.5 s | 12 MB | 4.00% | 24.5% |
| At rest | 11 MB | 0.00% | 7.0% |

The cost is that of moving the window, measured above, while the pet is in the air. Gravity is off by default.

### End of stage 3 part 3 (2026-12-20)

Release build of `aa586dd`, Pebble, `tools/measure.sh <pid> 25`, one round each, in one run of the app.

| | Memory | Our process | WindowServer, total |
|---|---|---|---|
| Standing | 12 MB | 0.04% | 6.8% |
| Free roam on | 12 MB | 2.72% | 15.2% |
| Resting in mini mode | 12 MB | 0.00% | 6.4% |

### End of stage 3 part 4 (2026-12-20)

Release build of `4c3c8e1`, Pebble standing, `tools/measure.sh <pid> 8`, one round each, a fresh start for each row. WindowServer varied with another app on screen.

| | Memory | Our process | WindowServer, total |
|---|---|---|---|
| No colour | 12 MB | 0.00% | 13.8% |
| Midnight | 14 MB | 0.00% | 16.3% |
| Gold | 14 MB | 0.12% | 17.5% |
| Vaporwave | 14 MB | 0.00% | 15.0% |
| Matcha | 14 MB | 0.25% | 15.0% |
| Monochrome | 14 MB | 0.12% | 15.0% |
| Size 6% (87 pt) | 12 MB | 0.50% | 10.0% |
| Size 18% (260 pt) | 12 MB | 0.00% | 11.3% |
| Hidden behind a fullscreen app | 13 MB | 0.50% | 3.8% |
| A theme with dark drawings, dark | 13 MB | 0.00% | 9.0% |

A colour costs about 2 MB, the coloured copy of the pictures; it costs nothing while the pet moves.

### HUD and badge (2026-12-20)

Release build, Pebble, three sessions at work, `tools/measure.sh <pid> 12`, one round each. WindowServer varied with other apps on screen.

| | Memory | Our process | WindowServer, total |
|---|---|---|---|
| Badge, no HUD | 17 MB | 0.00% | 35.0% |
| HUD pinned | 16 MB | 0.17% | 22.5% |
| HUD pinned, with the time counting seconds | 20 MB | 1.83% | 20.8% |

The HUD is only drawn again when its words change. The time is off by default, and counts whole minutes after the fifth.

### Bubbles open (2026-12-21)

Release build, a test copy, four requests sent by `curl` and left waiting: two tools, a question and a 60-line plan (six windows with the pet). Three samples of `ps` 3 s apart; WindowServer measured again with the app closed.

| | Memory | Our process | WindowServer, total |
|---|---|---|---|
| Four bubbles open | 23 MB | 0.0 to 3.9% | 29 to 34% |
| Pet only, after the agent hung up | 17 MB | 0.0% | 37.5 to 43.8% |
| App closed | | | 36.6 to 42.5% |

WindowServer was busy with other apps the whole time; the app adds nothing that shows above that. When the requests gave up, every bubble closed and no answer was sent.

### Other agents and Codex's log (2026-12-21)

Release build of `909a067`, started as `clawd-native asleep` in a temporary home that holds an empty `~/.codex/sessions` folder, so the Codex log reader runs (its thread was seen with `sample`). `tools/measure.sh <pid> 10`, one round each. Then a script appended a rollout line about 9 times a second (a turn of four records, again and again).

| | Memory | Our process | WindowServer, total |
|---|---|---|---|
| Idle, log reader looking every 1.5 s | 13 MB | 0.10% | 37.0% |
| Codex log growing about 9 lines a second | 13 MB | 0.10% | 28.0% |

The reader looks at the two newest day folders every 1.5 s, as the original, and reads only what was added. WindowServer varied with other apps on screen.

## Stages 7, 8 and 10 together

2026-12-21, release build, temporary home, default settings (channels off), 30 s without events: 14 MB, 0.03% of a core for our process. WindowServer was not measured.

## The fuller Codex log reader

2026-12-22, release builds, each in its own temporary home, `tools/measure.sh <pid> 9`, two rounds each in turn. A script appended about 9 tool calls and 2 token counts with limits a second.

| | Memory | Our process |
|---|---|---|
| Before (states only) | 13 MB | 0.33% and 0.22% |
| After (plans, context, limits, questions, subagents) | 13 MB | 0.33% and 0.33% |

A first version used 1.0 to 1.9%; now only the newest counts of each look are passed on.

## The windows after the last gaps

2026-12-22, release build of `077769a`, a temporary home with six sessions, `tools/measure.sh`, 8 s open and 5 s about 6 s after closing, one round.

| | Open | After closing |
|---|---|---|
| Dashboard | 27 MB, 1.50% | 25 MB, 0.00% |
| Settings, first tab | 29 MB, 0.13% | 28 MB, 0.00% |

The limit of 23 MB after closing is still not met. At rest, with a review command set: 18 MB, 0.10% (debug build).

## Against the original

2026-12-22: [comparison with Clawd on Desk 1.8.0](comparison-with-original.md), both running side by side.

## Smoother motion

2026-12-22. The owner compared both apps and found the original much smoother. Loops now change 24 times a second instead of 12, as the original's themes ask for; motions that play once and walks run at 60; the eyes glide for 0.2 s.

`tools/measure.sh compare 4 4`, Clawd Alive working at `P:9`, temporary homes, the original and another copy of ours open: WindowServer increase of -1.2% (-2.5 to 2.5) before and 2.5% (-2.5 to 5.0) after. The ranges overlap and one step is 2.5%, so this only shows that the difference is small; the same copy measured 11.7% earlier that day, with 6 s windows. Memory while working: 19 MB, as before. Walking at 60 was not measured again: in stage 3 it cost WindowServer 31% against 22% at 30, only while the pet walks.

## Windows

2026-12-22, Windows 11 x64, one display at 150% (the pet's window has 620 × 620 pixels), release build, a temporary home. Memory is the private memory, with the working set beside it. The processor is counted in cycles (`QueryProcessCycleTime`, against 3.7 GHz), in % of one core: the system's own clock ticks too slowly to see such short work, and said 0.00%.

| | Memory | Working set | Processor |
|---|---|---|---|
| Asleep | 5.6 MB | 22 MB | 0.00% |
| Awake, nothing to do | 5.6 MB | 29 MB | 0.46% |
| Working, 12 pictures a second | not measured | not measured | 0.8% (22 samples of 2 s) |
| Settings open, then closed | 6.2 MB, 6.1 MB | 29 MB, 29 MB | not measured |
| Dashboard open, then closed | 5.4 MB, 5.3 MB | 28 MB, 29 MB | not measured |

A picture takes about 0.4 ms to make and 0.2 ms to give to the system. What the system's compositor (`dwm.exe`) adds was not measured.

**Open:** in two earlier runs the main thread used about 0.9 s of processor within a few seconds, once right after the first event and once about half a minute after the start. It did not happen again in the 44 s sampled, nor with every message timed. The computer was in use, so it may have been the mouse on the pet; the cause is not known.

### Smoother motion on Windows

2026-12-22, the same computer and way of counting, after loops went from 12 to 24 changes a second and walks from 30 to 60 frames.

| | Before | After |
|---|---|---|
| Awake, nothing to do | 0.46% | 1.13% (one sample of 8 s) |
| Working | 0.8% | 1.2 to 1.7% (10 samples of 2 s, the mouse still in most) |
| Walking, 64 moves a second | not measured | 6 to 8% (samples of 1 s) |

Walking is above the target of 5%, as on macOS, and only lasts while the pet walks.

## Garden UI

2026-12-22, macOS, release build, a temporary home for each with Clawd Alive, five copies at the same time. `tools/measure.sh <pid> 20` from 9 s after the start, one sample each. WindowServer drew all five, so it says nothing of any of them.

| | Memory | CPU |
|---|---|---|
| Settings open, before this look | 30 MB | 0.80% |
| Settings open | 30 MB | 0.80% |
| Settings opened for 3 s, then closed | 27 MB | 0.85% |
| Guide open, with the pet moving in it | 40 to 42 MB | 0.90 to 2.40% |

### Screens at 60 frames a second

2026-12-22, one after another, 8 s each from 4 s after the start, one sample. The computer was in use: WindowServer took 39.5% of a core with nothing of ours open, so small differences mean little.

| | WindowServer | App | Memory |
|---|---|---|---|
| Pet at 24 changes a second (as shipped) | 40.4% | 0.0% | 13 MB |
| Pet at 60 (tried, not kept) | 47.1% | 0.0% | 13 MB |
| Guide before | 40.7% | 2.25% | 39 MB |
| Guide now | 47.3% | 4.37% | 27 MB |

### Performance profiles

2026-12-22, one after another, 5 s each from 3 s after the start, one sample, the computer in use. Pictures of the pet's window that differ from the one before, a second. An idle pet moves slowly, and a change too small to see is not drawn, so the numbers stay under the limit.

| Profile | Limit | Drawn |
|---|---|---|
| Potato, not watching the cursor | still | 0 |
| Low | 12 | 6 to 11 |
| Balanced (as shipped) | 24 | 8 to 12 |
| High | 30 | 9 to 14 |
| NASA | the display, 60 | 59 to 60 |

WindowServer took 29 to 46% of a core with no order among the profiles but NASA, the highest: the difference is smaller than the noise of a computer in use.

### Accessories

2026-12-29, macOS, release build, a temporary home for each with Clawd Alive idle, two copies at the same time, `tools/measure.sh <pid> 20` from 9 s after the start, one sample. The first wears the wizard hat, the cigarette and a colour; the second nothing. The computer was in use, so what WindowServer adds is rough: `compare 3 4`, one after the other.

| | Memory | Processor | WindowServer adds |
|---|---|---|---|
| With both and a colour | 26 MB | 0.25% | 5.0% (5.0 to 5.0) |
| With nothing | 24 MB | 0.10% | 2.5% (2.5 to 5.0) |

### Garden UI on Windows

2026-12-22, the computer of [Windows](#windows), release build, copies at the same time with a temporary home each and Clawd Alive, 20 s from 6 s after the start, one sample. Private memory; processor in cycles. The eyes did not follow the cursor: with the mouse in use that alone took the pet from 1.3 to 5.6% in other runs. What the compositor adds was not measured.

| | Memory | Working set | Processor |
|---|---|---|---|
| Pet alone | 4.9 MB | 21 MB | 0.87% |
| Settings open | 6.9 MB | 28 MB | 1.26% |
| Settings opened for 3 s, then closed | 6.0 MB | 28 MB | 0.97% |
| Guide open | 12.3 MB | 34 MB | 5.40% |
| Pet alone, Potato | 4.9 MB | 21 MB | 0.00% |
| Guide open, Potato | 12.5 MB | 34 MB | 0.01% |
