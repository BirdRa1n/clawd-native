# Stage 3, part 1: light animation and themes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Status:** built on branch `stage-03`. Only the owner's check (task 7, step 3) is open. Decisions taken on the way are at the end.

**Goal:** the animations cost less than 5% of a core, and the pet can change its look through a theme folder.

**Architecture:** every part of a drawing changes on one shared clock, so several moving parts cost one redraw instead of many. A new crate, `theme`, reads `theme.json`, checks it with the original's rules and answers three questions: which drawing, how long, and where. Outside drawings are converted once, by a short-lived second process, into a cache the pet reads.

**Tech Stack:** as in stage 2, with `svg2anim` also used at run time. No new dependency is planned.

**Spec:** [ANIM and THEME features](../01-features.md), [theme guide](../../reference/upstream-docs/guides/guide-theme-creation.md), [measurements](../measurements.md), upstream `src/theme-{schema,loader,sanitizer}.js`, `src/state-visual-resolver.js` and `src/hit-geometry.js` at commit `e911c8b0`.

## The four parts of stage 3

Each part ends with something the owner can try. Parts 2 to 4 get their own plan, `stage-03b.md` to `stage-03d.md`, when the one before is done.

| Part | What the owner sees | Scope |
|---|---|---|
| **1. Light animation and themes** (this file) | Choose a theme in the menu; less CPU | Shared clock, `theme.json`, safe conversion, cache, layout, theme switch |
| 2. Reactions and formats | Pokes, dizziness, sounds, GIF themes | Clicks, drag and dizzy; eyes, body and shadow; random idle animations and activities; GIF, APNG, WebP, PNG and JPG; smooth swaps and theme transitions; `displayHintMap`; sounds; test reactions; low power |
| 3. Movement | The pet walks, falls and hides at the edge | Mini mode, roam, roam area, gravity and throws |
| 4. Looks and displays | Colours, hats, size, fullscreen | Colour filters, accessories, holidays; variants, dark look and `.zip` import; size and keep-size; fullscreen, edges, send to display, optional topmost; final art |

Part 2 needs part 1. Parts 3 and 4 need part 2, but not each other.

Corrections to the survey, found while planning: 2 or 3 clicks poke, and half of those play *annoyed* when the theme has it; 4 clicks play the *double* reaction. The features document says "double click pokes, 4 clicks annoy". Task 7 corrects it.

## Why the working animation is expensive

Counted on 2026-12-20 with the code of `3a09e72`, for the 128-point pet on a 2x display: in how many of 60 frames per second at least one part changes. Each part repeats at its own rhythm today, so the changes rarely fall on the same frame.

| Drawing | Today | Shared clock, 24 per second | Shared clock, 12 per second |
|---|---|---|---|
| idle | 7.0 | 6.8 | 6.7 |
| thinking | 15.2 | 14.2 | 9.8 |
| working (1 session) | 23.5 | 19.4 | 11.6 |
| working (3 or more) | 50.1 | 24.0 | 12.0 |
| juggling (2 or more) | 60.0 | 24.0 | 12.0 |
| error | 47.8 | 24.0 | 12.0 |

Stage 1 measured about 7% for 24 changes per second and 4% for 12. That matches the 7.5% measured for *working*. The drawings for more sessions were never measured and are probably well above it. **So the clock runs at 12 per second.** These are counts, not CPU measurements; task 1 measures.

## Global Constraints

- Everything in [stage 2](stage-02.md), and the WindowServer target: at most 5% of one core while animating, 0% of our own process while nothing changes.
- A theme is data. No script, event or network address from a theme ever runs or loads, and a theme reads no file outside its own folder.
- A theme that cannot be used never takes the pet off the screen: the last good theme stays, or Pebble.
- Own art only. Tests use invented themes, never the original's drawings.
- Outside themes live in `~/.clawd-native/themes/<id>/`, the cache in `~/.clawd-native/theme-cache/`, the choice in `~/.clawd-native/settings.json`. Never the original's folders.
- The format stays the original's `schemaVersion` 1, so that themes made for it can be used here. A field this part does not support yet is ignored, not refused.

## Review Focus

1. A theme's drawings try to read a local file, reach the network, expand entities or nest 100,000 groups: refused or drawn without it; no crash, no wait longer than 30 s.
2. `theme.json` is invalid, or is deleted or edited while in use: the pet stays on screen, and the menu says why the theme cannot be used.
3. The canvas is not square, has a negative origin or is much larger than the body: the pet sits where the original puts it, clicks land on the body, and it can touch the screen edge.
4. The theme changes while the pet works, is dragged or sleeps: state, position and timers are kept.
5. Snapping to the clock makes very short loops stand still, or drops the last pose of a one-time animation.

