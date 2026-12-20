# Stage 3, part 3: movement Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Status:** reviewed with the owner on 2026-12-20. Decisions:

- The roam area picker is built in this part (task 4b), not in stage 5.
- The picker is a native AppKit overlay, like the pet. It does not bring in GPUI and does not settle the question of the screens' process.
- *Mini Mode*, *Free Roam* and *Gravity* are items of the pet menu and the menu bar icon until the settings exist. Roam and gravity are off by default.

**Goal:** the pet hides at the side of the screen, walks around when nothing happens, and falls and can be thrown.

**Architecture:** the paths (slide, jump, walk, fall, throw) are pure functions of time in `crates/core/src/movement.rs`. One mover in the app follows one path at a time with a display link that only runs while the pet moves. Mini mode is a layer between the state machine and the drawings: the machine stays as it is.

**Tech Stack:** as in [part 2](stage-03b.md). `CADisplayLink` from AppKit.

**Spec:** [MOVE features](../01-features.md), upstream `src/mini.js`, `src/roam.js`, `src/roam-fence.js`, `src/gravity.js` and the mini states in `src/state.js`, all at commit `e911c8b0`.

## Global Constraints

- Everything in [part 1](stage-03.md) and [part 2](stage-03b.md).
- Nothing ticks while the pet stands still. The display link stops with the movement.
- A drag, a real state, Do Not Disturb, a theme change and a display change each end a movement in a defined place: never off the screen, never between two displays.
- *Reduce Motion*: no walking, no throws and no spin. Mini mode places the pet without sliding.
- The position saved is where the pet rests, not a point of a movement.
- `gravity.js` has parts adapted from VS Code (MIT, Microsoft). Keep that notice with the code ported from them.

## Review Focus

1. A display is unplugged, or the Dock moves, while the pet slides, walks or falls.
2. The app quits in mini mode and starts again with another display: the pet is at an edge that exists.
3. Two displays side by side: the half hidden in mini mode must not show on the neighbour.
4. A permission or error arrives in mini mode: the pet must come out far enough to be seen, then go back.
5. The theme changes to one without mini drawings while the pet is mini: it returns to its normal place.

---

### Task 1: the mover

**Files:** create `crates/core/src/movement.rs` and tests, `crates/platform/src/macos/display_link.rs`; change `apps/desktop/src/{app,pet}.rs`.

`slide(from, to, ms)` eases with `t * (2 - t)`. `jump` adds an arc of 40 points, 350 ms. The window, the click area and the eyes follow the same position.

- [x] **Step 1:** write `slide_starts_and_ends_exactly`, `jump_peaks_at_40`, `a_new_path_starts_where_the_old_one_was`, `late_frames_do_not_overshoot`. Run. Expected: failure.
- [x] **Step 2:** implement, run again. Expected: pass.
- [x] **Step 3:** measure a 10 s walk: our process and WindowServer. Write it down. If our process passes 5%, move at 30 per second. Commit `feat: move the pet along a path`.

  Result: 6.2 to 6.5% for our process and 22.5% more for WindowServer at 30 per second, against 8% and 31% at 60; almost all of it is the cost of moving a window. The clock runs at 30. See [measurements](../measurements.md).

### Task 2: mini mode

**Files:** create `crates/core/src/mini.rs` and tests; change `crates/theme/src/{schema,check,visual}.rs`, `apps/desktop/src/{app,menu,pet,settings}.rs`; new drawings for Pebble.

Enter by dropping the pet within 30 points of the place where a quarter of it is over the left or right edge (slides in 100 ms), or from the menu (*Mini Mode*: walks at 120 points per second, then jumps). At rest, `miniMode.offsetRatio` of the window is outside. Hovering peeks: 25 points or `peek.offsetRatio`, after `delayMs`, in `durationMs` (default 200). `sleepPeek` overrides these while asleep. Leaving jumps back to the place before; if that is at the edge, 100 points away from it. Mini mode and the place before are saved.

Mini states: *enter*, *enter-sleep*, *crabwalk*, *idle*, *peek*, *peek-hold*, *working*, *alert*, *happy*, *sleep*, *sleep-peek*. *notification* becomes *alert*, *attention* becomes *happy*, the working states become *working* if the theme has it. A theme without `miniMode` or with `supported: false` has no menu item.

