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

## Windows

Built on 2026-12-22 from the owner's eight design pictures, as on macOS, with one difference they asked
for: the buttons of the window are at the top right.

- **No title bar of the system** (`windows/caption.rs`): the landscape or the page goes up to the
  edge, and the program draws minimise, maximise and close. The system still answers for them, so
  dragging, a double click, snapping and its menu stay.
- **The landscape and the pet in it** are one child window drawn by the program (`scenery.rs`), with
  the same player as the pet on the desktop.
- **A bubble is two windows**: a layered one with the round card and its shadow, and one with the
  system's controls over it. The pet on top is a third, and lets clicks through.
- **Moves** (`motion.rs`, `Coming` in `screen.rs`) follow the same switches of the Performance tab.
- **Controls that slide** take 0.25 s, the time and curve Core Animation uses by default, as the
  program draws them (`Slide` in `motion.rs`): the knob of a switch with its colour, what is behind
  the picked tab or side by side choice (`Group` in `kit.rs`), and the knob of a slider that is
  clicked or moved by the keyboard. A slider that is dragged stays under the mouse. They stand still
  with *Screens coming in* off or with the system's animations off. The times were not compared with
  a real Mac. A move costs 5 to 7 ms of processor, a change of tab 28 with its page, and nothing at
  rest.
- The page has a scroll bar of ours. A choice of two or three short words shows side by side,
  except the language, which is always a menu (`Input::Menu`).
- Letters are Segoe UI, as no font is added. The pictures use a rounder one.
- Debug builds take `CLAWD_LOOK=light` or `dark`, to look at both without changing the system.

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
- The computer's data on a real Linux (compiled, its parser tested).

- The motion of the question and plan forms, the Dashboard's opening, the HUD and Reduce Motion.

- The first run without a connection, the buttons that stop and retry the download, and VoiceOver.
- The new buttons were driven by the tests, not by hand with a mouse.

### On Windows

829 Rust tests, the 16 parts with real windows and 113 hook tests pass; fmt and clippy clean.

Looked at in the running app with a temporary home and Clawd Alive, at 150%: guide steps 1 and 2 by
night and 1, 3 and 5 by day, Settings in both, the Dashboard without sessions, a permission by day
and a question in both, and the guide and Settings maximised and restored. The HUD, the plan and a
Dashboard with sessions were only seen in the pictures of the tests, by night.

Maximising showed the hills covering the moon. `garden::hills` now stops growing in height when the
window is very wide; macOS shares it, and was not compiled after that change.

Not checked:

- The moves frame by frame, and each switch of the Performance tab alone. Potato as a whole was
  measured: nothing moves.
- A real mouse on the new title bar and scroll bar, the keyboard on the side by side choices, a
  screen reader, a second display or another scale, Windows 10.
- The download of Clawd Alive on a first run.
- The scroll bar of a long plan is still the system's, and shows as a darker strip by night.
