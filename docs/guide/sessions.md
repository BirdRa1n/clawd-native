# Sessions

<p align="center"><img src="../media/pet/working-3.png" width="190" alt="Clawd at three screens with headphones"></p>

<picture><source media="(prefers-color-scheme: dark)" srcset="../media/screens/sessions-dark.png"><img src="../media/screens/sessions-light.png" width="100%" alt="The compact list and the Dashboard"></picture>

## The compact list

Click the pet. Each row has the session's title, what it is doing and how much of its context is used. Click a row to go to its terminal. The pin keeps the list open.

*Settings › Sessions* chooses what the rows show: state labels, time, context, a marker for sessions that need you.

<picture><source media="(prefers-color-scheme: dark)" srcset="../media/screens/settings-sessions-dark.png"><img src="../media/screens/settings-sessions-light.png" width="100%" alt="The Sessions tab"></picture>

## The Dashboard

⌘-click the pet (Ctrl on Windows), or choose *Open Dashboard* in its menu. Each card has the tool, folder, last event, context and model. You can rename a session, hide it, or open its folder. Keys **1** to **9** go to a session; **Esc** closes.

## Back to the terminal

The app finds the window, and in many terminals the tab or pane, where the session runs. On macOS it knows iTerm2, tmux, Ghostty, cmux and others. Tabs of VS Code and Cursor need the extension of Clawd on Desk; without it, only the window comes forward.

## Quotas

A click on the pet can also show rings beside it, for up to three providers, with how much of your plan's limits is used or left. A reminder can come when little is left, at 20% and 10% unless you choose other levels. Turn both on or off in *Settings › Sessions* and *Notifications*.

## Footprints and history

<picture><source media="(prefers-color-scheme: dark)" srcset="../media/screens/settings-recap-dark.png"><img src="../media/screens/settings-recap-light.png" width="100%" alt="The Footprints tab, with the activity by hour"></picture>

**Footprints** draws when your agents worked. It keeps **counts only**: no prompts, commands, paths or project names. The detail lasts 14 days and the daily summaries 400.

**Recent sessions**, in the Dashboard, keeps up to 200 of the last 30 days. *Resume* picks up a Claude Code conversation that a restart interrupted, with `claude --resume`. It keeps ids, folder, times and title. If the folder is gone, it does not offer to resume.

---

<div align="center">

← [Permissions](permissions.md) · [**Documentation**](../README.md) · [AI coding tools](ai-tools.md) →

</div>
