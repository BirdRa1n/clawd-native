# 06. Licensing and art

> Technical summary, not legal advice.

| Item | Upstream licence | Here |
|---|---|---|
| Code, strings, `theme.json`, docs | AGPL-3.0 | May be adapted. The derived project stays AGPL-3.0 and keeps the credits |
| Clawd character | Belongs to Anthropic | **Not copied.** Needs permission |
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

Clawd Alive is the pet of who has not chosen one. It is not in this repository nor in the package: the app downloads it from the official catalogue on the first run, and the guide says who made it and under which licence while it does. Its new animations are CC BY-NC-SA 4.0, the art under them is not relicensed, and the character belongs to Anthropic. Downloading avoids copying the art; it is not a permission from its authors, which is needed before the app is made public.

## Pictures of the documentation

On 2026-12-22 the owner decided to show Clawd Alive in the pictures and recordings of the documentation, knowing that the art under it is not relicensed and that this publishes it. What was agreed with that decision:

- They are recordings of the app. The files of the theme are not copied here.
- They stay in `docs/media/`, with authors and terms in [its own page](media/README.md), and never go into the app or its packages.
- If someone who owns the art asks, they come out. **Pebble** can take their place: it covers the same states and is ours.

This is not a permission from the authors, which is still to be asked for.
