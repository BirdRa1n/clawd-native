# 02. Screens and visual components

All strings, per screen and in both languages, are in [screen-strings.md](catalog/screen-strings.md). Colours, fonts, radii and animations are in [styles.md](catalog/styles.md). Window sizes and options are in [windows-and-ipc.md](catalog/windows-and-ipc.md).

> This is the survey of the **original's** screens. For the screens of this app, with pictures, see the [guide](README.md). To compare looks, run the original side by side under a separate profile.

## Floating surfaces

| Screen | Content | Source | Area |
|---|---|---|---|
| Pet | Animation, accessories, particles | `index.html`, `renderer.js` | ANIM |
| Hit area | Invisible; click, drag, menu, folder drop | `hit.html`, `hit-renderer.js` | WIN |
| Extra pets | One pet per record | `companion-pet.html` | COMP |
| HUD | Session rows, pin, collapse | `session-hud.html` | HUD |
| Attention badge | `!` or `✓` | `session-status-badge.html` | HUD |
| Quota rings | Up to 3 providers | `quota-ring.html` | QUOTA |
| Bubble | Summary (~340 px) and detail (~500 px): permission, question, plan, notice | `bubble.html` | PERM |
| Bubble queue | "N more" entry and picker list | `permission-queue.html` | PERM |
| Update bubble | Available, progress, ready and error | `update-bubble.html` | UPD |
| Roam area picker | Draw the area on the display | `roam-fence-picker.html` | MOVE |

## Windows

| Screen | Content | Source | Area |
|---|---|---|---|
| Settings | 13 tabs, described below | `settings.html` | SET |
| Dashboard | Sessions, quotas, history and quick select | `dashboard.html` | DASH |
| First run | 5 steps and language picker | `tutorial.html` | TUT |
| Automation warning | Risk, "don't remind me" box and confirmation | `permission-automation-confirmation.html` | REVIEW |
| Resume session | Session ID field | created in `main.js` | HIST |
| Doctor | Modal inside Settings | `settings-doctor-modal.js` | DOC |
| Phone page | Pairing, read-only sessions and permissions | `pwa/` | MOB |

## Settings tabs

1. **General:** language, text size, start on login, low power, plugged-in sleep animation, keep awake, taskbar/Dock, hardware acceleration, reopen the guide.
2. **Pet:** size, keep size across displays, idle behaviour, roam style and area, gravity, edges, auto mini, fullscreen, topmost, eyes, test reactions and multiple pets.
3. **Notifications:** sound, volume, tray flash, bubble position and duration, unanswered question reminder.
4. **Sessions:** dashboard, HUD, label style, badge, rings, quota reminders and cleanup timers.
5. **Permissions & approval:** *On this machine*, *Channels* (Telegram, Feishu/Lark, Slack) and *LAN approval*.
6. **AI tools:** connected, discovered, install all, search, custom folder, WSL and one card per agent (approvals, alerts, connection, quota, advanced, removal).
7. **SSH hosts:** profiles, connect, deploy/repair, authenticate, identity, diagnostics and transport.
8. **Discord Presence:** enable, application ID, mirror animation and show project.
9. **Theme:** built-in, official, community, Codex Pets and user themes. The detail view holds appearance, colour, accessories and holiday outfit.
10. **Animation & sound:** *On/off*, *Animations* and *Sounds*; file picker, timings, hit area, import and export.
11. **Shortcuts:** record, clear, reset and fixed shortcuts.
12. **Footprints:** today, week, month and year; agents, grid, recording and clearing.
13. **About:** version, update, repository, licence, authors and integration removal.

Doctor appears as an indicator in the sidebar.

## Menus

- **Pet (right click):** mini mode, sleep/wake, meeting · dashboard, Footprints, new session, automation · send to display · settings, update, show/hide · quit.
- **Tray:** the state and dashboard items, plus bring to primary display, multiple pets, hide bubbles, sounds, menu bar/Dock icon and start on login.

## Shared behaviour

- Light and dark theme; text scale per display; respects reduced motion.
- Tabs: arrows move focus and Enter/Space activate. Option buttons change directly with the arrows.
- Focus, scroll and drafts survive redraws.
- Every control has normal, focus, loading, error (reverting to the previous value) and disabled states.
- Bubbles, HUD, badge, rings and the update notice must not overlap or leave the work area.
