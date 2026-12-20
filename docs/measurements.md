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
