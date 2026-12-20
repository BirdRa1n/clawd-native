# Measurements

Record results here with the date, machine and exact command.

## SVG converter coverage (2026-12-19)

`svg2anim --check ../clawd-on-desk/assets/svg`, in memory only, upstream commit `e911c8b0`.

| Result | Files |
|---|---|
| No warnings | 32 |
| Plays, with one approximated blend | 7 |
| Loses something (SMIL, `var()`, `fill`, clip around moving parts, turn after uneven scale, `:hover`) | 11 |
| Failed | 0 |

This counts warnings. It does not compare the motion with a browser frame by frame.
