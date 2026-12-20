# Stage 1: native test pet on macOS Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** prove that a native Rust pet animates, follows the cursor and can be dragged within the resource targets.

**Architecture:** a converter turns the SVG into layers and timelines. One native window draws with Core Animation; another, transparent and body-sized, takes the mouse. The maths lives in a pure module with no macOS code.

**Tech Stack:** Rust 1.100.1, resvg 0.51.0, roxmltree 0.21.3, serde_json 1.0.157, objc2 0.6.5, objc2-app-kit, objc2-foundation and objc2-quartz-core 0.3.2, GPUI 0.3.0 (task 7 only).

**Spec:** [architecture](../03-architecture.md), [WIN and ANIM features](../01-features.md).

## Global Constraints

- No upstream art. The test character is drawn here.
- Pin direct dependency versions with `=` and commit `Cargo.lock`.
- Prototype data only in `~/.clawd-native/`.
- Animation capped at 24 fps; no animation when hidden or asleep.
- `anim` does not depend on macOS. Unsafe code only in `platform`.
- Targets: < 40 MB and < 5% of one core animating; < 0.5% asleep. CPU counts our process plus the WindowServer increase.

## Review Focus

1. The pet's display is unplugged: it returns to a visible area (task 6).
2. SVG with an unsupported feature: warning and still image, no crash (task 2).
3. Displays with different scales: sharp image and aligned clicks (tasks 4 and 6).
4. Reduce Motion on in macOS: shows the first frame, still (task 4).
5. Corrupt position file: uses the default position (task 6).

---

### Task 1: animation format and sampling

**Files:** create `Cargo.toml`, `rust-toolchain.toml`, `crates/anim/Cargo.toml`, `crates/anim/src/lib.rs`, `crates/anim/tests/timeline.rs`.

**Interfaces (produces):**

```rust
pub struct Clip { pub version: u32, pub view_box: [f64; 4], pub duration_ms: f64, pub root: Layer }
pub struct Layer { pub id: Option<String>, pub image: Option<ImageRef>, pub origin: [f64; 2],
                   pub base: Pose, pub tracks: Vec<Track>, pub children: Vec<Layer> }
pub struct ImageRef { pub file: String, pub rect: [f64; 4] }       // rect in viewBox units
pub struct Pose { pub translate: [f64; 2], pub scale: [f64; 2], pub rotate_deg: f64, pub opacity: f64 }
pub enum Property { Transform, Opacity }
pub struct Track { pub property: Property, pub delay_ms: f64, pub duration_ms: f64, pub iterations: Option<f64>, // None = infinite
                   pub alternate: bool, pub fill_forwards: bool, pub keys: Vec<Key> }
pub struct Key { pub at: f64, pub pose: Pose, pub easing: Easing }  // at from 0 to 1
pub enum Easing { Linear, CubicBezier([f64; 4]), StepEnd }
pub fn sample(track: &Track, base: &Pose, t_ms: f64) -> Pose;
```

All types use `serde` and `Clone + PartialEq + Debug`. Order of application is translate, rotate, scale. `visibility: hidden` becomes opacity 0.

- [x] **Step 1:** write the tests. Use a 1000 ms track translating from `[0,0]` to `[10,0]`:
  - `linear_midpoint`: `sample(.., 500.0).translate == [5.0, 0.0]`
  - `step_end_holds`: still `[0.0, 0.0]` at 999 ms
  - `infinite_wraps`: `[2.5, 0.0]` at 1250 ms
  - `alternate_reverses`: `[7.5, 0.0]` at 1250 ms
  - `delay_uses_base`: with a 300 ms delay, 100 ms returns `base`
  - `forwards_keeps_last`: one iteration with `fill_forwards` gives `[10.0, 0.0]` at 5000 ms
  - `without_forwards_returns_base`: the same track without `fill_forwards` returns `base`
  - `ease_in_out_is_symmetric`: with `[0.42,0,0.58,1]`, 500 ms gives 5.0 within 0.001
  - `opacity_track_leaves_transform_alone`: an opacity track only changes opacity
  - `json_round_trip`: saving and reading a `Clip` returns an equal value
- [x] **Step 2:** run `cargo test -p anim`. Expected: compile failure.
- [x] **Step 3:** implement the types and `sample`.
- [x] **Step 4:** run `cargo test -p anim`. Expected: 10 tests pass.
- [x] **Step 5:** commit `feat(anim): add clip format and timeline sampling`.

### Task 2: SVG converter

**Files:** create `tools/svg2anim/Cargo.toml`, `tools/svg2anim/src/{lib,main,css,dom,motion}.rs`, `tools/svg2anim/tests/convert.rs`, `assets/test-pet/{idle,sleep}.svg`.

