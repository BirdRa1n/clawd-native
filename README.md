<div align="center">

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/art/hero-dark.png"><img src="docs/media/art/hero-light.png" width="100%" alt="Clawd Native: the pet types on a hill of the garden, by day in the light theme and by night in the dark one"></picture>

**A small, native pet that lives on your desktop and shows what your AI coding agents are doing.**<br>
It types while they work, waves when they need you, celebrates when they finish and naps when nobody is around.

[![Version 0.1.1 beta](https://img.shields.io/badge/version-0.1.1_beta-b34a29?style=flat-square)](https://github.com/BirdRa1n/clawd-native/releases)
[![macOS 14 or later](https://img.shields.io/badge/macOS-14+-a84f33?style=flat-square)](docs/guide/installation.md#macos)
[![Windows 11 x64](https://img.shields.io/badge/Windows-11_x64-a84f33?style=flat-square)](docs/guide/installation.md#windows)
[![Rust](https://img.shields.io/badge/made_with-Rust-3f7f3a?style=flat-square)](docs/03-architecture.md)
[![AGPL-3.0](https://img.shields.io/badge/licence-AGPL--3.0-7a5148?style=flat-square)](LICENSE)

[**Download**](https://github.com/BirdRa1n/clawd-native/releases) · [**Get started**](docs/guide/first-steps.md) · [**Meet the pet**](docs/gallery.md) · [**All the documentation**](docs/README.md)

</div>

## It reacts to your work

<table>
<tr>
<td align="center" width="20%"><img src="docs/media/pet/thinking.png" width="130" alt="Clawd thinking"><br><b>Thinking</b><br><sub>you sent a prompt</sub></td>
<td align="center" width="20%"><img src="docs/media/pet/working.png" width="130" alt="Clawd working"><br><b>Working</b><br><sub>a tool is running</sub></td>
<td align="center" width="20%"><img src="docs/media/pet/needs-you.png" width="130" alt="Clawd raising a light bulb"><br><b>Needs you</b><br><sub>a permission or a question</sub></td>
<td align="center" width="20%"><img src="docs/media/pet/done.png" width="130" alt="Clawd celebrating"><br><b>Done</b><br><sub>the turn is over</sub></td>
<td align="center" width="20%"><img src="docs/media/pet/sleeping.png" width="130" alt="Clawd sleeping"><br><b>Asleep</b><br><sub>nobody around</sub></td>
</tr>
</table>

The more sessions run at once, the busier its desk gets: two screens, three, a control room, chaos. **[See every animation →](docs/gallery.md)**

## Answer without leaving what you are doing

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/screens/bubbles-dark.png"><img src="docs/media/screens/bubbles-light.png" width="100%" alt="Three bubbles beside the pet: a permission request, a question with options and a plan to approve"></picture>

Permission requests, questions and plans open in a bubble next to the pet. Allow, deny, choose an option or suggest changes, and the answer goes straight back to the agent. If the app is closed, slow or in doubt, **it never answers for you**: the agent asks in its own way. [How permissions work →](docs/guide/permissions.md)

## Every session at a glance

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/screens/sessions-dark.png"><img src="docs/media/screens/sessions-light.png" width="100%" alt="The list of sessions beside the pet and the Dashboard, with state, folder, model and context use of each session"></picture>

Click the pet for the compact list. ⌘-click it (Ctrl on Windows) for the Dashboard. One click goes back to the right terminal. [Sessions →](docs/guide/sessions.md)

## Make it yours

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/screens/settings-dark.png"><img src="docs/media/screens/settings-light.png" width="100%" alt="The Performance and Theme tabs of the settings"></picture>

| | |
|---|---|
| 🎨 **[Pets and themes](docs/guide/pets-and-themes.md)** | Themes, colours, several pets at once, free roam, gravity, mini mode |
| 🤖 **[29 coding tools](docs/guide/ai-tools.md)** | Claude Code, Codex, Copilot, Gemini, Cursor, OpenCode and more |
| 📱 **[Away from the desk](docs/guide/channels.md)** | Telegram and Feishu to approve; Slack, phone and Discord to follow |
| 🔐 **[Over SSH](docs/guide/ssh.md)** | Follow agents that run on another computer |
| ⚡ **[Performance profiles](docs/guide/performance.md)** | From *Potato* to *NASA*, you choose what moves |
| 🩺 **[Doctor](docs/guide/troubleshooting.md)** | Says what is wrong and how to repair it |

## Light by design

It is written in Rust, and each system draws the pet and the windows itself. There is no browser inside.

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/art/memory-dark.svg"><img src="docs/media/art/memory-light.svg" width="100%" alt="Memory in use, side by side: Clawd on Desk 193 to 197 MB, Clawd Native 46 MB"></picture>

With settings close to the original's it used 14 to 19 MB. The app takes 15 MB on disk, against 317 MB.

<sub>One machine (MacBook Air M1, 8 GB), one session, 22 December 2026, with different themes. **Total processor use is not settled:** the app's own process uses close to none, but macOS's WindowServer draws the pet, and the original's share of that was not measured. [Method, numbers and limits](docs/comparison-with-original.md).</sub>

## Install

<table>
<tr><td width="50%" valign="top">

**🍎 macOS 14 or later**

1. Get `…-macos-apple-silicon.dmg` (M1 or later) or `…-macos-intel.dmg` from [Releases](https://github.com/BirdRa1n/clawd-native/releases). For 0.1.1, one `…-macos-universal.dmg` is for both.
2. Drag the app to *Applications* and open it.
3. The first time, allow it in *System Settings › Privacy & Security › Open Anyway*.

</td><td width="50%" valign="top">

**🪟 Windows 11 (x64)**

1. Get `…-windows-x64-setup.exe` from [Releases](https://github.com/BirdRa1n/clawd-native/releases) and open it.
2. If SmartScreen warns, choose *More info › Run anyway*.
3. For 0.1.1, which has no installer, get the `.zip`, take **everything** out and run `Install.cmd`.

</td></tr>
</table>

The packages are not signed by Apple or Microsoft yet, which is why both systems warn. [Details, updates and removal →](docs/guide/installation.md)

> [!NOTE]
> This is the **first beta**. Only Claude Code was tried in real sessions; the other tools and the remote channels were tested against recordings and stand-ins. Linux has not started. [What is done and what is missing](docs/parity-audit.md).

## Under the hood

<picture><source media="(prefers-color-scheme: dark)" srcset="docs/media/art/flow-dark.svg"><img src="docs/media/art/flow-light.svg" width="100%" alt="An event goes from the coding agent through a hook to the local server, the core and the pet; your answer goes back the same way"></picture>

Everything stays on `127.0.0.1` unless you turn on something remote. The hooks for your tools send ids, states, titles and folders, not your prompts, code or answers. [Architecture](docs/03-architecture.md) · [Events and protocol](docs/events.md) · [Security](docs/security.md)

```bash
git clone https://github.com/BirdRa1n/clawd-native.git
cd clawd-native
cargo run --release -p desktop
```

[Building and testing](docs/development.md) · [Contributing](CONTRIBUTING.md) · [Creating a theme](docs/creating-themes.md)

## Credits and licence

The code is **AGPL-3.0**. Clawd Native is derived from [Clawd on Desk](https://github.com/rullerzhou-afk/clawd-on-desk), by rullerzhou-afk and contributors. The name is provisional.

The pet in the pictures is **[Clawd Alive](https://github.com/AllanOliveiraM/clawd-alive-theme)**, by Allan Oliveira Miraballes: an unofficial, non-commercial fan theme whose new animations are CC BY-NC-SA 4.0. It is based on the art of Clawd on Desk, which is not relicensed. The Clawd character belongs to Anthropic. The app downloads the theme on the first run; its files are not in this repository. This project is not affiliated with or endorsed by Anthropic. [Pictures and their licences](docs/media/README.md) · [Notice](NOTICE.md)
