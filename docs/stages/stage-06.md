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

`packaging\windows.ps1` makes `dist\Clawd Native`, a zip of it and the installer, which has that zip in it. People download the installer; installed apps update from the zip. The C runtime is in both programs: a new Windows does not have `VCRUNTIME140.dll`, and 0.1.1 does not open there.

They are **not signed**: on another computer SmartScreen warns about them.

### The installer

`apps/setup`, one file, for this account and without an administrator. Its window is the one of the guide (`SetupWindow` in `platform`): the garden, Pebble doing what each step does, a plant for each step and a bed that grows with the progress. In English and Portuguese, light and dark.

1. *Welcome* says what it does, or which version is there and what becomes of it.
2. *Choices*: the folder, by hand or by the dialog of Windows, with the room it takes; an icon on the desktop (on the first time); opening with Windows (off). Someone who has the app finds what they have.
3. *Installation* closes the app, changes the files as an update does, and writes the shortcuts and the entry in *Installed apps*. When something fails, the old version stays.
4. *Ready* opens the app.

A folder that has other things gets a `Clawd Native` in it. It refuses folders only an administrator changes, as the app could not update itself there, those of the app's own data, and disks without room. When the folder changes, the old one is emptied of what is the app's, and nothing else.

`--quiet [--folder <folder>] [--no-desktop-icon]` does it without a window.

### Taking it away

*Installed apps* starts `clawd-native.exe uninstall`, or `uninstall --quiet` (`apps/desktop/src/uninstalling.rs`). It goes on from a copy in the temporary folder, closes the app, takes its hooks and plugins out of every tool, and removes the program, the shortcuts and the entry. `.clawd-native` stays, unless the owner asks in the window for the settings, the history and the saved keys to go too.

## Checked

- `crates/platform/tests/windows`: 18 parts with real windows, moved by messages, with a picture of each when `CLAWD_PHOTOS` names a folder.
- The whole app with a temporary home: a session through the real hook, a permission allowed by a click in the bubble, one without an answer (nothing was granted), *Go to Terminal* from the Dashboard to a PowerShell window, Settings, guide.
- The Credential Manager, by hand: `cargo test -p channels -- --ignored credential`.
- The system's `ssh` against a door where nobody answers.
- The real installer, in a temporary account: a first installation, a second over the open app, another folder, an update of an installation made by the scripts of 0.1.0 and 0.1.1, and taking it away with a hook of ours and one of the owner's in Claude Code. Its window and the one that takes it away, in light and dark.

Resources are in [measurements](../measurements.md).

## Not tested

- A real agent, Telegram, Slack, Feishu, Discord or phone from Windows, and a real SSH computer. `crates/remote/tests/deploy.rs` and `tunnel.rs` need `sh`; on Windows only their paths and the start of `ssh` are tested.
- A second display, displays with different scales, a screen reader, an input method.
- ARM64, and Windows 10.
- The installer on a Windows that never had the C runtime, by hand. The *Release* workflow installs and removes it on GitHub's computer, which has the runtime.
- *Open at login* and `clawd://` for real: they write to the account.
- **These changes on a Mac.** The macOS files were edited to share types and functions, and could not be compiled here. Run the whole suite on a Mac before merging.

## Left out

- WSL.
- DeepSeek Harness's desktop app, and `file:` addresses with `\` in the real `dsh`.
- The permissions of the folders of Footprints and settings are not checked: they trust the user's folder to be private.