---

### Task 1: one clock for every part

**Files:** change `crates/anim/src/lib.rs`, `crates/anim/tests/steps.rs`, `tools/svg2anim/tests/convert.rs`, `crates/platform/src/macos/player.rs`, `tools/measure.sh`, `docs/measurements.md`.

**Interfaces (produces):**

```rust
pub const TICKS_PER_SECOND: f64 = 12.0;
/// The clip with every delay and duration on a whole tick.
pub fn on_ticks(clip: &Clip) -> Clip;
/// Screen updates per second that a clip causes, for tests.
pub fn redraws_per_second(clip: &Clip, pixels_per_unit: f64) -> f64;
```

Rules: a duration rounds to the closest tick and keeps at least 2 ticks, or 1 if it has a single pose. Jumps (`step-end`) round to a tick too. `steps` loses its `fps` parameter.

- [x] **Step 1:** write the tests `parts_change_together` (loops of 500, 1600 and 1800 ms with a delay of -250 ms: at most 12 redraws per second), `short_loops_keep_moving` (100 ms), `one_time_ends_in_its_last_pose`, `still_clip_costs_nothing` and, in `svg2anim` and over every drawing in `assets/test-pet`, `no_drawing_exceeds_the_clock`.
- [x] **Step 2:** run `cargo test -p anim -p svg2anim`. Expected: failure. Implement, apply `on_ticks` in `Player::load`, run again. Expected: pass.
- [x] **Step 3:** add a third argument to `measure.sh` that alternates windows with the pet visible and hidden and prints the median and the range.
- [x] **Step 4:** measure idle, working with 1 and 3 sessions, juggling with 2, and error, on the commit before and after. Record in `docs/measurements.md`. Expected after: median at most 5% in each. If not, stop and find out what else redraws.
- [ ] **Step 5 (owner):** look at the same drawings at 12 and 24 changes per second, side by side, and say whether 12 looks good. If not, only short one-time animations go to 24.
- [x] **Step 6:** commit `perf(anim): move every part on one clock`.

### Task 2: converter ready for other people's drawings

**Files:** change `tools/svg2anim/src/{lib,dom,css,motion}.rs`, `tools/svg2anim/tests/convert.rs`; create `tools/svg2anim/tests/hostile.rs`.

**Interfaces (produces):**

```rust
pub struct Limits { pub depth: usize /* 256 */, pub elements: usize /* 50_000 */, pub image_bytes: usize /* 64 MiB of pixels */ }
pub fn convert(svg: &str, pixels_per_unit: f64, folder: Option<&Path>, limits: &Limits) -> Result<Output, ConvertError>;
```

`folder` is where `<image>` may read PNG and WebP, as in the original's `collectSafeRasterRefs`. Without it, none is read. Today the converter leaves the library's default in place, which opens any path on the computer.

- [x] **Step 1:** write the hostile tests: `does_not_read_outside_the_folder` (absolute path, `../`, `file:`, encoded `%2e%2e`, and a link inside the folder), `does_not_expand_entities`, `refuses_deep_nesting`, `refuses_huge_output`, `ignores_scripts_and_events`.
- [x] **Step 2:** write one test for each known converter problem in `CONTINUE-HERE.md`: art far outside the canvas, `rotate(720deg) translateX()`, `visibility: visible` with opacity, `url('#id')`, `!important`. Add `non_square_canvas_keeps_proportions` for playback.
- [x] **Step 3:** run `cargo test -p svg2anim`. Expected: each fails for its own reason. Implement, run again. Expected: pass.
- [x] **Step 4:** run `svg2anim --check` on the original's folder, in memory only. Expected: 0 failed and at least the 36 clean files of stage 1.
- [x] **Step 5:** commit `feat(svg2anim): convert untrusted drawings`.

### Task 3: read and check `theme.json`

**Files:** create `crates/theme/{Cargo.toml,src/lib.rs,src/schema.rs,src/check.rs}`, `crates/theme/tests/check.rs`, `crates/theme/tests/cases/*.json`, `tools/record-themes.cjs`.

**Interfaces (produces):**

