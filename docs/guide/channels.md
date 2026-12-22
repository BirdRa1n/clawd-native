# Away from the desk

<p align="center"><img src="../media/pet/carrying.png" width="170" alt="Clawd carrying"></p>

Everything on this page is **off until you turn it on**.

| Channel | See sessions | Told when done | Answer permissions |
|---|:-:|:-:|:-:|
| [**Telegram**](#telegram) | | ✅ | ✅ |
| [**Feishu / Lark**](#feishu--lark) | | ✅ | ✅ |
| [**Slack**](#slack) | | ✅ | Only told |
| [**Phone on your network**](#phone-on-your-network) | ✅ | ✅ | Only sees |
| [**Discord**](#discord) | Status on your profile | | |
| [**ntfy**](#ntfy) | Brings remote events *to* the pet | | |

> [!IMPORTANT]
> None of these was tried with a real account yet. They were tested against stand-ins on this computer.

**What they have in common:** the first valid answer wins, wherever it comes from. A channel that fails or takes too long decides nothing. Commands and tool input are not sent; the text that does go out has known kinds of secrets masked. Tokens are kept in the macOS Keychain or the Windows Credential Manager, not in the settings file.

## Telegram

1. In Telegram, talk to **@BotFather**, create a bot and copy its token.
2. In *Settings › Telegram*, paste the token and your numeric user ID, and save.
3. Send your bot a message, so that it may write to you.
4. Turn it on and answer the test card that arrives.

Requests come as cards with *Allow* and *Deny*. Only the user you configured, in that chat, can answer.

## Feishu / Lark

1. In the developer console of your platform, create an app with a bot and copy its **App ID** (`cli_…`) and **App Secret**.
2. In *Settings › Feishu / Lark*, choose the platform, save both, and say who approves, by email or ID.
3. Turn it on and send the test card.

Looking up someone by email needs the contact permission on your app.

## Slack

Slack **only tells you**: a session finished, failed, or needs you. You answer on the computer.

Paste an incoming webhook (`https://hooks.slack.com/services/…`), or a bot token with a channel ID, in *Settings › Slack*, and choose what it should tell. Removing it from the app does not revoke it at Slack.

## Phone on your network

<picture><source media="(prefers-color-scheme: dark)" srcset="../media/screens/settings-phone-dark.png"><img src="../media/screens/settings-phone-light.png" width="100%" alt="The LAN Approval tab, with the switch and the paired devices"></picture>

1. Turn on *Enable mobile preview* in *Settings › LAN Approval*.
2. Point the phone's camera at the QR code. Both must be on the same Wi-Fi.

The page shows your sessions and, if you allow it, a summary of the permissions waiting. It **cannot approve or deny**. Up to 20 devices can be paired, and *Reset phone access* cuts them all off.

> [!WARNING]
> It is plain HTTP on your local network: others on it could read what the page shows. Use it only on networks you trust.

## Discord

Shows which tool you are using and whether it is idle, thinking, working or waiting. You need the Discord app open, and an application of your own:

1. Create one at [discord.com/developers](https://discord.com/developers/applications) and copy its **Application ID**.
2. Upload an image called `clawd` in *Rich Presence › Art Assets*. For *Mirror the pet's animation*, also `clawd-working`, `clawd-idle` and so on.
3. Paste the ID in *Settings › Discord Presence* and turn it on.

The project's name is not shown unless you ask for it.

## ntfy

For agents that run where the app cannot reach. A small program listens to an [ntfy](https://ntfy.sh) topic and passes its `clawd-<state>` messages to the pet. It is not in the packages; build it from the source:

```bash
cargo run --release -p channels --bin clawd-ntfy-bridge -- --topic <topic> --agent-id <tool>
```

`--server <url>` uses another server, and `NTFY_TOKEN` a protected topic. Anyone who knows a public topic can write to it, so choose a name that is hard to guess.

---

<div align="center">

← [AI coding tools](ai-tools.md) · [**Documentation**](../README.md) · [Computers over SSH](ssh.md) →

</div>
