# Building and testing

<p align="center"><img src="media/pet/building.png" width="180" alt="Clawd building"></p>

## What you need

| | |
|---|---|
| [Rust](https://rustup.rs) | `rust-toolchain.toml` picks the version, 1.100.1 |
| [Node.js](https://nodejs.org) | For the hooks, their tests and the tools. 18 or later |
| macOS | Xcode. Version 26 or later to make the package |
| Windows | The Visual Studio build tools for C++ |

## Run it

```bash
git clone https://github.com/BirdRa1n/clawd-native.git
cd clawd-native
cargo run --release -p desktop
```

Only one copy runs for each home folder. To try things **without touching your settings**, give it another home:

```bash
HOME=$(mktemp -d) target/release/clawd-native
```

### Shortcuts for development

| Command | Opens |
|---|---|
| `clawd-native settings 600 theme` | Settings on a tab, for so many seconds |
| `clawd-native dashboard` | The Dashboard |
| `clawd-native guide 1` | The guide, at a step |
| `clawd-native asleep` | The pet in Do Not Disturb, to measure it |
| `clawd-native show working 3` | Only the pet, in a state, with so many sessions |
| `clawd-native convert-theme <folder> <out>` | Converts a theme and ends |

Tabs: `general` `performance` `pet` `companions` `notifications` `sessions` `permissions` `agents` `telegram` `feishu` `slack` `phone` `discord` `theme` `animOverrides` `shortcuts` `recap` `remoteSsh` `doctor` `about`.

## Test it

```bash
cargo test --workspace
```

```bash
node --test hooks/test/*.test.js
```

```bash
cargo clippy --workspace --all-targets
```

**Tests never touch your real `~/.claude`, `~/.codex` or `~/.clawd`.** Each one makes a folder of its own.

### Compared with the original

Much of the behaviour was recorded from the original's own code, by `tools/record-*.cjs`, and the tests replay it here. To record again, you need a copy of it at the commit in [`reference/UPSTREAM`](../reference/UPSTREAM):

```bash
git clone https://github.com/rullerzhou-afk/clawd-on-desk.git ../clawd-on-desk
git -C ../clawd-on-desk checkout e911c8b0c147fa92ca093ed2f65662915cd2d77a
```

## Measure it

```bash
tools/measure.sh <pid> 20
```

Always in a release build, and say on which computer. [Earlier results](measurements.md).

## Disk space

A build with all the tests takes about 3 GB. `target/` keeps what older versions left, and grows with each folder given in `CARGO_TARGET_DIR`: use one, `target/dev`, for tests and clippy too. To start afresh, `cargo clean` or `CARGO_TARGET_DIR=target/dev cargo clean`. The first also takes `target/release/clawd-native`.

## Package it

| | |
|---|---|
| macOS | `packaging/macos.sh` makes the app and the DMG in `dist/`. `ARCHS="arm64 x86_64"` makes them for Apple silicon and for Intel, apart. [`packaging/dmg`](../packaging/dmg) has the window of the DMG |
| Windows | `packaging\windows.ps1` makes the installer, and the zip that installed apps update from |

Both download Clawd Alive, whose art is not in the repository, and check it against the catalogue ([why](06-licensing-and-art.md#the-pet-of-the-first-run)). Nothing is published or installed. To publish a version, see [Releasing](releasing.md).

## Where things are

```text
apps/desktop/   the program, which connects everything
apps/setup/     the installer for Windows
crates/         the parts, one job each
hooks/          the scripts that the tools run, and their tests
assets/         our own pets and sounds
packaging/      icon and packages
tools/          recorders, measuring, documentation art
reference/      data from the original (generated; do not edit)
docs/           you are here
```

## The pictures of the documentation

The diagrams and the chart come from a script. Change it and run:

```bash
node tools/docs-art.js
```

The pictures of the app are recordings, by day and by night. [What each one is, and its licence](media/README.md).

---

<div align="center">

← [Creating a theme](creating-themes.md) · [**Documentation**](README.md)

</div>
