# 01. Features

Survey of clawd-on-desk 1.7.0. Each area has an ID used by the [plan](04-plan.md) and the [parity matrix](05-parity.md), which lists the original files and tests. Exact values live in the [catalog](catalog/README.md). Long-form rules live in [`reference/upstream-docs/`](../reference/upstream-docs/) (partly in Chinese).

**How to use it:** when porting an area, read the entry here, its files in the matrix and the matching tests. If this summary and the original code disagree, the code wins.

## Pet

### WIN. Windows, position and displays
- Two stacked windows: one only draws and ignores the mouse; the other, sized to the body, takes the clicks. Transparent areas let clicks through.
- Never steals keyboard focus. Stays off the taskbar and shows on every workspace.
- Always on top by default, with an option to turn it off. On macOS that change needs a restart.
- Remembers position, size and display. If the display is gone, it returns to a visible area.
- Size is proportional to the display, adjusted for portrait screens, with an option to keep size across displays.
- Send to another display, bring to the primary one, allow edge pinning.
- Hiding in fullscreen is optional (Windows and macOS). Known screen-capture tools get special handling.
- Windows: clicks without activation, recovery of an invisible window, drag watchdog, periodic topmost reassertion.
- Linux: X11, XWayland and cursor through KWin on Plasma Wayland.
- Option to turn off hardware acceleration (affects Windows; needs a restart).

### ANIM. Rendering, visual states and reactions
- Logical state and displayed image are separate. Every swap has a generation number and only counts once the image has really appeared.
- Eyes follow the cursor when idle, with body lean and shadow. 0.5 px steps. Can be turned off.
- Enter and exit transitions, animation restart and fallback image on failure.
- Formats: SVG (CSS, SMIL, and script only in built-in themes), GIF, APNG, WebP, PNG and JPG.
- 23 Clawd-theme animations are sampled at 24 steps per second.
- 2 or 3 clicks poke, on the side of the first one; half of those play *annoyed* when the theme has it. 4 clicks play *double*. Dragging has its own animation. Click window: 400 ms; drag starts after 3 px.
- Circling the pet twice with the cursor makes it dizzy; 12 s cooldown.
- Test results (optional): confetti on pass, shake on failure.
- Idle activities (optional): plays other animations at low, medium or high frequency.
- Outlaw easter egg: with western hat and cigarette, 50% chance per eligible draw, 30 min cooldown.
- Completion and confirmation sounds, volume, mute, and 10 s between sounds.
- Low power: pauses idle and dozing. Deep sleep already pauses by default, with an option to animate when plugged in.

### MOVE. Mini, roam, fence and gravity
- Mini mode on the left or right edge: 30 px snap, crab-walk and jump entry, peek on hover, its own alerts and celebration.
- Free roam: starts after 8 s idle, then every 4 s, at 80 px/s. Can be limited to one axis.
- Custom roam area, chosen on a picker screen.
- Optional gravity: falls, squashes on landing, can be thrown, spins and hits walls.
- Roam and idle activities are mutually exclusive. Roam stops when the pet is hidden or a bubble is visible.

### ACC. Appearance
- 5 colour filters besides the default: Midnight, Gold, Vaporwave, Matcha and Monochrome.
- 8 head accessories and 1 mouth accessory, in independent slots. They follow the body and ignore the colour filter.
- Automatic Halloween, Christmas and New Year outfit, without erasing the user's choice.
- Colours, accessories and light/dark appearance are stored per theme.

### THEME. Themes
- Built in: Clawd, Calico and Cloudling. A template helps create others.
- `theme.json` defines states, tiers by session count, mini, sleep, reactions, timings, sounds, hit areas, eyes and variants.
- Required states: `idle`, `working`, `thinking`. Anything missing uses a fallback chain.
- Imports a theme `.zip`, opens the themes folder, validates and deletes. External SVG is sanitised: no script, events or remote resources.
- Dark variant, mirrored files and per-theme cache.

### COMP. Multiple pets
- Extra pets with their own name, theme, size, display and visibility, managed in the Pet tab and the tray.

### CPET / OTHEME. Outside themes
- CPET: imports a Codex Pet package (`.zip` or `clawd://` link), converts its atlas to a theme, updates and removes it.
- OTHEME: remote catalog of official and community themes, with preview, progress, cancel, size and SHA-256 checks, minimum version, offline mode and uninstall.

## Sessions and agents

### STATE. States and sessions
- Priority: error 8, notification 7, sweeping 6, attention 5, carrying/juggling 4, executing 3.5, working 3, thinking 2, idle 1, sleeping 0.
- Minimum display, set by the theme. Clawd: sweeping 5.5 s; error and notification 5 s; attention 4 s; carrying 3 s; working and thinking 1 s. One-shot states return on their own after the same time, except sweeping (5 min, normally ended by the next event).
- A finished turn is celebrated at once, or after 2 quiet seconds when it is headless or a background task still runs. Live subagents, timers or a stop hook keep it working. Headless sessions never show work, only the celebration.
- Recorded behaviour: `crates/core/tests/traces/`, made by `tools/record-states.cjs`.
- Working changes with 1, 2 and 3+ sessions. Juggling changes with 1 and 2+ subagents.
- Sleep: looks around after 20 s still; yawns at 60 s; dozes; collapses and sleeps after 10 min. Moving the mouse wakes it.
- Do Not Disturb: sleeps and suppresses bubbles **without deciding** permissions for the user.
- Stale session cleanup with 4 configurable timers, dead process detection and recovery after restart.
- Session aliases, subagents, background sessions and deduplication.
- The session snapshot is one shared contract used by the HUD, dashboard, notifications, Discord and phone.

