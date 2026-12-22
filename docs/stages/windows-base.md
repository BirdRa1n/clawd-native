# Windows base

Everything so far was built on macOS. This makes the parts without windows build, work and be tested on Windows, before the pet itself ([stage 6](../04-plan.md)). Done on 2026-12-22 on Windows 11 x64 with Rust 1.100.1 and Node.js 26. Behaviour follows the original (`hooks/json-utils.js`, `hooks/shared-process.js`).

## What changed

- **Building:** the whole workspace builds. What only macOS has is behind `cfg`, and file modes behind `cfg(unix)`. `convert-theme` works, with its limits of time and memory. `.gitattributes` keeps LF everywhere: some tests compare text.
- **Random bytes** come from the system on every system. On Windows they were zeros, which gave every pet and Footprints file the same names and hung the creation of a second pet. A failure now stops instead.
- **Finding programs:** `node`, `claude`, `codex`, `opencode` and `hermes` with their endings (`.exe`, `.cmd`, `.bat`), in the usual folders of Windows, with nvm-windows, fnm, mise, Volta and Scoop. No console window opens.
- **Hook commands** have the form each agent needs (`crates/agents/src/windows_command.rs`). The path of Node.js decides, so what is written for an SSH computer stays as it was. Claude Code starts Node.js without a shell from 2.1.160, and through PowerShell before that or when Grok, which reads the same file, is there.
- **KiroCrew:** Windows has no locks on folders, so only its two lock files are taken.
- **Status line:** the line that was there before runs in Git's Bash or, without it, PowerShell. When it is stuck, everything it started stops after 3 s.
- **Paths:** sessions, folders of a history, key files, custom programs and Codex's memory worker take the paths of Windows. A path with `/` still counts: it may be an SSH computer's.
- **Terminals and agents** are told by the names of Windows (`crates/platform/src/process.rs`), given a list of processes.
- **Discord** through its named pipe.
- **Tests** set `USERPROFILE` with `HOME`: Node.js on Windows only reads the first, so tests could have reached the real settings.

## Not run on Windows

- `crates/remote/tests/deploy.rs` and `tunnel.rs`: their made-up `ssh` is a script for `sh`.
- The recorded folders of custom programs (they are a Mac's), links and named pipes in themes, file modes, and the whole text of a message to Codex with several lines (npm's `codex.cmd` cannot take one: it is refused, not cut).
- Links in the session history, when the account may not make them.

## Not tried

- Any real agent, Discord, or a real `settings.json`.
- These changes on a Mac. The code for Unix was checked for Linux with `cargo check`, except `channels` and `desktop`, which need the OpenSSL of Linux. **Run the whole suite on a Mac before merging anything on top.**

## Still missing for Windows

- [ ] The pet, screens, tray, shortcuts, sounds, open at login and installer (stages 6 and 12). The program only converts themes.
- [ ] Reading the processes of Windows, and bringing a terminal forward.
- [ ] SSH from Windows: `remote::deploy` builds the paths of the other computer with `Path::join`, which writes `\`.
- [ ] DeepSeek Harness's desktop app, and `file:` addresses with `\` in the real `dsh`.
- [ ] Footprints and settings trust the user's folder to be private; its permissions are not checked.
