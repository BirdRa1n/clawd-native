# Stage 9 on macOS: remote SSH

**Started on 2026-12-21** on branch `stage-05`.

**Goal:** the pet follows agents that run on another computer reached by SSH, and answers their permission requests, without opening anything on the network.

**Spec:** RSSH in the [parity matrix](../05-parity.md); upstream `src/remote-ssh-*.js` at commit `e911c8b0`.

**In scope:** a Mac here; Linux or macOS there, with `sh` and Node.js 18 or later. **Out of scope:** Windows there, WSL, GitHub Codespaces and the original's *stdio* transport for gateways that refuse forwarding (they come with stage 11 or when the owner asks).

## How it works

1. A **profile** is a host (`name` or `user@name`), and optionally a port, a key file and a label. Profiles live in the setting `remoteSsh.profiles`, with the original's rules.
2. **Follow** opens a listener on `127.0.0.1` for that profile only (the *ingress*) and runs the system's `ssh -N -R 127.0.0.1:<remote port>:127.0.0.1:<ingress port> host`. The remote port is 23437, the last of the app's five, because a pet running there takes the first.
3. **Install** writes our hook scripts and `~/.clawd-native/remote.json` (port and secret, mode 0600) there, and adds our entries to the agents' files. The files are fetched to a temporary folder here, changed by the same installers used on this Mac, and written back only if nobody changed them meanwhile.
4. The hooks there post to the remote end of the tunnel with the profile's secret.

## Rules

- **The other computer is not trusted.** Its other users can reach the remote end of the tunnel, so the ingress refuses anything without the profile's secret (32 hex digits, compared in constant time). It takes only `/state` and `/permission/<secret>`: no quota, process ids, folders or tmux names, which would act on this Mac.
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

## Gaps

- Only Claude Code, Codex, Gemini CLI, Cursor, Copilot and Qwen Code. Plugins (Pi, OpenCode, OpenClaw) and the other tools are not installed there.
- A port or a key file other than SSH's own choice: the port can be typed; the key file comes from `~/.ssh/config`.
- No *Open Terminal*, diagnostics, per-profile isolated folders, jump host mode, Codex log reading or status line there.
- When a tunnel falls and does not come back at the first try, its sessions are forgotten; they return with their next event.
