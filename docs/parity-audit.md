# Parity audit on macOS

Made on 2026-12-22 on branch `stage-05`, against the original's commit `e911c8b0`. The areas are those of the [parity matrix](05-parity.md), which maps files, not behaviour. This file says what each area does here.

It rests on the notes of each stage, on the recordings of the original's code that the tests replay, and on the list of settings keys, each with a control or a reason (`crates/ui/tests/screens.rs`). The 735 upstream test files were not read again one by one for it.

- **Done**: does what the original does on macOS, apart from small differences written in the stage's notes.
- **Partly**: the main part is there; what is missing is named.
- **Exception**: left out on purpose. Those marked *owner* were decided by the owner; the others wait for their OK.

"Done" never means "seen with the real tool or account": see *What only the owner can check*.

| Area | State | Missing or different |
|---|---|---|
| WIN: windows, displays | Done | |
| AG-CLAUDE | Done | A session without a window (`claude -p`) is left to decide by itself; the original denies |
| AG-CODEX | Done | |
| AG-BASE: registry, install | Done | |
| SRV: local server | Done | |
| STATE | Done | |
| ACC: accessories, holidays | Done, with our own drawings | Eight hats, a cigarette, the holiday hats and the outlaw drawing they bring, on themes that say where they go. The Work outfit is not built: Clawd Alive does not offer it. Extra pets wear nothing. Not compiled or seen on Windows |
| THEME | Partly | Our own drawings, not the original's characters. The original's scripts that start and check a theme (`create-theme`, `validate-theme`) are not here |
| MOVE | Done | |
| ANIM | Done | |
| SHORT: shortcuts | Done | |
| REVIEW: automation, own check, reminder | Done | The reminder holds a few harmless commands the original lets pass, never the reverse. The own check was tried in the app: an exit code of 0 allowed, 2 and a timeout left the bubble waiting |
| PERM: bubbles | Done | Granting trust to a session does not answer what already waits |
| HUD | Done | Letters instead of the tools' logos; the dot does not pulse |
| FOCUS | Partly | No editor extension of our own: VS Code and Cursor tabs are reached only through the original's extension. A Ghostty tab is found by its terminal, process or folder, not by an id kept from the start. No Orca pane over SSH |
| SYS: menus, meeting, power | Done | |
| I18N | Exception | English and Brazilian Portuguese only, as planned |
| TUT: guide | Done | |
| DASH | Done | |
| OVER: animation and sound | Partly | No pictures of the drawings in the list; `.ogg` cannot be picked |
| SET | Done | Settings changed by another program while the app runs are not seen, as in the original |
| DOC: Doctor | Done | Speaks both languages |
| AG-OTHER | Done | All against recordings or stand-ins; none of the real tools is on this Mac |
| TG, FEISHU, SLACK, NTFY | Done | Never met the real services |
| MOB: phone | Partly | No service worker or lock-screen notice (plain `http` has none) |
| DISC | Done | The owner brings the application and its art |
| RSSH | Partly | Linux and macOS computers only: no Windows ones, no GitHub Codespaces |
| WSL | Not for macOS | |
| QUOTA | Done | |
| RECAP | Done | How much of each hour was recorded is not told |
| HIST | Done | |
| COMP: several pets | Done | |
| CPET | Done | The import of old `profiles.json` files is not here |
| OTHEME | Partly | No preview pictures; `hash-sage` is not offered, by its licence |
| PKG | Partly | The app and DMG are made and checked for Apple silicon. `ARCHS="arm64 x86_64"` makes one for both, not tried: Rust's Intel target is not installed. Not signed for other Macs |
| UPD: updates | Done | Signed releases of this repository, with notes and the owner's OK ([releasing](releasing.md)). Tried with test versions on Windows and macOS |

## What stays open

1. **An editor extension of our own**, for tabs of VS Code and Cursor.
2. **Memory after closing a window**: 25 to 32 MB against a limit of 23 ([stage 5](stages/stage-05.md)).
3. **Intel**: install the target (`rustup target add x86_64-apple-darwin`), build, and try it on such a Mac.

## Decisions of the owner

- Accept the exceptions above that are not marked *owner* and the *Partly* rows, or ask for them.
- Accept the memory after closing a window, or ask for the windows in a process of their own.
- Developer ID certificate and notarization; the final name; when to publish, and with it the updates.

## What only the owner can check

The steps are in each stage's file; this is the whole list.

| Stage | Check |
|---|---|
| [1](stages/stage-01.md) | Clicks beside the pet reach the window behind; typing goes on in another app while the pet is clicked; motion is smooth and sharp, also on an ordinary display |
| [2](stages/stage-02.md) | Remove the hooks and compare `~/.claude/settings.json` with the copy from before |
| [2b and 7](stages/stage-07.md) | Codex and any other tool in use: connect, run, allow and deny, disconnect. The Doctor and its connection test |
| [3](stages/stage-03.md) | 12 against 24 changes per second; the pet on a second display; *Import Theme…* by its file window |
| [4](stages/stage-04.md) | With real Claude Code: allow, deny, a question, a plan, *Go to Terminal*; the menus. Tabs and panes in iTerm2, tmux, Ghostty, cmux, Orca, herdr, Superset, VS Code or Cursor, those in use. A review command of one's own |
| [5](stages/stage-05.md) | Every tab, the guide and the Dashboard by hand, by keyboard and with VoiceOver; the trust button on a Codex bubble |
| [8](stages/stage-08.md) | Telegram, Feishu or Lark, Slack, ntfy, Discord and the phone, with real accounts |
| [9](stages/stage-09.md) | A real computer by SSH: every row of the tab, Codex there, a dropped network, sleep and wake |
| [10](stages/stage-10.md) | Quotas of Claude, Codex, Kimi and DeepSeek; *Resume*; a theme download; a `clawd://` link from the browser; several pets; that Footprints keeps no prompt text |
| [12](stages/stage-12.md) | Open at login, the Dock icon, opening the app again, *Disconnect from every tool…*, another Mac |
| Added on 2026-12-22 | Confetti and shake, edge pinning, the power rules, Antigravity's status line |
