# Stage 3, part 2: reactions and formats Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Status:** draft. Review it with the owner before task 1.

**Goal:** the pet reacts to clicks, dragging and a circling cursor, does small things when idle, makes sounds, and can wear themes made of pictures.

**Architecture:** a reaction is a drawing laid over the current state for a fixed time; the state machine does not know about it. Picture formats are decoded by macOS (ImageIO) and become a clip with frames, so the player, cache and limits of part 1 stay the same.

**Tech Stack:** as in [part 1](stage-03.md). ImageIO and AVFAudio come with macOS; their `objc2` crates are new dependencies, pinned like the others.

**Spec:** [ANIM features](../01-features.md), upstream `src/hit-renderer.js` (clicks), `src/tick.js` (idle drawings, dizzy), `src/renderer.js` (transitions, drag) and `src/theme-schema.js` at commit `e911c8b0`.

## Global Constraints

- Everything in [part 1](stage-03.md): the 12-per-second clock, the CPU targets, themes as data, own art only.
- No timer while nothing is due. Idle drawings use the single wake-up of the app.
- Reactions only play while *idle* and awake, as in the original. A real state always wins.
- Sounds come from the theme folder or the app, never from an address.

## Review Focus

1. A state arrives in the middle of a reaction: the state shows at once, and the reaction does not come back.
2. The theme changes, or the pet falls asleep, during a reaction or a drag.
3. A GIF says it has 100,000 frames, or frames of 20,000 pixels: refused by the limits before decoding, in the second process.
4. A file that lasts 0 ms per frame, or never ends: no redraw above the clock.
5. Many completions at the same moment: one sound, with 10 s between sounds.

---

### Task 1: clicks and dragging

**Files:** change `crates/theme/src/schema.rs`, `crates/platform/src/gesture.rs`, `apps/desktop/src/pet.rs`; create `crates/core/src/reactions.rs` and its tests; new drawings for Pebble.

Rules: clicks less than 400 ms apart count together. 4 play `reactions.double` at once (any of its files, 3500 ms). 2 or 3 play after the 400 ms: half of the time `annoyed` if the theme has it (3500 ms), otherwise `clickLeft` or `clickRight`, by the half of the body that took the first click (2500 ms). A drag starts after 3 points, plays `reactions.drag` with a left and a right drawing, and cancels the count. The gesture code reports a double click today and must count instead.

- [ ] **Step 1:** write `four_clicks_play_at_once`, `two_clicks_wait_400_ms`, `half_are_annoyed` with a given random number, `side_of_the_first_click`, `drag_cancels_clicks`, `nothing_while_working_or_asleep`, `a_state_ends_the_reaction`. Run. Expected: failure.
- [ ] **Step 2:** implement, run again. Expected: pass. Commit `feat: react to clicks and dragging`.

### Task 2: dizzy, shadow and idle drawings

**Files:** change `crates/anim/src/eyes.rs`, `crates/core/src/{display,reactions}.rs`, `crates/theme/src/schema.rs`, `apps/desktop/src/pet.rs`.

Two turns of the cursor around the pet make it dizzy, then not again for 12 s. The shadow follows the eyes (`shadowStretch`, `shadowShift`). After `mouseIdleTimeout` with a still cursor, one of `idleAnimations` plays once per idle period. Read the turn detection in upstream `src/tick.js` first and record it with a Node tool, as in stage 2.

- [ ] **Step 1:** write the recording and the tests `dizzy_after_two_turns`, `back_and_forth_is_not_a_turn`, `one_idle_drawing_per_period`, `yawn_waits_for_the_idle_drawing`. Run. Expected: failure.
- [ ] **Step 2:** implement, run again. Expected: pass. Commit `feat: idle drawings and dizziness`.

### Task 3: picture formats

**Files:** create `crates/theme/src/pictures.rs`; change `crates/theme/src/cache.rs`, `crates/anim/src/lib.rs`, `crates/platform/src/macos/player.rs`; extend the tests of all three.

GIF, APNG, WebP, PNG and JPG become a clip whose only layer has a list of frames with their times, on the shared clock. Frames are scaled to the size on screen when converted, not when shown. Limits: 64 MiB of decoded pixels per file after scaling, 600 frames. Files are told apart by content, not by name.

- [ ] **Step 1:** measure first: one 120-frame file at 240 points, memory and WindowServer. If it costs more than 40 MB, keep the frames compressed and decode ahead. Write down the result.
- [ ] **Step 2:** write `gif_keeps_its_times`, `frames_fall_on_the_clock`, `still_picture_costs_nothing`, `too_many_frames_are_refused`, `wrong_extension_is_read_by_content`, `broken_file_is_named`. Run. Expected: failure.
- [ ] **Step 3:** implement, run again. Expected: pass. Commit `feat(theme): GIF, APNG, WebP, PNG and JPG`.

### Task 4: transitions and hints

**Files:** change `crates/theme/src/{schema,visual}.rs`, `crates/platform/src/macos/player.rs`, `crates/agents`, `hooks/`.

`transitions` fades a drawing in or out, in steps of the clock. A drawing that fails to load leaves the old one on screen. `displayHintMap` and `completionVisualMap` choose a drawing by what the agent reports.

- [ ] **Step 1:** write `fade_uses_the_clock`, `failed_drawing_keeps_the_old_one`, `hint_of_the_latest_session_wins`. Run. Expected: failure.
- [ ] **Step 2:** implement, run again. Expected: pass. Commit `feat: transitions and display hints`.

### Task 5: sounds and low power

**Files:** create `crates/platform/src/macos/sound.rs`; change `apps/desktop/src/{app,menu,settings}.rs`; two own sounds in `assets/sounds/`.

*complete* plays with *attention*, *confirm* with *notification*. At most one sound in 10 s, never in Do Not Disturb. The menu gains *Mute*. On low power (macOS *Low Power Mode*), idle and dozing stand still.

- [ ] **Step 1:** write `one_sound_in_ten_seconds`, `silent_when_muted_or_asleep`, `sound_outside_the_theme_is_refused`. Run. Expected: failure.
- [ ] **Step 2:** implement, run again. Expected: pass. Commit `feat: sounds and low power`.

### Task 6: accept

- [ ] **Step 1:** measure memory and CPU with Pebble and with a theme made of invented GIF files. Expected: the targets of part 1, and at most 60 MB with pictures.
- [ ] **Step 2 (owner):** click, drag and circle the pet, listen to both sounds, and try a GIF theme.
- [ ] **Step 3:** update `CONTINUE-HERE.md`, write `docs/stages/stage-03c.md` and commit `docs: record stage 3 part 2`.

## Open questions for the owner

- Test reactions (confetti and shake) and idle activities are optional in the original and need a setting. Here, or with the settings screens in stage 5?
- Which sounds: own recordings, or none until the final art?

## Out of scope

Layered eye tracking (`trackingLayers`, used by Calico), scripts in themes, mini mode, movement, colours, accessories and the outlaw easter egg, which needs accessories.
