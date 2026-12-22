# Security

<p align="center"><img src="media/pet/working-4.png" width="180" alt="Clawd in a control room"></p>

The app sits between you and programs that can change your computer. This page says what it trusts, what it does not, and what it cannot protect you from.

## The first rule

> [!IMPORTANT]
> **A failure, a delay or a doubt never becomes a permission given or refused.** With no clear answer from you, or from a rule that you turned on, the request goes back to the agent.

It holds for the bubbles, shortcuts, every channel, SSH and the hooks.

## The local server

- It listens on `127.0.0.1`: other computers cannot reach it.
- It refuses requests from web pages (with `Origin`) and with another host name, so that a site cannot use your browser to talk to it.
- It limits the size of headers and bodies, the time to send them (2 s) and the number of connections.
- An event may change what the pet shows. It cannot approve anything.

**What it does not do:** other programs of your own user can reach it, as they can read your files. The app does not protect you from them.

## Your tools' files

Installing touches **only our entries**. The first time, a copy is kept. A file that changed in the meantime or cannot be read is left alone. Removing puts it back as it was, if nothing else changed.

## Automation

It is off until you turn it on. *Auto-approve* does not survive a restart. The reminder for destructive commands **is not a protection**: it reads the command and holds what it knows, but a script can hide anything. [Modes and checks](guide/permissions.md#automation).

## Channels

- Secrets go to the Keychain or the Credential Manager. They are never in the settings, in files or in logs.
- Only the person and chat that you configured can answer. Each card carries a random number of its own, and the first valid answer wins.
- Text that goes out has known kinds of secrets masked. It is a filter, not a guarantee.
- **The phone only reads.** Its page is plain HTTP on your network: use it only where you trust everyone.

## Computers over SSH

**The other computer is not trusted.**

- The tunnel is the system's own `ssh`, in a mode that never asks for a password. An unknown key is refused; you accept it, in a terminal.
- Each computer has a random secret and an entrance of its own here, which takes only events and permission requests.
- Process ids and folders that come from there are ignored, as they would act on this computer.
- The secret is written on the other computer in a file that only your user can read. An administrator there can read it, and could send false requests.

## Themes

A theme is data. Drawings go through a converter that takes only shapes and movement: **scripts never run**. What it does not know becomes a still picture.

## Updates

`update.json` is signed with Ed25519. The app has the public key, and checks signature, size and SHA-256 before it unpacks anything. The packages are **not** signed by Apple or Microsoft yet, so the first installation depends on GitHub and on you. [How a version is made](releasing.md).

## Found a problem?

Do not write the details in a public issue. Use [**Report a vulnerability**](https://github.com/BirdRa1n/clawd-native/security/advisories/new) if it is available, or open an issue that only asks for a private contact.

---

<div align="center">

← [Events and protocol](events.md) · [**Documentation**](README.md) · [Creating a theme](creating-themes.md) →

</div>