```rust
/// Raw theme with the original's defaults filled in and file names reduced to their last part.
pub struct Theme { pub id: String, pub name: String, /* view_box, layout, states, tiers, timings, hit_boxes, eye_tracking, ... */ }
pub fn parse(id: &str, json: &str) -> Result<Theme, Vec<String>>;
/// Files the theme needs, in a stable order.
impl Theme { pub fn files(&self) -> Vec<&str>; }
```

As in stage 2, the original is the reference: the tool gives invented themes to `validateTheme` and `mergeDefaults` and records the messages and the filled-in values. Ours must match, message by message. Left out until their part: accessories, mini mode, variants, `updateVisuals` and `rendering`.

- [x] **Step 1:** record these cases: `smallest_valid`, `missing_everything`, `wrong_schema_version`, `missing_required_state`, `fallback_cycle`, `fallback_too_long`, `fallback_to_nothing`, `fallback_not_allowed`, `full_sleep_incomplete`, `direct_sleep`, `eyes_on_a_gif`, `tiers_out_of_order`, `paths_in_file_names`, `layout_without_box`. Run twice. Expected: identical files.
- [x] **Step 2:** write the replay test and `wrong_types_are_errors_not_panics` (a number, list or null in each field) and `refuses_more_than_512_kb`. Run `cargo test -p theme`. Expected: failure.
- [x] **Step 3:** implement, run again. Expected: pass. Commit `feat(theme): read and check theme.json`.

### Task 4: which drawing, how long and where

**Files:** create `crates/theme/src/{visual,layout}.rs`, `crates/theme/tests/{visual,layout}.rs`; change `crates/core/src/display.rs`, `crates/platform/src/placement.rs` and their tests; extend `tools/record-themes.cjs`.

**Interfaces (produces):**

```rust
impl Theme {
    /// `pick` chooses among several files: it gets the count and returns an index.
    pub fn file_for(&self, shown: Shown, pick: impl FnOnce(usize) -> usize) -> &str;
    pub fn rules(&self) -> clawd_core::Rules;
    /// Where the canvas of `file` goes in a window of `side` points.
    pub fn canvas_rect(&self, file: &str, side: f64) -> Rect;
    /// The part of the window that takes clicks.
    pub fn hit_rect(&self, shown: Shown, file: &str, side: f64) -> Rect;
}
```

`Rules` gains `direct_sleep: bool`. `Player` takes the canvas rectangle instead of filling the window. A position is valid when the body, not the transparent window, is on a display.

- [x] **Step 1:** extend the recordings with `resolveVisualBinding`, the tiers and `getAssetRectScreen` for `layout` and `objectScale` themes, a wide canvas and a negative origin.
- [x] **Step 2:** write the replay tests, plus `sleeps_directly` in `core` and `body_can_touch_the_edge` in `platform`. Run. Expected: failure.
- [x] **Step 3:** implement, run again. Expected: pass, and the recordings of stage 2 unchanged. Commit `feat(theme): choose and place the drawing`.

### Task 5: convert outside themes into a cache

**Files:** create `crates/theme/src/cache.rs`, `crates/theme/tests/cache.rs`; change `apps/desktop/src/main.rs`.

**Interfaces (produces):**

```rust
pub struct Listed { pub id: String, pub name: String, pub problem: Option<String> }
pub fn list(themes: &Path) -> Vec<Listed>;
/// Converts every drawing of a theme to `out`. Runs in the second process.
pub fn convert_all(theme: &Path, out: &Path) -> Result<Vec<String>, String>;
/// Folder with the converted theme, if it is complete and up to date.
pub fn cached(theme: &Path, cache: &Path) -> Option<PathBuf>;
```

The app runs itself as `clawd-native convert-theme <folder> <out>`, stops it after 30 s and only accepts a complete result, which is renamed into place at the end. The memory of the conversion goes away with that process, and a drawing that crashes it cannot take the pet down. The cache key is the converter version plus name, size and date of each file. Drawings are converted at the resolution they need in a 240-point window on a 2x display. Folders that start with a dot are skipped. GIF and the other image formats are reported as "not supported yet" until part 2.

- [x] **Step 1:** write the tests `second_start_reads_the_cache`, `edited_drawing_is_converted_again`, `half_written_cache_is_ignored`, `slow_conversion_is_stopped`, `crash_is_reported`, `missing_drawing_is_named`, `ids_cannot_leave_the_folder`.
- [x] **Step 2:** run. Expected: failure. Implement, run again. Expected: pass. Commit `feat(theme): convert outside themes once`.

