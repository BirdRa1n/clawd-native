# Computers over SSH

<p align="center"><img src="../media/pet/working-2.png" width="180" alt="Clawd at two screens"></p>

The pet can follow agents that run on another computer and answer their permission requests. **Nothing is opened to the network**: it all goes through your own SSH connection.

<picture><source media="(prefers-color-scheme: dark)" srcset="../media/screens/settings-remoteSsh-dark.png"><img src="../media/screens/settings-remoteSsh-light.png" width="100%" alt="The SSH computers tab"></picture>

## Before you start

| | |
|---|---|
| **There** | Linux or macOS, with [Node.js](https://nodejs.org) 18 or later |
| **Here** | A connection that works without typing a password: `ssh user@server` must just enter |

Connect once in a terminal first, to accept the computer's key. The app never accepts one for you, and never asks for a password.

## Follow a computer

1. In *Settings › SSH computers*, type it as you do after `ssh`: a name, `user@name`, or a name from `~/.ssh/config`.
2. **Install** puts the hooks there.
3. **Follow** opens the tunnel. Its sessions appear with the computer's name.

If the connection drops, the app tries again after 5 s, 15 s, 45 s, 2 min and 5 min. It stops when waiting would not help: a refused key, an unknown host, a port in use.

## Good to know

- Each computer has its own secret, and requests without it are refused.
- Two of your computers cannot follow the same account at once. The last one to install does.
- Windows computers, WSL and GitHub Codespaces are not supported.
- It was tested with the real `ssh` against a server on the same Mac, not against another computer.

[How it is protected →](../security.md#computers-over-ssh)

---

<div align="center">

← [Away from the desk](channels.md) · [**Documentation**](../README.md) · [Performance](performance.md) →

</div>
