# Garden UI

The owner chose the "Garden" proposal on 2026-12-22: one warm look for the guide, the Settings
window, the bubbles, the HUD and the Dashboard, in light and dark, with Clawd Alive as the main pet.

## Goals

- A landscape instead of plain system windows: day in light, night in dark, orange as the accent.
- The guide shows its five steps as plants that grow, and the pet stands in the landscape.
- The pet stands on top of each bubble that asks something.
- Switches, menus, sliders and fields stay the system's own, so VoiceOver, the keyboard and Liquid
  Glass come with them.

## Approaches

| Approach | Trade-off |
|---|---|
| **Own colours, buttons and landscape around the system's controls** (chosen) | Keeps accessibility and memory use; each window is laid out by us |
| A web view for each screen | Closest to the mock-up; tens of megabytes and a second process |
| Everything drawn by us, as on Windows | Same picture everywhere; loses the system's controls on macOS |

## Decisions

- `platform::garden` holds the colours and the landscape, as plain data and SVG, for every system.
  A test keeps the text contrast at 4.5:1 or more.
- The pet on a screen is the drawing of the theme in use, played by the same player. No art of
  Clawd is in this repository.
- Clawd Alive is **downloaded, not bundled**: on the first run, from the official catalogue, with
  its size and SHA-256 checked, its author and licence on the welcome page, and a button to stop.
  Pebble shows until it is ready, and stays when there is no connection.
- A theme the owner already chose is never replaced.
- **Screens move at the rate of the display**, by Core Animation (`macos/motion.rs`): the guide
  opens with the land, the sun or moon, the sprouts and the pet falling into place; pages, the tab
  picked, bubbles, the HUD and the Dashboard come in as they open. The pet plays smoothly on them.
  On the desktop it comes at 24 changes a second, as it is always there. Nothing moves with Reduce
  Motion.
- **Performance tab**, asked for by the owner: the computer (`platform::hardware`, with a picture of
  ours for macOS, Windows and Linux), five profiles from Potato to NASA, the frames a second of the
  pet and of the screens, and a switch for each animation. Any other mix shows as Custom. It is
  saved as this app's own `performance`; watching the cursor and resting stay the original's own
  settings, which a profile picks too. Every choice takes effect at once, in open windows as well.
- The guide waits for the theme chosen instead of showing Pebble first.
- Letters use the system's rounded face; no font is added.

## Not part of it

- The application icon stays, as it cannot use Clawd without permission.

## State on 2026-12-22

Built on branch `feat/garden-ui` for macOS. 836 Rust tests and 113 hook tests pass, fmt and clippy
clean. A first run in a temporary home downloaded Clawd Alive and switched to it. The guide, the
Settings, the permission, question and plan bubbles and the Dashboard were looked at in the running
app in light and dark; the HUD in light. What they cost is in the [measurements](../measurements.md).

The guide, the Settings and a permission bubble were filmed frame by frame while they moved: 60
frames a second, with 1 to 14 frames late in each film, mostly as a window opens.

The Performance tab was looked at in light and dark, down to the first switch. With Potato the pet's
window did not change by a pixel in 8 s, cursor included; the other profiles kept to their rate.

Not checked:

- The confetti, the squash and the rings with their switches off, in the running app.
- The computer's data on Windows (not compiled) and on a real Linux (compiled, its parser tested).

- The motion of the question and plan forms, the Dashboard's opening, the HUD and Reduce Motion.

- **Windows was not compiled.** It got the same colours, the guide as a list of steps and no pet on
  its screens. It was merged on 2026-12-22 as the owner asked, and must still be built and tried there.
- The first run without a connection, the buttons that stop and retry the download, and VoiceOver.
- The new buttons were driven by the tests, not by hand with a mouse.