### Task 6: Pebble becomes a theme, and the menu offers others

**Files:** move `assets/test-pet/` to `assets/themes/pebble/` and add its `theme.json`, updating the paths in `apps/desktop/src/app.rs` and the tests of `svg2anim` and `platform`; add a small second theme, `assets/themes/pebble-dots/`, in other colours and with only the required states; change `apps/desktop/{build.rs,src/app.rs,src/pet.rs,src/menu.rs}`; create `apps/desktop/src/settings.rs`; delete `apps/desktop/src/clips.rs`; change `crates/platform/src/macos/menu.rs` for submenus and check marks.

The menu gains *Theme*, with the built-in themes, the outside ones, and *Open Themes Folder*. A theme with a problem is listed and, when chosen, explains it. The list is read when the menu opens, not watched.

The window becomes larger than the body, as in the original, so that drawings have room. It stays at 240 points until part 4 brings the size setting, which keeps Pebble as large on screen as it is today: about twice the original's default, whose window is 9% of the display's long side.

- [x] **Step 1:** write the tests `pebble_passes_the_checks`, `every_state_has_a_drawing` for both themes, `remembers_the_theme`, `missing_theme_falls_back_to_pebble`, `broken_settings_file_is_kept_aside`, `menu_marks_the_current_theme`, `switching_keeps_state_and_position`.
- [x] **Step 2:** run. Expected: failure. Implement, run again. Expected: pass.
- [x] **Step 3:** photograph every state of both themes in the real app with invented events, as in stage 2. Expected: same size and place as before for Pebble.
- [x] **Step 4:** commit `feat(desktop): change themes from the menu`.

### Task 7: accept

- [x] **Step 1:** measure memory and CPU again: idle, working, asleep, and right after a theme change. Expected: at most 20 MB, and the targets above.
- [x] **Step 2:** in a temporary home, try a valid outside theme, a broken one and a hostile one in the real app.
- [x] **Step 3 (owner):** switch themes while Claude Code works, restart the app, and copy a theme folder in by hand. (2026-12-20: the owner ran the app and reported that it worked, without details for each item.)
- [x] **Step 4:** correct `docs/01-features.md`, update `CONTINUE-HERE.md`, write `docs/stages/stage-03b.md` and commit `docs: record stage 3 part 1`.

## Out of scope

Everything in parts 2 to 4 above. Settings screens (stage 5), the remote theme catalog and Codex Pets (stage 10), Windows (stage 6).

## Decisions taken while building

- Pictures embedded in a drawing as data are allowed, except SVG. The original drops all of them.
- A `DOCTYPE` without an internal subset is accepted, because drawing programs write it. With one, the drawing is refused.
- `Theme::files_for(shown)` returns all candidates instead of `file_for` choosing one: the app keeps its random choice while the list stays the same.
- `canvas_rect` and `hit_rect` also need the state, because the original places drawings whose eyes move differently when the theme has no layout. They return areas relative to the window.
- The click area is cut to the window. In the original a theme can make it as large as it likes.
- A theme is refused if less than 8 of the window's 240 points of a drawing would be seen, or if a canvas is more than 50 windows large.
- Drawings are in `<theme>/assets/`, as in the original. The menu bar icon moved to `assets/menu-bar.svg`.
- `pet.json` also keeps the size of the window, so that the pet's feet stay in place when the size changes.
- An outside theme with the ID of a built-in one is not listed.
- `eyeTracking.ids` is not read: the layers are always `eyes-js` and `body-js`.
- The program grew from 1.2 to 5.4 MB, because it now contains the converter.

## Independent review

One reviewer read the whole branch. Found and fixed, each with a test:

- An animation of `1e300s` was accepted and then crashed the pet. Durations, layers and poses now have limits.
- A sleeping pet looked awake after a change to a theme that sleeps directly.
- Choosing a theme twice during its conversion made both attempts fail.
- Copied shapes could use any amount of memory, and a conversion went on after quitting. The second process now stops itself after 30 s or at 1 GB.
- Loops with more poses than ticks showed only their first part.
- `.DS_Store` emptied the cache; drawings of unsupported states refused the theme; `autoReturn` on *working* could wake the app without end; an unreadable `settings.json` was overwritten; long problem texts filled the screen.
- The eyes used the old theme for a moment after a change. Fixed without a test.

Known limits: the menu does not show that a theme is being converted, and loops of different lengths can drift apart by a tick.
