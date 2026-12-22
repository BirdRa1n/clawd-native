# Installation

<p align="center"><img src="../media/pet/building.png" width="170" alt="Clawd building"></p>

Clawd Native runs on **macOS 14 or later** and **Windows 11 (x64)**. Both packages are on the [Releases](https://github.com/BirdRa1n/clawd-native/releases) page.

To follow coding tools it also needs **[Node.js](https://nodejs.org)**, because the hooks that report to the pet are small Node scripts.

## macOS

1. Look at *Apple menu › About This Mac*, and download the file for your Mac:

   | It says | File |
   |---|---|
   | **Chip**: Apple M1 or later | `…-macos-apple-silicon.dmg` |
   | **Processor**: Intel | `…-macos-intel.dmg` |

   Version 0.1.1 has one file for both, `…-macos-universal.dmg`.
2. Open it and drag **Clawd Native** to *Applications*. Open the app from there.
3. macOS says that it cannot check the app. Open *System Settings › Privacy & Security*, go down to the message about Clawd Native and choose **Open Anyway**.

<p align="center"><img src="../media/screens/dmg.png" width="520" alt="The window of the DMG: the app on the left, an arrow over the pet Pebble, and the Applications folder on the right"></p>

You do step 3 once. The app is not notarized by Apple yet.

> [!NOTE]
> The Intel version was not tried on an Intel Mac. A Mac with an Apple chip needs Rosetta to run it, and uses more energy: take the other one. The Apple silicon version does not open on an Intel Mac.

## Windows

### From version 0.1.2 on

1. Download `…-windows-x64-setup.exe` and open it.
2. If SmartScreen shows a blue notice, choose **More info**, then **Run anyway**. The program has no code signing certificate yet.
3. Choose the folder, and whether you want an icon on the desktop and the app to open with Windows.

It installs for your user only and needs no administrator. Run it again later to update, repair or move the app. `--quiet`, with `--folder <folder>` and `--no-desktop-icon` if you like, installs without a window.

### Version 0.1.1

It has no installer yet:

1. Download `…-windows-x64.zip` and **take everything out** of it. Running it from inside the zip does not work.
2. Run `Install.cmd`. The same SmartScreen notice may show up.

It goes to `%LOCALAPPDATA%\Programs\Clawd Native`. If the app does not open and Windows says that `VCRUNTIME140.dll` is missing, install the [Visual C++ Redistributable](https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist) from Microsoft. Later versions do not need it.

## Updates

The app looks for a new version when it opens and every 12 hours, and shows the notes. **It installs only with your OK.** You can also look for one in *Settings › About*.

Each update is signed with this project's key. The app checks the signature, the size and the SHA-256 of the package before it touches anything. If the new version does not start within 90 seconds, the old one comes back and tells you why.

> [!NOTE]
> Updating was tried with test versions, on Windows and on a Mac with an Apple chip. No published version has updated another on a Mac yet.

## Removing it

**macOS, and version 0.1.1 on Windows:** disconnect your tools first, with *Settings › About › Disconnect from every tool…*. It takes the app's entries out of their configuration files, and leaves everything else in them alone.

| | Then |
|---|---|
| **macOS** | Quit the app and move it from *Applications* to the Trash |
| **Windows, from 0.1.2 on** | Use *Installed apps*, in the settings of Windows. It disconnects every tool by itself |
| **Windows, 0.1.1** | Run `Uninstall.cmd` |

Your settings, themes and local records stay in `~/.clawd-native/` (on Windows, `%USERPROFILE%\.clawd-native`). Delete that folder too if you want nothing left. From 0.1.2 on, the window that removes the app on Windows can do it for you.

---

<div align="center">

[**Documentation**](../README.md) · [First steps](first-steps.md) →

</div>
