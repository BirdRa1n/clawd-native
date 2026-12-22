# Stage 6: Windows

**Started and built on 2026-12-22** on branch `stage-06`, on top of the [Windows base](windows-base.md), because the owner asked for everything missing on Windows at once. Windows 11 x64, one display at 150%, Rust 1.100.1.

## Decisions

- **The pet is a layered window** (`UpdateLayeredWindow`), drawn by the program itself from the converted drawings, instead of Windows Composition. The system keeps the picture, so a pet that does not move costs nothing, the window has no opaque rectangle, and no graphics device has to live in memory. The player only wakes when a track changes.
- **The screens are the system's own controls**, painted here (`crates/platform/src/windows/kit.rs`), so that the keyboard, the caret, input methods and screen readers work as everywhere. They follow the light or dark mode.
- **One layer for both systems:** the app only knows `platform::native`, which is `macos` or `windows`. What both share is in `screens.rs`, `review.rs` and `run_command.rs`.
- **The tray icon is always there**, as in the original; *Show in menu bar* and *Show in Dock* do not exist on Windows.
- **Secrets** go to the Credential Manager, as `clawd-native/<account>`, for this account on this computer.
- **Words** that spoke of the Mac have others on Windows (`crates/ui/src/windows_words.rs`), and shortcuts are written `Ctrl+Shift+Y`.
- **Emoji** show in one colour: the text is drawn by GDI.

## Done

- [x] Pet: drawing, tints, drag, click without taking the keyboard, menu, roaming, several displays with their own scales, fullscreen.
- [x] Permission bubbles, questions and plans, HUD, badge, quota ring, area picker.
- [x] Dashboard, Settings, guide.
- [x] Tray, menus, global shortcuts, notices, sounds (in a second process, through the system's player), keep awake, battery.
- [x] Processes of Windows and terminal focus.
- [x] SSH through the OpenSSH of Windows. What is written for the other computer has its paths, not those of Windows.
- [x] Resuming a session and opening a terminal: Windows PowerShell in the terminal the owner chose.
- [x] Open at login, `clawd://` addresses, one copy at a time (opening it again shows the running one).
- [x] Icon, version and manifest in the program, and `packaging/windows.ps1`.

## The package

`packaging\windows.ps1` makes `dist\Clawd Native` and a zip. The program runs from that folder as it is. `Install.cmd` copies it to `%LOCALAPPDATA%\Programs\Clawd Native`, with an entry in the Start menu and in *Installed apps*, for this account and without an administrator; `Uninstall.cmd` takes all of it out and leaves `.clawd-native`.

It is **not signed**: on another computer SmartScreen warns about it.

## Checked

- `crates/platform/tests/windows`: 14 parts with real windows, moved by messages, with a picture of each when `CLAWD_PHOTOS` names a folder.
- The whole app with a temporary home: a session through the real hook, a permission allowed by a click in the bubble, one without an answer (nothing was granted), *Go to Terminal* from the Dashboard to a PowerShell window, Settings, guide.
- The Credential Manager, by hand: `cargo test -p channels -- --ignored credential`.
- The system's `ssh` against a door where nobody answers.
- The package installed and removed in a temporary folder and registry key.

Resources are in [measurements](../measurements.md).

## Not tested

- A real agent, Telegram, Slack, Feishu, Discord or phone from Windows, and a real SSH computer. `crates/remote/tests/deploy.rs` and `tunnel.rs` need `sh`; on Windows only their paths and the start of `ssh` are tested.
- A second display, displays with different scales, light mode, a screen reader, an input method.
- ARM64, and Windows 10.
- *Open at login* and `clawd://` for real: they write to the account.
- **These changes on a Mac.** The macOS files were edited to share types and functions, and could not be compiled here. Run the whole suite on a Mac before merging.

## Left out

- WSL.
- DeepSeek Harness's desktop app, and `file:` addresses with `\` in the real `dsh`.
- The permissions of the folders of Footprints and settings are not checked: they trust the user's folder to be private.