### SRV. Local server
- Listens on `127.0.0.1` only. Tries the previous port, 23333–23337, the last dynamic one, then one from the system. Publishes it in `~/.clawd/runtime.json`.
- Routes: `GET/POST /state`, `POST /permission`, `POST /permission/clawd-on-desk`, `POST /question`, `GET /dsh/focus-stream` and the KWin cursor route.
- Rejects browser requests (`Origin` header, non-local host, duplicated headers).

### AG-BASE / AG-CLAUDE / AG-CODEX / AG-OTHER. Agents
- 29 agents. List, capabilities and event map in [agents.md](catalog/agents.md).
- Only Claude Code and Codex are active by default. Install, pause and uninstall are separate actions; pausing does not remove hooks.
- Detects installed tools, custom folders, and syncs integrations at launch.
- Only changes its own entries in the user's configuration files.
- Claude: several config folders, hook watcher and self-repair, optional status line, auto-start.
- Codex: official hooks with log reading as fallback, profiles, subagents, temporary chats and optional auto-start.
- Custom HTTP agent: reports state only, never decides permissions.

### FOCUS. Back to the right place
- Goes to the session's terminal, tab, editor or app on Windows, macOS and Linux, including multiplexers and a VS Code/Cursor extension.
- If it is not sure, it does not guess the window.

### HIST. History
- Keeps local Claude sessions for 30 days (up to 200) and can resume them. Does not store conversation content.
- New Claude session from a folder, the home directory or by dropping a folder on the pet (Windows/Linux), in normal or dangerous mode.

## Permissions

### PERM. Bubbles
- Summary and detail card. Allow, deny, always allow, agent suggestions and trust session.
- Questions: single or multiple choice, free text, several steps. Plans: view, approve and reply.
- Bubbles stack; when space runs out they group into a queue. Drafts and scroll are kept.
- Follows the pet or stays in a corner. Auto-close configurable per type.
- If the answer comes from the terminal, the bubble goes away.
- Hiding the pet does **not** block new permissions; Do Not Disturb does.
- Optional reminder for an unanswered Claude Desktop question.

### REVIEW. Automation
- Ask every time, auto-approve tools only, or approve everything. The last mode drops to the middle one on restart.
- Per-session permission, risk warning, optional pause on destructive commands and an external review command.
- The list of eligible agents is explicit. Failure or doubt **never** becomes automatic approval.

## Information

### HUD
- Appears when the pet is clicked and can be pinned. Shows state, title, time, context, plan and actions.
- Optional attention badge: `!` for a pending answer and `✓` for an unseen completion.

### DASH. Dashboard
- Local and remote active sessions, quotas, alias, open folder, go to terminal, per-session automation and history.
- Quick select with keys 1 to 9 (macOS and Windows).

### QUOTA. Quotas
- Rings beside the pet and bars in the dashboard, used or remaining, up to 3 providers, merged across machines.
- Low and recovered quota reminders. Claude, Kimi and DeepSeek balance collection is optional, with encrypted keys.

### RECAP. Footprints
- Activity for today, week, month and year per agent. Minimal, local-only data: details for 14 days and summaries for 400.
- Tells apart "zero", "not measured" and "not recorded". No telemetry, cost, tokens or scores.

## Remote

- **TG. Telegram:** approve, deny, answer questions, trust session, completion notices and direct reply to the session.
- **FEISHU. Feishu/Lark:** approval cards over a long connection and approver lookup by e-mail.
- **SLACK:** notices only, by webhook or bot.
- **NTFY:** script bridge, state only; secrets are redacted from messages.
- **MOB. Phone:** installable, read-only page on the local network. QR, paired devices, revocation and optional permission summary.
- **DISC. Discord:** shows agent and state; project name is optional.
- **RSSH. Remote SSH:** profiles, tunnel, hook install and repair, reconnection, single-session mode, Codespaces and per-profile identity.
- **WSL:** finds distributions, pairs and unpairs.
- A failing remote channel never approves or denies.

## System

- **SYS:** pet and tray menus, Do Not Disturb, meeting mode (30, 60 or 120 min), start on login, keep awake, Dock and taskbar icons, tray flash, single instance.
- **SET:** 124 settings, 13 tabs, version migration, backup of a corrupt file, text scale per display.
- **OVER:** swap animation, timings, transitions and sounds per state; import, export and reset.
- **SHORT:** show/hide, quick select, allow and deny; detects conflicts.
- **TUT:** 5-step guide: welcome, agents, shortcuts, features and done.
- **DOC:** checks preferences, server, agents, bubbles, theme, Feishu and SSH; connection test, repair and report.
- **UPD:** check, download and install updates, with progress. The `.deb` package uses APT.
- **PKG:** Windows x64/ARM64, macOS x64/ARM64 and Linux (AppImage and `.deb`).
- **I18N:** the original has 7 languages. Here, **English and pt-BR only**; the structure must accept more later.
