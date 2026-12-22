# Contributing

<p align="center"><img src="docs/media/pet/curious.png" width="170" alt="Clawd curious"></p>

Thank you for wanting to help. The most useful thing today is **trying the app with real tools**: only Claude Code was tried in real sessions so far.

## Tell us how it went

[Open an issue](https://github.com/BirdRa1n/clawd-native/issues) with your system, the app's version, the tool and its version, and what happened. "It works with Gemini CLI" is worth an issue too.

Good places to start:

- One of the [28 tools not tried yet](docs/guide/ai-tools.md#the-tools)
- A [channel](docs/guide/channels.md) with a real account
- An Intel Mac, a second display, a [computer over SSH](docs/guide/ssh.md)
- VoiceOver or Narrator, and the keyboard alone

For a security problem, see [Security](docs/security.md#found-a-problem).

## Change the code

1. For anything large, open an issue first, so that we agree on it.
2. [Build it and run the tests](docs/development.md).
3. Make a branch with one subject.
4. Open a pull request that says what changes, why, and what you did **not** test.

### The rules

| | |
|---|---|
| **Doubt never answers** | A failure, delay or doubt never becomes a permission given or refused |
| **The core is pure** | No files, network or screens in `crates/core` |
| **Only our entries** | We never change anything else in the user's files |
| **Safe tests** | Always in a temporary folder, never in the real `~/.claude`, `~/.codex` or `~/.clawd` |
| **No borrowed art** | Never copy drawings from the original. See [Licensing and art](docs/06-licensing-and-art.md) |
| **Generated files** | Do not edit `docs/catalog/`, `docs/05-parity.md` or the JSON in `reference/` by hand |
| **Two languages** | Every text in the app is in English and Brazilian Portuguese. Code, comments, commits and documentation are in English |

If you use a coding agent, point it to [AGENTS.md](AGENTS.md).

## Draw a pet

A theme does not need Rust. [Creating a theme](docs/creating-themes.md) starts with three drawings.

## Licence

What you send is under the [AGPL-3.0](LICENSE), like the rest.
