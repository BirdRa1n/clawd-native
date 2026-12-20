# Janelas e canais internos

> Gerado por `tools/extract-catalog.cjs` a partir do clawd-on-desk 1.7.0 (commit `e911c8b0c147fa92ca093ed2f65662915cd2d77a`). Não edite à mão.

## Janelas

| Origem | Classe | Opções | Página |
|---|---|---|---|
| `src/companion-pet-runtime.js:358` | BrowserWindow | show: false; frame: false; transparent: true; skipTaskbar: true; alwaysOnTop: !!options.alwaysOnTop; focusable: false; hasShadow: false; resizable: false; width: bounds.width; height: bounds.height } }; | PAGE) |
| `src/dashboard-host.js:44` | BrowserWindow | width: size[0]; height: size[1] }); | filePath) |
| `src/dashboard-host.js:66` | BaseWindow | width: size[0]; height: size[1] }); | filePath) |
| `src/dashboard-quick-mode.js:152` | BaseWindow | show: false; frame: true; resizable: true; alwaysOnTop: false; skipTaskbar: platform !== "darwin" | opções montadas antes |
| `src/main.js:5035` | BrowserWindow | width: scaleWidth(420; height: scaleHeight(180; resizable: false; alwaysOnTop: true; frame: false; transparent: true; skipTaskbar: true; parent: win && !win.isDestroyed() ? win : undefined | opções montadas antes |
| `src/menu.js:420` | BrowserWindow | parent: ctx.win; width: 1; height: 1; show: false; frame: false; transparent: true; alwaysOnTop: true; resizable: false; skipTaskbar: true; focusable: true; hasShadow: false | opções montadas antes |
| `src/permission-automation-confirmation.js:237` | BrowserWindow |  | htmlPath) |
| `src/permission.js:2035` | BrowserWindow | width: initialSize.width; height: initialSize.height; show: false; frame: false; transparent: true; alwaysOnTop: !isMac; resizable: false; skipTaskbar: true; hasShadow: false; focusable: true | path.join(__dirname, "permission-queue.html") |
| `src/permission.js:2912` | BrowserWindow | width: pos.width; height: pos.height; show: false; frame: false; transparent: true; alwaysOnTop: !isMac; resizable: false; skipTaskbar: true; hasShadow: false; focusable: true on macOS to receive clicks; focusable: isMac ? true : needsTextInput | path.join(__dirname, "bubble.html") |
| `src/pet-window-runtime.js:2423` | BrowserWindow | width: size.width; height: size.height; frame: false; transparent: true; alwaysOnTop: getAlwaysOnTop(); resizable: false; skipTaskbar: true; hasShadow: false | optionsArg.loadFilePath) |
| `src/pet-window-runtime.js:2552` | BrowserWindow | show: false } : {}); width: initialHitWindowBounds.width; height: initialHitWindowBounds.height; frame: false; transparent: true; alwaysOnTop: getAlwaysOnTop(); resizable: false; skipTaskbar: true; hasShadow: false; focusable: isWin ? windowsHitWindowFocusable : !isLinux; width: initialHitWindowBounds.width; height: initialHitWindowBounds.height }]); | optionsArg.loadFilePath) |
| `src/roam-fence-picker.js:318` | BrowserWindow |  | htmlPath) |
| `src/session-hud.js:775` | BrowserWindow | parent: ctx.win; width: Math.round(content.width * scale); height: Math.round(content.height * scale); show: false; frame: false; transparent: true; resizable: false; skipTaskbar: true; alwaysOnTop: !isMac; focusable: false; hasShadow: false | path.join(__dirname, "session-status-badge.html") |
| `src/session-hud.js:920` | BrowserWindow | parent: ctx.win; width: scaleHeight(provisional.COIN_SIZE + provisional.READOUT_W + 40; height: scaleHeight(provisional.COIN_SIZE * 2 + 40; show: false; frame: false; transparent: true; resizable: false; skipTaskbar: true; alwaysOnTop: !isMac; focusable: false; hasShadow: false | path.join(__dirname, "quota-ring.html") |
| `src/session-hud.js:1044` | BrowserWindow | parent: ctx.win; width: computeHudOuterWidth(hudWidth; height: scaleHeight(HUD_HEIGHT + HUD_WINDOW_SHELL.top + HUD_WINDOW_SHELL.bottom; show: false; frame: false; transparent: true; resizable: false; skipTaskbar: true; alwaysOnTop: !isMac; focusable: false; hasShadow: false | path.join(__dirname, "session-hud.html") |
| `src/settings-animation-overrides-main.js:390` | BrowserWindow | width: ANIMATION_OVERRIDE_PREVIEW_POSTER_SIZE.width; height: ANIMATION_OVERRIDE_PREVIEW_POSTER_SIZE.height; show: false; frame: false; transparent: true; resizable: false; skipTaskbar: true | path.join(__dirname, "settings-animation-preview.html") |
| `src/settings-window.js:482` | BrowserWindow |  | settingsHtmlPath) |
| `src/tutorial.js:228` | BrowserWindow |  | path.join(__dirname, "tutorial.html") |
| `src/update-bubble.js:344` | BrowserWindow | width: scaleWidth(WIDTH; height: scaleHeight(estimateHeight(activePayload); show: false; frame: false; transparent: true; alwaysOnTop: !isMac; resizable: false; skipTaskbar: true; hasShadow: false; focusable: false | path.join(__dirname, "update-bubble.html") |

## Canais IPC (275)

No projeto novo estes canais viram mensagens tipadas entre núcleo e interface.

| Canal | Tipo | Lado da tela | Lado principal |
|---|---|---|---|
| `accessory-mirror` | on, send | preload.js | pet-interaction-ipc.js |
| `always-on-top-changed` | on |  | topmost-runtime.js |
| `before-input-event` | on |  | shortcut-runtime.js |
| `before-quit` | on |  | main.js |
| `bubble-composition-active` | on, send | preload-bubble.js | permission.js |
| `bubble-height` | on, send | preload-bubble.js | permission.js |
| `bubble-ime-editing` | on, send | preload-bubble.js | permission.js |
| `cancel-click-reaction` | on, sendToRenderer | preload.js | preload.js, settings-animation-overrides-main.js |
| `cloudling-pointer` | on, sendToRenderer | preload.js | preload.js, tick.js |
| `companion:drag` | send | preload-companion-pet.js |  |
| `companion:hit` | send | preload-companion-pet.js |  |
| `companion:pointer` | on | preload-companion-pet.js | preload-companion-pet.js |
| `companion:visual` | send, on | preload-companion-pet.js | companion-pet-runtime.js, preload-companion-pet.js |
| `context-menu` | on |  | companion-pet-runtime.js |
| `dashboard:clear-session-automation-grant` | invoke, handle | preload-dashboard.js | session-ipc.js |
| `dashboard:focus-session` | send, on | preload-dashboard.js | session-ipc.js |
| `dashboard:get-i18n` | invoke, handle | preload-dashboard.js | session-ipc.js |
| `dashboard:get-kimi-quota-status` | invoke, handle | preload-dashboard.js | session-ipc.js |
| `dashboard:get-session-history` | invoke, handle | preload-dashboard.js | session-ipc.js |
| `dashboard:get-snapshot` | invoke, handle | preload-dashboard.js | session-ipc.js |
| `dashboard:hide-session` | invoke, handle | preload-dashboard.js | session-ipc.js |
| `dashboard:lang-change` | on | preload-dashboard.js | preload-dashboard.js |
| `dashboard:open-session-folder` | invoke, handle | preload-dashboard.js | session-ipc.js |
| `dashboard:open-session-terminal` | invoke, handle | preload-dashboard.js | session-ipc.js |
| `dashboard:quick-activate` | invoke, handle | preload-dashboard.js | session-ipc.js |
| `dashboard:quick-dismiss` | invoke, handle | preload-dashboard.js | session-ipc.js |
| `dashboard:quick-dismissed` | on | preload-dashboard.js | preload-dashboard.js |
| `dashboard:quick-enter` | invoke, handle | preload-dashboard.js | session-ipc.js |
| `dashboard:quick-entries` | on | preload-dashboard.js | preload-dashboard.js |
| `dashboard:quick-intent` | on | preload-dashboard.js | preload-dashboard.js |
| `dashboard:quick-pending` | invoke, handle | preload-dashboard.js | session-ipc.js |
| `dashboard:quick-ready` | invoke, handle | preload-dashboard.js | session-ipc.js |
| `dashboard:refresh-kimi-quota` | invoke, handle | preload-dashboard.js | session-ipc.js |
| `dashboard:resume-session` | invoke, handle | preload-dashboard.js | session-ipc.js |
| `dashboard:session-snapshot` | on | preload-dashboard.js | preload-dashboard.js |
| `dashboard:set-session-alias` | invoke, handle | preload-dashboard.js | session-ipc.js |
| `dashboard:set-session-automation` | invoke, handle | preload-dashboard.js | session-ipc.js |
| `deep-sleep-animation-on-ac-change` | sendToRenderer, on | preload.js | main.js, preload.js, settings-effect-router.js |
| `did-fail-load` | on |  | dashboard.js |
| `did-finish-load` | on |  | companion-pet-runtime.js, main.js, pet-window-runtime.js, text-scale.js |
| `did-start-loading` | on |  | main.js |
| `did-start-navigation` | on |  | dashboard.js, roam-fence-picker.js, settings-window.js |
| `display-added` | on |  | main.js |
| `display-metrics-changed` | on |  | main.js, roam-fence-picker.js |
| `display-removed` | on |  | main.js, roam-fence-picker.js |
| `dnd-change` | sendToRenderer, on | preload.js | main.js, mini.js, preload.js, state.js |
| `doctor:claude-hook-health` | handle, invoke | preload-settings.js | doctor-ipc.js |
| `doctor:codex-hook-health` | handle, invoke | preload-settings.js | doctor-ipc.js |
| `doctor:get-report` | handle, invoke | preload-settings.js | doctor-ipc.js |
| `doctor:open-clawd-log` | handle, invoke | preload-settings.js | doctor-ipc.js |
| `doctor:run-checks` | handle, invoke | preload-settings.js | doctor-ipc.js |
| `doctor:test-connection` | handle, invoke | preload-settings.js | doctor-ipc.js |
| `download-progress` | on |  | updater.js |
| `drag-end` | on, send | preload-hit.js | pet-interaction-ipc.js |
| `drag-lock` | on, send | preload-hit.js | pet-interaction-ipc.js |
| `drag-move` | handle, invoke | preload-hit.js | pet-interaction-ipc.js |
| `end-drag-reaction` | sendToRenderer, on, send | preload-hit.js, preload.js | main.js, pet-interaction-ipc.js, preload.js |
| `exit-mini-mode` | on, send | preload-hit.js | pet-interaction-ipc.js |
| `eye-move` | on, sendToRenderer | preload.js | preload.js, state.js, tick.js |
| `focus-terminal` | on, send | preload-hit.js | pet-interaction-ipc.js |
| `force-drag-release` | sendToHitWin, on | preload-hit.js | main.js, preload-hit.js |
| `gravity-landed` | sendToRenderer, on | preload.js | pet-interaction-ipc.js, preload.js |
| `gravity-rotation` | sendToRenderer, on | preload.js | main.js, preload.js |
| `gravity-squash-end` | sendToRenderer, on | preload.js | pet-interaction-ipc.js, preload.js |
| `hit-cancel-reaction` | on, sendToHitWin | preload-hit.js | preload-hit.js, state.js |
| `hit-state-sync` | sendToHitWin, on | preload-hit.js | main.js, mini.js, preload-hit.js, state.js |
| `invalidate-sound-cache` | on, sendToRenderer | preload.js | preload.js, settings-ipc.js |
| `kimi-permission-pulse` | on, sendToRenderer | preload.js | preload.js, state.js |
| `low-power-idle-mode-change` | sendToRenderer, on | preload.js | main.js, preload.js, settings-effect-router.js |
| `low-power-idle-paused` | on, send | preload.js | pet-interaction-ipc.js |
| `low-power-visual-refresh` | on, send | preload.js | pet-interaction-ipc.js |
| `mini-clip` | sendToRenderer, on | preload.js | mini.js, preload.js |
| `mini-mode-change` | sendToRenderer, on | preload.js | main.js, mini.js, preload.js |
| `officialTheme:progress` | on | preload-settings.js | preload-settings.js |
| `open-url` | on |  | main.js |
| `pause-cursor-polling` | on, send | preload.js | pet-interaction-ipc.js |
| `permission-automation-confirmation:ready` | send | preload-permission-automation-confirmation.js |  |
| `permission-automation-confirmation:result` | send | preload-permission-automation-confirmation.js |  |
| `permission-automation-confirmation:state` | on | preload-permission-automation-confirmation.js | preload-permission-automation-confirmation.js |
| `permission-automation-confirmation:state-applied` | send | preload-permission-automation-confirmation.js |  |
| `permission-decide` | on, send | preload-bubble.js | permission.js |
| `permission-hide` | on | preload-bubble.js | preload-bubble.js |
| `permission-presentation` | send, on | preload-bubble.js | permission.js, preload-bubble.js |
| `permission-queue-ack` | on, send | preload-permission-queue.js | permission.js |
| `permission-queue-close` | on, send | preload-permission-queue.js | permission.js |
| `permission-queue-open` | on, send | preload-permission-queue.js | permission.js |
| `permission-queue-select` | on, send | preload-permission-queue.js | permission.js |
| `permission-queue-show` | send, on | preload-permission-queue.js | permission.js, preload-permission-queue.js |
| `permission-restore-active-control` | send, on | preload-bubble.js | permission.js, preload-bubble.js |
| `permission-set-expanded` | on, send | preload-bubble.js | permission.js |
| `permission-show` | send, on | preload-bubble.js | permission.js, preload-bubble.js |
| `pet-accessory-change` | on | preload.js | preload.js |
| `pet-accessory-slots-change` | sendToRenderer, on | preload.js | holiday-accessory.js, main.js, preload.js, settings-effect-router.js |
| `pet-drop-accepted` | on | preload-hit.js | preload-hit.js |
| `pet-drop-paths` | on, send | preload-hit.js | pet-interaction-ipc.js |
| `pet-hidden-change` | sendToRenderer, on | preload.js | main.js, pet-window-runtime.js, preload.js |
| `pet-interaction:reveal-session-hud` | on, send | preload-hit.js | pet-interaction-ipc.js |
| `pet-screen-side` | on | preload.js | preload.js |
| `pet-tint-change` | sendToRenderer, on | preload.js | main.js, preload.js, settings-effect-router.js |
| `pet-visual-ready` | on, send | preload.js | pet-interaction-ipc.js |
| `pet-visual-settled` | on, send | preload.js | pet-interaction-ipc.js |
| `play-click-reaction` | on, sendToRenderer, send | preload-hit.js, preload.js | pet-interaction-ipc.js, preload.js, settings-animation-overrides-main.js |
| `play-sound` | sendToRenderer, on | preload.js | main.js, preload.js, settings-ipc.js |
| `play-test-reaction` | on, sendToRenderer | preload.js | preload.js, test-reaction.js |
| `preload-sounds` | sendToRenderer, on | preload.js | main.js, preload.js, settings-ipc.js |
| `query-session-end` | on |  | pet-window-runtime.js |
| `quota-ring:lang-change` | on, send | preload-quota-ring.js | preload-quota-ring.js, session-hud.js |
| `quota-ring:snapshot` | on, send | preload-quota-ring.js | preload-quota-ring.js, session-hud.js |
| `quota-ring:visibility` | on, send | preload-quota-ring.js | preload-quota-ring.js, session-hud.js |
| `released-pose-fallback` | on, send | preload.js | pet-interaction-ipc.js |
| `remote-node-detected` | on |  | remote-ssh-ipc.js |
| `remoteApproval:status-changed` | on | preload-settings.js | preload-settings.js |
| `remoteSsh:authenticate` | invoke, handle | preload-settings.js | remote-ssh-ipc.js |
| `remoteSsh:cleanup` | invoke, handle | preload-settings.js | remote-ssh-ipc.js |
| `remoteSsh:connect` | invoke, handle | preload-settings.js | remote-ssh-ipc.js |
| `remoteSsh:deploy` | invoke, handle | preload-settings.js | remote-ssh-ipc.js |
| `remoteSsh:disconnect` | invoke, handle | preload-settings.js | remote-ssh-ipc.js |
| `remoteSsh:force-revoke` | invoke, handle | preload-settings.js | remote-ssh-ipc.js |
| `remoteSsh:list-statuses` | invoke, handle | preload-settings.js | remote-ssh-ipc.js |
| `remoteSsh:open-terminal` | invoke, handle | preload-settings.js | remote-ssh-ipc.js |
| `remoteSsh:progress` | on | preload-settings.js | preload-settings.js |
| `remoteSsh:set-runtime-mode` | invoke, handle | preload-settings.js | remote-ssh-ipc.js |
| `remoteSsh:status` | invoke, handle | preload-settings.js | remote-ssh-ipc.js |
| `remoteSsh:status-changed` | on | preload-settings.js | preload-settings.js |
| `render-process-gone` | on |  | dashboard.js, main.js, permission.js, pet-window-runtime.js, settings-window.js |
| `renderer-config:get-hit` | sendSync | preload-hit.js |  |
| `renderer-config:get-pet` | sendSync | preload.js |  |
| `resume-from-reaction` | on, send | preload.js | pet-interaction-ipc.js |
| `roam-fence-picker:ready` | send | preload-roam-fence-picker.js |  |
| `roam-fence-picker:result` | send | preload-roam-fence-picker.js |  |
| `roam-fence-picker:state` | on | preload-roam-fence-picker.js | preload-roam-fence-picker.js |
| `roam-fence-picker:state-applied` | send | preload-roam-fence-picker.js |  |
| `roam-heading` | sendToRenderer, on | preload.js | main.js, preload.js |
| `second-instance` | on |  | main.js |
| `session-end` | on |  | pet-window-runtime.js |
| `session-hud:focus-session` | send, on | preload-session-hud.js | session-ipc.js |
| `session-hud:get-i18n` | invoke, handle | preload-quota-ring.js, preload-session-hud.js, preload-session-status-badge.js | session-ipc.js |
| `session-hud:lang-change` | on, send | preload-session-hud.js, preload-session-status-badge.js | preload-session-hud.js, preload-session-status-badge.js, session-hud.js |
| `session-hud:open-dashboard` | send, on | preload-quota-ring.js, preload-session-hud.js | session-ipc.js |
| `session-hud:open-session-folder` | invoke, handle | preload-session-hud.js | session-ipc.js |
| `session-hud:session-snapshot` | on, send | preload-session-hud.js | preload-session-hud.js, session-hud.js |
| `session-hud:set-pinned` | send, on | preload-session-hud.js | session-ipc.js |
| `session-status-badge:open-dashboard` | invoke, handle | preload-session-status-badge.js | session-ipc.js |
| `session-status-badge:snapshot` | on, send | preload-session-status-badge.js | preload-session-status-badge.js, session-hud.js |
| `session:ack-completion` | invoke, handle | preload-dashboard.js, preload-session-hud.js | session-ipc.js |
| `settings-changed` | on, send | preload-settings.js | preload-settings.js, settings-effect-router.js |
| `settings:agent-activity` | on | preload-settings.js | preload-settings.js |
| `settings:animation-preview-poster-ready` | on, send | preload-settings.js | preload-settings.js, settings-animation-overrides-main.js |
| `settings:begin-size-preview` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:cancel-official-theme-install` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:check-for-updates` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:claude-config-dirs` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:clear-roam-fence` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:clear-update-error` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:command` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:companions` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:companions-changed` | on | preload-settings.js | preload-settings.js |
| `settings:confirm-remove-theme` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:confirm-uninstall-official-theme` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:copy-update-error` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:deepseek-balance-connect` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:deepseek-balance-disconnect` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:deepseek-balance-forget` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:deepseek-balance-reconnect` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:deepseek-balance-status` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:deepseek-balance-status-changed` | on | preload-settings.js | preload-settings.js |
| `settings:detect-agent-installations` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:dsh-notice-ack` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:dsh-notices` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:end-size-preview` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:end-text-scale-preview` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:enterShortcutRecording` | invoke, handle | preload-settings.js | shortcut-runtime.js |
| `settings:exitShortcutRecording` | invoke, handle | preload-settings.js | shortcut-runtime.js |
| `settings:export-animation-overrides` | invoke, handle | preload-settings.js | settings-animation-overrides-main.js |
| `settings:get-about-info` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:get-animation-overrides-data` | invoke, handle | preload-settings.js | settings-animation-overrides-main.js |
| `settings:get-pet-accessory-options` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:get-pet-mouth-accessory-options` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:get-pet-tint-options` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:get-preview-sound-url` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:get-quota-ring-providers` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:get-quota-source-count` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:get-roam-fence` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:get-size-context` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:get-snapshot` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:get-startup-render-state` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:get-text-scale-context` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:getShortcutFailures` | invoke, handle | preload-settings.js | shortcut-runtime.js |
| `settings:import-animation-overrides` | invoke, handle | preload-settings.js | settings-animation-overrides-main.js |
| `settings:import-codex-pet-zip` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:import-user-theme-zip` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:install-official-theme` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:kimi-quota-connect` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:kimi-quota-disconnect` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:kimi-quota-forget` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:kimi-quota-reconnect` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:kimi-quota-refresh` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:kimi-quota-status` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:list-agents` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:list-official-themes` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:list-themes` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:mobile-connection-info` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:mobile-devices` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:open-codex-pets-dir` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:open-dashboard` | send, on | preload-settings.js | session-ipc.js |
| `settings:open-external` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:open-sound-overrides-dir` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:open-theme-assets-dir` | invoke, handle | preload-settings.js | settings-animation-overrides-main.js |
| `settings:open-user-themes-dir` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:pick-agent-discovery-path` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:pick-claude-config-dir` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:pick-sound-file` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:preview-animation-override` | invoke, handle | preload-settings.js | settings-animation-overrides-main.js |
| `settings:preview-reaction` | invoke, handle | preload-settings.js | settings-animation-overrides-main.js |
| `settings:preview-size` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:preview-sound` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:preview-text-scale` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:quota-ring-providers-changed` | on | preload-settings.js | preload-settings.js |
| `settings:quota-test-notification` | invoke | preload-settings.js |  |
| `settings:recap-changed` | on | preload-settings.js | preload-settings.js |
| `settings:recap-clear` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:recap-query` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:refresh-codex-pets` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:refresh-mobile-pair-code` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:remove-codex-pet` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:reset-mobile-access` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:revoke-mobile-device` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:revoke-mobile-legacy` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:select-roam-fence` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:select-tab` | on | preload-settings.js | preload-settings.js |
| `settings:show-tutorial` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:size-context-changed` | on | preload-settings.js | preload-settings.js |
| `settings:text-scale-context-changed` | on | preload-settings.js | preload-settings.js |
| `settings:uninstall-official-theme` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:update` | invoke, handle | preload-settings.js | settings-ipc.js |
| `settings:update-check-status` | on | preload-settings.js | preload-settings.js |
| `shortcut-failures-changed` | on, send | preload-settings.js | preload-settings.js, shortcut-runtime.js |
| `shortcut-record-key` | on, send | preload-settings.js | preload-settings.js, shortcut-runtime.js |
| `show-context-menu` | on, send | preload-hit.js | pet-interaction-ipc.js |
| `show-dashboard` | send, on | preload-hit.js | session-ipc.js |
| `sound-playback-error` | on, send | preload.js | main.js |
| `start-drag-reaction` | on, sendToRenderer, send | preload-hit.js, preload.js | pet-interaction-ipc.js, preload.js |
| `state-change` | sendToRenderer, on | preload.js | idle-activity.js, main.js, pet-interaction-ipc.js, preload.js, state.js, tick.js |
| `status-changed` | on |  | remote-ssh-ipc.js, remote-ssh-runtime.js, remote-ssh-transport-coordinator.js |
| `system-wake` | on, sendToRenderer | preload.js | preload.js, system-wake-recovery.js |
| `system-wake-status` | send, on | preload.js | system-wake-recovery.js |
| `theme-config` | sendToRenderer, sendToHitWin, on | preload-hit.js, preload.js | main.js, preload-hit.js, preload.js |
| `tutorial:finish` | send, on | preload-tutorial.js | tutorial.js |
| `tutorial:get-state` | invoke, handle | preload-tutorial.js | tutorial.js |
| `tutorial:install-agent` | invoke, handle | preload-tutorial.js | tutorial.js |
| `tutorial:mark-seen` | send, on | preload-tutorial.js | tutorial.js |
| `tutorial:open-settings-tab` | send, on | preload-tutorial.js | tutorial.js |
| `tutorial:open-shortcuts` | send, on | preload-tutorial.js | tutorial.js |
| `tutorial:register-shortcut` | invoke, handle | preload-tutorial.js | tutorial.js |
| `tutorial:reset-shortcut` | invoke, handle | preload-tutorial.js | tutorial.js |
| `tutorial:set-lang` | send, on | preload-tutorial.js | tutorial.js |
| `tutorial:state` | on, send | preload-tutorial.js | preload-tutorial.js, tutorial.js |
| `tutorial:uninstall-agent` | invoke, handle | preload-tutorial.js | tutorial.js |
| `unlock-screen` | on |  | holiday-accessory.js, main.js, recap-runtime.js, system-wake-recovery.js |
| `update-available` | on |  | updater.js |
| `update-bubble-action` | send, on | preload-update-bubble.js | update-bubble.js |
| `update-bubble-copy-result` | on, send | preload-update-bubble.js | preload-update-bubble.js, update-bubble.js |
| `update-bubble-height` | send, on | preload-update-bubble.js | update-bubble.js |
| `update-bubble-hide` | on, send | preload-update-bubble.js | preload-update-bubble.js, update-bubble.js |
| `update-bubble-progress` | on, send | preload-update-bubble.js | preload-update-bubble.js, update-bubble.js |
| `update-bubble-show` | on, send | preload-update-bubble.js | preload-update-bubble.js, update-bubble.js |
| `update-downloaded` | on |  | updater.js |
| `update-not-available` | on |  | updater.js |
| `viewport-offset` | sendToRenderer, on | preload.js | pet-window-runtime.js, preload.js |
| `viewport-offset-x` | sendToRenderer, on | preload.js | pet-window-runtime.js, preload.js |
| `wake-from-doze` | on, sendToRenderer | preload.js | preload.js, state.js |
| `will-navigate` | on |  | companion-pet-runtime.js, roam-fence-picker.js |
| `will-quit` | on |  | main.js |
| `will-redirect` | on |  | roam-fence-picker.js |
| `window-all-closed` | on |  | main.js |
