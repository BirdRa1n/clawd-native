# Matriz de paridade

> Gerado por `tools/coverage.cjs`. Para mudar a área de um arquivo, edite `tools/areas.json`.

**640** arquivos de código e **735** de teste do original; **0** sem área. A classificação é por nome de arquivo: indica onde procurar, não prova que a regra já foi portada.

| Área | Etapa | Código | Linhas | Testes |
|---|---|---|---|---|
| [WIN](#win) Janelas, posição, tela cheia e vários monitores | 1 | 25 | 8989 | 38 |
| [AG-CLAUDE](#ag-claude) Integração Claude Code | 2 | 18 | 7417 | 20 |
| [AG-CODEX](#ag-codex) Integração Codex | 2 | 32 | 11574 | 48 |
| [AG-BASE](#ag-base) Registro, instalação e sincronização de agentes | 2 | 18 | 8602 | 30 |
| [SRV](#srv) Servidor HTTP local | 2 | 4 | 3283 | 8 |
| [STATE](#state) Máquina de estados e sessões | 2 | 16 | 8320 | 12 |
| [ACC](#acc) Cores, acessórios e roupas de feriado | 3 | 7 | 1277 | 14 |
| [THEME](#theme) Temas, variantes e criação de temas | 3 | 20 | 11061 | 28 |
| [MOVE](#move) Movimento: mini, passeio, cerca e gravidade | 3 | 9 | 3484 | 17 |
| [ANIM](#anim) Renderização, estados visuais e reações | 3 | 13 | 6001 | 19 |
| [SHORT](#short) Atalhos globais | 4 | 4 | 1307 | 4 |
| [REVIEW](#review) Automação de permissões, revisão e lembretes | 4 | 14 | 3950 | 9 |
| [PERM](#perm) Balões de permissão, perguntas e planos | 4 | 24 | 15488 | 61 |
| [HUD](#hud) HUD de sessões e marcador de atenção | 4 | 10 | 2780 | 8 |
| [FOCUS](#focus) Foco de terminal, editor e app de origem | 4 | 14 | 7997 | 40 |
| [SYS](#sys) Menus, bandeja, reunião, energia e ciclo de vida | 4 | 15 | 9784 | 19 |
| [I18N](#i18n) Idiomas (inglês e pt-BR) | 5 | 5 | 15310 | 2 |
| [TUT](#tut) Guia de primeiros passos | 5 | 5 | 1755 | 4 |
| [DASH](#dash) Painel de sessões e seleção rápida | 5 | 7 | 5327 | 10 |
| [OVER](#over) Troca de animações e sons | 5 | 5 | 4260 | 1 |
| [SET](#set) Janela e motor de configurações | 5 | 27 | 26951 | 26 |
| [DOC](#doc) Doctor (diagnóstico e reparo) | 7 | 17 | 7506 | 19 |
| [AG-OUTROS](#ag-outros) Demais 27 agentes | 7 | 125 | 46805 | 110 |
| [TG](#tg) Telegram (aprovação, resposta e notificações) | 8 | 16 | 11913 | 22 |
| [FEISHU](#feishu) Feishu / Lark | 8 | 5 | 3049 | 6 |
| [SLACK](#slack) Slack | 8 | 3 | 1785 | 4 |
| [NTFY](#ntfy) Ponte ntfy e saídas de segredo | 8 | 1 | 67 | 2 |
| [MOB](#mob) Acompanhamento pelo celular (PWA na rede local) | 8 | 11 | 3702 | 11 |
| [DISC](#disc) Discord Rich Presence | 8 | 3 | 930 | 2 |
| [RSSH](#rssh) SSH remoto | 9 | 22 | 18206 | 29 |
| [WSL](#wsl) WSL | 9 | 3 | 902 | 4 |
| [QUOTA](#quota) Cotas, anéis, saldo e lembretes | 10 | 21 | 4210 | 24 |
| [RECAP](#recap) Rastros (retrospectiva local) | 10 | 11 | 5110 | 16 |
| [HIST](#hist) Histórico e retomada de sessões | 10 | 6 | 2256 | 9 |
| [COMP](#comp) Vários pets | 10 | 10 | 1363 | 3 |
| [CPET](#cpet) Importação de Codex Pet | 10 | 3 | 2579 | 5 |
| [OTHEME](#otheme) Temas oficiais e da comunidade (download) | 10 | 6 | 3391 | 7 |
| [PKG](#pkg) Empacotamento, distribuição e scripts de manutenção | 12 | 79 | 16187 | 33 |
| [UPD](#upd) Atualizações do app | 12 | 6 | 3255 | 11 |

## WIN

Janelas, posição, tela cheia e vários monitores. Etapa 1.

<details><summary>Código (25)</summary>

- `src/display-edge.js`
- `src/drag-position.js`
- `src/floating-window-runtime.js`
- `src/hit-geometry.js`
- `src/hit-renderer.js`
- `src/hit.html`
- `src/kwin-scripting.js`
- `src/linux-kwin-cursor.js`
- `src/linux-x11-cursor.js`
- `src/linux-x11-input-hint.js`
- `src/mac-fullscreen-detect.js`
- `src/mac-hide.js`
- `src/mac-window.js`
- `src/pet-geometry-main.js`
- `src/pet-interaction-ipc.js`
- `src/pet-window-runtime.js`
- `src/size-utils.js`
- `src/topmost-runtime.js`
- `src/visible-margins.js`
- `src/win-cloak-recovery.js`
- `src/win-drag-watchdog.js`
- `src/win-fullscreen-detect.js`
- `src/win-hit-window-activation.js`
- `src/window-opacity-transition.js`
- `src/work-area.js`

</details>

<details><summary>Testes a portar (38)</summary>

- `test/display-edge.test.js`
- `test/display-scale-compositor-electron.test.js`
- `test/drag-lock-strand-cross-module.test.js`
- `test/drag-position.test.js`
- `test/edge-virtualization.test.js`
- `test/floating-window-runtime.test.js`
- `test/hit-geometry.test.js`
- `test/linux-x11-input-hint-electron.test.js`
- `test/linux-x11-input-hint.test.js`
- `test/mac-dock-icon-runtime.test.js`
- `test/mac-dock-visibility.test.js`
- `test/mac-fullscreen-detect.test.js`
- `test/mac-hide.test.js`
- `test/mac-tray-icon-assets.test.js`
- `test/mac-window.test.js`
- `test/main-mac-dock-icon.test.js`
- `test/menu-display.test.js`
- `test/menu-drag-lock-strand.test.js`
- `test/menu-owner-xwayland.test.js`
- `test/pet-geometry-main.test.js`
- `test/pet-interaction-ipc.test.js`
- `test/pet-window-runtime.test.js`
- `test/plugin-win-ancestry-walk.test.js`
- `test/size-utils.test.js`
- `test/taskbar.test.js`
- `test/topmost-runtime.test.js`
- `test/visible-margins.test.js`
- `test/win-auto-start-desktop-guard.test.js`
- `test/win-cloak-recovery.test.js`
- `test/win-drag-watchdog.test.js`
- `test/win-fullscreen-detect.test.js`
- `test/win-hit-window-activation.test.js`
- `test/win-native-ancestry-walk.test.js`
- `test/win-snapshot-backoff.test.js`
- `test/window-opacity-transition.test.js`
- `test/windows-installer-app-check.test.js`
- `test/windows-uninstall-cleanup.test.js`
- `test/work-area.test.js`

</details>

## AG-CLAUDE

Integração Claude Code. Etapa 2.

<details><summary>Código (18)</summary>

- `agents/claude-code.js`
- `hooks/auto-start.js`
- `hooks/claude-config-dirs.js`
- `hooks/claude-session-id.js`
- `hooks/claude-statusline-local-chain.js`
- `hooks/claude-statusline.js`
- `hooks/claude-stop-disposition.js`
- `hooks/claude-tool-batch.js`
- `hooks/clawd-hook.js`
- `hooks/install.js`
- `hooks/uninstall.js`
- `src/claude-hook-health-badge.js`
- `src/claude-hook-health.js`
- `src/claude-hook-operations.js`
- `src/claude-settings-watcher.js`
- `src/claude-statusline-consent.js`
- `src/claude-tool-phase.js`
- `src/settings-actions-claude-config-dirs.js`

</details>

<details><summary>Testes a portar (20)</summary>

- `test/auto-start.test.js`
- `test/claude-config-dirs.test.js`
- `test/claude-exec-form.test.js`
- `test/claude-hook-health-badge.test.js`
- `test/claude-hook-health.test.js`
- `test/claude-hook-operations.test.js`
- `test/claude-settings-watcher.test.js`
- `test/claude-statusline-consent.test.js`
- `test/claude-statusline-local-chain.test.js`
- `test/claude-statusline.test.js`
- `test/claude-stop-disposition.test.js`
- `test/claude-subagent-event-sampler.test.js`
- `test/claude-tool-phase-followup.test.js`
- `test/claude-tool-phase.test.js`
- `test/clawd-hook.test.js`
- `test/install-dependency-cli.test.js`
- `test/install.test.js`
- `test/settings-actions-claude-config-dirs.test.js`
- `test/state-claude-executing.test.js`
- `test/uninstall-entrypoint.test.js`

</details>

## AG-CODEX

Integração Codex. Etapa 2.

<details><summary>Código (32)</summary>

- `agents/codex-delegated-child.js`
- `agents/codex-log-monitor.js`
- `agents/codex-subagent-classifier.js`
- `agents/codex.js`
- `hooks/codex-assistant-output.js`
- `hooks/codex-debug-hook.js`
- `hooks/codex-debug-install.js`
- `hooks/codex-hook.js`
- `hooks/codex-install-utils.js`
- `hooks/codex-install.js`
- `hooks/codex-internal-worker.js`
- `hooks/codex-log-event.js`
- `hooks/codex-originator.js`
- `hooks/codex-plan-progress.js`
- `hooks/codex-remote-monitor.js`
- `hooks/codex-session-index.js`
- `hooks/codex-subagent-fields.js`
- `hooks/codex-user-input.js`
- `src/codex-approval-routing.js`
- `src/codex-archive-tracker.js`
- `src/codex-hook-health.js`
- `src/codex-monitor-callback.js`
- `src/codex-official-activity.js`
- `src/codex-profiles.js`
- `src/codex-queue-delivery.js`
- `src/codex-remote-fallback-notice.js`
- `src/codex-session-persistence.js`
- `src/codex-subagent-presentation.js`
- `src/codex-thread-id.js`
- `src/codex-turn-fence.js`
- `src/codex-turn-id.js`
- `src/server-codex-official-turns.js`

</details>

<details><summary>Testes a portar (48)</summary>

- `test/agent-runtime-codex-sessionstart.test.js`
- `test/codex-active-progress.test.js`
- `test/codex-approval-routing-http.test.js`
- `test/codex-approval-routing.test.js`
- `test/codex-archive-tracker.test.js`
- `test/codex-boot-boundary.test.js`
- `test/codex-compaction-followup.test.js`
- `test/codex-debug-hook.test.js`
- `test/codex-debug-install.test.js`
- `test/codex-desktop-title-fallback.test.js`
- `test/codex-dual-ingress.test.js`
- `test/codex-ephemeral-pet-presentation.test.js`
- `test/codex-file-identity.test.js`
- `test/codex-hook-health.test.js`
- `test/codex-hook.test.js`
- `test/codex-install-remote-windows.test.js`
- `test/codex-install.test.js`
- `test/codex-internal-worker.test.js`
- `test/codex-live-process-handoff.test.js`
- `test/codex-log-event.test.js`
- `test/codex-log-monitor.test.js`
- `test/codex-notify-subgate.test.js`
- `test/codex-originator.test.js`
- `test/codex-plan-progress.test.js`
- `test/codex-profiles.test.js`
- `test/codex-queue-delivery.test.js`
- `test/codex-remote-fallback-notice.test.js`
- `test/codex-remote-fallback-review.test.js`
- `test/codex-remote-mcp-http.test.js`
- `test/codex-remote-mcp-routing.test.js`
- `test/codex-remote-monitor.test.js`
- `test/codex-session-index.test.js`
- `test/codex-subagent-animation.test.js`
- `test/codex-subagent-classifier.test.js`
- `test/codex-subagent-completion-cue.test.js`
- `test/codex-subagent-ephemeral-seam.test.js`
- `test/codex-subagent-fields.test.js`
- `test/codex-subagent-file-growth.test.js`
- `test/codex-subagent-priority.test.js`
- `test/codex-title-refresh.test.js`
- `test/codex-turn-fence.test.js`
- `test/codex-turn-id.test.js`
- `test/codex-user-input-fence.test.js`
- `test/codex-user-input.test.js`
- `test/main-codex-auto-start-gate.test.js`
- `test/main-codex-callback.test.js`
- `test/main-codex-log-suppress.test.js`
- `test/state-codex-compaction.test.js`

</details>

## AG-BASE

Registro, instalação e sincronização de agentes. Etapa 2.

<details><summary>Código (18)</summary>

- `agents/registry.js`
- `hooks/cleanup-integrations.js`
- `hooks/context-usage.js`
- `hooks/file-identity.js`
- `hooks/hook-dependency-preflight.js`
- `hooks/json-utils.js`
- `hooks/server-config.js`
- `hooks/state-payload-size.js`
- `src/agent-display-name.js`
- `src/agent-gate.js`
- `src/agent-installation-detector.js`
- `src/agent-runtime-main.js`
- `src/integration-sync.js`
- `src/jsonl-session-title.js`
- `src/server-agent-id.js`
- `src/server-hook-events.js`
- `src/settings-agent-order.js`
- `src/transcript-path.js`

</details>

<details><summary>Testes a portar (30)</summary>

- `test/agent-artifact-kinds.test.js`
- `test/agent-display-name.test.js`
- `test/agent-gate.test.js`
- `test/agent-installation-detector.test.js`
- `test/agent-runtime-main.test.js`
- `test/agents.test.js`
- `test/buddy-hook-delivery.test.js`
- `test/cleanup-integrations-managed-mapping.test.js`
- `test/cleanup-integrations.test.js`
- `test/completion-notify-integration.test.js`
- `test/context-usage.test.js`
- `test/file-identity-integration.test.js`
- `test/file-identity.test.js`
- `test/hook-adapter-b1a-contract.test.js`
- `test/hook-adapter-offline-contract.test.js`
- `test/icon-canonicalization.test.js`
- `test/integration-sync.test.js`
- `test/json-utils.test.js`
- `test/registry.test.js`
- `test/server-agent-id.test.js`
- `test/server-config.test.js`
- `test/server-hook-management.test.js`
- `test/settings-agent-group-layout-electron.test.js`
- `test/settings-agent-managed-uninstall.test.js`
- `test/settings-agent-order.test.js`
- `test/spawned-hook-helper.test.js`
- `test/state-agent-icons.test.js`
- `test/state-notification-hook-gate.test.js`
- `test/state-payload-size.test.js`
- `test/subagent-lifecycle.test.js`

</details>

## SRV

Servidor HTTP local. Etapa 2.

<details><summary>Código (4)</summary>

- `src/local-server-port-hint.js`
- `src/server-route-state.js`
- `src/server-windows-process-metadata.js`
- `src/server.js`

</details>

<details><summary>Testes a portar (8)</summary>

- `test/local-port-clients.test.js`
- `test/local-server-fallback.test.js`
- `test/server-ringbuffer.test.js`
- `test/server-route-state.test.js`
- `test/server-runtime-write.test.js`
- `test/server-start-http.test.js`
- `test/server-state-title.test.js`
- `test/server-windows-process-metadata.test.js`

</details>

## STATE

Máquina de estados e sessões. Etapa 2.

<details><summary>Código (16)</summary>

- `src/host-boot-time.js`
- `src/session-alias.js`
- `src/session-ipc.js`
- `src/session-key.js`
- `src/start-after-pending-loads.js`
- `src/state-account-quota.js`
- `src/state-agent-icons.js`
- `src/state-hitbox-resolver.js`
- `src/state-priority.js`
- `src/state-session-dedupe.js`
- `src/state-session-events.js`
- `src/state-session-snapshot.js`
- `src/state-stale-cleanup.js`
- `src/state-visual-resolver.js`
- `src/state.js`
- `src/subagent-lifecycle.js`

</details>

<details><summary>Testes a portar (12)</summary>

- `test/host-boot-time.test.js`
- `test/session-alias.test.js`
- `test/session-ipc.test.js`
- `test/session-key.test.js`
- `test/start-after-pending-loads.test.js`
- `test/state-hitbox-resolver.test.js`
- `test/state-priority.test.js`
- `test/state-session-events.test.js`
- `test/state-session-snapshot.test.js`
- `test/state-stale-cleanup.test.js`
- `test/state-stdin-diag.test.js`
- `test/state.test.js`

</details>

## ACC

Cores, acessórios e roupas de feriado. Etapa 3.

<details><summary>Código (7)</summary>

- `src/holiday-accessory.js`
- `src/pet-accessory-descriptor.js`
- `src/pet-accessory-hitbox.js`
- `src/pet-accessory-layout.js`
- `src/pet-accessory-mirror.js`
- `src/pet-accessory-state.js`
- `src/pet-customization-catalog.js`

</details>

<details><summary>Testes a portar (14)</summary>

- `test/accessory-assets.test.js`
- `test/accessory-motion-electron.test.js`
- `test/accessory-review-followup.test.js`
- `test/accessory-theme-capability.test.js`
- `test/cigarette-accessory-electron.test.js`
- `test/holiday-accessory.test.js`
- `test/pet-accessory-descriptor.test.js`
- `test/pet-accessory-hitbox.test.js`
- `test/pet-accessory-layout.test.js`
- `test/pet-accessory-mirror.test.js`
- `test/pet-accessory-slots-state.test.js`
- `test/pet-customization-catalog.test.js`
- `test/pr811-accessory-decisions.test.js`
- `test/theme-accessory-overrides.test.js`

</details>

## THEME

Temas, variantes e criação de temas. Etapa 3.

<details><summary>Código (20)</summary>

- `scripts/create-theme.js`
- `scripts/validate-theme.js`
- `src/settings-actions-theme-overrides.js`
- `src/settings-tab-theme.js`
- `src/settings-theme-importer.js`
- `src/theme-appearance.js`
- `src/theme-assets-cache.js`
- `src/theme-attribution.js`
- `src/theme-context.js`
- `src/theme-fade-sequencer.js`
- `src/theme-loader.js`
- `src/theme-metadata.js`
- `src/theme-runtime.js`
- `src/theme-sanitizer.js`
- `src/theme-schema.js`
- `src/theme-variants.js`
- `themes/calico/theme.json`
- `themes/clawd/theme.json`
- `themes/cloudling/theme.json`
- `themes/template/theme.json`

</details>

<details><summary>Testes a portar (28)</summary>

- `test/cloudling-theme.test.js`
- `test/create-theme.test.js`
- `test/main-theme-transition.test.js`
- `test/settings-actions-theme-overrides.test.js`
- `test/settings-tab-theme-official-followups.test.js`
- `test/settings-tab-theme-official-offline.test.js`
- `test/settings-tab-theme-progress-patch.test.js`
- `test/settings-theme-importer-reserved-ids.test.js`
- `test/state-theme-reload-timers.test.js`
- `test/theme-appearance-animation.test.js`
- `test/theme-appearance-loader.test.js`
- `test/theme-appearance-runtime.test.js`
- `test/theme-appearance-settings.test.js`
- `test/theme-assets-cache.test.js`
- `test/theme-context.test.js`
- `test/theme-dotted-dir.test.js`
- `test/theme-fade-sequencer.test.js`
- `test/theme-loader-validate-shape.test.js`
- `test/theme-loader.test.js`
- `test/theme-metadata.test.js`
- `test/theme-override.test.js`
- `test/theme-reload-drag-strand.test.js`
- `test/theme-roam-asset-config.test.js`
- `test/theme-runtime.test.js`
- `test/theme-sanitizer.test.js`
- `test/theme-schema.test.js`
- `test/theme-variants.test.js`
- `test/validate-theme-cli.test.js`

</details>

## MOVE

Movimento: mini, passeio, cerca e gravidade. Etapa 3.

<details><summary>Código (9)</summary>

- `src/gravity.js`
- `src/mini.js`
- `src/preload-roam-fence-picker.js`
- `src/roam-fence-picker-geometry.js`
- `src/roam-fence-picker-renderer.js`
- `src/roam-fence-picker.html`
- `src/roam-fence-picker.js`
- `src/roam-fence.js`
- `src/roam.js`

</details>

<details><summary>Testes a portar (17)</summary>

- `test/clawd-crabwalk-transition.test.js`
- `test/clawd-mini-enter-rendering.test.js`
- `test/gravity.test.js`
- `test/main-gravity-interaction-wiring.test.js`
- `test/main-gravity-placement-wiring.test.js`
- `test/main-gravity-roam-wiring.test.js`
- `test/main-mini-animation-cycle.test.js`
- `test/main-pet-hidden-roam-wiring.test.js`
- `test/main-screen-capture-roam-wiring.test.js`
- `test/mini.test.js`
- `test/preload-roam-fence-picker.test.js`
- `test/roam-fence-picker-geometry.test.js`
- `test/roam-fence-picker-renderer.test.js`
- `test/roam-fence-picker.test.js`
- `test/roam-fence.test.js`
- `test/roam.test.js`
- `test/size-preview-roam.test.js`

</details>

## ANIM

Renderização, estados visuais e reações. Etapa 3.

<details><summary>Código (13)</summary>

- `src/animation-cycle.js`
- `src/displayed-visual-projection.js`
- `src/idle-activity.js`
- `src/idle-visual.js`
- `src/index.html`
- `src/mirrored-files.js`
- `src/pet-visual-swap-policy.js`
- `src/preload-hit.js`
- `src/preload.js`
- `src/renderer-config-channel.js`
- `src/renderer.js`
- `src/styles.css`
- `src/test-reaction.js`

</details>

<details><summary>Testes a portar (19)</summary>

- `test/animation-cycle.test.js`
- `test/clawd-object-channel-compositing.test.js`
- `test/default-sounds.test.js`
- `test/displayed-visual-projection.test.js`
- `test/hit-renderer.test.js`
- `test/idle-activity.test.js`
- `test/idle-visual.test.js`
- `test/main-idle-activity-wiring.test.js`
- `test/main-idle-mirror.test.js`
- `test/main-idle-visual-wiring.test.js`
- `test/mirrored-files.test.js`
- `test/outlaw-bender-asset.test.js`
- `test/outlaw-bender-electron.test.js`
- `test/renderer-config-channel.test.js`
- `test/renderer-low-power.test.js`
- `test/session-renderer-behavior.test.js`
- `test/state-display-svg.test.js`
- `test/state-visual-resolver.test.js`
- `test/test-reaction.test.js`

</details>

## SHORT

Atalhos globais. Etapa 4.

<details><summary>Código (4)</summary>

- `src/settings-actions-shortcuts.js`
- `src/settings-tab-shortcuts.js`
- `src/shortcut-actions.js`
- `src/shortcut-runtime.js`

</details>

<details><summary>Testes a portar (4)</summary>

- `test/settings-actions-shortcuts.test.js`
- `test/shortcut-actions.test.js`
- `test/shortcut-platform-gate.test.js`
- `test/shortcut-runtime.test.js`

</details>

## REVIEW

Automação de permissões, revisão e lembretes. Etapa 4.

<details><summary>Código (14)</summary>

- `src/permission-automation-confirmation-renderer.js`
- `src/permission-automation-confirmation.css`
- `src/permission-automation-confirmation.html`
- `src/permission-automation-confirmation.js`
- `src/permission-automation-policy.js`
- `src/permission-reminder.js`
- `src/permission-review-command.js`
- `src/permission-review.js`
- `src/preload-permission-automation-confirmation.js`
- `src/session-automation-coordinator.js`
- `src/session-automation-dialog-parent.js`
- `src/session-automation-identity.js`
- `src/session-automation-remote.js`
- `src/session-automation-store.js`

</details>

<details><summary>Testes a portar (9)</summary>

- `test/permission-automation-confirmation.test.js`
- `test/permission-automation-policy.test.js`
- `test/permission-destructive-reminder.test.js`
- `test/permission-session-automation-live-gate.test.js`
- `test/session-automation-coordinator.test.js`
- `test/session-automation-dialog-parent.test.js`
- `test/session-automation-identity.test.js`
- `test/session-automation-remote.test.js`
- `test/session-automation-store.test.js`

</details>

## PERM

Balões de permissão, perguntas e planos. Etapa 4.

<details><summary>Código (24)</summary>

- `src/agent-question-wire.js`
- `src/approval-reminder-session.js`
- `src/bubble-format.js`
- `src/bubble-policy.js`
- `src/bubble-renderer.js`
- `src/bubble-work-area.js`
- `src/bubble.css`
- `src/bubble.html`
- `src/claude-turn-ask-reminder.js`
- `src/claude-turn-ask.js`
- `src/opencode-family-permission-identity.js`
- `src/passive-notify-entry.js`
- `src/permission-overflow-model.js`
- `src/permission-presentation-refresh.js`
- `src/permission-queue-renderer.js`
- `src/permission-queue.css`
- `src/permission-queue.html`
- `src/permission.js`
- `src/preload-bubble.js`
- `src/preload-permission-queue.js`
- `src/server-permission-utils.js`
- `src/server-route-permission.js`
- `src/server-route-question.js`
- `src/settings-tab-permissions.js`

</details>

<details><summary>Testes a portar (61)</summary>

- `test/agent-question-roundtrip.test.js`
- `test/agent-question-wire.test.js`
- `test/bubble-elicitation-layout-electron.test.js`
- `test/bubble-elicitation-other.test.js`
- `test/bubble-elicitation-overflow.test.js`
- `test/bubble-elicitation-stepper.test.js`
- `test/bubble-family-render.test.js`
- `test/bubble-format.test.js`
- `test/bubble-go-to-terminal.test.js`
- `test/bubble-html-assets.test.js`
- `test/bubble-irreversible.test.js`
- `test/bubble-kimi-cue.test.js`
- `test/bubble-mcp-labeling.test.js`
- `test/bubble-policy.test.js`
- `test/bubble-work-area.test.js`
- `test/claude-turn-ask-reminder.test.js`
- `test/claude-turn-ask.test.js`
- `test/codex-permission-state-cleanup.test.js`
- `test/codex-remote-fallback-bubble.test.js`
- `test/codex-remote-fallback-permission.test.js`
- `test/dsh-permission-close.test.js`
- `test/elicitation.test.js`
- `test/opencode-v2-permission.test.js`
- `test/permission-640-editing-freeze.test.js`
- `test/permission-auto-approve.test.js`
- `test/permission-autoclose-dismiss.test.js`
- `test/permission-codex-response.test.js`
- `test/permission-dismiss-by-agent.test.js`
- `test/permission-dsh-response.test.js`
- `test/permission-elicitation-deny-focus.test.js`
- `test/permission-expanded-bubble.test.js`
- `test/permission-external-review.test.js`
- `test/permission-family-lifecycle.test.js`
- `test/permission-family-payload.test.js`
- `test/permission-family-roundtrip.test.js`
- `test/permission-first-position.test.js`
- `test/permission-go-to-terminal-wire.test.js`
- `test/permission-hidden-pet-hotkeys.test.js`
- `test/permission-hotkey-focus.test.js`
- `test/permission-ime-editing.test.js`
- `test/permission-ingress-electron.test.js`
- `test/permission-notify-autoclose.test.js`
- `test/permission-overflow-model.test.js`
- `test/permission-overflow-queue.test.js`
- `test/permission-partial-create-rollback.test.js`
- `test/permission-plan-feedback.test.js`
- `test/permission-queue-renderer.test.js`
- `test/permission-reposition.test.js`
- `test/permission-session-dismiss.test.js`
- `test/permission-zcode-response.test.js`
- `test/server-agent-question.test.js`
- `test/server-codex-permission.test.js`
- `test/server-permission-ingress.test.js`
- `test/server-permission-input.test.js`
- `test/server-permission-state-cleanup.test.js`
- `test/server-permission-subgate.test.js`
- `test/server-qwen-permission.test.js`
- `test/server-route-permission.test.js`
- `test/server-zcode-permission.test.js`
- `test/state-kimi-permission.test.js`
- `test/windows-installer-permission-check.test.js`

</details>

## HUD

HUD de sessões e marcador de atenção. Etapa 4.

<details><summary>Código (10)</summary>

- `src/preload-session-hud.js`
- `src/preload-session-status-badge.js`
- `src/session-hud-renderer.js`
- `src/session-hud-tagged-fallback.js`
- `src/session-hud.html`
- `src/session-hud.js`
- `src/session-status-badge-geometry.js`
- `src/session-status-badge-renderer.js`
- `src/session-status-badge.html`
- `src/session-status-summary.js`

</details>

<details><summary>Testes a portar (8)</summary>

- `test/codex-ephemeral-hud.test.js`
- `test/session-hud-fallback-layout-electron.test.js`
- `test/session-hud-style.test.js`
- `test/session-hud.test.js`
- `test/session-status-badge-layout-electron.test.js`
- `test/session-status-badge.test.js`
- `test/session-status-summary.test.js`
- `test/settings-codex-ephemeral-hud.test.js`

</details>

## FOCUS

Foco de terminal, editor e app de origem. Etapa 4.

<details><summary>Código (14)</summary>

- `extensions/vscode/extension.js`
- `hooks/kimi-process-names.js`
- `hooks/pid-cache.js`
- `hooks/shared-process.js`
- `src/copilot-terminal-wait.js`
- `src/dsh-focus-stream.js`
- `src/focus.js`
- `src/process-app-focus.js`
- `src/session-focus-handoff.js`
- `src/session-focus-unavailable.js`
- `src/session-focus.js`
- `src/win-foreground-terminal.js`
- `src/win-process-ancestry.js`
- `src/windows-process-chain-shadow-log.js`

</details>

<details><summary>Testes a portar (40)</summary>

- `test/clawd-hook-pid-cache.test.js`
- `test/codebuddy-ide-focus.test.js`
- `test/codebuddy-pid-cache.test.js`
- `test/codex-ephemeral-focus.test.js`
- `test/codex-hook-pid-cache.test.js`
- `test/codex-subagent-official-terminal.test.js`
- `test/copilot-terminal-wait-runtime.test.js`
- `test/copilot-terminal-wait.test.js`
- `test/dsh-focus-stream.test.js`
- `test/focus-cmux.test.js`
- `test/focus-cmux2.test.js`
- `test/focus-ghostty-space.test.js`
- `test/focus-ghostty-stone.test.js`
- `test/focus-herdr.test.js`
- `test/focus-iterm-tab.test.js`
- `test/focus-linux-kde.test.js`
- `test/focus-mac-extras.test.js`
- `test/focus-mac-open.test.js`
- `test/focus-orca.test.js`
- `test/focus-superset.test.js`
- `test/focus-tmux.test.js`
- `test/focus-windows-console-probe.test.js`
- `test/focus-windows-editor.test.js`
- `test/focus-windows.test.js`
- `test/hook-pid-cache-contexts.test.js`
- `test/pid-cache-sanitized.test.js`
- `test/pid-cache.test.js`
- `test/pid-resolver-context.test.js`
- `test/pid-resolver-offline-gate.test.js`
- `test/process-app-focus.test.js`
- `test/session-focus-handoff.test.js`
- `test/session-focus-unavailable.test.js`
- `test/session-focus.test.js`
- `test/shared-process.test.js`
- `test/state-source-pid-merge.test.js`
- `test/vscode-extension.test.js`
- `test/win-foreground-terminal.test.js`
- `test/win-process-ancestry.test.js`
- `test/windows-process-chain-shadow-log.test.js`
- `test/workbuddy-pid-cache.test.js`

</details>

## SYS

Menus, bandeja, reunião, energia e ciclo de vida. Etapa 4.

<details><summary>Código (15)</summary>

- `src/log-rotate.js`
- `src/log-timestamp.js`
- `src/login-item.js`
- `src/mac-dock-icon-runtime.js`
- `src/mac-dock-visibility.js`
- `src/main.js`
- `src/meeting-mode.js`
- `src/menu.js`
- `src/session-open-folder.js`
- `src/system-wake-recovery.js`
- `src/taskbar.js`
- `src/tick.js`
- `src/tray-balloon-owner.js`
- `src/tray-flash-icon.js`
- `src/win-auto-start-desktop-guard.js`

</details>

<details><summary>Testes a portar (19)</summary>

- `test/log-rotate.test.js`
- `test/log-timestamp.test.js`
- `test/main-meeting-mode-wiring.test.js`
- `test/main-pet-hidden-page-wiring.test.js`
- `test/main-size-preview-wiring.test.js`
- `test/main-startup-health-nudges.test.js`
- `test/meeting-mode.test.js`
- `test/menu-auto-approve.test.js`
- `test/menu-autostart.test.js`
- `test/menu-hide-pet.test.js`
- `test/menu-size-preview.test.js`
- `test/powershell-single-quote.test.js`
- `test/session-open-folder.test.js`
- `test/startup-node-lookup.test.js`
- `test/state-startup-recovery-detect.test.js`
- `test/system-wake-recovery.test.js`
- `test/tick.test.js`
- `test/tray-balloon-owner.test.js`
- `test/tray-flash-icon.test.js`

</details>

## I18N

Idiomas (inglês e pt-BR). Etapa 5.

<details><summary>Código (5)</summary>

- `src/i18n.js`
- `src/language-picker.css`
- `src/language-picker.js`
- `src/network/mobile-pwa-i18n.js`
- `src/settings-i18n.js`

</details>

<details><summary>Testes a portar (2)</summary>

- `test/i18n.test.js`
- `test/mobile-pwa-i18n.test.js`

</details>

## TUT

Guia de primeiros passos. Etapa 5.

<details><summary>Código (5)</summary>

- `src/preload-tutorial.js`
- `src/tutorial-agent-buckets.js`
- `src/tutorial-renderer.js`
- `src/tutorial.html`
- `src/tutorial.js`

</details>

<details><summary>Testes a portar (4)</summary>

- `test/tutorial-agent-buckets.test.js`
- `test/tutorial-hero-asset.test.js`
- `test/tutorial-renderer-agent-icons.test.js`
- `test/tutorial.test.js`

</details>

## DASH

Painel de sessões e seleção rápida. Etapa 5.

<details><summary>Código (7)</summary>

- `src/dashboard-host.js`
- `src/dashboard-quick-mode.js`
- `src/dashboard-renderer.js`
- `src/dashboard.html`
- `src/dashboard.js`
- `src/preload-dashboard.js`
- `src/quick-select-origin-focus.js`

</details>

<details><summary>Testes a portar (10)</summary>

- `test/dashboard-host.test.js`
- `test/dashboard-plan-progress.test.js`
- `test/dashboard-quick-app-quit.test.js`
- `test/dashboard-quick-hidden-exit.test.js`
- `test/dashboard-quick-invalidate-focus.test.js`
- `test/dashboard-quick-mode.test.js`
- `test/dashboard-quick-renderer.test.js`
- `test/dashboard-quick-scroll.test.js`
- `test/dashboard.test.js`
- `test/quick-select-origin-focus.test.js`

</details>

## OVER

Troca de animações e sons. Etapa 5.

<details><summary>Código (5)</summary>

- `src/settings-anim-overrides-merge.js`
- `src/settings-animation-overrides-main.js`
- `src/settings-animation-preview.html`
- `src/settings-tab-anim-map.js`
- `src/settings-tab-anim-overrides.js`

</details>

<details><summary>Testes a portar (1)</summary>

- `test/settings-animation-overrides-main.test.js`

</details>

## SET

Janela e motor de configurações. Etapa 5.

<details><summary>Código (27)</summary>

- `src/prefs.js`
- `src/preload-settings.js`
- `src/roam-fence-settings.js`
- `src/settings-actions-agents.js`
- `src/settings-actions-system.js`
- `src/settings-actions.js`
- `src/settings-controller.js`
- `src/settings-effect-router.js`
- `src/settings-icons.js`
- `src/settings-ipc.js`
- `src/settings-renderer.js`
- `src/settings-size-preview-session.js`
- `src/settings-size-slider.js`
- `src/settings-store.js`
- `src/settings-tab-about.js`
- `src/settings-tab-agents.js`
- `src/settings-tab-general.js`
- `src/settings-tab-notifications.js`
- `src/settings-tab-pet.js`
- `src/settings-tab-sessions.js`
- `src/settings-ui-core.js`
- `src/settings-validators.js`
- `src/settings-window-icon.js`
- `src/settings-window.js`
- `src/settings.css`
- `src/settings.html`
- `src/text-scale.js`

</details>

<details><summary>Testes a portar (26)</summary>

- `test/main-gravity-settings-wiring.test.js`
- `test/prefs.test.js`
- `test/preload-settings.test.js`
- `test/roam-fence-settings.test.js`
- `test/settings-about-confirmation.test.js`
- `test/settings-actions-agents.test.js`
- `test/settings-actions-system.test.js`
- `test/settings-actions.test.js`
- `test/settings-choice-electron.test.js`
- `test/settings-choice-inventory.test.js`
- `test/settings-controller.test.js`
- `test/settings-detail-polish-electron.test.js`
- `test/settings-effect-router-notify-autoclose.test.js`
- `test/settings-effect-router.test.js`
- `test/settings-icons.test.js`
- `test/settings-ipc.test.js`
- `test/settings-picker-layout-electron.test.js`
- `test/settings-renderer-browser-env.test.js`
- `test/settings-size-preview-session.test.js`
- `test/settings-size-slider.test.js`
- `test/settings-store.test.js`
- `test/settings-tabs-split.test.js`
- `test/settings-validators.test.js`
- `test/settings-window-icon.test.js`
- `test/settings-window.test.js`
- `test/text-scale.test.js`

</details>

## DOC

Doctor (diagnóstico e reparo). Etapa 7.

<details><summary>Código (17)</summary>

- `src/doctor-detectors/agent-descriptors.js`
- `src/doctor-detectors/agent-integrations.js`
- `src/doctor-detectors/agent-node-bin-parser.js`
- `src/doctor-detectors/codex-features-check.js`
- `src/doctor-detectors/local-server.js`
- `src/doctor-detectors/openclaw-entry-validator.js`
- `src/doctor-detectors/opencode-entry-validator.js`
- `src/doctor-detectors/opencode-managed-inspector.js`
- `src/doctor-detectors/permission-bubble-policy.js`
- `src/doctor-detectors/prefs-readability.js`
- `src/doctor-detectors/theme-health.js`
- `src/doctor-hook-activity.js`
- `src/doctor-ipc.js`
- `src/doctor-logs.js`
- `src/doctor-report.js`
- `src/doctor.js`
- `src/settings-doctor-modal.js`

</details>

<details><summary>Testes a portar (19)</summary>

- `test/copilot-doctor.test.js`
- `test/doctor-agent-descriptors.test.js`
- `test/doctor-agent-integrations.test.js`
- `test/doctor-codex-features.test.js`
- `test/doctor-find-hook-commands.test.js`
- `test/doctor-find-kimi-hook-commands.test.js`
- `test/doctor-hook-activity.test.js`
- `test/doctor-installer-defaults.test.js`
- `test/doctor-ipc.test.js`
- `test/doctor-local-server.test.js`
- `test/doctor-logs.test.js`
- `test/doctor-modal-no-active-integrations.test.js`
- `test/doctor-node-bin-parser.test.js`
- `test/doctor-opencode-entry.test.js`
- `test/doctor-opencode-managed.test.js`
- `test/doctor-permission-bubble-policy.test.js`
- `test/doctor-report.test.js`
- `test/doctor.test.js`
- `test/dsh-desktop-doctor.test.js`

</details>

## AG-OUTROS

Demais 27 agentes. Etapa 7.

<details><summary>Código (125)</summary>

- `agents/antigravity-cli.js`
- `agents/codebuddy.js`
- `agents/codewhale.js`
- `agents/copilot-cli.js`
- `agents/cursor-agent.js`
- `agents/deepseek-harness.js`
- `agents/gemini-cli.js`
- `agents/gemini-log-monitor.js`
- `agents/grok-build.js`
- `agents/hermes.js`
- `agents/kimi-cli.js`
- `agents/kimi-log-monitor.js`
- `agents/kiro-cli.js`
- `agents/kiro-desktop-log-monitor.js`
- `agents/kiro-desktop.js`
- `agents/kirocrew.js`
- `agents/mimocode.js`
- `agents/minimax.js`
- `agents/omp.js`
- `agents/openclaw.js`
- `agents/opencode-family.js`
- `agents/opencode.js`
- `agents/pi.js`
- `agents/qoder.js`
- `agents/qoderwork.js`
- `agents/qwen-code.js`
- `agents/qwenwork.js`
- `agents/reasonix.js`
- `agents/traecode.js`
- `agents/workbuddy.js`
- `agents/zcode.js`
- `hooks/antigravity-context-usage.js`
- `hooks/antigravity-hook.js`
- `hooks/antigravity-install.js`
- `hooks/antigravity-statusline.js`
- `hooks/antigravity-stdout.js`
- `hooks/codebuddy-hook.js`
- `hooks/codebuddy-install.js`
- `hooks/codewhale-hook.js`
- `hooks/codewhale-install.js`
- `hooks/copilot-hook.js`
- `hooks/copilot-install.js`
- `hooks/cursor-hook.js`
- `hooks/cursor-install.js`
- `hooks/cursor-session-title.js`
- `hooks/dsh-clawd-bridge/cordis.patch.yml`
- `hooks/dsh-clawd-bridge/lib/clawd-client.js`
- `hooks/dsh-clawd-bridge/lib/client.js`
- `hooks/dsh-clawd-bridge/lib/index.js`
- `hooks/dsh-install.js`
- `hooks/dsh-notices.js`
- `hooks/dsh-remote-task.js`
- `hooks/gemini-hook.js`
- `hooks/gemini-install.js`
- `hooks/grok-hook.js`
- `hooks/grok-install.js`
- `hooks/hermes-install.js`
- `hooks/hermes-plugin/__init__.py`
- `hooks/hermes-plugin/plugin.yaml`
- `hooks/kimi-hook.js`
- `hooks/kimi-install.js`
- `hooks/kiro-desktop-hook.js`
- `hooks/kiro-desktop-install.js`
- `hooks/kiro-hook.js`
- `hooks/kiro-install.js`
- `hooks/kirocrew-command.js`
- `hooks/kirocrew-hook-payload.js`
- `hooks/kirocrew-hook-session.js`
- `hooks/kirocrew-hook.js`
- `hooks/kirocrew-install.js`
- `hooks/kirocrew-store.js`
- `hooks/mimocode-install.js`
- `hooks/mimocode-plugin/index.mjs`
- `hooks/minimax-hook.js`
- `hooks/minimax-install.js`
- `hooks/omp-extension-core.js`
- `hooks/omp-extension.ts`
- `hooks/omp-install.js`
- `hooks/openclaw-install.js`
- `hooks/openclaw-plugin/index.js`
- `hooks/openclaw-plugin/openclaw.plugin.json`
- `hooks/opencode-family-entry-ownership.js`
- `hooks/opencode-family-install.js`
- `hooks/opencode-family-jsonc.js`
- `hooks/opencode-family-managed-generation.js`
- `hooks/opencode-family-plugin/core.mjs`
- `hooks/opencode-family-plugin/session-ids.mjs`
- `hooks/opencode-family-v2-registration.js`
- `hooks/opencode-host-detect.js`
- `hooks/opencode-install.js`
- `hooks/opencode-plugin-v2/index.mjs`
- `hooks/opencode-plugin/index.mjs`
- `hooks/pi-extension-core.js`
- `hooks/pi-extension.ts`
- `hooks/pi-install.js`
- `hooks/qoder-hook.js`
- `hooks/qoder-install.js`
- `hooks/qoderwork-hook.js`
- `hooks/qoderwork-install.js`
- `hooks/qwen-code-hook.js`
- `hooks/qwen-code-install.js`
- `hooks/qwenwork-hook.js`
- `hooks/qwenwork-install.js`
- `hooks/reasonix-hook.js`
- `hooks/reasonix-install.js`
- `hooks/traecode-hook.js`
- `hooks/traecode-install.js`
- `hooks/workbuddy-hook.js`
- `hooks/workbuddy-install.js`
- `hooks/zcode-hook.js`
- `hooks/zcode-install.js`
- `src/custom-applications.js`
- `src/dsh-carrier.js`
- `src/dsh-state-sequence.js`
- `src/grok-turn-fence.js`
- `src/hermes-installer-result.js`
- `src/kiro-desktop-interactions.js`
- `src/kiro-desktop-reminder.js`
- `src/kiro-desktop-runtime.js`
- `src/opencode-attach-target.js`
- `src/opencode-family-bridge-url.js`
- `src/opencode-session-attach.js`
- `src/qoder-desktop-sessions.js`
- `src/qoder-session-title.js`
- `src/workbuddy-session-title.js`

</details>

<details><summary>Testes a portar (110)</summary>

- `test/antigravity-context-usage.test.js`
- `test/antigravity-hook.test.js`
- `test/antigravity-install.test.js`
- `test/antigravity-statusline.test.js`
- `test/codebuddy-install.test.js`
- `test/codewhale-hook.test.js`
- `test/codewhale-install.test.js`
- `test/copilot-hook.test.js`
- `test/copilot-install.test.js`
- `test/cursor-hook-delivery.test.js`
- `test/cursor-install.test.js`
- `test/cursor-session-title.test.js`
- `test/custom-applications.test.js`
- `test/dsh-bridge-client.test.js`
- `test/dsh-bridge-plugin.test.js`
- `test/dsh-bridge-remote.test.js`
- `test/dsh-clawd-client.test.js`
- `test/dsh-desktop-carriers.test.js`
- `test/dsh-desktop-file-lock-electron.test.js`
- `test/dsh-desktop-keepalive.test.js`
- `test/dsh-desktop-orchestration.test.js`
- `test/dsh-desktop-repair.test.js`
- `test/dsh-desktop-targets.test.js`
- `test/dsh-install-bridge.test.js`
- `test/dsh-install-remote.test.js`
- `test/dsh-notices.test.js`
- `test/dsh-remote-task.test.js`
- `test/dsh-state-sequence.test.js`
- `test/gemini-hook.test.js`
- `test/gemini-install.test.js`
- `test/gemini-log-monitor.test.js`
- `test/grok-compatibility-guards.test.js`
- `test/grok-hook.test.js`
- `test/grok-install.test.js`
- `test/grok-route-state.test.js`
- `test/grok-turn-fence.test.js`
- `test/hermes-install.test.js`
- `test/hermes-installer-result.test.js`
- `test/hermes-plugin.test.js`
- `test/kimi-agent-config.test.js`
- `test/kimi-hook.test.js`
- `test/kimi-install.test.js`
- `test/kimi-log-monitor.test.js`
- `test/kiro-desktop-hook.test.js`
- `test/kiro-desktop-install.test.js`
- `test/kiro-desktop-interactions.test.js`
- `test/kiro-desktop-management.test.js`
- `test/kiro-desktop-monitor.test.js`
- `test/kiro-desktop-runtime.test.js`
- `test/kiro-install.test.js`
- `test/kirocrew-install.test.js`
- `test/linux-kwin-cursor.test.js`
- `test/linux-x11-cursor-electron.test.js`
- `test/linux-x11-cursor.test.js`
- `test/main-gemini-hook-only.test.js`
- `test/minimax-hook.test.js`
- `test/minimax-install.test.js`
- `test/omp-extension-core.test.js`
- `test/omp-install.test.js`
- `test/openclaw-install.test.js`
- `test/openclaw-plugin.test.js`
- `test/opencode-attach-plugin.test.js`
- `test/opencode-attach-snapshot.test.js`
- `test/opencode-family-bridge-url.test.js`
- `test/opencode-family-bridge.test.js`
- `test/opencode-family-context-usage.test.js`
- `test/opencode-family-core.test.js`
- `test/opencode-family-hydration-scheduling.test.js`
- `test/opencode-family-jsonc.test.js`
- `test/opencode-family-line-endings.test.js`
- `test/opencode-family-loopback.test.js`
- `test/opencode-family-node-bridge.test.js`
- `test/opencode-family-session-directory.test.js`
- `test/opencode-family-state-ordering-disposal.test.js`
- `test/opencode-family-v2.test.js`
- `test/opencode-host-detect.test.js`
- `test/opencode-install.test.js`
- `test/opencode-managed-generation.test.js`
- `test/opencode-managed-hardening.test.js`
- `test/opencode-plugin-session.test.js`
- `test/opencode-session-attach.test.js`
- `test/opencode-v2-registration.test.js`
- `test/pi-extension-core.test.js`
- `test/pi-install.test.js`
- `test/qoder-desktop-delegation.test.js`
- `test/qoder-desktop-sessions.test.js`
- `test/qoder-hook.test.js`
- `test/qoder-install.test.js`
- `test/qoder-session-title.test.js`
- `test/qoderwork-hook.test.js`
- `test/qoderwork-install.test.js`
- `test/qwen-code-hook.test.js`
- `test/qwen-code-install.test.js`
- `test/qwenwork-hook.test.js`
- `test/qwenwork-install.test.js`
- `test/reasonix-hook-delivery.test.js`
- `test/reasonix-hook.test.js`
- `test/reasonix-install.test.js`
- `test/reasonix-windows-command.test.js`
- `test/registry-kimi.test.js`
- `test/traecode-hook.test.js`
- `test/traecode-install.test.js`
- `test/workbuddy-context-usage.test.js`
- `test/workbuddy-hook.test.js`
- `test/workbuddy-install.test.js`
- `test/workbuddy-notification-lifecycle.test.js`
- `test/workbuddy-session-title.test.js`
- `test/zcode-hook-cmdline.test.js`
- `test/zcode-hook.test.js`
- `test/zcode-install.test.js`

</details>

## TG

Telegram (aprovação, resposta e notificações). Etapa 8.

<details><summary>Código (16)</summary>

- `src/settings-tab-telegram-approval.js`
- `src/telegram-approval-log-meta.js`
- `src/telegram-approval-runtime-status.js`
- `src/telegram-approval-settings.js`
- `src/telegram-companion.js`
- `src/telegram-direct-send.js`
- `src/telegram-fetch-transport.js`
- `src/telegram-message-format.js`
- `src/telegram-migration-controller.js`
- `src/telegram-migration-nudge.js`
- `src/telegram-migration-state.js`
- `src/telegram-native-client.js`
- `src/telegram-native-runner.js`
- `src/telegram-token-store.js`
- `src/telegram-verification-failure.js`
- `src/windows-console-input.js`

</details>

<details><summary>Testes a portar (22)</summary>

- `test/assert-no-retired-telegram-sidecar.test.js`
- `test/permission-telegram-approval.test.js`
- `test/telegram-approval-log-meta.test.js`
- `test/telegram-approval-runtime-status.test.js`
- `test/telegram-approval-settings.test.js`
- `test/telegram-companion.test.js`
- `test/telegram-direct-send.test.js`
- `test/telegram-elicitation.test.js`
- `test/telegram-fetch-transport.test.js`
- `test/telegram-identity-wiring-main.test.js`
- `test/telegram-legacy-retirement.test.js`
- `test/telegram-message-format.test.js`
- `test/telegram-migration-controller.test.js`
- `test/telegram-migration-nudge.test.js`
- `test/telegram-migration-state.test.js`
- `test/telegram-migration-user-data.test.js`
- `test/telegram-native-client.test.js`
- `test/telegram-native-runner.test.js`
- `test/telegram-status-command-main.test.js`
- `test/telegram-token-store.test.js`
- `test/telegram-verification-failure.test.js`
- `test/windows-console-input.test.js`

</details>

## FEISHU

Feishu / Lark. Etapa 8.

<details><summary>Código (5)</summary>

- `src/doctor-detectors/feishu-approval.js`
- `src/feishu-approval-client.js`
- `src/feishu-approval-migration-nudge.js`
- `src/feishu-approval-recipient.js`
- `src/feishu-approval-settings.js`

</details>

<details><summary>Testes a portar (6)</summary>

- `test/feishu-approval-client.test.js`
- `test/feishu-approval-migration-nudge.test.js`
- `test/feishu-approval-recipient.test.js`
- `test/feishu-approval-sdk-security.test.js`
- `test/feishu-approval-settings.test.js`
- `test/main-feishu-approval-platform.test.js`

</details>

## SLACK

Slack. Etapa 8.

<details><summary>Código (3)</summary>

- `src/slack-message-format.js`
- `src/slack-notify-client.js`
- `src/slack-notify-settings.js`

</details>

<details><summary>Testes a portar (4)</summary>

- `test/permission-slack-announce.test.js`
- `test/slack-message-format.test.js`
- `test/slack-notify-client.test.js`
- `test/slack-notify-settings.test.js`

</details>

## NTFY

Ponte ntfy e saídas de segredo. Etapa 8.

<details><summary>Código (1)</summary>

- `src/secret-redact.js`

</details>

<details><summary>Testes a portar (2)</summary>

- `test/ntfy-bridge.test.js`
- `test/secret-redact.test.js`

</details>

## MOB

Acompanhamento pelo celular (PWA na rede local). Etapa 8.

<details><summary>Código (11)</summary>

- `pwa/app.js`
- `pwa/icons.js`
- `pwa/index.html`
- `pwa/manifest.json`
- `pwa/style.css`
- `pwa/sw.js`
- `src/mobile-pair-qr.js`
- `src/network/mobile-device-store.js`
- `src/network/mobile-preview-lifecycle.js`
- `src/network/mobile-preview-server.js`
- `src/settings-tab-mobile.js`

</details>

<details><summary>Testes a portar (11)</summary>

- `test/mobile-device-tokens.test.js`
- `test/mobile-freeze-e2e.test.js`
- `test/mobile-pair-qr.test.js`
- `test/mobile-preview-lifecycle.test.js`
- `test/mobile-preview-server.test.js`
- `test/permission-mobile-observation.test.js`
- `test/pwa-device-credentials.test.js`
- `test/pwa-icon-canonicalization.test.js`
- `test/pwa-permission-banner.test.js`
- `test/settings-mobile-consent.test.js`
- `test/settings-mobile-reset.test.js`

</details>

## DISC

Discord Rich Presence. Etapa 8.

<details><summary>Código (3)</summary>

- `src/discord-presence-rpc.js`
- `src/discord-presence-settings.js`
- `src/settings-tab-discord-presence.js`

</details>

<details><summary>Testes a portar (2)</summary>

- `test/discord-presence-rpc.test.js`
- `test/discord-presence-settings.test.js`

</details>

## RSSH

SSH remoto. Etapa 9.

<details><summary>Código (22)</summary>

- `hooks/remote-ssh-stdio-bridge.js`
- `src/remote-process-metadata.js`
- `src/remote-ssh-command.js`
- `src/remote-ssh-decode.js`
- `src/remote-ssh-deploy.js`
- `src/remote-ssh-identity.js`
- `src/remote-ssh-ingress.js`
- `src/remote-ssh-ipc.js`
- `src/remote-ssh-layout.js`
- `src/remote-ssh-local-config.js`
- `src/remote-ssh-node-launch.js`
- `src/remote-ssh-node.js`
- `src/remote-ssh-platform.js`
- `src/remote-ssh-profile.js`
- `src/remote-ssh-quote.js`
- `src/remote-ssh-runtime.js`
- `src/remote-ssh-shell-detect.js`
- `src/remote-ssh-stdio-transport.js`
- `src/remote-ssh-transport-coordinator.js`
- `src/remote-ssh-transport.js`
- `src/remote-ssh-win-ops.js`
- `src/settings-tab-remote-ssh.js`

</details>

<details><summary>Testes a portar (29)</summary>

- `test/remote-deploy.test.js`
- `test/remote-ssh-codespaces-harness.test.js`
- `test/remote-ssh-command.test.js`
- `test/remote-ssh-decode.test.js`
- `test/remote-ssh-deploy.test.js`
- `test/remote-ssh-identity.test.js`
- `test/remote-ssh-ingress.test.js`
- `test/remote-ssh-ipc.test.js`
- `test/remote-ssh-layout.test.js`
- `test/remote-ssh-local-config.test.js`
- `test/remote-ssh-node-launch.test.js`
- `test/remote-ssh-node.test.js`
- `test/remote-ssh-path-isolation.test.js`
- `test/remote-ssh-platform.test.js`
- `test/remote-ssh-posix-snapshots.test.js`
- `test/remote-ssh-profile.test.js`
- `test/remote-ssh-quote.test.js`
- `test/remote-ssh-runtime.test.js`
- `test/remote-ssh-shell-detect.test.js`
- `test/remote-ssh-stdio-bridge-license.test.js`
- `test/remote-ssh-stdio-transport.test.js`
- `test/remote-ssh-transport-coordinator.test.js`
- `test/remote-ssh-transport.test.js`
- `test/remote-ssh-win-ops-user-installer.test.js`
- `test/remote-ssh-win-ops.test.js`
- `test/remote-ssh-windows-deploy.test.js`
- `test/remote-ssh-windows-foundation.test.js`
- `test/remote-ssh-windows-runtime.test.js`
- `test/settings-tab-remote-ssh.test.js`

</details>

## WSL

WSL. Etapa 9.

<details><summary>Código (3)</summary>

- `hooks/wsl-connectivity-probe.js`
- `src/wsl-deploy.js`
- `src/wsl-utils.js`

</details>

<details><summary>Testes a portar (4)</summary>

- `test/agent-installation-detector-wsl-refresh.test.js`
- `test/state-wsl-pid.test.js`
- `test/wsl-deploy.test.js`
- `test/wsl-utils.test.js`

</details>

## QUOTA

Cotas, anéis, saldo e lembretes. Etapa 10.

<details><summary>Código (21)</summary>

- `hooks/claude-rate-limits.js`
- `hooks/codex-rate-limits.js`
- `hooks/quota-bucket.js`
- `src/deepseek-balance-client.js`
- `src/deepseek-balance-credential-store.js`
- `src/deepseek-balance-normalizer.js`
- `src/deepseek-balance-runtime.js`
- `src/kimi-quota-client.js`
- `src/kimi-quota-credential-store.js`
- `src/kimi-quota-normalizer.js`
- `src/kimi-quota-runtime.js`
- `src/preload-quota-ring.js`
- `src/quota-alerts-runtime.js`
- `src/quota-alerts.js`
- `src/quota-balance.js`
- `src/quota-credential-store.js`
- `src/quota-notification-ipc.js`
- `src/quota-notifications.js`
- `src/quota-ring-geometry.js`
- `src/quota-ring-renderer.js`
- `src/quota-ring.html`

</details>

<details><summary>Testes a portar (24)</summary>

- `test/claude-rate-limits.test.js`
- `test/codex-rate-limits.test.js`
- `test/deepseek-balance-client.test.js`
- `test/deepseek-balance-credential-store.test.js`
- `test/deepseek-balance-dashboard.test.js`
- `test/deepseek-balance-main.test.js`
- `test/deepseek-balance-normalizer.test.js`
- `test/deepseek-balance-runtime.test.js`
- `test/kimi-quota-client.test.js`
- `test/kimi-quota-credential-store.test.js`
- `test/kimi-quota-normalizer.test.js`
- `test/kimi-quota-phase0-smoke.test.js`
- `test/kimi-quota-runtime.test.js`
- `test/main-quota-ring-providers.test.js`
- `test/quota-alerts-backoff.test.js`
- `test/quota-alerts-runtime.test.js`
- `test/quota-alerts.test.js`
- `test/quota-bucket.test.js`
- `test/quota-notification-ipc.test.js`
- `test/quota-notifications.test.js`
- `test/quota-palette.test.js`
- `test/quota-ring-geometry.test.js`
- `test/quota-ring-renderer.test.js`
- `test/state-account-quota.test.js`

</details>

## RECAP

Rastros (retrospectiva local). Etapa 10.

<details><summary>Código (11)</summary>

- `src/recap-aggregate.js`
- `src/recap-coverage.js`
- `src/recap-event.js`
- `src/recap-journal.js`
- `src/recap-metrics.js`
- `src/recap-private-permissions.js`
- `src/recap-runtime.js`
- `src/recap-sink.js`
- `src/recap-store.js`
- `src/recap-time.js`
- `src/settings-tab-recap.js`

</details>

<details><summary>Testes a portar (16)</summary>

- `test/recap-aggregate.test.js`
- `test/recap-coverage.test.js`
- `test/recap-event.test.js`
- `test/recap-ingress-integration.test.js`
- `test/recap-journal.test.js`
- `test/recap-metrics.test.js`
- `test/recap-private-permissions-electron.test.js`
- `test/recap-private-permissions.test.js`
- `test/recap-recording-boundary.test.js`
- `test/recap-runtime.test.js`
- `test/recap-settings-contract.test.js`
- `test/recap-store.test.js`
- `test/recap-time.test.js`
- `test/recap-ui-runtime.test.js`
- `test/settings-recap-year-render.test.js`
- `test/settings-recap.test.js`

</details>

## HIST

Histórico e retomada de sessões. Etapa 10.

<details><summary>Código (6)</summary>

- `hooks/session-history.js`
- `hooks/session-recovery-lease.js`
- `src/launch-claude.js`
- `src/session-history-loader.js`
- `src/session-history-runtime.js`
- `src/session-recovery-loader.js`

</details>

<details><summary>Testes a portar (9)</summary>

- `test/claude-recovery-lease-hook.test.js`
- `test/dashboard-session-history.test.js`
- `test/launch-claude.test.js`
- `test/session-history-loader.test.js`
- `test/session-history-runtime.test.js`
- `test/session-history.test.js`
- `test/session-recovery-lease.test.js`
- `test/session-recovery-pid-cache.test.js`
- `test/startup-session-recovery-regressions.test.js`

</details>

## COMP

Vários pets. Etapa 10.

<details><summary>Código (10)</summary>

- `src/companion-pet-hit.js`
- `src/companion-pet-renderer.js`
- `src/companion-pet-runtime.js`
- `src/companion-pet-state.js`
- `src/companion-pet.css`
- `src/companion-pet.html`
- `src/companion-pets-store.js`
- `src/companion-pets.js`
- `src/preload-companion-pet.js`
- `src/settings-companions.js`

</details>

<details><summary>Testes a portar (3)</summary>

- `test/companion-pet-hit.test.js`
- `test/companion-pet-renderer.test.js`
- `test/companion-pets.test.js`

</details>

## CPET

Importação de Codex Pet. Etapa 10.

<details><summary>Código (3)</summary>

- `src/codex-pet-adapter.js`
- `src/codex-pet-importer.js`
- `src/codex-pet-main.js`

</details>

<details><summary>Testes a portar (5)</summary>

- `test/codex-pet-adapter.test.js`
- `test/codex-pet-importer.test.js`
- `test/codex-pet-main.test.js`
- `test/main-codex-pet-protocol.test.js`
- `test/main-codex-pet-theme-sync.test.js`

</details>

## OTHEME

Temas oficiais e da comunidade (download). Etapa 10.

<details><summary>Código (6)</summary>

- `src/official-theme-catalog-snapshot.json`
- `src/official-theme-catalog.js`
- `src/official-theme-download.js`
- `src/official-theme-installer.js`
- `src/official-theme-main.js`
- `src/official-theme-preview.js`

</details>

<details><summary>Testes a portar (7)</summary>

- `test/official-theme-catalog.test.js`
- `test/official-theme-download.test.js`
- `test/official-theme-installer.test.js`
- `test/official-theme-lock.test.js`
- `test/official-theme-main.test.js`
- `test/official-theme-preview.test.js`
- `test/official-theme-snapshot.test.js`

</details>

## PKG

Empacotamento, distribuição e scripts de manutenção. Etapa 12.

<details><summary>Código (79)</summary>

- `build/appimage-launcher.sh`
- `build/installer-diagnostics.nsh`
- `build/installer.nsh`
- `build/nsis/extractAppPackage.nsh`
- `build/nsis/installUtil.nsh`
- `build/nsis/instrument.cjs`
- `build/uninstall-claude-hooks.ps1`
- `ci/appimage-wrapper-shutdown.py`
- `ci/install-wayland-deps.sh`
- `ci/wayland-apt-packages.txt`
- `ci/wayland-smoke.sh`
- `distribution/apt/archive-key.asc`
- `distribution/apt/config.json`
- `distribution/apt/index.html`
- `extensions/vscode/package.json`
- `hooks/appimage-hook-materializer.js`
- `hooks/dsh-clawd-bridge/package.json`
- `hooks/mimocode-plugin/package.json`
- `hooks/openclaw-plugin/package.json`
- `hooks/opencode-plugin/package.json`
- `scripts/after-pack-koffi.js`
- `scripts/apt/repository.py`
- `scripts/apt/smoke-installed.py`
- `scripts/apt/verify-package-formats.py`
- `scripts/assert-no-retired-telegram-sidecar.js`
- `scripts/audit-packaged-native.js`
- `scripts/audit-pr-history-assets.js`
- `scripts/audit-repository-assets.js`
- `scripts/build-remote-ssh-stdio-bridge.js`
- `scripts/export-agent-icons.js`
- `scripts/generate-mac-tray-icons.js`
- `scripts/generate-readme-contributors.js`
- `scripts/manual/README.md`
- `scripts/manual/claude-subagent-event-sampler.js`
- `scripts/manual/kimi-quota-phase0-smoke.js`
- `scripts/manual/kimi-quota-phase0-smoke.ps1`
- `scripts/manual/mobile-freeze-e2e.js`
- `scripts/manual/reasonix-hook-budget/README.md`
- `scripts/manual/reasonix-hook-budget/main.go`
- `scripts/manual/reasonix-hook-budget/run-consumer.cjs`
- `scripts/manual/remote-ssh-codespaces-546-observe.ps1`
- `scripts/manual/remote-ssh-codespaces-546-port-holder.js`
- `scripts/manual/remote-ssh-codespaces-546-readiness.js`
- `scripts/manual/remote-ssh-codespaces-546.ps1`
- `scripts/monitor-clawd-power.ps1`
- `scripts/monitor-clawd-resources.sh`
- `scripts/native-package-policy.json`
- `scripts/ntfy-bridge.js`
- `scripts/prepare-appimage-launcher.js`
- `scripts/prepare-macos-signing.js`
- `scripts/remote-deploy.sh`
- `scripts/remote-ssh-stdio-bridge-entry.js`
- `scripts/run-clawdbot-stress.sh`
- `scripts/run-packaged-koffi-smoke.js`
- `scripts/submit-winget-manifest.js`
- `scripts/update-official-theme-catalog-snapshot.js`
- `scripts/verify-appimage-apprun.js`
- `scripts/verify-electron-install.js`
- `scripts/verify-release-contributors.js`
- `scripts/verify-release-version.js`
- `scripts/verify-updater-metadata.js`
- `scripts/verify-winget-arch-contract.js`
- `scripts/verify-winget-generated-manifest.js`
- `scripts/windows-process-chain-benchmark.js`
- `scripts/windows-process-chain-observer.ps1`
- `src/koffi-package-contract.js`
- `src/linux-ozone.js`
- `src/native-package-target.js`
- `src/package-koffi-smoke.js`
- `tools/build-discord-presence-gifs.py`
- `tools/calico-test.html`
- `tools/copilot-permission-capture/README.md`
- `tools/copilot-permission-capture/capture.js`
- `tools/copilot-permission-capture/e2e-hook.js`
- `tools/generate-grok-fallback-icon.js`
- `tools/generate-kirocrew-fallback-icon.js`
- `tools/png2svg.py`
- `tools/repository-asset-policy.json`
- `launch.js`

</details>

<details><summary>Testes a portar (33)</summary>

- `test/after-pack-koffi.test.js`
- `test/agents-md-budget.test.js`
- `test/appimage-apprun.test.js`
- `test/appimage-hook-materializer.test.js`
- `test/appimage-launcher.test.js`
- `test/audit-packaged-native.test.js`
- `test/claude-appimage-hooks.test.js`
- `test/contribution-template-parity.test.js`
- `test/dependency-security-floor.test.js`
- `test/koffi-exit-with-null-stdio.test.js`
- `test/koffi-lockfile.test.js`
- `test/linux-ozone.test.js`
- `test/macos-signing-keychain.test.js`
- `test/main-drag-release.test.js`
- `test/native-package-target.test.js`
- `test/package-build-config.test.js`
- `test/package-koffi-smoke.test.js`
- `test/readme-agent-lists.test.js`
- `test/readme-contributors.test.js`
- `test/release-contributor-contract.test.js`
- `test/release-version-contract.test.js`
- `test/repository-asset-audit.test.js`
- `test/repository-pr-history-audit.test.js`
- `test/run-tests-concurrency.test.js`
- `test/run-tests-report.test.js`
- `test/run-tests-timeout.test.js`
- `test/verify-electron-install.test.js`
- `test/wayland-apt-install.test.js`
- `test/windows-audit-554.test.js`
- `test/windows-installer-diagnostics.test.js`
- `test/winget-arch-contract.test.js`
- `test/winget-generated-manifest.test.js`
- `test/winget-submit.test.js`

</details>

## UPD

Atualizações do app. Etapa 12.

<details><summary>Código (6)</summary>

- `src/preload-update-bubble.js`
- `src/update-bubble.html`
- `src/update-bubble.js`
- `src/update-install-format.js`
- `src/updater.js`
- `src/windows-update-guard.js`

</details>

<details><summary>Testes a portar (11)</summary>

- `test/permission-update-bubble-ipc.test.js`
- `test/settings-ui-refinements-and-update-diagnostics.test.js`
- `test/update-bubble-autoclose.test.js`
- `test/update-bubble-page.test.js`
- `test/update-bubble-position.test.js`
- `test/update-bubble-style.test.js`
- `test/update-install-format.test.js`
- `test/updater-ready-bubble.test.js`
- `test/updater.test.js`
- `test/verify-updater-metadata.test.js`
- `test/windows-update-guard.test.js`

</details>