- [x] **Step 1:** extend `tools/record-themes.cjs` with mini themes, and write `drops_near_the_edge_enter`, `peeks_and_hides_again`, `alerts_come_out`, `leaving_returns_to_the_place_before`, `restored_on_another_display`, `themes_without_mini_leave_it`. Run. Expected: failure.
- [x] **Step 2:** implement, run again. Expected: pass.
- [x] **Step 3:** at a border between two displays, clip the hidden part. Test with `seam_is_clipped`. Commit `feat: mini mode`.

  Done 2026-12-20. Pebble got ten original `side-*.svg` drawings and a `miniMode` block. Checked in a copy of the app that drove the menu walk, a peek, leaving, a drop at the left edge and Do Not Disturb, with screenshots. The seam cut was checked only by `seam_is_clipped`: the machine has one display. At the left edge the pet shows its back until task 3 mirrors the drawings.

### Task 3: mirrored drawings

**Files:** change `crates/theme/src/layout.rs`, `crates/platform/src/macos/{panel,player}.rs`, `apps/desktop/src/pet.rs`.

On the left edge, and for `idleAnimations[].mirrorOnRightSide` on the right half of the screen, the drawing is mirrored. Eyes, shadow, click area and poke sides must follow. `miniMode.glyphFlips` keeps text readable; `roamFlipAssets` names the drawings that face the other way.

- [x] **Step 1:** write `mirrored_eyes_still_look_at_the_cursor`, `mirrored_click_area`, `text_stays_readable`. Run. Expected: failure.
- [x] **Step 2:** implement, run again. Expected: pass. Commit `feat: mirrored drawings`.

  Done 2026-12-20. The rule is the original's, checked in 144 situations recorded from it (`mirrored_like_the_original`), with `mirroredFiles` variants and `glyphFlips`. The window turns around its middle; the click area and the eyes follow. Two choices of ours: the click area is mirrored too (the original keeps it unturned), and a click still reports the side of the screen, since reactions are not mirrored. Free roam will pass the walk's heading in task 4. Checked on screen at the left edge, awake, peeking and asleep with the "z".

### Task 4: free roam

**Files:** create `crates/core/src/roam.rs` and tests; change `apps/desktop/src/{app,menu,settings}.rs`; a walking drawing for Pebble.

Off by default. First walk 8 s after *idle* starts, then 4 s after each walk, at 80 points per second, at least 100 points far, 15% away from the edges of the work area. The walk shows *roam*, or *idle* if the theme has none. It ends at once when anything else happens. With gravity on, only sideways.

- [x] **Step 1:** write `first_walk_after_8_s`, `work_ends_the_walk`, `targets_stay_inside`, `small_screens_have_no_target`, `sideways_with_gravity`, with given random numbers. Run. Expected: failure.
- [x] **Step 2:** implement, run again. Expected: pass. Commit `feat: free roam`.

  Done 2026-12-20. Target picking and timing follow the original's `roam.js` (eight tries, then the farthest corner; a drag holds the wait, anything else starts it over). Idle drawings wait while the pet walks. Pebble got an original `walk.svg`, mirrored when heading left. The *Free Roam* item is saved in `settings.json`. The original's skip of a walk just before the sleep timeout is left out: our pet leaves *idle* then anyway. Checked on screen: first walk at 8 s, the next 4 s after it ends.

### Task 4b: the roam area

**Files:** create `crates/core/src/fence.rs` and tests, `crates/platform/src/macos/area_picker.rs`; change `apps/desktop/src/{app,menu,settings}.rs` and the roam target picking of task 4.

The area is a rectangle in fractions of the work area of each display, saved in `~/.clawd-native/roam-area.json` with the format of the original's `~/.clawd/roam-area.json` (`enabled`, `left`, `top`, `right`, `bottom`; strict check, a leading BOM allowed, at most 64 KiB, regular files only). Saves are atomic, with mode 600; removing the area writes `{"enabled": false}`. A bad or unreadable file keeps the last good area; before the first good read, roam waits instead of using the whole screen. A missing file only removes an active area when it is missing twice in a row.

Targets: the area narrows the 15% band; on an axis the area narrows, if the two do not overlap, the area wins. If the pet starts outside the area, the next walk brings it back (any distance of at least 1 point; with one-axis walks, one axis per walk). The smallest walk shrinks with the area: `min(100, max(24, (width + height) / 4))`.

The picker covers the work area of the pet's display, above everything, and takes the keyboard while open. Dragging draws a rectangle; dragging inside moves it; dragging within 12 points of an edge or corner resizes it. Its size shows in the middle. *Cancel* or Escape closes it; *Use this area* or Enter saves it, only when it is at least the size of the pet. A display change while open cancels it. The menu has *Choose Roam Area…* and *Remove Roam Area*; the first is disabled when the pet is larger than the work area. Strings in English and pt-BR.

