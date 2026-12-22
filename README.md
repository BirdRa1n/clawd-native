# clawd-native

A native, lighter version of [Clawd on Desk](https://github.com/rullerzhou-afk/clawd-on-desk), with the same features, in English and Brazilian Portuguese.

> Beta, for Windows 11 (x64) and macOS 14 or later. The name is provisional.

## Install

Take the package from [Releases](https://github.com/BirdRa1n/clawd-native/releases):

- **Windows:** `…-windows-x64-setup.exe` (from 0.1.2 on). Open it, choose the folder and whether you want an icon on the desktop. It needs no administrator, and *Installed apps* takes it away again. The program has no certificate of Microsoft's, so SmartScreen may warn: *More info*, *Run anyway*.
- **macOS:** `…-macos-universal.dmg`. Drag the app to Applications. It is not notarized by Apple, so the first time it has to be allowed in *System Settings › Privacy & Security*, *Open Anyway*.

The app tells you about new versions when it opens and in *Settings › About*, and installs them only with your OK.

**To continue the work, open [CONTINUE-HERE.md](CONTINUE-HERE.md).**

| Document | Content |
|---|---|
| [Features](docs/01-features.md) | What the app does, by area |
| [Screens](docs/02-screens.md) | Windows, tabs, menus and behaviour |
| [Architecture](docs/03-architecture.md) | Technology, targets and decisions |
| [Plan](docs/04-plan.md) | Stages 0 to 12 and acceptance criteria |
| [Parity matrix](docs/05-parity.md) | Every original file mapped to an area and stage |
| [Parity audit](docs/parity-audit.md) | What each area does here on macOS, what is missing and the owner's checks |
| [Releasing](docs/releasing.md) | Publishing a version, the signing key and how the app updates |
| [Licensing and art](docs/06-licensing-and-art.md) | What may and may not be reused |
| [Catalog](docs/catalog/README.md) | Settings, strings, agents, themes, assets, styles and tests |
| [`reference/`](reference/) | JSON data and original documentation |

## Licence

AGPL-3.0. Derived from Clawd on Desk, by rullerzhou-afk and contributors. See [NOTICE.md](NOTICE.md).
