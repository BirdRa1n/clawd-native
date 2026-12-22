# Installation

<p align="center"><img src="../media/pet/building.png" width="170" alt="Clawd building"></p>

Clawd Native runs on **macOS 14 or later** and **Windows 11 (x64)**. Both packages are on the [Releases](https://github.com/BirdRa1n/clawd-native/releases) page.

To follow coding tools it also needs **[Node.js](https://nodejs.org)**, because the hooks that report to the pet are small Node scripts.

## macOS

1. Download `…-macos-universal.dmg` and open it.
2. Drag **Clawd Native** to *Applications* and open it from there.
3. macOS says that it cannot check the app. Open *System Settings › Privacy & Security*, go down to the message about Clawd Native and choose **Open Anyway**.

You do step 3 once. The app is not notarized by Apple yet.

> [!NOTE]
> The package is made for Apple silicon and Intel, but it was not tried on an Intel Mac.

## Windows

1. Download `…-windows-x64.zip`.
2. **Take everything out** of the zip. Running it from inside the zip does not work.
3. Run `Install.cmd`.
4. If SmartScreen shows a blue notice, choose **More info**, then **Run anyway**. The program has no code signing certificate yet.

It goes to `%LOCALAPPDATA%\Programs\Clawd Native`, for your user only.

## Updates

The app looks for a new version when it opens and every 12 hours, and shows the notes. **It installs only with your OK.** You can also look for one in *Settings › About*.

Each update is signed with this project's key. The app checks the signature, the size and the SHA-256 of the package before it touches anything. If the new version does not start within 90 seconds, the old one comes back and tells you why.

> [!NOTE]
> Updating was tried on Windows. On a Mac it is built but was not tried.

## Removing it

**First, disconnect your tools:** *Settings › About › Disconnect from every tool…* takes the app's entries out of their configuration files, and leaves everything else in them alone.

| | Then |
|---|---|
| **macOS** | Quit the app and move it from *Applications* to the Trash |
| **Windows** | Run `Uninstall.cmd` |

Your settings, themes and local records are in `~/.clawd-native/` (on Windows, `%USERPROFILE%\.clawd-native`). Delete that folder too if you want nothing left.

---

<div align="center">

[**Documentation**](../README.md) · [First steps](first-steps.md) →

</div>
