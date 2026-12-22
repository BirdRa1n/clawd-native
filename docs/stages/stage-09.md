# Stage 9 on macOS: remote SSH

**Started on 2026-12-21** on branch `stage-05`.

**Goal:** the pet follows agents that run on another computer reached by SSH, and answers their permission requests, without opening anything on the network.

**Spec:** RSSH in the [parity matrix](../05-parity.md); upstream `src/remote-ssh-*.js` at commit `e911c8b0`.

**In scope:** a Mac here; Linux or macOS there, with `sh` and Node.js 18 or later. **Out of scope:** Windows there, WSL and GitHub Codespaces (they come with stage 11 or when the owner asks).

## How it works

1. A **profile** is a host (`name` or `user@name`), and optionally a port, a key file and a label. Profiles live in the setting `remoteSsh.profiles`, with the original's rules.
2. **Follow** opens a listener on `127.0.0.1` for that profile only (the *ingress*) and runs the system's `ssh -N -R 127.0.0.1:<remote port>:127.0.0.1:<ingress port> host`. The remote port is 23437, the last of the app's five, because a pet running there takes the first.
3. **Install** writes our hook scripts and `~/.clawd-native/remote.json` (port and secret, mode 0600) there, and adds our entries to the agents' files. The files are fetched to a temporary folder here, changed by the same installers used on this Mac, and written back only if nobody changed them meanwhile.
4. The hooks there post to the remote end of the tunnel with the profile's secret.

## Rules

- **The other computer is not trusted.** Its other users can reach the remote end of the tunnel, so the ingress refuses anything without the profile's secret (32 hex digits, compared in constant time). It takes only `/state` and `/permission/<secret>`: no process ids, folders or tmux names, which would act on this Mac. Claude's limits are kept under that computer's name (since 2026-12-22).
- A remote session's id is `ssh:<profile>:<id>`, so that it can never pass for a local one. Its host is shown.
- The secret is in the address that Claude Code's settings there call, as in the original, so that file is closed to other users (mode 0600) when we write it.
- `remote.json` wins over `runtime.json`: a computer followed through SSH is not followed by a pet of its own as well. Two Macs cannot follow the same account at once; the last one that installs does.
- A failure, a closed tunnel or a doubt never answers a permission: the agent asks in its own terminal.
- `ssh` runs with `BatchMode=yes` (it never asks for a password), `ExitOnForwardFailure=yes`, keepalives and no agent, X11 or connection sharing. Host keys are never accepted by the app: the owner does that in a terminal.
- A host that begins with `-`, or has anything but letters, digits, `.`, `_`, `-` and one `@`, is refused. Nothing from a profile is ever put in a shell command here.
- The secret is not written to logs or to `settings.json`; it is kept in the Keychain here and in `remote.json` there.
- Errors that waiting does not fix (refused key, unknown host, unknown host key, port taken) stop the profile. The others try again after 5 s, 15 s, 45 s, 2 min and 5 min.

## Tasks

- [x] **1. Profiles** (`crates/remote/src/profile.rs`): parse, validate, compare with cases recorded from `remote-ssh-profile.js`.
- [x] **2. The `ssh` command** (`crates/remote/src/ssh.rs`): arguments, reading its errors, waits; recorded from `remote-ssh-runtime.js`.
- [x] **3. Ingress** (`crates/server`): a second listener with a secret, for one profile.
- [x] **4. Tunnel** (`crates/remote/src/tunnel.rs`): run, watch, try again, stop; tested with a made-up `ssh` program.
- [x] **5. Hook scripts**: `remote.json` instead of `runtime.json` when it exists.
- [x] **6. Install and remove** (`crates/remote/src/deploy.rs`): probe, fetch, change, write back; tested with a made-up `ssh` that runs `sh` in a temporary home.
- [x] **7. Settings tab and wiring**: list, add, remove, follow, install; the computer's name beside the folder's in the HUD and Dashboard.
- [ ] **8. Acceptance**: a real host (the owner's), a dropped network, sleep and wake, memory with a tunnel open.

## What was tested

- `crates/remote/tests/real_ssh.rs` runs the system's `ssh` against a temporary `sshd` on `127.0.0.1` with keys and a home folder made for the test: an unknown host key is refused, the hooks go in, an event and a permission come through, the tunnel comes back after the server falls, nothing stays open after it ends, and the settings file comes back as it was.
- `deploy.rs` and `tunnel.rs` use a made-up `ssh`: a file changed meanwhile, a broken file, linked files, refused keys, a port still held.

## Not tested

Another computer, Linux, a dropped network, sleep and wake, the tab by hand or with VoiceOver, the secret in the real Keychain, the agents themselves, memory with a tunnel open.

## Added on 2026-12-22

- **Our own program there** (`hooks/clawd-native-relay.js`) runs only while the connection lives. It tells what Codex adds to its session logs, after taking out what was said and run, and the Codex log reader here reads those lines as it reads a local file.
- **Without port forwarding** (the original's `stdio` mode): the same program carries the connections over SSH's own input and output, for servers that forbid forwarding.
- **Settings of its own** (the original's `profile-isolated`): Claude Code, Codex and Copilot get folders in `~/.clawd-native/profiles/<id>`, and small programs in its `bin` start them with those. A login made there stays when the hooks go.
- **Claude Code's status line** there, when Claude's quota is on and there is no other. The limits are kept under that computer's name.
- **Hermes Agent**, by its own command.
- On the tab: the name, the key file, the port there, *In the Terminal* and *Details for help* (no secret and no path of this Mac).

Tested: `real_ssh.rs` now goes the whole way twice, with and without forwarding, the Codex lines included; `deploy.rs` covers the status line, the folders of a profile and a made-up `hermes`; `relay.test.js` checks that no text of a conversation leaves that computer.

Not tested: the new rows on screen, *In the Terminal* (macOS asks for permission the first time), the real Codex and Hermes there. The app itself was not driven with a computer, because its secret would go to the owner's real Keychain.

Hooks installed by an earlier version go on working by port forwarding; *Install or repair* brings the rest.

## Gaps

- Windows computers, and with them DeepSeek Harness, which the original installs only there.
- GitHub Codespaces, which the original connects to one command at a time.
- The other tools: the original does not install them there either. Here Gemini CLI, Cursor and Qwen Code are installed as well.
- When a tunnel falls and does not come back at the first try, its sessions are forgotten; they return with their next event.
