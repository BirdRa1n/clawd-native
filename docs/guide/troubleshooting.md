# Troubleshooting

<p align="center"><img src="../media/pet/error.png" width="170" alt="Clawd error"></p>

## Start with the Doctor

Right-click the pet and choose **Doctor…**. It checks the settings file, the local address, your tools, bubbles and theme, and has a *Repair* button for what it can repair. It changes nothing by itself.

<picture><source media="(prefers-color-scheme: dark)" srcset="../media/screens/settings-doctor-dark.png"><img src="../media/screens/settings-doctor-light.png" width="100%" alt="The Doctor tab saying that all is well, with its checks"></picture>

**Connection test** listens for 10 seconds. Ask one of your tools for something in the meantime and it says whether the event came.

## The pet does not react

| Check | Do this |
|---|---|
| The session is older than the connection | Open a **new** session |
| The tool is not connected | *Settings › AI Coding Tools*, **Install** |
| Another program rewrote the tool's settings | **Repair** in the same place |
| Codex has not reviewed the hooks | Run `/hooks` in Codex and trust them |
| Node.js is missing | Install [Node.js](https://nodejs.org) |
| A firewall, security program or proxy is in the way | Allow connections to `127.0.0.1` |

## Bubbles do not show up

- **Do Not Disturb** is on. The pet is asleep; turn it off in its menu.
- **Bubbles are hidden**: see *Settings › Notifications › Bubbles*.
- The tool cannot ask through the pet. See the [*Bubbles* column](ai-tools.md#the-tools).

## I cannot find the pet

Press <kbd>⌘⇧⌥C</kbd> (<kbd>Ctrl+Shift+Alt+C</kbd> on Windows), or open the app again. It may also be in [mini mode](pets-and-themes.md#mini-mode), at the side of the screen, or in a meeting.

## The system will not open the app

See [Installation](installation.md): the first time, both systems ask you to allow it. With 0.1.1 on Windows, make sure that you took everything out of the zip, and that `VCRUNTIME140.dll` [is there](installation.md#version-011).

## A shortcut does nothing

Another program may own it. Choose another in *Settings › Shortcuts*. *Allow* and *Deny* only work while a permission bubble is on screen.

## It uses too much

Choose *Low* or *Potato* in [Performance](performance.md).

## Reset

Quit the app and rename `~/.clawd-native/settings.json`. It starts again with the default settings.

## Report a problem

[Open an issue](https://github.com/BirdRa1n/clawd-native/issues) with the system, the app's version (*Settings › About*), what you did and what happened. The Doctor's *Full report* helps, in English. Read it before you post it.

---

<div align="center">

← [Privacy](privacy.md) · [**Documentation**](../README.md)

</div>
