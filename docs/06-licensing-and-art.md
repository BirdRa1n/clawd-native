# 06. Licensing and art

> Technical summary, not legal advice.

| Item | Upstream licence | Here |
|---|---|---|
| Code, strings, `theme.json`, docs | AGPL-3.0 | May be adapted. The derived project stays AGPL-3.0 and keeps the credits |
| Clawd character | Belongs to Anthropic | **Not copied** into the repository. Needs permission. The packages bring one theme with it: see [The pet of the first run](#the-pet-of-the-first-run) |
| Calico and Cloudling art, icons and other images | All rights reserved | **Not copied.** Needs permission |
| Grok and KiroCrew fallback icons | CC0 | May be used |
| Lobe icons and Fluent Emoji | MIT | May be used with the licence notice |
| `complete.mp3` | CC0 | May be used |

Check the origin of the other sounds before use.

## What this changes

- The survey records name, size, use, animations and hash of [every asset](catalog/assets.md), but **does not include the art files**.
- **One exception, in the documentation only:** see [Pictures of the documentation](#pictures-of-the-documentation).
- Keeping a repository private does not remove the restriction: the upstream licence also forbids modifying and copying.
- "Same features" is possible without the art. "Same characters" depends on permission.
- If the program is distributed, the source code must be offered to whoever receives it.

## Ways forward

1. **Ask for written permission** from the clawd-on-desk author (Calico and Cloudling) and Anthropic (Clawd).
2. **Create our own characters** covering the same states. This is the plan's default.
3. Choose another name before any publicity; `clawd-native` is provisional.

Keep permissions in `docs/permissions/`.

## The pet of the first run

Clawd Alive is the pet of who has not chosen one. Until 0.1.2 it was not in the packages: the app downloaded it on the first run.

On 2026-12-22 the owner decided that **the packages bring it**, and that the installers show it, after being told that the art under it is not relicensed and that the character belongs to Anthropic. Its new animations are CC BY-NC-SA 4.0. How it is done:

- It is still **not in this repository**. `clawd-native bundle-pet`, which both packaging scripts run, downloads the archive of the official catalogue and checks its size and SHA-256.
- In the package it is in `bundled/`: the archive as it was published, and its drawings converted, with the theme's `LICENSE` and `README.md` beside them.
- The guide and *Settings › Theme* say who made it and under which licence. Clawd Native is free; the licence of the animations forbids commercial use.
- If someone who owns the art asks, it comes out: without `bundled/` the app downloads the theme as before, and the installer shows Pebble.

This is not a permission from the authors, which is still to be asked for.

## Accessories

The hats and the cigarette are this project's own drawings, made by `tools/draw-accessories.py`. Only their ids, sizes and places follow the original.

## Pictures of the documentation

On 2026-12-22 the owner decided to show Clawd Alive in the pictures and recordings of the documentation, knowing that the art under it is not relicensed and that this publishes it. What was agreed with that decision:

- They are recordings of the app. The files of the theme are not copied here.
- They stay in `docs/media/`, with authors and terms in [its own page](media/README.md). The pictures themselves never go into the app or its packages.
- If someone who owns the art asks, they come out. **Pebble** can take their place: it covers the same states and is ours.

This is not a permission from the authors, which is still to be asked for.