- [x] **Step 1:** write `parse_matches_the_original` (the cases of upstream `test/roam-fence*.test.js`), `bad_file_keeps_the_last_area`, `unknown_waits`, `one_missing_read_is_kept`, `area_beats_the_band`, `outside_walks_back`, `selection_hit_test`, `selection_to_fractions`, `too_small_is_refused`. Run. Expected: failure.
- [x] **Step 2:** implement, run again. Expected: pass.
  - The original's results were recorded with `tools/record-fence.cjs` (30 files, 504 hit tests, 270 drags, 9 selections) into `crates/core/tests/fence_cases.json`.
  - The picker is checked with real mouse and key events in `crates/platform/tests/area_picker.rs`; the file, with its mode and its limits, in `apps/desktop/src/roam_area.rs`.
  - A menu item cannot be disabled here, so *Choose Roam Area…* is left out when the pet is larger than the work area. *Remove Roam Area* shows only while an area is on.
- [x] **Step 3:** open the picker, measure our process while it is open and 10 s after it closes. Commit `feat: choose the roam area`.
  - Open: 25 MB, 1.7% of our process, WindowServer 20%. 10 s after: 21 MB, 0%, 7% ([measurements](../measurements.md)).

### Task 5: gravity and throws

**Files:** extend `crates/core/src/movement.rs`; change `crates/platform/src/gesture.rs`, `apps/desktop/src/{app,menu,pet,settings}.rs`.

Off by default. Falls at 2800 points/s² up to 2400 points/s. The landing squashes from a drop of 40 points and fully from 500. A release faster than 650 points/s throws: fastest 30 ms of the last 120 ms, soft limit of 3200, one turn, 20% of the speed back from walls and the top, at most 4 s in the air. Record the paths of the original with a Node tool: `gravity.js` runs without Electron.

- [x] **Step 1:** write the recording, `paths_match_the_original`, `a_drag_catches_the_pet`, `resting_before_release_drops`. Run. Expected: failure.
  - `tools/record-gravity.cjs` drives `gravity.js` with a fake clock and timer: 24 whole falls and throws (walls, the top, late frames, a catch, a display change), 12 releases and 9 single steps, in `crates/core/tests/gravity_cases.json`. All of them match, position by position and to a tenth of a degree.
- [x] **Step 2:** implement, run again. Expected: pass. Commit `feat: gravity and throws`.
  - The physics is in `crates/core/src/gravity.rs`; the window follows it on the frame clock of the path mover. The drawing turns around the middle of its body and squashes onto its feet line, both skipped in Do Not Disturb, as in the original.
  - The drag pose lasts until the fall ends. A drag catches the pet in the air. With gravity on, free roam walks along the floor only. A display change drops the pet onto the new floor.
  - Unlike the original, a click on a falling pet does not catch it: the fall goes on.
  - With Reduce Motion the pet goes straight onto the floor and is never thrown, as this plan's constraints ask; the original still lets it fly, without the spin.
  - Seen on screen: a drop to the floor above the Dock, and a throw to the right turning clockwise. Throwing every 2.5 s costs 4% of our process and WindowServer 24.5% while it lasts; at rest with gravity on, 0% and 7% ([measurements](../measurements.md)).
  - The release rules, the step in the air and the pose at a wall come from VS Code through the original, under the MIT license; the notice is in `NOTICE.md` and in the module.

### Task 6: accept

- [x] **Step 1:** measure standing, walking and mini mode. Expected: 0% of our process while standing, the targets of part 1 otherwise.
  - 2026-12-20, release build of `aa586dd`, 25 s each: standing 0.04% of our process and WindowServer 6.8% in all; free roam on 2.72% and 15.2%; resting in mini mode 0.00% and 6.4%; 12 MB each time. Walking stays above the 5% WindowServer target while the pet moves, as measured in task 1 ([measurements](../measurements.md)).
- [x] **Step 2 (owner):** mini mode on both sides and between two displays, a walk, a walk inside a chosen area, a fall and a throw.
  - 2026-12-20: the owner ran the release build and reported that it worked, without details for each item. Between two displays was not tried: this machine has one.
- [x] **Step 3:** update `CONTINUE-HERE.md`, write `docs/stages/stage-03d.md` and commit `docs: record stage 3 part 3`.
  - Part 4's plan is a draft with four questions for the owner.

## Out of scope

The *Movement style* choice of the original (natural or one axis): the core supports one-axis walks, the control comes with the settings in stage 5. Bubbles that follow the pet (stage 4), size changes (part 4), and the Linux rules of `mini.js`.
