# Configurações persistidas

> Gerado por `tools/extract-catalog.cjs` a partir do clawd-on-desk 1.7.0 (commit `e911c8b0c147fa92ca093ed2f65662915cd2d77a`). Não edite à mão.

Versão do schema: **21**. Total: **124** chaves. Fonte: `src/prefs.js`.

| Chave | Tipo | Padrão | Valores | Obs. | Validação | Regra (comentário original) |
|---|---|---|---|---|---|---|
| `version` | number | `21` |  |  |  |  |
| `x` | number | `0` |  |  | `(v) => Number.isFinite(v)` | Pet window state |
| `y` | number | `0` |  |  | `(v) => Number.isFinite(v)` |  |
| `positionSaved` | boolean | `false` |  |  |  |  |
| `positionThemeId` | string | `""` |  |  |  |  |
| `positionVariantId` | string | `""` |  |  |  |  |
| `positionDisplay` | object | `null` |  |  | normalize: `normalizePositionDisplay` | Snapshot of the display the pet sat on at save time. Used on next launch to distinguish "monitor got unplugged" (saved position is now stranded on a phantom screen) from "monitor still here" (saved position is still safe, even if a generic clamp would nudge it). `null` when no snapshot was captured (legacy prefs, headless CI, startup race). |
| `savedPixelWidth` | number | `0` |  |  | `(v) => Number.isFinite(v) && v >= 0` | Last realized pixel bounds. Used to restore proportional mode exactly when keepSizeAcrossDisplays is enabled. |
| `savedPixelHeight` | number | `0` |  |  | `(v) => Number.isFinite(v) && v >= 0` |  |
| `savedPixelWorkArea` | object | `null` |  |  | normalize: `normalizeSavedPixelWorkArea` | #408: work area of the display the keep-size was *frozen* on (i.e. the realized origin). Kept separately from positionDisplay because that one tracks the LAST display the window sat on — after a "Send to display" the two diverge, and using positionDisplay as the frozen origin would clamp legitimate cross-display sizes back to the launch fallback. |
| `settingsWindowBounds` | object | `null` |  |  | normalize: `normalizeSettingsWindowBounds` | Normal-state geometry for the resizable Settings window. `null` means the user has not placed it yet, so the runtime centers it on the pet display. The Settings runtime prefers Electron's normal bounds so maximized, minimized, and fullscreen rectangles are not stored here. |
| `dashboardWindowBounds` | object | `null` |  |  | normalize: `normalizeSettingsWindowBounds` | Normal-state geometry for the resizable Sessions/Dashboard window. Same contract as settingsWindowBounds: `null` means the user has not placed it yet, so the runtime keeps the computed pet/Settings-anchored placement. |
| `size` | string | `"P:9"` |  |  | `(v) => typeof v === "string" && (v === "S" \|\| v === "M" \|\| v === "L" \|\| /^P:\d+(?:\.\d+)?$/.test(v))` |  |
| `miniMode` | boolean | `false` |  |  |  | Mini mode runtime state (persisted so Mini Mode survives restart) |
| `miniEdge` | string | `"right"` | left, right |  |  |  |
| `preMiniX` | number | `0` |  |  | `(v) => Number.isFinite(v)` |  |
| `preMiniY` | number | `0` |  |  | `(v) => Number.isFinite(v)` |  |
| `lang` | string | `"en"` | en, zh, zh-TW, ko, ja, pt-BR, es |  |  | Pure data prefs |
| `showTray` | boolean | `true` |  |  |  |  |
| `recapEnabled` | boolean | `true` |  |  |  | Local activity recap is enabled by default for both fresh installs and upgrades. It stores only bounded aggregate/ticket data under ~/.clawd; there is no network export and the user can disable or clear it later. |
| `showDock` | boolean | `false` |  |  |  | Default off (macOS): a fresh install runs as an accessory/agent app — pet + menu-bar icon, no Dock tile. Existing users keep their Dock — a persisted showDock is kept (save() bakes the full snapshot), and the v11->v12 migration backfills showDock=true for any pre-v12 file that lacks the key — so ONLY brand-new installs (which never run migrate) pick up this off default. showTray stays default-on so there is always one access point (menu bar). |
| `manageClaudeHooksAutomatically` | boolean | `true` |  |  |  |  |
| `autoStartWithClaude` | boolean | `false` |  |  |  |  |
| `autoStartWithCodex` | boolean | `false` |  |  |  | Fresh installs require an explicit opt-in before a local Codex SessionStart hook may cold-launch Clawd. The v17 -> v18 migration pins this on for existing users so an upgrade does not change prior behavior. |
| `codexHookHealthNotifyEnabled` | boolean | `true` |  |  |  | Codex approval awareness depends entirely on the official PermissionRequest hook (JSONL no longer infers approvals). These surface its health: the toggle gates the startup nudge, and LastNotified is the edge-trigger dedup signature (empty = healthy/never-warned) so a broken hook nags at most once per distinct breakage, not every launch. See codex-hook-health.js. |
| `codexHookHealthLastNotified` | string | `""` |  |  |  |  |
| `telegramMigrationLastNotified` | string | `""` |  |  |  | Edge-triggered startup nudge for users whose retired Telegram sidecar requires native verification. Cleared after native activation or an explicit switch-off so a future migration requirement can warn once. |
| `feishuApprovalMigrationLastNotified` | string | `""` |  |  |  | One-time upgrade nudge for Feishu/Lark credentials saved before platform and approver provenance binding existed. Cleared after repair or disable. |
| `openAtLogin` | boolean | `false` |  |  |  | System-backed: actual truth lives in OS login items / autostart files. `openAtLoginHydrated` starts false; main.js's startup hydrate helper imports the current system value into prefs on first run, then flips this flag. Without hydration, an upgrading user with login-startup already enabled would see prefs report `false` and have it written back to the system. |
| `openAtLoginHydrated` | boolean | `false` |  |  |  |  |
| `bubbleFollowPet` | boolean | `false` |  |  |  |  |
| `bubbleFollowPreference` | string | `"auto"` | auto, left, right |  |  |  |
| `bubbleFixedCorner` | string | `"bottom-right"` | top-left, top-right, bottom-left, bottom-right |  |  |  |
| `sessionHudEnabled` | boolean | `true` |  |  |  |  |
| `sessionStatusBadgeEnabled` | boolean | `false` |  |  |  | Independent opt-in floating overlay. Keep this separate from the click-revealed Session HUD so either surface can be used alone. |
| `sessionHudShowStateLabels` | boolean | `true` |  |  |  |  |
| `sessionHudStateLabelStyle` | string | `"classic"` | classic, text, dot-text |  |  |  |
| `sessionHudShowElapsed` | boolean | `false` |  |  |  |  |
| `sessionHudShowContextUsage` | boolean | `true` |  |  |  |  |
| `sessionHudHideCompletedCodexEphemeral` | boolean | `false` |  |  |  | Display-only and opt-in: completed ordinary ephemeral side chats are also collapsed; the Dashboard remains the complete session list. |
| `sessionHudHideActiveCodexEphemeral` | boolean | `false` |  |  |  | Independent opt-in: active temporary side chats are also collapsed, without changing execution, canonical sessions or pending-attention visibility. |
| `sessionHudShowQuota` | boolean | `true` |  |  |  |  |
| `quotaRingDisplayMode` | string | `"used"` | used, remaining |  |  | Preserve the historical used-percentage presentation for existing users; remaining is a display-only choice and never changes stored quota data. |
| `quotaAlertsEnabled` | boolean | `false` |  |  |  |  |
| `quotaAlertThresholds` | array | `[20,10]` |  |  | normalize: `normalizeQuotaAlertThresholds` |  |
| `quotaRecoveryAlertsEnabled` | boolean | `true` |  |  |  |  |
| `quotaRingShownProviders` | array | `null` |  |  | normalize: `normalizeQuotaRingShownProviders` | Once the user chooses, only those providers appear: a newly connected provider must not silently replace a vacancy in their explicit selection. |
| `quotaRingHiddenProviders` | array | `[]` |  |  | normalize: `normalizeQuotaRingHiddenProviders` | Legacy exclusions still apply in automatic mode, so existing users keep their hidden choices without a migration. Manual selections ignore these. |
| `claudeQuotaCollectionEnabled` | boolean | `false` |  |  |  | Claude Code exposes the reported context window and subscription limits through its visible, single-slot statusline. The historical key name is retained for compatibility, but it authorizes the whole local Claude statusline metadata stream. Keep it opt-in so a fresh Clawd install never changes the user's terminal UI without an explicit choice. |
| `kimiQuotaCollectionEnabled` | boolean | `false` |  |  |  | Kimi quota uses a separately encrypted API Key owned by the main process. This boolean is only the durable collection opt-in; the secret is never a preference and never enters a settings snapshot. |
| `deepseekBalanceCollectionEnabled` | boolean | `false` |  |  |  |  |
| `quotaMergeSources` | boolean | `false` |  |  |  |  |
| `sessionHudCleanupDetached` | boolean | `true` |  |  |  |  |
| `sessionHudPinned` | boolean | `false` |  |  |  |  |
| `sessionStaleMs` | number | `600000` |  |  | `(v) => Number.isInteger(v) && (v === 0 \|\| (v >= 60_000 && v <= 86_400_000))` | Stale-cleanup intervals (ms). Defaults match the historical constants in state-stale-cleanup.js so upgrading users see no behavioral change. sessionStaleMs = 0 means "never drop a session by idle age". |
| `workingStaleMs` | number | `300000` |  |  | `(v) => Number.isInteger(v) && v >= 30_000 && v <= 86_400_000` |  |
| `codexWorkingStaleMs` | number | `1200000` |  |  | `(v) => Number.isInteger(v) && (v === 0 \|\| (v >= 30_000 && v <= 86_400_000))` | Local Codex Desktop/CLI turns can remain legitimately silent while the model or network retries. Keep the historical 20-minute guard as the default, but make it explicit and independently disableable so it does not inherit Claude Code's missing-Stop fallback. |
| `detachedIdleStaleMs` | number | `30000` |  |  | `(v) => Number.isInteger(v) && v >= 5_000 && v <= 300_000` |  |
| `hideBubbles` | boolean | `false` |  |  |  |  |
| `permissionBubblesEnabled` | boolean | `true` |  |  |  |  |
| `permissionAutomationMode` | string | `"off"` | off, auto-tools, unattended |  |  | Global permission automation keeps the user's safe startup preference. `off` and `auto-tools` survive relaunches; `unattended` is a runtime-only elevation that validate() always downgrades to `auto-tools` for disk/load. |
| `permissionAutomationAutoToolsWarningDismissed` | boolean | `false` |  |  |  | Risk acknowledgements persist independently from the selected mode. Each trust level is remembered separately so acknowledging auto-tools can never suppress the stronger unattended warning. |
| `permissionAutomationUnattendedWarningDismissed` | boolean | `false` |  |  |  |  |
| `destructiveActionReminder` | boolean | `false` |  |  |  | Opt-in reminder that pauses an otherwise-automatic allow for recognized high-risk operations so a human sees the card. Off by default, and deliberately NOT command-gated like the keys above: those widen what runs without a human, this only narrows it, so there is no trust transition to confirm. |
| `permissionReviewCommand` | array | `[]` |  |  | normalize: `normalize` | Optional external review command (#995). Opt-in and empty by default. Stored as an argv array and executed without a shell; the first element is the executable. It runs only when permission automation is about to answer `allow`, and any outcome other than exit 0 pauses for a human card. Like the reminder above it can only narrow what automation allows, but unlike it this setting names an executable, so it is command-only at the controller boundary and can only be changed through the prefs file in this first release. A malformed value normalizes to "off". |
| `permissionReviewTimeoutMs` | number | `5000` |  |  | `(v) => Number.isInteger(v) && v >= PERMISSION_REVIEW_MIN_TIMEOUT_MS && v <= PERMISSION_REVIEW_MAX_TIMEOUT_MS` |  |
| `autoApproveAllPermissions` | boolean | `false` |  | não persiste |  | One-release tombstone for old files/tests. It can never become the current automation source: validation forces ephemeral fields to defaults, save() drops them, and no product writer targets this key. |
| `notificationBubbleAutoCloseSeconds` | number | `6` |  |  | `(v) => Number.isInteger(v) && v >= 0 && v <= MAX_AUTO_CLOSE_SECONDS` |  |
| `permissionBubbleAutoCloseSeconds` | number | `0` |  |  | `(v) => Number.isInteger(v) && v >= 0 && v <= MAX_AUTO_CLOSE_SECONDS` |  |
| `updateBubbleAutoCloseSeconds` | number | `9` |  |  | `(v) => Number.isInteger(v) && v >= 0 && v <= MAX_AUTO_CLOSE_SECONDS` |  |
| `soundMuted` | boolean | `false` |  |  |  |  |
| `soundVolume` | number | `1` |  |  | `(v) => Number.isFinite(v) && v >= 0 && v <= 1` |  |
| `flashTaskbarOnComplete` | boolean | `true` |  |  |  |  |
| `flashIntervalMs` | number | `500` |  |  | `(v) => Number.isInteger(v) && v >= 200 && v <= 2000` |  |
| `flashDurationMs` | number | `5000` |  |  | `(v) => Number.isInteger(v) && v >= 0 && v <= 60000` |  |
| `claudeTurnAskReminder` | boolean | `false` |  |  |  | #1326 follow-up: opt-in reminder for a Claude Desktop end-of-turn question (mcp__ccd_turn__wrap_up) still unanswered after the configured minutes. |
| `claudeTurnAskReminderMinutes` | number | `5` |  |  | `(v) => Number.isInteger(v) && v >= 1 && v <= 120` |  |
| `testReactionsEnabled` | boolean | `false` |  |  |  | Opt-in decorative feedback for recognized Claude Code Bash test runs. The hook sends only pass/fail, never the command or full test output. |
| `lowPowerIdleMode` | boolean | `false` |  |  |  |  |
| `deepSleepAnimationOnAc` | boolean | `false` |  |  |  | #1449: let deep sleep (collapsing / sleeping) keep playing while on AC. Whether the machine is on AC is renderer runtime state, never stored here. |
| `mobilePreviewEnabled` | boolean | `false` |  |  |  |  |
| `mobilePermissionPreviewEnabled` | boolean | `false` |  |  |  | Separate, explicit consent for the broader permission-summary disclosure. Never infer this from the legacy session-only mobile preview opt-in. |
| `keepAwakeWhileWorking` | boolean | `false` |  |  |  | When true, prevent the OS from sleeping while any agent task is in progress (working/thinking/etc.); allow sleep again once tasks finish. |
| `allowEdgePinning` | boolean | `false` |  |  |  |  |
| `disableMiniMode` | boolean | `false` |  |  |  |  |
| `eyeTrackingEnabled` | boolean | `true` |  |  |  | #1276: when false, the pet's eyes stop following the mouse cursor — idle and mini-idle gaze stays centered and Cloudling-style pointer bridges stop receiving pointer payloads. Dizzy (cursor-circle) detection is untouched. |
| `keepSizeAcrossDisplays` | boolean | `false` |  |  |  | When true, moving the pet between displays does not trigger a proportional pixel-size recomputation. The pet keeps its current window size; the size slider still works (per-display proportional). |
| `freeRoam` | boolean | `false` |  |  |  | Free roam: when enabled and the pet is idle, it will wander around the screen |
| `roamConstrainAxis` | boolean | `false` |  |  |  | #686: constrain roam movement to horizontal or vertical only (axis-aligned). When enabled, each roam picks a random target that varies in only one axis. |
| `gravity` | boolean | `false` |  |  |  | Gravity: a pet released in mid-air falls to the floor of its display, and Free roam moves sideways only while this is on (src/gravity.js). |
| `idleActivities` | boolean | `false` |  |  |  | #1252: while no agent is active, occasionally play another animation from the theme's state set (thinking / working / happy / sweeping / …) for a few seconds. Off by default; purely cosmetic and never changes the logical session state. |
| `idleActivityFrequency` | string | `"medium"` | low, medium, high |  |  | How often an idle activity may play: low / medium / high. Only consulted while idleActivities is on. |
| `fullscreenOverlay` | boolean | `true` |  |  |  | #562: Windows-only. When ON, the pet floats ON TOP of a foreground fullscreen app (e.g. a borderless game) and stays draggable, instead of standing down below it (#538). Default ON — most users want to glance at the pet while gaming. OFF only restores the #538 stand-down, which depends on the game grabbing topmost: that fires for exclusive-fullscreen, but a borderless-fullscreen game never yields topmost, so the pet floats on top there regardless of this pref (a Windows platform limit — forcing the pet below via setAlwaysOnTop(false) scrambles z-order, so we don't). To remove the pet entirely the user hides it (Hide Pet). No settings UI as of #562 (the toggle was a non-choice for borderless games — see settings-tab-general.js); this pref persists as an escape hatch and can be re-exposed. #1282: recognized screen capture overlays always stand down. |
| `fullscreenAutoHide` | boolean | `false` |  |  |  | #935: opt-in auto-hide — when a real fullscreen app owns the foreground (Windows or macOS native Space probe, #1275), hide the pet + floating surfaces entirely and restore them when fullscreen ends. Takes precedence over fullscreenOverlay while active (a hidden pet has nothing to overlay). Windows and macOS only. Default OFF preserves the existing overlay; a non-topmost Mac pet also auto-hides, but leaves approvals visible. |
| `petAlwaysOnTop` | boolean | `true` |  |  |  | #1275: controls the pet body (render + hit windows). Default ON keeps it above normal windows and macOS fullscreen apps. OFF lets windows cover it; Mac also hides it and adjacent surfaces in native fullscreen while keeping permission bubbles visible. Mac applies the launch value because private-Space membership cannot be undone across all Spaces at runtime. |
| `disableHardwareAcceleration` | boolean | `false` |  |  |  | #1183: escape hatch for machines whose GPU compositor draws the transparent pet window as an opaque black square once part of it leaves the virtual desktop (edge snap / mini mode). Read once at startup, before app ready, because Electron can only turn GPU acceleration off then — a change takes effect on the next launch. Windows-only in effect. |
| `textScale` | number | `1` |  |  | `(v) => Number.isFinite(v) && v >= TEXT_SCALE_MIN && v <= TEXT_SCALE_MAX` | Text-window zoom (bubbles, HUD, dashboard, settings, resume input). The pet itself scales via `size` and is never zoomed. `textScale` is the global default; `textScaleByDisplay` overrides it per display id (the slider writes the entry for the display the settings window sits on, via the setTextScaleForDisplay command). |
| `textScaleByDisplay` | object | `{}` |  |  | normalize: `normalizeTextScaleByDisplay` |  |
| `shortcuts` | object | `{"togglePet":"CommandOrControl+Shift+Alt+C","quickSelectSession":null,"permissionAllow":"CommandOrControl+Shift+Y","permissionDeny":"CommandOrControl+Shift+N"}` |  |  | normalize: `normalizeShortcuts` |  |
| `theme` | string | `"clawd"` |  |  |  | Theme |
| `petTint` | object | `{}` |  |  | normalize: `normalizePetTint` | Per-theme color filter choice, e.g. { clawd: "matcha", cloudling: "mono" }. Missing entries preserve the theme's native colors. The normalizer also accepts the short-lived pre-detail-view string shape and seeds supported built-ins with that value so Draft PR testers do not lose their choice. |
| `themeAppearance` | object | `{}` |  |  | normalize: `normalizeThemeAppearance` | Per-theme appearance choice: "light" or "dark". A missing entry means "follow the system", which is why the default map is empty rather than seeded with a value. |
| `petAccessory` | object | `{}` |  |  | normalize: `normalizePetAccessory` | Per-theme wardrobe choice. Missing entries mean no accessory. The discarded PR #529 global scalar was never shipped, so it is deliberately not treated as a migration source. |
| `petMouthAccessory` | object | `{}` |  |  | normalize: `normalizePetMouthAccessory` | Per-theme mouth-slot choice. Missing entries mean no mouth accessory. This is intentionally independent from the legacy-stable head slot above. |
| `holidayAccessoryEnabled` | object | `{}` |  |  | normalize: `normalizeHolidayAccessoryEnabled` | Per-theme opt-in for temporary date-based holiday accessories. Missing entries mean disabled; the saved manual petAccessory choice remains the source restored outside a holiday window. |
| `agents` | object | `ver agentes.md` |  |  | normalize: `normalizeAgents` | Phase 2/3 placeholders — schema reserves the keys so future migrations don't need v2. |
| `customToolDiscoveryPaths` | array | `[]` |  |  | normalize: `normalizePathList` |  |
| `customApplications` | array | `[]` |  |  | normalize: `normalizeCustomApplications` |  |
| `dismissedAgentInstallHints` | object | `{}` |  |  | normalize: `normalizeDismissedAgentHintMap` |  |
| `dismissedAgentCleanupHints` | object | `{}` |  |  | normalize: `normalizeDismissedAgentHintMap` |  |
| `themeOverrides` | object | `{}` |  |  | normalize: `normalizeThemeOverrides` |  |
| `themeVariant` | object | `{}` |  |  | normalize: `normalizeThemeVariant` | Phase 3b-swap: per-theme variant selection (e.g. {clawd: "chill", calico: "default"}). Missing key for a theme = use that theme's `default` variant. Unknown variantIds get lenient-fallback to default at load time (see theme-loader._resolveVariant). |
| `idleVisual` | object | `{}` |  |  | normalize: `normalizeIdleVisual` | #509: per-theme default idle visual (e.g. {clawd: "clawd-idle-reading.svg"}). Missing key for a theme = that theme's stock idle behavior. Values are bare filenames validated against the LOADED theme at resolve time (idle-visual.js), never here, so a theme update that drops the file degrades gracefully to the theme default. |
| `sessionAliases` | object | `{}` |  |  | normalize: `normalizeSessionAliases` |  |
| `remoteSsh` | object | `{"profiles":[]}` |  |  | normalize: `normalizeRemoteSsh` | Remote SSH (Phase 2 plan-remote-ssh-one-click v7). Stores user-defined SSH tunnel profiles. The runtime is owned by `remote-ssh-runtime.js` — this field is data only. |
| `tgApproval` | object | `{"enabled":false,"allowedTgUserId":"","targetSessionKey":"","notifyOnComplete":false,"completionOutputMode":"off","r3DirectSendEnabled":false}` |  |  | normalize: `normalizeTelegramApproval` |  |
| `discordPresence` | object | `{"enabled":false,"applicationId":"","privacyShowProject":false,"mirrorPetAnimation":false}` |  |  | normalize: `normalizeDiscordPresence` |  |
| `feishuApproval` | object | `{"enabled":false,"platform":"feishu","idType":"open_id","approverId":"","approverSource":"none","approverBoundPlatform":"","approverBoundAppId":"","connectionTimeoutSeconds":15}` |  |  | normalize: `normalizeFeishuApproval` |  |
| `slackNotify` | object | `{"enabled":false,"channelId":"","notifyOnDone":true,"notifyOnError":true,"notifyOnPermission":true,"outputMode":"off"}` |  |  | normalize: `normalizeSlackNotify` |  |
| `tgMigration` | object | `{"transport":null,"nativeVerifiedAt":null,"legacyEnabled":null,"migration":{"importedAt":null,"importError":null}}` |  |  | normalize: `normalize` | v0.9.0 migration state. transport defaults to null (undecided) so v0.8.x users upgrading without this key fall onto the "detect legacy artefacts" path inside the migration reducer. |
| `autoUpdateCheck` | boolean | `true` |  |  |  | Background update-check toggle. When true, the scheduler in updater.js runs a quiet GitHub discovery on a 12-hour cycle (packaged builds only). Default on per #329. |
| `pendingUpdateVersion` | string | `""` |  |  |  | Last version the scheduler discovered that is newer than the running app. Empty string = none pending. Surfaced in the tray label and the About version-row hint. Cleared on install or by reconcilePendingOnStartup() when app.getVersion() catches up. |
| `dismissedUpdateVersions` | object | `{}` |  |  | normalize: `normalizeDismissedUpdateVersions` | Versions the user explicitly dismissed (clicked Later on the scheduler bubble after actually seeing it). Object map of `{ "v0.9.0": true }` Keep this as a true-only object map so membership remains explicit and older prefs readers do not need array-specific dismissal semantics. |
| `tutorialSeen` | boolean | `false` |  |  |  | First-run tutorial gate: false until the user has seen (completed OR skipped) the onboarding tutorial once, then true forever. Persisted (NOT ephemeral), and intentionally NOT backfilled by any migration. Existing users' files have no tutorialSeen key, so validate() resolves it to the false default — meaning they ALSO get the tutorial once on their next launch after updating, exactly like a brand-new install. "Seen once → true → never shown again", across any future version update. (Contrast showDock, which is migration-backfilled so ONLY fresh installs pick up its new default.) |
