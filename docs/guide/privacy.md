# Privacy

<p align="center"><img src="../media/pet/shy.png" width="170" alt="Clawd shy"></p>

**In short:** the app works on your computer. It has no account, no telemetry and no server of its own.

## What the hooks tell the app

| Sent, on this computer only | Not sent |
|---|---|
| Ids of the session and of the tool call | Your prompts |
| What is happening, such as *a tool started* | The agent's answers |
| Name of the tool, the model and the project's folder | The content of your files |
| Title of the session, and how much context is used | Commands and their output |

**Permission requests are different.** To show you what an agent wants to do, the bubble gets the request itself, with the command, question or plan. It stays in memory while it waits.

## What is kept

All in `~/.clawd-native/`:

| | Content | For how long |
|---|---|---|
| Settings and themes | What you chose | Until you delete them |
| Footprints | Counts and hashes. No text, paths or names | 14 days in detail, 400 in daily summaries |
| Recent sessions | Ids, folder, times and title | 30 days, up to 200 sessions |
| Tokens of the channels | In the Keychain or the Credential Manager, **not** in that folder | Until you remove them |

Footprints can be turned off and cleared in *Settings › Footprints*.

## What goes to the internet

| When | To | What |
|---|---|---|
| The app opens, and every 12 hours | GitHub | A look for a new version |
| You close the guide | The theme catalogue on GitHub | A look for a newer Clawd Alive, and its download if there is one |
| You open *Settings › Theme*, or choose a theme there | The theme catalogue on GitHub | The list, and a download |
| You turn on Telegram, Feishu, Slack or Discord | That service | What [its section](channels.md) says |
| You turn on quotas that need it | The provider of that quota | A question about your limits |

The channels' settings can ask for the agent's last reply in the notices. In this version that changes nothing: **what the agent wrote is never sent**.

---

<div align="center">

← [Shortcuts](shortcuts.md) · [**Documentation**](../README.md) · [Troubleshooting](troubleshooting.md) →

</div>
