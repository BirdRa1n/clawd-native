# Agent instructions

Rust reimplementation of clawd-on-desk, with the same features and lower resource use. App languages: English and pt-BR. Documentation, code, comments and commits are always in English.

## Start here

1. `CONTINUE-HERE.md`: status and next task.
2. `docs/04-plan.md` and the stage plan in `docs/stages/`.
3. `docs/03-architecture.md`: decisions and rules that must not change.
4. Only the area you will work on: `docs/01-features.md` and `docs/05-parity.md`.

Files in `docs/catalog/` are large. Search them instead of reading them whole.

## Rules

- The original is the behaviour reference, at the commit in `reference/UPSTREAM`. It is read-only.
- **Never copy art** from the original into this repository. See `docs/06-licensing-and-art.md`.
- Do not hand-edit `docs/catalog/`, `docs/05-parity.md` or the JSON in `reference/`; they are generated.
- Commit messages carry no AI co-author or attribution line.
- Tests never use the real `~/.claude`, `~/.codex` or `~/.clawd` folders. Use a temporary folder.
- Do not install hooks in the user's account without a clear request.
- A channel failure, delay or doubt never becomes a granted or denied permission.
- Keep `core` free of network, files and UI.
- Write the test before the code. Mark as done only after running it.
- Measure resource use when touching the pet or windows.
- The repository is public since 2026-12-22. Do not push, tag or publish a release without the owner's permission.
- The key that signs updates never enters the repository. See `docs/releasing.md`.
