# Finishing the project on macOS

**Decided on 2026-12-21.** The owner asked to finish the project in one go, with full freedom to plan it and split it into sessions. Windows (stage 6), Linux (stage 11) and WSL come after this plan, once macOS is complete. The [staged plan](04-plan.md) still holds; this page only sets the order, what runs in parallel and how the pieces come together.

## Order

| Wave | Work | Where | Branch | Starts after |
|---|---|---|---|---|
| A | Stage 5, tasks 3 to 9: Settings window, tabs, Theme and Animation, Dashboard, guide, import, acceptance | this session | `stage-05` | now |
| B1 | Stage 7: Codex (the old stage 2b), the other agents in the plan's groups, custom HTTP agents, then Doctor | own session | `stage-07` | now |
| B2 | Stage 8: Telegram, Feishu/Lark, Slack, ntfy, phone companion, Discord | own session | `stage-08` | now |
| B3 | Stage 10: quotas and balance, reminders, footprints, history, multiple pets, Codex Pets, theme catalog | own session | `stage-10` | now |
| C | Stage 9 on macOS: remote SSH (WSL waits for Windows) | own session | `stage-09` | B1 merged |
| D | Stage 12 on macOS: app bundle, DMG, signing and notarization, updates, clean removal, parity audit, final measurements | this session | `stage-12` | A, B, C merged |
| later | Stage 6 Windows, stage 11 Linux, WSL, then stage 12 again for them | - | - | the owner asks |

Waves B start from the tip of `stage-05`, which already has the `settings` and `ui` crates. Their engines, adapters and rules do not need the Settings window; each adds its own tab once wave A has the window.

**2026-12-21:** B1, B2 and B3 are merged into `stage-05` rather than `main`, so the Settings window of wave A can draw their tabs. `main` got everything on 2026-12-22, when the owner asked for the merge. Each stage file lists what is still missing.

## How the parallel sessions work

- Each session works in its own worktree and branch, writes its own `docs/stages/stage-NN.md` first (the format of stage 1), and follows [AGENTS.md](../AGENTS.md).
- New code goes in its own crate or module. Changes to `apps/desktop/src/app.rs` stay small: one field, one constructor call, one event hook. This keeps merges simple.
- Settings tabs go in a file of their own under `crates/ui/src/`; the only shared edits are one line in `TABS` and moving their keys out of `not_shown()`.
- A session never edits `CONTINUE-HERE.md`, `docs/04-plan.md` or this page; it writes its status, gaps and the owner's checks in its stage file. This session updates the shared files when it merges.
- A session pushes its branch and does not merge into `main`. This session merges the branches into `main` one at a time, after `stage-05`, running every test after each merge; a branch is first brought up to date with `main` by its own session if the merge conflicts.
- Everything the original tests is ported or marked not applicable with a reason; recorders run the original's code, as the earlier stages did.

## Limits that stay

- Tests never touch the real `~/.claude`, `~/.codex`, `~/.clawd` or any agent's real folder. Nothing is installed in the owner's account without a clear request.
- No real accounts, tokens or bots are created. Channels are tested against local fake servers; the real test with the owner's accounts is an owner check. Secrets go in the Keychain, never in files or logs.
- A channel failure, delay or doubt never becomes a granted or denied permission.
- No publishing (until 2026-12-22, when the owner made the repository public and asked for a first beta): the repository stays private, nothing is released, and the art and licensing questions in [licensing and art](06-licensing-and-art.md) are settled with the owner before stage 12 produces anything public. Signing and notarization need the owner's Apple developer account; that step is the owner's.
- Tools the owner does not have (Codex and most other agents) are implemented against the original's recorded behaviour and marked *not tested in the real tool*.

## Done

macOS is complete when every area of the [parity matrix](05-parity.md) that applies to macOS is done or has an exception the owner approved, the owner's checks of each stage are listed in one place, and the measurements are recorded. The [parity audit](parity-audit.md) of 2026-12-22 lists what is done, what is missing and the owner's checks.
