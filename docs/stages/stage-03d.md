# Stage 3, part 4: looks and displays Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Status:** reviewed with the owner on 2026-12-20. Decisions:

- Accessories and holiday outfits wait for a later stage: task 5 is left out of this part.
- Size: a *Size* submenu (6, 9, 12, 15 and 18% of the display's long side) and *Keep Size Across Displays*, in the pet menu and the menu bar icon, until the settings window of stage 5.
- Fullscreen: detected with SkyLight, as the original does. It is private API: loaded once and lazily, any failure means "not fullscreen", and the option is off by default as upstream.
- Final art: this part only makes sure a new set of drawings replaces Pebble's without code changes.

**Goal:** the pet can change size and colour, follows the owner across displays, and stays out of the way of fullscreen apps.

**Architecture:** size, colour, accessories and appearance are per-theme choices in `settings.json`, kept as ids only; the values they map to live in the code, as in the original, so no setting can carry a filter or a path. Colours are Core Image filters on the layer that holds the drawing, so the window server applies them and our process stays idle. Accessories are layers of their own above the body, outside the filter. Display rules are pure functions in `platform/src/placement.rs` and `core`, tested without a screen.

**Tech Stack:** as in [part 3](stage-03c.md). Core Image filters through `CALayer.filters`. `zip` reading for theme import, with the size and path limits of the original.

**Spec:** [ACC, PET and THEME features](../01-features.md), upstream `src/size-utils.js`, `src/settings-size-slider.js`, `src/pet-customization-catalog.js`, `src/pet-accessory-*.js`, `src/holiday-accessory.js`, `src/theme-variants.js`, `src/theme-appearance.js`, `src/settings-theme-importer.js`, `src/mac-fullscreen-detect.js`, `src/topmost-runtime.js` and `src/display-edge.js`, all at commit `e911c8b0`.

## Questions for the owner

Answered on 2026-12-20; see the status above.

## Global Constraints

- Everything in parts [1](stage-03.md) to [3](stage-03c.md).
- Settings keep ids only. An unknown id means the default, never an error, and is left in the file.
- A colour filter changes nothing while the drawing stands still: 0% of our process at rest, measured with each filter.
- A size change keeps the middle of the pet's lower edge where it was, as the window size change of part 1 does, and never leaves the body off the display.
- Theme `.zip` import keeps the original's limits (80 MiB file, 40 MiB per entry, 160 MiB unpacked, 512 KiB `theme.json`), refuses links, absolute paths, `.` and `..` parts and the characters the original refuses, and runs the checks of part 1 before anything is shown.
- No upstream art, in the code or in tests.

## Review Focus

1. A display with another scale or orientation (portrait) while the size follows the display, and with *keep size* on.
2. A filter on a theme with a mirrored drawing and a mini drawing.
3. A `.zip` that tries to escape its folder, or is a bomb.
4. The pet on a display that is unplugged while it is sent to another.

---

### Task 1: size

**Files:** change `crates/platform/src/placement.rs` and tests, `apps/desktop/src/{app,pet,menu,settings}.rs`, the drawing density in `crates/theme/src/cache.rs`.

The size is a share of the display's long side, lifted 1.6 times on portrait displays up to 60% of their width, as upstream `getProportionalPixelSize`. The default is 18%, twice the original's `P:9`: part 1 promised the size setting would keep Pebble as large as the 240-point window it had (259 points on a 1440-point display). *Keep size across displays* freezes the size in points when the pet changes display; a kept size larger than the display the pet starts on is dropped, as upstream. Pebble's drawings were made for 240 points; the window follows the size and the drawing scales with it. Drawings are now cached at 4 pixels per point of a 240-point window, sharp on a Retina display up to 480 points (the converted Pebble grew from 728 KB to 872 KB; memory did not change). The size is applied when a drag ends, when mini mode ends and when displays change; mini mode itself keeps its size.

The original's slider (`settings-size-slider.js`) is not recorded: its range belongs to the settings window of stage 5, and the menu offers fixed steps.

- [x] **Step 1:** recorded `getProportionalPixelSize` with `tools/record-size.cjs` (73 cases); wrote `size_matches_the_original`, `portrait_is_lifted`, `keep_size_freezes_points`, `a_kept_size_larger_than_the_display_is_dropped`, `bad_shares_mean_the_default`, `resize_keeps_the_feet`. They failed to build.
- [x] **Step 2:** implemented, with the *Size* submenu in both menus. All tests pass.
- [x] **Step 3:** checked on screen at 6% (86 points) and 18% (259 points): standing, mini mode, a walk with gravity on, and a change of size while running (the middle of the lower edge stayed at the same point). A walk measured 13 MB and 2.7% CPU at 6%, 13 MB and 3.4% at 18%. Not checked: two displays (this machine has one), and *Keep Size Across Displays* on screen; tests cover both.

### Task 2: displays

**Files:** change `apps/desktop/src/{app,menu}.rs`, `crates/platform/src/placement.rs`.

*Send to Display* and *Bring to Primary Display*, as upstream `menu.js` and `pet-window-runtime.js`: the pet takes the size chosen for that display, goes to its middle (rounded as the original rounds), and falls if gravity is on. *Send to Display* lists every display with its size, only with more than one display; *Bring to Primary Display* is always there as a way back. Neither is offered in mini mode. Our menus have no disabled items, so the display the pet is on is marked instead of disabled, and choosing it does nothing.

Edge pinning moves to stage 5. Upstream it is `allowEdgePinning`, a switch in the settings window, off by default: it lets the pet rest over the Dock and the display's edges by measuring against the whole display instead of the work area (`visible-margins.js`, `work-area.js`). It would change how every placement keeps the pet on screen, and it belongs with the other switches of that window. `display-edge.js` itself only tells a seam from an outer edge, which mini mode already does.

- [x] **Step 1:** wrote `send_to_display_centers`, `bring_back_to_primary`, `the_pet_is_on_the_display_nearest_its_middle` and the menu test `displays_are_offered_outside_mini_mode`. They failed to build.
- [x] **Step 2:** implemented; all tests pass. On screen (one display), *Bring to Primary Display* centered the pet at x 591 for a 259-point window, and with gravity it then fell above the Dock. At rest: 12 MB, 0% CPU, WindowServer 7.3%. Not checked: *Send to Display* to a second display.

### Task 3: on top and fullscreen

**Files:** create `crates/core/src/fullscreen.rs`, `crates/platform/src/macos/fullscreen.rs`; change `crates/platform/src/macos/panel.rs`, `hit_panel.rs`, `apps/desktop/src/{app,menu,pet,settings}.rs`.

*Always on Top*, on by default; off puts both of the pet's windows at the normal window level, at once (the original needs a restart on macOS; we do not). *Hide in Fullscreen*, off by default, with SkyLight as upstream (`SLSMainConnectionID`, `SLSGetActiveSpace`, `SLSSpaceGetType`, a space of type 4 is fullscreen), loaded with `dlopen` once, on first use; any failure means "not fullscreen". As upstream, a pet that is not on top hides in fullscreen too, so the menu shows *Hide in Fullscreen* only while the pet is on top.

No polling: the app asks SkyLight only when macOS reports that the active space changed (`NSWorkspaceActiveSpaceDidChangeNotification`), which entering and leaving fullscreen both do, and only while the options call for it. A hidden pet stops walking and falling and does not draw; it shows again, and drops if gravity is on, when the fullscreen app leaves. Like upstream, SkyLight's active space is the one of the display in use: a fullscreen app on another display may not hide the pet.

- [x] **Step 1:** wrote `the_probe_is_not_called_while_off`, `hides_in_fullscreen_and_comes_back`, `not_on_top_hides_too`, `a_change_of_options_looks_again` with a fake probe, the level checks in the `hit_panel` and `pet_panel` tests, `on_top_until_chosen` and the menu test `hide_in_fullscreen_only_while_on_top`. They failed to build. The menu tests that counted positions now find items by name.
- [x] **Step 2:** implemented; all tests pass. Checked with a fullscreen window of our own: with the option on, the pet is gone while it is fullscreen and back after; with it off, it stays over the fullscreen app. With *Always on Top* off, both windows sit at level 0 and hide in fullscreen; by default they are at level 1000. Measured 11 MB and 0% CPU both at rest with the option on and while hidden. WindowServer read 45% during that run, but 46% without the pet too: it came from another app.

### Task 4: colours

**Files:** create `crates/theme/src/look.rs`, `crates/platform/src/tint.rs`; change `crates/theme/src/schema.rs`, `crates/platform/src/macos/{player,panel}.rs`, `apps/desktop/src/{app,menu,pet,settings}.rs`, both built-in `theme.json`.

The five colours of the original (Midnight, Gold, Vaporwave, Matcha, Monochrome) plus *Default*, in a *Color* submenu shown only for themes whose `theme.json` sets `customization.petTint: true`, as upstream. The choice is kept per theme in `petTint`, the original's key and shape (no entry is the default). The recipes are kept as the original's CSS text and turned into colour matrices with the Filter Effects formulas, clamped after each step as browsers draw them.

The colour goes into the pixels of each picture as it is loaded, on its sRGB values. A Core Image filter on the layer was tried first: it costs the same, but Core Image works in the display's colour space (Display P3 here), which put Gold off by up to 0.12 per channel from the CSS result and would differ from display to display. In the pixels it matches the formulas exactly, costs nothing while the pet moves, and only a change of colour reloads the drawing. Only 8-bit RGBA pictures are coloured, which every converted picture is.

The recipes were made for the original's orange pet. Upstream swaps Vaporwave and Matcha for its blue built-in Cloudling so each looks like its name; Pebble and Pebble Dots are blue too and get the same swap. Midnight turns them brown, as it does Cloudling upstream.

- [x] **Step 1:** wrote `filters_follow_the_css` (the spec's values), `each_step_is_clamped`, `recipes_are_the_originals`, `unknown_filter_is_none`, `only_themes_that_allow_it_are_tinted`, the pixel tests in `crates/platform/tests/tint.rs`, `kept_per_theme` and the menu test `colors_only_for_themes_that_allow_them`. They failed to build.
- [x] **Step 2:** implemented; all tests pass, and the panel test reads the coloured pixels back from the real player. Photographed every colour on screen with the first (Core Image) version; the pixel version could not be photographed because the display was asleep, and is to be checked in task 7. Walking with a colour measured as without one (13 MB, 3.5% CPU).

### Task 5: accessories and holidays

**Built on 2026-12-29**, without recorded cases of the original: the rules were read and are tested in `crates/theme/tests/wear.rs`. That the colour leaves the hat alone was seen on macOS.

**Left out of this part by the owner (2026-12-20).** When it comes back, with our own art: One head slot and one mouth slot, placed by the original's layout rules (`pet-accessory-layout.js`), mirrored with the body and outside the colour filter. The holiday outfits (Halloween, Christmas, New Year) replace the head slot on those dates without changing the saved choice.

- [ ] **Step 1 (as planned; not recorded):** record the layout and the holiday windows; write `layout_matches_the_original`, `holiday_keeps_the_choice`, `accessory_ignores_the_filter`. Run. Expected: failure.
- [x] **Step 2:** implemented; all tests pass on macOS. Windows was not compiled.

### Task 6: variants, dark look and import

**Files:** create `crates/theme/src/{variants,import}.rs`, `crates/platform/src/macos/{appearance,choose_file}.rs`, `tools/record-variants.cjs`, `tools/record-import.cjs`; change `crates/theme/src/{schema,cache,look}.rs`, `apps/desktop/src/{themes,menu,app,settings,main}.rs`.

**Variants.** A theme's `variants` are applied to the raw `theme.json` before it is checked, with the original's allow-list of fields and merge rules (`theme-variants.js`): arrays and the listed fields are replaced, objects are merged deeply, `fileHitBoxes` is keyed by file name and drops broken boxes. An unknown variant falls back to `default`. The menu lists them under *Theme → Variant*, default first, when a theme has more than one; the choice is kept per theme in `themeVariant`, without an entry for the default, as upstream. The converter now converts the drawings of every variant, each at the size that variant shows it, so switching never converts again.

**Dark look.** `appearance.dark.assetsDir` names one plain folder beside `assets/` (a single name of letters, digits, `_` and `-`, not `assets`), and every file of `assets/` must have a real file of the same name inside it, as `theme-appearance.js` checks. *Theme → Appearance* offers Follow System, Light and Dark when a theme has a usable dark look; the choice is kept per theme in `themeAppearance` with the original's values (`"light"`, `"dark"`, no entry follows the system). The dark drawings are converted into their own cache (`theme-cache-dark`), and the cache key now covers the whole package, so changing a dark drawing converts again. The system's setting is read from `AppleInterfaceStyle` and watched through the distributed `AppleInterfaceThemeChangedNotification`, with no polling; only a theme that follows the system and has a dark look changes.

**Import.** *Theme → Import Theme…* asks for a `.zip`, unpacks it in the background and shows the theme; a refusal is explained in an alert. The checks are the original's (`settings-theme-importer.js` and the zip reader of `codex-pet-importer.js`): at most 80 MiB zipped, 40 MiB per file and 160 MiB unpacked, `theme.json` at most 512 KiB; exactly one `theme.json` at the root or in one top folder, whose name (or the zip's) becomes the id, cleaned; no `..`, `.` or empty parts, control characters, `<>:"|?*`, Windows device names, names that collide on a case-insensitive disk, encrypted entries, zip64, methods other than stored and deflate, sizes that do not match, or the original's official-theme marker. Reserved ids are the original's built-in themes plus ours (Pebble, Pebble Dots). The files go to a hidden folder first, the theme is checked there (drawings included), and only then renamed into place; a refusal leaves nothing behind.

- [x] **Step 1:** recorded 11 variant merges and 33 zips with the original (the zips themselves are kept in the cases, so the same bytes are imported here); wrote `variants_match_the_original`, `a_theme_lists_its_variants_and_shows_the_one_asked`, `converts_the_drawings_of_every_variant`, `dark_needs_a_full_mirror`, `converts_the_dark_look_from_its_folder`, `dark_follows_the_system`, `imports_and_refuses_as_the_original`, `an_imported_theme_has_only_its_files`, `our_own_themes_are_reserved_too`, `variant_and_appearance_per_theme`, `opens_the_variant_and_the_dark_look_asked`, `variants_appearance_and_import_under_theme` and the AppKit test `appearance`. They failed to build.
- [x] **Step 2:** implemented; every test passes. On screen, a test theme with a dark folder showed its dark drawings with *Dark* chosen and its light ones with *Light* and a variant, each from its own cache; 13 MB, 0% CPU at rest. The file chooser itself is left to the owner's check.

### Task 7: accept

- [x] **Step 1:** measured at rest with each colour, at 6% and 18%, hidden behind a fullscreen app and with a dark look ([measurements](../measurements.md)). Photographed every colour with the pixel version: each matches its name, with Vaporwave and Matcha swapped for the blue pet as upstream does for Cloudling.
- [x] **Step 1b:** made a copy of Pebble with every file renamed (`alt-*.svg`) and every drawing at twice the units (a 128-unit view box), changing only `theme.json` (file names, view box, content box, hit box). It converted and showed at the same size and place as Pebble, eyes and blinks included, with no code change.
- [ ] **Step 2 (owner):** sizes, a second display, a filter, a fullscreen app, and importing a theme.
- [ ] **Step 3:** update `CONTINUE-HERE.md` and commit `docs: record stage 3 part 4`.

## Out of scope

Extra pets (stage 6), the remote theme catalog and Codex Pet import (later stages), the Windows-only rules of `topmost-runtime.js` (recovery of an invisible window, the drag watchdog), and the settings window itself (stage 5).