**Interfaces:** consumes the task 1 types. Produces:

```rust
pub struct Output { pub clip: anim::Clip, pub images: Vec<(String, Vec<u8>)>, pub warnings: Vec<String> }
pub fn convert(svg: &str, pixels_per_unit: f64) -> Result<Output, ConvertError>;
```

Command line: `svg2anim input.svg --out folder --scale 16`. Writes `clip.json` and PNGs.

Every element that is animated or has the ID `eyes-js`, `body-js` or `shadow-js` becomes a layer. Still parts between layers are drawn together into one PNG by resvg, keeping stacking order.

Accept: `@keyframes`, class and ID rules, short and long `animation`, several animations per element, `transform-origin`, `transform-box: fill-box`, `translate/X/Y`, `scale/X/Y`, `rotate`, `opacity`, `visibility`, `linear`, `ease*`, `cubic-bezier`, `step-end`, `<use>` and `<defs>`. Anything else warns and stays still. `<script>`, events and external addresses are dropped with a warning.

- [x] **Step 1:** draw `idle.svg`: our own character, `viewBox="0 0 64 64"`, body `#body-js` breathing (`scaleY` 1 → 1.03 over 3200 ms, `ease-in-out`, infinite), eyes `#eyes-js` blinking (`step-end`, 4000 ms) and shadow `#shadow-js`. `sleep.svg` is the same figure with closed eyes and no animation. Do not imitate Clawd, Calico or Cloudling.
- [x] **Step 2:** write the tests:
  - `test_pet_layers`: the result for `idle.svg` has the three layers by ID and empty `warnings`
  - `breathing_duration`: the `body-js` track has 3200 ms and `iterations == None`
  - `sleep_has_no_tracks`: no layer of `sleep.svg` has tracks
  - `first_frame_matches_resvg`: composing the layers at t=0 differs from the whole SVG rendering in at most 1% of pixels (tolerance 8 per channel)
  - `script_is_dropped`: an SVG with `<script>` converts, with a warning containing `script`
  - `unsupported_property_is_static`: animating `fill` gives a warning and no track
  - also covered: nested static transforms, external references, longhand and list syntax, `fill-box` origin, transform order
  - `malformed_svg_is_error`: `"<svg"` returns `Err`, no panic
- [x] **Step 3:** run `cargo test -p svg2anim`. Expected: failure.
- [x] **Step 4:** implement.
- [x] **Step 5:** run `cargo test -p svg2anim`. Expected: 12 tests pass.
- [x] **Step 6:** check coverage on the upstream SVGs **without writing anything**: add `--check <folder>`, which only prints warnings per file. Run on `../clawd-on-desk/assets/svg` and note in `docs/measurements.md` how many convert without warnings.
- [x] **Step 7:** commit `feat(svg2anim): convert animated SVG into layered clips`.

### Task 3: transparent window

**Files:** create `crates/platform/Cargo.toml`, `crates/platform/src/lib.rs`, `crates/platform/src/macos/{mod,panel}.rs`, `apps/prototype/Cargo.toml`, `apps/prototype/src/main.rs`.

**Interfaces (produces):**

```rust
pub struct Rect { pub x: f64, pub y: f64, pub w: f64, pub h: f64 } // points, origin at the top left of the primary display
pub struct PetPanel;                                             // main thread only
impl PetPanel {
    pub fn new(mtm: MainThreadMarker, frame: Rect) -> Self;
    pub fn show(&self); pub fn hide(&self); pub fn set_frame(&self, frame: Rect);
}
pub fn flip_y(rect: Rect, primary_height: f64) -> Rect;          // converts to AppKit coordinates
```

Setup: borderless `NSPanel`, `NonactivatingPanel`, transparent background, no shadow, level `NSScreenSaverWindowLevel` (what upstream uses), `CanJoinAllSpaces | Stationary | FullScreenAuxiliary | IgnoresCycle`, `ignoresMouseEvents = true`, `hidesOnDeactivate = false`. `Accessory` application, no Dock icon.

- [x] **Step 1:** write the test `flip_y_round_trip`: `flip_y(Rect{x:10,y:20,w:100,h:50}, 900)` gives `y == 830`, and applying it again returns the original.
- [x] **Step 2:** run `cargo test -p platform`. Expected: failure.
- [x] **Step 3:** implement and make the prototype show the first `idle` image.
- [x] **Step 4:** run `cargo test -p platform` and `cargo run -p prototype`. Checked: transparent background, the active app keeps focus.
- [ ] **Step 4b (owner, by eye):** clicks pass through, the pet appears on another workspace and over a fullscreen app. *(2026-12-20: workspace and fullscreen tested; clicks passing through not reported.)*
- [x] **Step 5:** commit `feat(platform): add transparent macOS pet panel`.

