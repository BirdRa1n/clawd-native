# 04. Staged plan

Each stage ends with something that works and can be tested. The order tackles the biggest risk first: a light native pet.

**Rule:** before starting a stage, create `docs/stages/stage-NN.md` with small tasks and tests, in the format of [stage 1](stages/stage-01.md). IDs lead to the [features](01-features.md) and the [parity matrix](05-parity.md).

| Stage | Result | Areas | Depends on |
|---|---|---|---|
| 0 | Survey, plan and repository | all | - |
| 1 | Native test pet on macOS, measured | WIN | 0 |
| 2 | Pet reacts to Claude Code and Codex | SRV, STATE, AG-BASE, AG-CLAUDE, AG-CODEX | 1 |
| 3 | Complete pet: themes, mini, roam, reactions | ANIM, THEME, MOVE, ACC and the rest of WIN on macOS | 1 |
| 4 | Permissions, HUD, focus, menus and shortcuts | PERM, REVIEW, HUD, FOCUS, SYS, SHORT | 2, 3 |
| 5 | Settings, dashboard, guide and languages | SET, DASH, OVER, TUT, I18N | 4 |
| 6 | Windows at the same level; first daily-use version | WIN and screens 1–5 on Windows | 5 |
| 7 | Remaining agents and Doctor | AG-OTHER, DOC | 5 |
| 8 | Remote channels and phone | TG, FEISHU, SLACK, NTFY, MOB, DISC | 5 |
| 9 | Remote SSH and WSL | RSSH, WSL | 6, 7 |
| 10 | Quotas, footprints, history, multiple pets, outside themes | QUOTA, RECAP, HIST, COMP, CPET, OTHEME | 5 |
| 11 | Linux | all, on Linux | 6 |
| 12 | Installers, updates and final audit | PKG, UPD | 6–11 |

Stages 2 and 3 can run in parallel. So can 7, 8 and 10.

## Done, in any stage

- [ ] Every rule in the stage's areas was compared with the original code and tests.
- [ ] Relevant upstream tests were ported or marked not applicable, with a reason.
- [ ] Strings exist in English and pt-BR.
- [ ] Resource use measured and recorded in `docs/measurements.md`.
- [ ] Tests, `cargo fmt --check` and `cargo clippy -- -D warnings` pass.
- [ ] Manual test done on the real system, with the result recorded.
- [ ] [CONTINUE-HERE.md](../CONTINUE-HERE.md) updated.

## Stages

### 1. Native test pet
Detailed plan: [stage-01.md](stages/stage-01.md).
**Acceptance:** transparent pet, always on top, never stealing focus, clickable only on the body, draggable, eyes following the cursor, within the resource targets.
**If it fails:** revisit the architecture before going on.

### 2. Core, Claude Code and Codex
1. States, priorities, timings and sleep. 2. Sessions, subagents and cleanup. 3. Server and `runtime.json`. 4. Claude hooks with install, repair and removal. 5. Codex hooks and log reading. 6. Connect to the pet.
**Acceptance:** a real session of each tool changes the pet correctly; user configuration is intact after install and removal; the same event sequence yields the same states as the original.

### 3. Complete pet
In four parts; the first is planned in [stage-03.md](stages/stage-03.md).
1. `theme.json` and fallbacks. 2. Full converter plus APNG/GIF/WebP. 3. Visual swap by generation. 4. Eyes, clicks and dragging. 5. Mini, roam, fence and gravity. 6. Colours, accessories and holidays. 7. Sounds and low power. 8. Fullscreen, size across displays, edges and optional topmost. 9. Own or authorised art.
**Acceptance:** one own theme covers every state; an invalid theme does not crash the app; a malicious SVG runs nothing.

### 4. Daily interaction
1. Permission bubble. 2. Questions and plans. 3. Stack and queue. 4. Automation, review and session trust. 5. HUD and badge. 6. Terminal focus. 7. Menus, tray (macOS already has a simple icon, `StatusItem`), meeting and power. 8. Shortcuts.
**Acceptance:** allow, deny, question and plan tested with real Claude and Codex; no failure approves or denies; drafts and IME preserved.

### 5. Screens
1. Engine for the 124 settings. 2. Components and styles. 3. The 13 tabs. 4. Dashboard and quick select. 5. Animation and sound overrides. 6. Guide. 7. Import of the original's preferences.
**Acceptance:** every key in [settings.md](catalog/settings.md) has a control or a justification; screen reader and keyboard work; memory returns after closing. Areas from later stages stay hidden, not broken.

### 6. Windows
1. Pet in a layered window ([decided in stage 6](stages/stage-06.md)). 2. Click without activation, fullscreen and multiple displays. 3. Terminal focus. 4. Tray and auto-start. 5. All screens.
**Acceptance:** the script of stages 1 to 5 repeated on Windows x64 and ARM64.

### 7. Remaining agents
Port in groups: OpenCode family; Kiro; Qwen and Qoder; Pi and OMP; Copilot, Cursor, Gemini and Antigravity; the rest; custom HTTP. Doctor last.
**Acceptance per agent:** install, repair, pause and remove without touching foreign data; events checked; state whether it was tested in the real tool.

### 8. Remote channels
Telegram, Feishu/Lark, Slack, ntfy, phone and Discord.
**Acceptance:** drops and timeouts do not decide; keys in the vault; the phone follows [protocol v1](../reference/upstream-docs/mobile-protocol-v1.md) and is read-only.

### 9. SSH and WSL
Profiles, transports, identity, install, recovery and diagnostics. Read [remote-ssh.md](../reference/upstream-docs/project/remote-ssh.md) first.
**Acceptance:** the original's manual script run on Linux, macOS, Windows, Codespaces and WSL; gaps recorded.

### 10. Information and extras
Quotas, balance, reminders, footprints, history, multiple pets, Codex Pets and theme catalog.
**Acceptance:** no conversation content is stored; not measured shows as `—`; tampered packages are refused.

### 11. Linux
X11, XWayland, GNOME and KDE; focus, tray, auto-start and cursor on KWin.
**Acceptance:** public table of what works in each environment.

### 12. Release
Installers, signing, updates, clean removal, matrix audit and final resource comparison with the original.
**Acceptance:** every area done or with an exception approved by the project owner. Publishing requires settling [licensing and art](06-licensing-and-art.md).

## Risks

| Risk | Response |
|---|---|
| Upstream moves fast (147 commits in 30 days) | Keep the version pinned; update only between stages |
| Unauthorised art | Own art by default |
| GPUI changes or uses too much | Isolated in `ui`; fallback already planned |
| Volume of rules (17 thousand catalogued test cases) | Port by area, never all at once |
| User configuration damaged by hooks | Test in a temporary folder; backup and atomic write |

## Updating the reference

1. Check out the new upstream commit; the extractor records it in `reference/UPSTREAM`.
2. Run `tools/extract-catalog.cjs` and `tools/coverage.cjs`.
3. If a file has no area, the command fails. Classify it in `tools/areas.json`.
4. Review the differences and adjust the plan.