### Task 4: play the animation

**Files:** create `crates/platform/src/macos/player.rs`; change `panel.rs` and `apps/prototype/src/main.rs`.

**Interfaces:** consumes `Clip`, `Track`. Produces:

```rust
pub struct KeyframeSpec { pub key_path: &'static str, pub key_times: Vec<f64>, pub values: Vec<f64>,
                          pub duration_s: f64, pub repeat: f32, pub autoreverses: bool } // always discrete
pub fn to_specs(track: &anim::Track, steps: &[(f64, Pose)]) -> Vec<KeyframeSpec>;
pub fn anim::steps(track: &Track, reach: f64, tolerance: f64, fps: f64) -> Vec<(f64, Pose)>;
impl PetPanel {
    pub fn load(&self, clip: &anim::Clip, dir: &Path) -> io::Result<()>;
    pub fn set_paused(&self, paused: bool);
    pub fn set_layer_offset(&self, id: &str, dx: f64, dy: f64);
}
```

Use discrete `CAKeyframeAnimation`s on a 24 fps grid, keeping only steps that move at least half a pixel. (The first version used `preferredFrameRateRange`; it is ignored and costs 17% of a core in WindowServer, see [measurements](../measurements.md).) `set_paused(true)` removes the animations and keeps the current frame; hiding the window is not enough. Images carry 2x pixels and are stretched to their box, so no change is needed between displays. `set_layer_offset` moves a wrapper around the layer without disturbing its animation.

- [x] **Step 1:** write the tests:
  - `infinite_repeat`: `iterations == None` gives `repeat == f32::INFINITY`
  - `discrete_times_have_one_more_entry_than_values`
  - `anim`: `slow_motion_takes_few_steps`, `fast_motion_is_capped_at_the_frame_rate`, `jumps_keep_their_exact_time`, `finite_tracks_end_on_the_last_pose`
  - `only_changed_paths`: an opacity-only track gives one spec with `key_path == "opacity"`
- [x] **Step 2:** run `cargo test -p platform`. Expected: failure.
- [x] **Step 3:** implement. Pause when hidden, when the system sleeps and with *Reduce Motion* on.
- [x] **Step 4:** test and check on screen: breathing moves the expected 5 pixels, blinks every 4 s, sharp on Retina.
- [ ] **Step 4b (owner, by eye):** motion looks smooth, sharp on an ordinary display, still with *Reduce Motion*. *(2026-12-20: Reduce Motion tested; smoothness and sharpness not reported.)*
- [x] **Step 5:** commit `feat(platform): play clips with Core Animation`.

### Task 5: eyes follow the cursor

**Files:** create `crates/anim/src/eyes.rs`, `crates/anim/tests/eyes.rs`, `crates/platform/src/macos/cursor.rs`.

**Interfaces (produces):**

```rust
pub fn eye_offset(cursor: [f64; 2], eye_center: [f64; 2], max_offset: f64) -> [f64; 2];
pub fn body_offset(eyes: [f64; 2], body_scale: f64) -> [f64; 2];
pub struct CursorMonitor; // NSEvent global + local for mouseMoved, no polling
impl CursorMonitor { pub fn new(mtm: MainThreadMarker, on_move: impl Fn([f64; 2]) + 'static) -> Self; }
```

Same rule as upstream (`src/tick.js`, lines 585 to 630): within 300 px the offset is proportional to distance, beyond that it is the maximum; the result is rounded to 0.5 steps. Horizontal is clamped to 85% of the maximum and vertical to 50%, after rounding. A cursor within 1 px of the centre gives zero. Test values: maximum 3 and body 0.33.

- [x] **Step 1:** write the tests, eyes at `[0,0]` and maximum 3:
  - `centered`: cursor at `[0,0]` gives `[0,0]`
  - `far_right`: `[1000,0]` gives `[2.55,0]`
  - `near_is_scaled`: `[150,0]` gives `[1.5,0]`
  - `vertical_is_clamped`: `[0,1000]` gives `[0,1.5]`
  - `body_follows`: `body_offset([2.55,0], 0.33)` gives `[0.8415,0]` within 0.001
- [x] **Step 2:** run `cargo test -p anim`. Expected: failure.
- [x] **Step 3:** implement. Update the layer only when the rounded value changes.
- [x] **Step 4:** run `cargo test -p anim` (19 tests pass) and check on screen: eyes and body lean towards the cursor.
- [x] **Step 5:** commit `feat(anim): follow the cursor with the eyes`.

### Task 6: click, drag and position

**Files:** create `crates/platform/src/placement.rs`, `crates/platform/src/macos/hit_panel.rs`, `crates/platform/tests/placement.rs`; change `apps/prototype/src/main.rs`.

**Interfaces (produces):**

```rust
pub struct Saved { pub x: f64, pub y: f64 }
pub fn hit_rect(pet: Rect, view_box: [f64; 4], body: [f64; 4]) -> Rect;
pub fn place(saved: Option<Saved>, size: [f64; 2], work_areas: &[Rect]) -> Rect; // work_areas[0] is the primary
pub fn load_saved(path: &Path) -> Option<Saved>;
pub fn store_saved(path: &Path, saved: &Saved) -> io::Result<()>;               // writes a temp file and renames
pub enum PetInput { Click, DoubleClick, RightClick, DragStart, DragMove([f64; 2] /* travel since the press */), DragEnd }
```

The second window is body-sized, invisible and sets `ignoresMouseEvents = false`. Dragging starts after 3 px; double click uses 400 ms. With no saved position the pet sits at the bottom right, 20 px from the edges.

- [x] **Step 1:** write the tests:
  - `hit_rect_scales`: pet 128×128, `view_box [0,0,64,64]`, body `[16,32,32,32]` gives `x+32, y+64, 64×64`
  - `default_corner`: area `0,0,1440×900` and pet 128×128 gives `x 1292, y 752`
  - `missing_display_returns_to_primary`: saved position `[3000,500]` with a single display ends fully inside the area
  - `secondary_is_kept`: the same position with a second display at `1440,0,2560×1440` does not change
  - `corrupt_file_is_none`: a file containing `{oops` returns `None`
- [x] **Step 2:** run `cargo test -p platform`. Expected: failure.
- [x] **Step 3:** implement with `~/.clawd-native/prototype.json`. Reposition when displays change. Right click opens a menu with *Sleep/Wake* and *Quit*; *Sleep* loads `sleep`, pauses and stops the cursor monitor.
- [x] **Step 4:** checked automatically: clicks, double click, drag and right click reach the window (`tests/hit_panel.rs`, in process); macOS routes a point outside the body to the app below; the position survives a restart; a missing display and a corrupt file fall back to a visible place.
- [ ] **Step 4b (owner, by hand):** drag with the real mouse and between displays, use the right click menu, keep typing in another app while clicking the pet. *(2026-12-20: drag, displays and menu tested; the menu opened behind the pet, fixed the same day; typing not reported.)*
- [x] **Step 5:** commit `feat(platform): add hit panel, dragging and placement`.

### Task 7: coexist with GPUI, measure and decide

**Files:** create `tools/measure.sh`, `docs/measurements.md`; change `apps/prototype`.

- [x] **Step 1:** create `tools/measure.sh <pid> <seconds>`. Prints memory from `footprint <pid>` and average CPU of one core, computed from the `ps -o cputime=` difference over the period.
- [x] **Step 2:** build with `cargo build --release -p prototype`. Wait 30 s after launch and measure 60 s, three times, while: animating, asleep and hidden. Record Mac model, system version, display and median.
- [x] **Step 3:** add GPUI as an option, `--features gpui`. The menu item *Open test screen* creates a window with a 100-row list and a text field. Check that the pet keeps animating without stealing focus.
- [x] **Step 4:** measure before opening, with the screen open, and 1 and 10 minutes after closing.
- [x] **Step 5:** decide and write it in `docs/03-architecture.md`:

| Result | Decision |
|---|---|
| Pet targets met (**this one**) | Go on to stages 2 and 3 |
| Pet over target | Investigate with Instruments; if still over, revisit the animation before going on |
| GPUI coexists and gives memory back (within 10 MB) | One process |
| GPUI coexists but keeps memory (**this one, by about 1 MB; owner to confirm**) | Screens in a separate process, ended on close |
| GPUI does not coexist with the pet | Separate process; if it still fails, try Slint |

- [x] **Step 6:** run `cargo test --workspace`, `cargo fmt --check` and `cargo clippy --workspace -- -D warnings`. Expected: all pass.
- [x] **Step 7:** update `CONTINUE-HERE.md`, write `docs/stages/stage-02.md` and commit `docs: record prototype results`.

## Out of scope

Hooks, real states, themes, mini mode, bubbles and settings. Fullscreen, keep size, edge pinning and the rest of the WIN area come in stage 3. Windows comes in 6 and Linux in 11.
