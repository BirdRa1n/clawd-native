# Tempos, limites, variáveis de ambiente e URLs

> Gerado por `tools/extract-catalog.cjs` a partir do clawd-on-desk 1.7.0 (commit `e911c8b0c147fa92ca093ed2f65662915cd2d77a`). Não edite à mão.

## Constantes nomeadas (620)

| Nome | Valor | Origem |
|---|---|---|
| `MAX_PARTIAL_BYTES` | `65536` | `agents/codex-log-monitor.js:50` |
| `MAX_POLL_READ_BYTES` | `4 * 1024 * 1024` | `agents/codex-log-monitor.js:51` |
| `MAX_POLL_TOTAL_REQUEST_BYTES` | `16 * 1024 * 1024` | `agents/codex-log-monitor.js:52` |
| `REPLAY_NO_PROGRESS_TIMEOUT_MS` | `30 * 1000` | `agents/codex-log-monitor.js:66` |
| `REPLAY_RETRY_BASE_BACKOFF_MS` | `30 * 1000` | `agents/codex-log-monitor.js:67` |
| `REPLAY_RETRY_MAX_BACKOFF_MS` | `5 * 60 * 1000` | `agents/codex-log-monitor.js:68` |
| `RECENT_DAY_DIR_CACHE_MS` | `60 * 60 * 1000` | `agents/codex-log-monitor.js:70` |
| `ACTIVE_SESSION_WINDOW_MS` | `5 * 60 * 1000` | `agents/codex-log-monitor.js:75` |
| `BACKFILL_GRACE_MS` | `5 * 1000` | `agents/codex-log-monitor.js:80` |
| `RECOVERY_HEAD_LINE_MAX_BYTES` | `256 * 1024` | `agents/codex-log-monitor.js:101` |
| `RECOVERY_TAIL_SCAN_BYTES` | `1024 * 1024` | `agents/codex-log-monitor.js:102` |
| `RECOVERY_MAX_AGE_MS` | `24 * 60 * 60 * 1000` | `agents/codex-log-monitor.js:113` |
| `RECOVERY_SWEEP_MAX_TOTAL_BYTES` | `20 * 1024 * 1024` | `agents/codex-log-monitor.js:121` |
| `DEFER_COMPLETION_MS` | `4000` | `agents/gemini-log-monitor.js:14` |
| `MAX_READ_BYTES` | `1024 * 1024` | `agents/kiro-desktop-log-monitor.js:14` |
| `MAX_LINE_BYTES` | `256 * 1024` | `agents/kiro-desktop-log-monitor.js:15` |
| `MAX_AGE_MS` | `24 * 60 * 60 * 1000` | `agents/kiro-desktop-log-monitor.js:16` |
| `ANTIGRAVITY_PERMISSION_TIMEOUT_MS` | `590000` | `hooks/antigravity-hook.js:11` |
| `DEFAULT_HOOK_TIMEOUT_SECONDS` | `10` | `hooks/antigravity-install.js:42` |
| `FAIL_OPEN_CHILD_TIMEOUT_SECONDS` | `6` | `hooks/antigravity-install.js:49` |
| `FAIL_OPEN_STDIN_TIMEOUT_SECONDS` | `2` | `hooks/antigravity-install.js:50` |
| `STATE_POST_TIMEOUT_MS` | `150` | `hooks/antigravity-statusline.js:26` |
| `INITIAL_DISCOVER_TIMEOUT_MS` | `300` | `hooks/auto-start.js:19` |
| `STARTUP_READY_TIMEOUT_MS` | `6000` | `hooks/auto-start.js:20` |
| `STARTUP_DISCOVER_TIMEOUT_MS` | `100` | `hooks/auto-start.js:21` |
| `STARTUP_POLL_INTERVAL_MS` | `100` | `hooks/auto-start.js:22` |
| `WINDOWS_UPDATE_MARKER_FUTURE_TOLERANCE_MS` | `2 * 1000` | `hooks/auto-start.js:23` |
| `RATE_LIMIT_KEYS` | `{` | `hooks/claude-rate-limits.js:15` |
| `MAX_RECORD_BYTES` | `65536` | `hooks/claude-statusline-local-chain.js:16` |
| `STATE_POST_TIMEOUT_MS` | `150` | `hooks/claude-statusline.js:38` |
| `CHAIN_EXIT_CAP_MS` | `3000` | `hooks/claude-statusline.js:65` |
| `HEADLESS_COMPLETION_DEBOUNCE_MS` | `2000` | `hooks/claude-stop-disposition.js:2` |
| `BACKGROUND_TASKS_COMPLETION_DEBOUNCE_MS` | `2000` | `hooks/claude-stop-disposition.js:4` |
| `TRANSCRIPT_TAIL_BYTES` | `262144` | `hooks/clawd-hook.js:21` |
| `STDIN_READ_TIMEOUT_MS` | `4500` | `hooks/clawd-hook.js:27` |
| `SAFETY_TIMEOUT_MS` | `800` | `hooks/codebuddy-hook.js:167` |
| `POST_EXIT_BACKSTOP_MS` | `5000` | `hooks/codebuddy-hook.js:176` |
| `TRANSCRIPT_TAIL_BYTES` | `262144` | `hooks/codex-assistant-output.js:5` |
| `CODEX_PERMISSION_TIMEOUT_MS` | `590000` | `hooks/codex-hook.js:146` |
| `CODEX_AUTO_START_TIMEOUT_MS` | `10000` | `hooks/codex-hook.js:147` |
| `SESSION_META_READ_CHUNK_BYTES` | `8192` | `hooks/codex-hook.js:148` |
| `SESSION_META_READ_MAX_BYTES` | `256 * 1024` | `hooks/codex-hook.js:149` |
| `RATE_LIMIT_KEYS` | `["primary", "secondary"]` | `hooks/codex-rate-limits.js:18` |
| `LONG_WINDOW_THRESHOLD_MINUTES` | `24 * 60` | `hooks/codex-rate-limits.js:19` |
| `CODEX_MAIN_LIMIT_ID` | `"codex"` | `hooks/codex-rate-limits.js:20` |
| `CODEX_SPARK_LIMIT_ID` | `"codex_bengalfox"` | `hooks/codex-rate-limits.js:21` |
| `CODEX_SPARK_LIMIT_NAME` | `"GPT-5.3-Codex-Spark"` | `hooks/codex-rate-limits.js:22` |
| `CODEX_QUOTA_MAX_AGE_MS` | `10 * 60 * 1000` | `hooks/codex-rate-limits.js:34` |
| `CODEX_QUOTA_MAX_FUTURE_SKEW_MS` | `2 * 60 * 1000` | `hooks/codex-rate-limits.js:41` |
| `POLL_INTERVAL_MS` | `1500` | `hooks/codex-remote-monitor.js:44` |
| `STALE_MS` | `300000` | `hooks/codex-remote-monitor.js:45` |
| `BACKFILL_GRACE_MS` | `5 * 1000` | `hooks/codex-remote-monitor.js:46` |
| `REPLAY_LINE_GRACE_MS` | `1500` | `hooks/codex-remote-monitor.js:47` |
| `DELIVERY_FAILURE_EXIT_MS` | `24 * 60 * 60 * 1000` | `hooks/codex-remote-monitor.js:49` |
| `MAX_PARTIAL_BYTES` | `65536` | `hooks/codex-remote-monitor.js:50` |
| `MAX_POLL_READ_BYTES` | `4 * 1024 * 1024` | `hooks/codex-remote-monitor.js:51` |
| `MAX_POLL_TOTAL_REQUEST_BYTES` | `16 * 1024 * 1024` | `hooks/codex-remote-monitor.js:52` |
| `REPLAY_NO_PROGRESS_TIMEOUT_MS` | `30 * 1000` | `hooks/codex-remote-monitor.js:60` |
| `REPLAY_RETRY_BASE_BACKOFF_MS` | `30 * 1000` | `hooks/codex-remote-monitor.js:61` |
| `REPLAY_RETRY_MAX_BACKOFF_MS` | `5 * 60 * 1000` | `hooks/codex-remote-monitor.js:62` |
| `RECOVERY_HEAD_LINE_MAX_BYTES` | `256 * 1024` | `hooks/codex-remote-monitor.js:102` |
| `RECOVERY_TAIL_SCAN_BYTES` | `1024 * 1024` | `hooks/codex-remote-monitor.js:103` |
| `RECOVERY_MAX_AGE_MS` | `24 * 60 * 60 * 1000` | `hooks/codex-remote-monitor.js:112` |
| `RECOVERY_SWEEP_MAX_TOTAL_BYTES` | `20 * 1024 * 1024` | `hooks/codex-remote-monitor.js:119` |
| `SESSION_INDEX_READ_MAX_BYTES` | `512 * 1024` | `hooks/codex-session-index.js:4` |
| `DEFAULT_CLAUDE_CONTEXT_LIMIT` | `200000` | `hooks/context-usage.js:2` |
| `CLAUDE_1M_CONTEXT_LIMIT` | `1000000` | `hooks/context-usage.js:4` |
| `PERMISSION_HTTP_TIMEOUT_MS` | `540000` | `hooks/copilot-hook.js:45` |
| `WORKSPACE_YAML_MAX_BYTES` | `16384` | `hooks/copilot-hook.js:49` |
| `HOOK_PERMISSION_BODY_MAX_BYTES` | `262144` | `hooks/copilot-hook.js:208` |
| `PERMISSION_HTTP_TIMEOUT_MS` | `540000` | `hooks/copilot-install.js:100` |
| `DELIVERY_TIMEOUT_MS` | `800` | `hooks/cursor-hook.js:110` |
| `MAX_RESPONSE_BYTES` | `64 * 1024` | `hooks/dsh-clawd-bridge/lib/clawd-client.js:12` |
| `PROBE_TIMEOUT_MS` | `500` | `hooks/dsh-clawd-bridge/lib/clawd-client.js:13` |
| `STATE_TIMEOUT_MS` | `1000` | `hooks/dsh-clawd-bridge/lib/clawd-client.js:14` |
| `PERMISSION_TIMEOUT_MS` | `10 * 60 * 1000` | `hooks/dsh-clawd-bridge/lib/clawd-client.js:15` |
| `DISCOVERY_COOLDOWN_MS` | `1000` | `hooks/dsh-clawd-bridge/lib/clawd-client.js:16` |
| `REMOTE_PROBE_TIMEOUT_MS` | `2000` | `hooks/dsh-clawd-bridge/lib/clawd-client.js:23` |
| `PERMISSION_LIVENESS_INTERVAL_MS` | `15000` | `hooks/dsh-clawd-bridge/lib/clawd-client.js:24` |
| `PERMISSION_LIVENESS_TIMEOUT_MS` | `2000` | `hooks/dsh-clawd-bridge/lib/clawd-client.js:25` |
| `PROBE_TIMEOUT_MS` | `2000` | `hooks/dsh-clawd-bridge/lib/client.js:16` |
| `RETRY_MS` | `3000` | `hooks/dsh-clawd-bridge/lib/client.js:18` |
| `RETRY_MAX_MS` | `15000` | `hooks/dsh-clawd-bridge/lib/client.js:22` |
| `LIST_WAIT_MS` | `20000` | `hooks/dsh-clawd-bridge/lib/client.js:24` |
| `DEFAULT_PERMISSION_TIMEOUT_MS` | `10 * 60 * 1000` | `hooks/dsh-clawd-bridge/lib/index.js:21` |
| `DEFAULT_OPERATION_TIMEOUT_MS` | `120000` | `hooks/dsh-install.js:124` |
| `DSH_WRITE_TIMEOUT_MS` | `300000` | `hooks/dsh-install.js:127` |
| `DSH_NPM_VERSION_TIMEOUT_MS` | `5000` | `hooks/dsh-install.js:128` |
| `DSH_DESKTOP_VERSION_TIMEOUT_MS` | `15000` | `hooks/dsh-install.js:130` |
| `DSH_WINDOWS_POWERSHELL_TIMEOUT_MS` | `10000` | `hooks/dsh-install.js:131` |
| `MAX_MUTATION_LOCK_OPERATION_TIMEOUT_MS` | `24 * 60 * 60 * 1000` | `hooks/dsh-install.js:134` |
| `MAX_COMMAND_OUTPUT_BYTES` | `1024 * 1024` | `hooks/dsh-install.js:138` |
| `START_DEADLINE_MS` | `60000` | `hooks/dsh-remote-task.js:22` |
| `SAFETY_TIMEOUT_MS` | `800` | `hooks/gemini-hook.js:169` |
| `STDIN_TIMEOUT_MS` | `1500` | `hooks/grok-hook.js:38` |
| `SAFETY_TIMEOUT_MS` | `1800` | `hooks/grok-hook.js:39` |
| `POST_TIMEOUT_MS` | `150` | `hooks/grok-hook.js:40` |
| `DEFAULT_EVENT_TIMEOUT_SECONDS` | `5` | `hooks/grok-install.js:68` |
| `GROK_EVENT_TIMEOUT_SECONDS` | `Object.freeze({` | `hooks/grok-install.js:75` |
| `MAX_CLAUDE_SHIM_BYTES` | `64 * 1024` | `hooks/install.js:117` |
| `STATE_HOOK_TIMEOUT_SECONDS` | `5` | `hooks/install.js:519` |
| `REMOTE_STATE_HOOK_TIMEOUT_SECONDS` | `Math.ceil(REMOTE_HOOK_HTTP_TIMEOUT_MS / 1000) + 5` | `hooks/install.js:520` |
| `AUTO_START_HOOK_TIMEOUT_SECONDS` | `15` | `hooks/install.js:521` |
| `DEFAULT_HOOK_DEBUG_MAX_BYTES` | `5 * 1024 * 1024` | `hooks/kimi-hook.js:57` |
| `HOOK_TIMEOUT_SECONDS` | `30` | `hooks/kimi-install.js:75` |
| `HOOK_TIMEOUT_SECONDS` | `5` | `hooks/kirocrew-install.js:47` |
| `SAFETY_TIMEOUT_MS` | `800` | `hooks/minimax-hook.js:237` |
| `HOOK_TIMEOUT_SECONDS` | `2` | `hooks/minimax-install.js:75` |
| `NODE_PROBE_TIMEOUT_MS` | `1500` | `hooks/minimax-install.js:449` |
| `SERVER_PORTS` | `[23333, 23334, 23335, 23336, 23337]` | `hooks/openclaw-plugin/index.js:13` |
| `POST_TIMEOUT_MS` | `1000` | `hooks/openclaw-plugin/index.js:14` |
| `DEFAULT_LOCK_TIMEOUT_MS` | `60 * 1000` | `hooks/opencode-family-managed-generation.js:54` |
| `KNOWN_PATH_LIMIT` | `16` | `hooks/opencode-family-managed-generation.js:55` |
| `DEFAULT_LOCK_RETRY_DELAY_MS` | `100` | `hooks/opencode-family-managed-generation.js:490` |
| `DEFAULT_RENAME_RETRY_DELAY_MS` | `25` | `hooks/opencode-family-managed-generation.js:492` |
| `SERVER_PORTS` | `[23333, 23334, 23335, 23336, 23337]` | `hooks/opencode-family-plugin/core.mjs:74` |
| `CONTEXT_LIMIT_CACHE_MS` | `60 * 1000` | `hooks/opencode-family-plugin/core.mjs:82` |
| `CONTEXT_HISTORY_LIMIT` | `20` | `hooks/opencode-family-plugin/core.mjs:89` |
| `CONTEXT_BOOTSTRAP_LIMIT` | `20` | `hooks/opencode-family-plugin/core.mjs:90` |
| `CONTEXT_HISTORY_TIMEOUT_MS` | `2000` | `hooks/opencode-family-plugin/core.mjs:91` |
| `CONTEXT_HISTORY_RETRY_MS` | `30 * 1000` | `hooks/opencode-family-plugin/core.mjs:92` |
| `POST_TIMEOUT_MS` | `1000` | `hooks/opencode-family-plugin/core.mjs:97` |
| `PERMISSION_LIFECYCLE_RETRY_DELAYS_MS` | `[100, 400]` | `hooks/opencode-family-plugin/core.mjs:102` |
| `BRIDGE_MAX_BODY_BYTES` | `64 * 1024` | `hooks/opencode-family-plugin/core.mjs:108` |
| `MANAGED_KNOWN_PATH_LIMIT` | `16` | `hooks/opencode-family-plugin/core.mjs:766` |
| `PERMISSION_SEEN_LIMIT` | `256` | `hooks/opencode-family-plugin/core.mjs:1062` |
| `TOOL_EVENT_SEEN_LIMIT` | `512` | `hooks/opencode-family-plugin/core.mjs:2150` |
| `V2_PERMISSION_BLOCKING_TIMEOUT_MS` | `590 * 1000` | `hooks/opencode-family-plugin/core.mjs:3569` |
| `V2_PERMISSION_MAX_BODY_BYTES` | `512 * 1024` | `hooks/opencode-family-plugin/core.mjs:3573` |
| `V2_REGISTRATION_DISPOSE_TIMEOUT_MS` | `2000` | `hooks/opencode-family-plugin/core.mjs:3580` |
| `TOOL_EVENT_SEEN_LIMIT` | `512` | `hooks/opencode-family-plugin/core.mjs:3650` |
| `HYDRATION_TIMEOUT_MS` | `3000` | `hooks/opencode-family-plugin/core.mjs:3656` |
| `LOCATE_TIMEOUT_MS` | `1500` | `hooks/opencode-host-detect.js:30` |
| `VERSION_PROBE_TIMEOUT_MS` | `5000` | `hooks/opencode-host-detect.js:32` |
| `DEFAULT_SNAPSHOT_BACKOFF_TTL_MS` | `5000` | `hooks/pid-cache.js:103` |
| `MAX_SNAPSHOT_BACKOFF_TTL_MS` | `60 * 1000` | `hooks/pid-cache.js:104` |
| `MAX_SNAPSHOT_BACKOFF_BYTES` | `4096` | `hooks/pid-cache.js:105` |
| `BACKOFF_LOCK_MAX_WAIT_MS` | `200` | `hooks/pid-cache.js:106` |
| `BACKOFF_LOCK_RETRY_MS` | `5` | `hooks/pid-cache.js:107` |
| `BACKOFF_LOCK_STALE_MS` | `10 * 1000` | `hooks/pid-cache.js:108` |
| `SWEEP_AGE_MS` | `24 * 60 * 60 * 1000` | `hooks/pid-cache.js:115` |
| `QWEN_PERMISSION_HTTP_TIMEOUT_MS` | `590000` | `hooks/qwen-code-hook.js:21` |
| `DEFAULT_HOOK_DEBUG_MAX_BYTES` | `256 * 1024` | `hooks/qwen-code-hook.js:22` |
| `DEFAULT_HOOK_DEBUG_MAX_BYTES` | `256 * 1024` | `hooks/qwenwork-hook.js:17` |
| `STOP_DELAY_MS` | `200` | `hooks/reasonix-hook.js:85` |
| `STDIN_READ_TIMEOUT_MS` | `2000` | `hooks/reasonix-hook.js:91` |
| `HARD_DEADLINE_MS` | `2200` | `hooks/reasonix-hook.js:109` |
| `RELAXED_DEADLINE_MS` | `15000` | `hooks/reasonix-hook.js:110` |
| `STDIN_PHASE_BUDGET_MS` | `STDIN_READ_TIMEOUT_MS + 500` | `hooks/reasonix-hook.js:111` |
| `BLOCKING_POST_STDIN_BUDGET_MS` | `200` | `hooks/reasonix-hook.js:112` |
| `POST_STDIN_BUDGET_MS` | `3500` | `hooks/reasonix-hook.js:113` |
| `STOP_EXTRA_MS` | `STOP_DELAY_MS + 200` | `hooks/reasonix-hook.js:114` |
| `DEFAULT_SERVER_PORT` | `23333` | `hooks/server-config.js:8` |
| `SERVER_PORT_COUNT` | `5` | `hooks/server-config.js:9` |
| `SERVER_PORTS` | `Array.from({ length: SERVER_PORT_COUNT }, (_, i) => DEFAULT_SERVER_PORT + i)` | `hooks/server-config.js:10` |
| `DEFAULT_HOOK_HTTP_TIMEOUT_MS` | `100` | `hooks/server-config.js:14` |
| `REMOTE_HOOK_HTTP_TIMEOUT_MS` | `5000` | `hooks/server-config.js:15` |
| `REMOTE_FAILURE_LOG_INTERVAL_MS` | `5 * 60 * 1000` | `hooks/server-config.js:25` |
| `RUNTIME_REASON_PORT_INVALID` | `"runtime-port-invalid"` | `hooks/server-config.js:345` |
| `MAX_HISTORY_BYTES` | `16 * 1024` | `hooks/session-history.js:39` |
| `MAX_HISTORY_AGE_MS` | `30 * 24 * 60 * 60 * 1000` | `hooks/session-history.js:41` |
| `REFRESH_INTERVAL_MS` | `30 * 1000` | `hooks/session-history.js:45` |
| `BOOT_TOLERANCE_MS` | `5 * 60 * 1000` | `hooks/session-history.js:49` |
| `MAX_LEASE_AGE_MS` | `24 * 60 * 60 * 1000` | `hooks/session-recovery-lease.js:16` |
| `MAX_LEASE_BYTES` | `16 * 1024` | `hooks/session-recovery-lease.js:18` |
| `TOMBSTONE_RETENTION_MS` | `10 * 60 * 1000` | `hooks/session-recovery-lease.js:19` |
| `LOCK_RETRY_COUNT` | `40` | `hooks/session-recovery-lease.js:20` |
| `LOCK_RETRY_MS` | `5` | `hooks/session-recovery-lease.js:21` |
| `DEFAULT_STDIN_READ_TIMEOUT_MS` | `400` | `hooks/shared-process.js:1597` |
| `DEFAULT_TARGET_BYTES` | `14 * 1024` | `hooks/state-payload-size.js:23` |
| `MIN_ASSISTANT_BYTES` | `64` | `hooks/state-payload-size.js:26` |
| `SAFETY_TIMEOUT_MS` | `800` | `hooks/traecode-hook.js:128` |
| `SAFETY_TIMEOUT_MS` | `800` | `hooks/workbuddy-hook.js:179` |
| `POST_EXIT_BACKSTOP_MS` | `process.platform === "win32" ? 7500 : 5000` | `hooks/workbuddy-hook.js:190` |
| `TIMEOUT_MS` | `1500` | `hooks/wsl-connectivity-probe.js:15` |
| `DEFAULT_HOOK_DEBUG_MAX_BYTES` | `256 * 1024` | `hooks/zcode-hook.js:42` |
| `ZCODE_PERMISSION_HTTP_TIMEOUT_MS` | `590000` | `hooks/zcode-hook.js:48` |
| `ZCODE_PERMISSION_MAX_BODY_BYTES` | `524288` | `hooks/zcode-hook.js:53` |
| `ZCODE_ELICITATION_INPUT_MAX_BYTES` | `65536` | `hooks/zcode-hook.js:373` |
| `CODEX_OFFICIAL_LOG_SUPPRESS_TTL_MS` | `10 * 60 * 1000` | `src/agent-runtime-main.js:30` |
| `DEFAULT_ZERO_DELAY_MS` | `10` | `src/animation-cycle.js:21` |
| `MAX_LCM_MS` | `10 * 60 * 1000` | `src/animation-cycle.js:22` |
| `PROBE_CACHE_LIMIT` | `256` | `src/animation-cycle.js:23` |
| `NOTIFICATION_DEFAULT_SECONDS` | `6` | `src/bubble-policy.js:5` |
| `UPDATE_DEFAULT_SECONDS` | `9` | `src/bubble-policy.js:6` |
| `PERMISSION_DEFAULT_SECONDS` | `0` | `src/bubble-policy.js:10` |
| `MAX_AUTO_CLOSE_SECONDS` | `3600` | `src/bubble-policy.js:11` |
| `MIN_ELICITATION_FORM_HEIGHT` | `80` | `src/bubble-renderer.js:58` |
| `DEFAULT_HEALTH_CHECK_INTERVAL_MS` | `5 * 60 * 1000` | `src/claude-settings-watcher.js:29` |
| `DEFAULT_REPAIR_RETRY_DELAYS_MS` | `Object.freeze([5000, 30000])` | `src/claude-settings-watcher.js:31` |
| `DEFAULT_UNSTABLE_RECHECK_MS` | `2000` | `src/claude-settings-watcher.js:32` |
| `HEAD_LIMIT` | `256 * 1024` | `src/codex-approval-routing.js:8` |
| `SCAN_CHUNK_BYTES` | `1024 * 1024` | `src/codex-approval-routing.js:10` |
| `MAX_SCAN_BYTES` | `32 * 1024 * 1024` | `src/codex-approval-routing.js:11` |
| `FIRST_LINE_MAX_BYTES` | `256 * 1024` | `src/codex-archive-tracker.js:50` |
| `DEFAULT_POLL_INTERVAL_MS` | `5000` | `src/codex-archive-tracker.js:52` |
| `DEFAULT_VALIDATE_BATCH_SIZE` | `64` | `src/codex-archive-tracker.js:53` |
| `FAILED_RETRY_BASE_MS` | `15 * 1000` | `src/codex-archive-tracker.js:59` |
| `FAILED_RETRY_MAX_MS` | `10 * 60 * 1000` | `src/codex-archive-tracker.js:60` |
| `DEFAULT_TTL_MS` | `10 * 60 * 1000` | `src/codex-official-activity.js:4` |
| `MAX_ZIP_BYTES` | `25 * 1024 * 1024` | `src/codex-pet-importer.js:14` |
| `MAX_SPRITESHEET_BYTES` | `16 * 1024 * 1024` | `src/codex-pet-importer.js:16` |
| `MAX_PET_JSON_BYTES` | `64 * 1024` | `src/codex-pet-importer.js:17` |
| `DEFAULT_TIMEOUT_MS` | `8000` | `src/codex-queue-delivery.js:13` |
| `MAX_BUFFER_BYTES` | `64 * 1024` | `src/codex-queue-delivery.js:15` |
| `CODEX_SHIM_SOURCE_MAX_BYTES` | `64 * 1024` | `src/codex-queue-delivery.js:97` |
| `DEFAULT_DELAY_MS` | `2_500` | `src/codex-remote-fallback-notice.js:2` |
| `ENTER_MARGIN` | `10` | `src/companion-pet-hit.js:10` |
| `LEAVE_MARGIN` | `14` | `src/companion-pet-hit.js:11` |
| `LEAVE_CHECK_MS` | `100` | `src/companion-pet-runtime.js:22` |
| `COMPLETION_DURATION_MS` | `5000` | `src/companion-pet-state.js:9` |
| `MAX_PENDING_AGE_MS` | `2 * 60 * 60 * 1000` | `src/copilot-terminal-wait.js:10` |
| `MAX_UNCONSUMED_AGE_MS` | `60 * 1000` | `src/copilot-terminal-wait.js:11` |
| `SESSION_FOLDER_FEEDBACK_MS` | `4000` | `src/dashboard-renderer.js:27` |
| `QUICK_HANDOFF_QUIET_MS` | `120` | `src/dashboard-renderer.js:46` |
| `DEFAULT_QUOTA_STALE_AFTER_MS` | `5 * 60 * 1000` | `src/dashboard-renderer.js:651` |
| `PROVIDER_STALE_AFTER_MS` | `Object.freeze({` | `src/dashboard-renderer.js:652` |
| `DEFAULT_WIDTH` | `480` | `src/dashboard.js:14` |
| `DEFAULT_HEIGHT` | `600` | `src/dashboard.js:16` |
| `MIN_WIDTH` | `320` | `src/dashboard.js:17` |
| `MIN_HEIGHT` | `400` | `src/dashboard.js:18` |
| `BOUNDS_SAVE_DEBOUNCE_MS` | `500` | `src/dashboard.js:19` |
| `DEFAULT_TIMEOUT_MS` | `8000` | `src/deepseek-balance-client.js:6` |
| `DEFAULT_MAX_BODY_BYTES` | `64 * 1024` | `src/deepseek-balance-client.js:7` |
| `POLL_INTERVAL_MS` | `5 * 60 * 1000` | `src/deepseek-balance-runtime.js:15` |
| `READY_TIMEOUT_MS` | `5000` | `src/discord-presence-rpc.js:92` |
| `RECONNECT_MAX_MS` | `30000` | `src/discord-presence-rpc.js:94` |
| `MIN_SEND_INTERVAL_MS` | `5000` | `src/discord-presence-rpc.js:98` |
| `SEAM_TOLERANCE_PX` | `4` | `src/display-edge.js:20` |
| `DEFAULT_CONNECTION_TEST_DURATION_MS` | `10000` | `src/doctor-hook-activity.js:6` |
| `MAX_CONNECTION_TEST_DURATION_MS` | `30000` | `src/doctor-hook-activity.js:8` |
| `HEARTBEAT_MS` | `15000` | `src/dsh-focus-stream.js:15` |
| `REPLAY_WINDOW_MS` | `30000` | `src/dsh-focus-stream.js:18` |
| `ACTION_ROW_SIZE` | `3` | `src/feishu-approval-client.js:12` |
| `RECENT_TERMINAL_CARD_TTL_MS` | `60_000` | `src/feishu-approval-client.js:1222` |
| `RECENT_TERMINAL_CARD_LIMIT` | `64` | `src/feishu-approval-client.js:1224` |
| `TERMINAL_CARD_REPLAY_DELAY_MS` | `250` | `src/feishu-approval-client.js:1228` |
| `CONNECTION_TIMEOUT_SECONDS` | `new Set([5, 10, 15, 30, 60])` | `src/feishu-approval-settings.js:24` |
| `MAC_FOCUS_THROTTLE_MS` | `1500` | `src/focus.js:649` |
| `MAC_FOCUS_TIMEOUT_MS` | `1500` | `src/focus.js:650` |
| `MAC_FOCUS_CONSENT_TIMEOUT_MS` | `15000` | `src/focus.js:654` |
| `MAC_OPEN_TIMEOUT_MS` | `3000` | `src/focus.js:655` |
| `GHOSTTY_STEP_SETTLE_MS` | `600` | `src/focus.js:659` |
| `WINDOWS_FOCUS_DEDUP_MS` | `400` | `src/focus.js:660` |
| `WINDOWS_FOCUS_RESULT_TIMEOUT_MS` | `3000` | `src/focus.js:661` |
| `WINDOWS_FOCUS_REDISPATCH_MAX_AGE_MS` | `1500` | `src/focus.js:665` |
| `ORCA_CLI_TIMEOUT_MS` | `6000` | `src/focus.js:1153` |
| `ORCA_PANE_FOCUS_DELAY_MS` | `150` | `src/focus.js:1156` |
| `HERDR_CLI_TIMEOUT_MS` | `3000` | `src/focus.js:1377` |
| `KDE_DBUS_TIMEOUT_MS` | `1500` | `src/focus.js:1379` |
| `CMUX_CLI_TIMEOUT_MS` | `6000` | `src/focus.js:1998` |
| `FRAME_MS` | `16` | `src/gravity.js:22` |
| `MAX_FRAME_MS` | `32` | `src/gravity.js:24` |
| `MIN_DROP_PX` | `2` | `src/gravity.js:25` |
| `THROW_RELEASE_GRACE_MS` | `80` | `src/gravity.js:32` |
| `THROW_MAX_DURATION_MS` | `4000` | `src/gravity.js:34` |
| `WALL_IMPACT_MS` | `48` | `src/gravity.js:37` |
| `SPIN_UPRIGHT_TURN_MS` | `1100` | `src/gravity.js:45` |
| `SPIN_SIDEWAYS_TURN_MS` | `600` | `src/gravity.js:46` |
| `SPIN_MIN_TURN_MS` | `450` | `src/gravity.js:47` |
| `HARD_STOP_MS` | `2 * THROW_MAX_DURATION_MS` | `src/gravity.js:50` |
| `THROW_PEAK_WINDOW_MS` | `120` | `src/gravity.js:56` |
| `THROW_PEAK_SPAN_MS` | `30` | `src/gravity.js:57` |
| `DRAG_SAMPLE_LIMIT` | `16` | `src/gravity.js:59` |
| `DRAG_THRESHOLD` | `3` | `src/hit-renderer.js:59` |
| `CLICK_WINDOW_MS` | `400` | `src/hit-renderer.js:285` |
| `MAX_REFRESH_INTERVAL_MS` | `60 * 60 * 1000` | `src/holiday-accessory.js:14` |
| `MIN_REFRESH_DELAY_MS` | `1000` | `src/holiday-accessory.js:16` |
| `DEFAULT_DURATION_MS` | `3000` | `src/idle-activity.js:23` |
| `MIN_DURATION_MS` | `2000` | `src/idle-activity.js:24` |
| `MAX_DURATION_MS` | `8000` | `src/idle-activity.js:25` |
| `RETRY_MS` | `4000` | `src/idle-activity.js:26` |
| `DEFAULT_CHUNK_BYTES` | `64 * 1024` | `src/jsonl-session-title.js:12` |
| `DEFAULT_MAX_LINE_BYTES` | `2 * 1024 * 1024` | `src/jsonl-session-title.js:13` |
| `FILE_ANCHOR_BYTES` | `64` | `src/jsonl-session-title.js:15` |
| `DEFAULT_TIMEOUT_MS` | `8_000` | `src/kimi-quota-client.js:6` |
| `DEFAULT_MAX_BODY_BYTES` | `64 * 1024` | `src/kimi-quota-client.js:7` |
| `MAX_RETRY_AFTER_SECONDS` | `10 * 365 * 24 * 60 * 60` | `src/kimi-quota-client.js:9` |
| `MAX_PENDING_AGE_MS` | `24 * 60 * 60 * 1000` | `src/kiro-desktop-interactions.js:5` |
| `DEFAULT_TIMEOUT_MS` | `1500` | `src/kwin-scripting.js:13` |
| `MENU_GAP_PX` | `6` | `src/language-picker.js:88` |
| `VIEWPORT_EDGE_INSET_PX` | `12` | `src/language-picker.js:90` |
| `DEFAULT_MENU_MAX_HEIGHT_PX` | `240` | `src/language-picker.js:91` |
| `PREFERRED_PLACEMENT_MIN_HEIGHT_PX` | `120` | `src/language-picker.js:92` |
| `MENU_CLOSE_FALLBACK_MIN_MS` | `180` | `src/language-picker.js:93` |
| `MENU_CLOSE_SAFETY_MS` | `40` | `src/language-picker.js:94` |
| `SEND_INTERVAL_MS` | `50` | `src/linux-kwin-cursor.js:37` |
| `HEARTBEAT_MS` | `2000` | `src/linux-kwin-cursor.js:39` |
| `HEARTBEAT_TIMEOUT_MS` | `5000` | `src/linux-kwin-cursor.js:40` |
| `REQUEST_TIMEOUT_MS` | `1000` | `src/linux-kwin-cursor.js:41` |
| `BACKOFF_BASE_MS` | `500` | `src/linux-kwin-cursor.js:42` |
| `MAX_BODY_BYTES` | `128` | `src/linux-kwin-cursor.js:44` |
| `STABLE_RESET_MS` | `300000` | `src/linux-kwin-cursor.js:47` |
| `RESTART_DELAY_MS` | `10000` | `src/linux-kwin-cursor.js:48` |
| `WM_HINTS_FIELD_COUNT` | `9` | `src/linux-x11-input-hint.js:40` |
| `DEFAULT_MAX_BYTES` | `1024 * 1024` | `src/log-rotate.js:5` |
| `DEFAULT_POLL_MS` | `250` | `src/mac-hide.js:17` |
| `MINI_RETRY_MS` | `120` | `src/mac-hide.js:19` |
| `THEME_SWITCH_FADE_OUT_MS` | `140` | `src/main.js:250` |
| `THEME_SWITCH_FADE_IN_MS` | `180` | `src/main.js:251` |
| `THEME_SWITCH_FADE_FALLBACK_MS` | `4000` | `src/main.js:252` |
| `FOCUS_HELPER_START_FALLBACK_MS` | `5000` | `src/main.js:253` |
| `THEME_STARTUP_RETRY_DELAYS_MS` | `[100, 250, 500, 1000]` | `src/main.js:1144` |
| `STRANDED_DRAG_FINISH_GRACE_MS` | `80` | `src/main.js:1238` |
| `SOUND_COOLDOWN_MS` | `10000` | `src/main.js:2088` |
| `BUSY_RETRY_MS` | `250` | `src/meeting-mode.js:18` |
| `MENU_FOCUS_WAIT_MS` | `200` | `src/menu.js:15` |
| `MENU_OWNER_HIDE_DELAY_MS` | `500` | `src/menu.js:16` |
| `JUMP_PEAK_HEIGHT` | `40` | `src/mini.js:11` |
| `MINI_ENTER_FALLBACK_MS` | `3200` | `src/mini.js:13` |
| `MINI_ENTER_PRELOAD_MS` | `300` | `src/mini.js:14` |
| `PAIR_TTL_MS` | `10 * 60 * 1000` | `src/network/mobile-device-store.js:11` |
| `DEFAULT_PORT` | `23334` | `src/network/mobile-preview-server.js:21` |
| `HEARTBEAT_MS` | `30000` | `src/network/mobile-preview-server.js:23` |
| `CLIENT_TIMEOUT_MS` | `90000` | `src/network/mobile-preview-server.js:24` |
| `RATE_WINDOW_MS` | `60000` | `src/network/mobile-preview-server.js:25` |
| `SHUTDOWN_FORCE_CLOSE_MS` | `250` | `src/network/mobile-preview-server.js:28` |
| `ROTATION_INTERVAL_MS` | `24 * 60 * 60 * 1000` | `src/network/mobile-preview-server.js:29` |
| `WS_MAX_PAYLOAD_BYTES` | `4096` | `src/network/mobile-preview-server.js:32` |
| `MAX_CATALOG_BYTES` | `256 * 1024` | `src/official-theme-catalog.js:25` |
| `DEFAULT_CATALOG_STALL_TIMEOUT_MS` | `10 * 1000` | `src/official-theme-catalog.js:27` |
| `DEFAULT_CATALOG_TOTAL_TIMEOUT_MS` | `30 * 1000` | `src/official-theme-catalog.js:28` |
| `ARCHIVE_MAX_BYTES` | `256 * 1024 * 1024` | `src/official-theme-catalog.js:35` |
| `UNPACKED_MAX_BYTES` | `256 * 1024 * 1024` | `src/official-theme-catalog.js:36` |
| `MIN_ARCHIVE_BYTES` | `1` | `src/official-theme-catalog.js:37` |
| `MIN_UNPACKED_BYTES` | `1` | `src/official-theme-catalog.js:38` |
| `PREVIEW_MAX_BYTES` | `1024 * 1024` | `src/official-theme-catalog.js:39` |
| `MIN_PREVIEW_BYTES` | `1` | `src/official-theme-catalog.js:40` |
| `DEFAULT_STALL_TIMEOUT_MS` | `30 * 1000` | `src/official-theme-download.js:24` |
| `SPACE_HEADROOM_FLOOR_BYTES` | `64 * 1024 * 1024` | `src/official-theme-download.js:26` |
| `SPACE_HEADROOM_RATIO` | `0.1` | `src/official-theme-download.js:27` |
| `OFFICIAL_THEME_DIALOG_MAX_BYTES` | `256 * 1024 * 1024` | `src/official-theme-main.js:22` |
| `ORPHAN_MAX_AGE_MS` | `24 * 60 * 60 * 1000` | `src/official-theme-main.js:24` |
| `DELETE_RETRY_BACKOFF_MS` | `[40, 120, 320]` | `src/official-theme-main.js:25` |
| `RELOAD_SETTLE_TIMEOUT_MS` | `8000` | `src/official-theme-main.js:26` |
| `PROGRESS_MIN_INTERVAL_MS` | `250` | `src/official-theme-main.js:27` |
| `DEFAULT_PREVIEW_TIMEOUT_MS` | `10 * 1000` | `src/official-theme-preview.js:12` |
| `STARTUP_TIMEOUT_MS` | `5000` | `src/permission-automation-confirmation.js:9` |
| `DEFAULT_WIDTH` | `520` | `src/permission-automation-confirmation.js:11` |
| `CONFIRM_HEIGHT` | `376` | `src/permission-automation-confirmation.js:12` |
| `ERROR_HEIGHT` | `280` | `src/permission-automation-confirmation.js:13` |
| `DEFAULT_TIMEOUT_MS` | `5000` | `src/permission-review-command.js:27` |
| `MIN_TIMEOUT_MS` | `250` | `src/permission-review-command.js:29` |
| `MAX_TIMEOUT_MS` | `60_000` | `src/permission-review-command.js:30` |
| `MAX_STDOUT_BYTES` | `64 * 1024` | `src/permission-review-command.js:40` |
| `MAX_PAYLOAD_BYTES` | `1024 * 1024` | `src/permission-review-command.js:50` |
| `RESTORE_FOCUS_DELAY_MS` | `300` | `src/permission.js:72` |
| `MAC_FLOATING_TOPMOST_DELAY_MS` | `120` | `src/permission.js:74` |
| `BUBBLE_HEIGHT_RESERVE` | `24` | `src/permission.js:79` |
| `BUBBLE_BASE_WIDTH` | `340` | `src/permission.js:83` |
| `BUBBLE_EXPANDED_BASE_WIDTH` | `500` | `src/permission.js:84` |
| `BUBBLE_EXPANDED_PREFERRED_HEIGHT` | `620` | `src/permission.js:85` |
| `BUBBLE_EXPANDED_WORK_AREA_RATIO` | `0.6` | `src/permission.js:86` |
| `BUBBLE_MAX_WORK_AREA_WIDTH_RATIO` | `0.9` | `src/permission.js:91` |
| `QUEUE_COMPACT_BASE_HEIGHT` | `64` | `src/permission.js:93` |
| `QUEUE_DRAWER_PREFERRED_HEIGHT` | `620` | `src/permission.js:94` |
| `QUEUE_COMMIT_TIMEOUT_MS` | `1500` | `src/permission.js:95` |
| `ZCODE_ELICITATION_INPUT_MAX_BYTES` | `65536` | `src/permission.js:271` |
| `MIN_BUBBLE_DISPLAY_MS` | `2000` | `src/permission.js:4412` |
| `MAX_TARGET_WIDTH` | `4096` | `src/pet-accessory-layout.js:13` |
| `SWAP_LOAD_FALLBACK_MS` | `3000` | `src/pet-visual-swap-policy.js:7` |
| `ACCESSORY_SETTLE_TIMEOUT_MS` | `3000` | `src/pet-visual-swap-policy.js:9` |
| `SWAP_VISIBILITY_RESCUE_BUFFER_MS` | `750` | `src/pet-visual-swap-policy.js:10` |
| `VISUAL_SETTLEMENT_DEADLINE_MS` | `(` | `src/pet-visual-swap-policy.js:11` |
| `DEFAULT_CRASH_RELOAD_LIMIT` | `5` | `src/pet-window-runtime.js:28` |
| `DEFAULT_CRASH_RELOAD_WINDOW_MS` | `30_000` | `src/pet-window-runtime.js:29` |
| `RECONCILE_QUIET_MS` | `100` | `src/pet-window-runtime.js:44` |
| `SETTLE_MS` | `400` | `src/pet-window-runtime.js:45` |
| `HIT_QUIET_MS` | `250` | `src/pet-window-runtime.js:46` |
| `HIT_TOPOLOGY_CHECK_DELAYS_MS` | `[250, 500, 1000]` | `src/pet-window-runtime.js:49` |
| `MAC_HIT_REPAIR_LIMIT` | `2` | `src/pet-window-runtime.js:50` |
| `NATIVE_PLACEMENT_SETTLE_MS` | `2000` | `src/pet-window-runtime.js:54` |
| `HIT_MIN_PX` | `8` | `src/pet-window-runtime.js:59` |
| `CLOAK_BACKOFF_BASE_MS` | `5_000` | `src/pet-window-runtime.js:1623` |
| `CLOAK_BACKOFF_MAX_MS` | `300_000` | `src/pet-window-runtime.js:1624` |
| `TITLE_POLL_MS` | `2000` | `src/qoder-desktop-sessions.js:15` |
| `IDLE_POLL_MS` | `10000` | `src/qoder-desktop-sessions.js:17` |
| `MAX_DB_TITLE_BYTES` | `4096` | `src/qoder-desktop-sessions.js:19` |
| `MAX_SNAPSHOT_BYTES` | `65536` | `src/qoder-desktop-sessions.js:20` |
| `QUOTA_ALERT_MAX_AGE_MS` | `10 * 60 * 1000` | `src/quota-alerts.js:8` |
| `HISTORY_RETENTION_MS` | `60 * 24 * 60 * 60 * 1000` | `src/quota-alerts.js:9` |
| `MAX_RESET_AHEAD_MS` | `45 * 24 * 60 * 60 * 1000` | `src/quota-alerts.js:10` |
| `MAX_HISTORY_BYTES` | `256 * 1024` | `src/quota-alerts.js:12` |
| `PERSIST_DEBOUNCE_MS` | `2000` | `src/quota-alerts.js:13` |
| `FAILURE_RETRY_BASE_MS` | `30_000` | `src/quota-alerts.js:14` |
| `FAILURE_RETRY_CAP_MS` | `15 * 60_000` | `src/quota-alerts.js:15` |
| `COIN_SIZE` | `26` | `src/quota-ring-geometry.js:45` |
| `COIN_GAP` | `10` | `src/quota-ring-geometry.js:46` |
| `COIN_READOUT_GAP` | `6` | `src/quota-ring-geometry.js:48` |
| `RING_PET_GAP` | `8` | `src/quota-ring-geometry.js:50` |
| `RING_EDGE_MARGIN` | `8` | `src/quota-ring-geometry.js:51` |
| `DEFAULT_QUOTA_STALE_AFTER_MS` | `5 * 60 * 1000` | `src/quota-ring-renderer.js:18` |
| `PROVIDER_STALE_AFTER_MS` | `Object.freeze({` | `src/quota-ring-renderer.js:19` |
| `FLASH_MS` | `1600` | `src/quota-ring-renderer.js:557` |
| `HEARTBEAT_MS` | `60000` | `src/recap-coverage.js:15` |
| `MAX_OPEN_FUTURE_SKEW_MS` | `5 * 60000` | `src/recap-coverage.js:18` |
| `MAX_CANONICAL_EVENT_BYTES` | `512` | `src/recap-event.js:11` |
| `MAX_PERSISTED_RECORD_BYTES` | `2048` | `src/recap-journal.js:18` |
| `MAX_RETAINED_RESTORE_BYTES` | `256 * 1024 * 1024` | `src/recap-journal.js:25` |
| `RESTORE_READ_CHUNK_BYTES` | `64 * 1024` | `src/recap-journal.js:27` |
| `SHARING_RETRY_DELAYS_MS` | `Object.freeze([10, 10, 10])` | `src/recap-private-permissions.js:33` |
| `MAX_FUTURE_SKEW_MS` | `5 * 60000` | `src/recap-runtime.js:20` |
| `STORAGE_RETRY_DELAYS_MS` | `Object.freeze([100, 250, 500, 1000, 2000, 5000, 10000, 30000])` | `src/recap-runtime.js:22` |
| `TEMP_FILE_TTL_MS` | `24 * 60 * 60 * 1000` | `src/recap-store.js:18` |
| `QUARANTINE_TTL_MS` | `7 * 24 * 60 * 60 * 1000` | `src/recap-store.js:19` |
| `QUARANTINE_MAX_BYTES` | `1024 * 1024` | `src/recap-store.js:21` |
| `MAX_MANAGED_JSON_BYTES` | `8 * 1024 * 1024` | `src/recap-store.js:22` |
| `MAX_META_BYTES` | `64 * 1024` | `src/recap-store.js:23` |
| `WINDOWS_COMMAND_LENGTH_LIMIT` | `32000` | `src/remote-ssh-command.js:8` |
| `DSH_INSTALLER_TIMEOUT_MS` | `300000` | `src/remote-ssh-deploy.js:133` |
| `HERMES_CLI_TIMEOUT_MS` | `15000` | `src/remote-ssh-deploy.js:149` |
| `HERMES_OUTER_TIMEOUT_BASE_MS` | `30000` | `src/remote-ssh-deploy.js:150` |
| `HERMES_OUTER_TIMEOUT_PER_TARGET_MS` | `5000` | `src/remote-ssh-deploy.js:151` |
| `HERMES_OUTER_TIMEOUT_MAX_MS` | `300000` | `src/remote-ssh-deploy.js:152` |
| `DEFAULT_PREVIOUS_NONCE_TTL_MS` | `15 * 60 * 1000` | `src/remote-ssh-identity.js:19` |
| `NODE_PROBE_TIMEOUT_MS` | `60000` | `src/remote-ssh-node.js:17` |
| `REMOTE_FORWARD_PORTS` | `[23333, 23334, 23335, 23336, 23337]` | `src/remote-ssh-profile.js:42` |
| `PROBE_WINDOW_MS` | `12000` | `src/remote-ssh-runtime.js:76` |
| `SERIALIZED_READINESS_TIMEOUT_MS` | `30000` | `src/remote-ssh-runtime.js:78` |
| `SERIALIZED_READINESS_DRAIN_TIMEOUT_MS` | `5000` | `src/remote-ssh-runtime.js:79` |
| `STDIO_READY_TIMEOUT_MS` | `20000` | `src/remote-ssh-runtime.js:80` |
| `PROBE_MIN_GAP_MS` | `250` | `src/remote-ssh-runtime.js:81` |
| `PROBE_CHILD_TIMEOUT_MS` | `5000` | `src/remote-ssh-runtime.js:82` |
| `BACKOFF_SCHEDULE_MS` | `[5000, 15000, 45000, 120000, 300000]` | `src/remote-ssh-runtime.js:83` |
| `UNKNOWN_STRIKES_LIMIT` | `3` | `src/remote-ssh-runtime.js:84` |
| `FORWARD_RECOVERY_FAILURE_LIMIT` | `4` | `src/remote-ssh-runtime.js:85` |
| `PROBE_TIMEOUT_MS` | `15000` | `src/remote-ssh-shell-detect.js:25` |
| `MANAGED_PROBE_TIMEOUT_MS` | `30000` | `src/remote-ssh-shell-detect.js:31` |
| `DEFAULT_HEARTBEAT_INTERVAL_MS` | `8000` | `src/remote-ssh-stdio-transport.js:8` |
| `DEFAULT_DRAIN_TIMEOUT_MS` | `10000` | `src/remote-ssh-transport-coordinator.js:6` |
| `INSPECT_TIMEOUT_MS` | `5000` | `src/remote-ssh-transport.js:17` |
| `INSPECT_DRAIN_TIMEOUT_MS` | `1000` | `src/remote-ssh-transport.js:19` |
| `MAX_INSPECT_OUTPUT_BYTES` | `64 * 1024` | `src/remote-ssh-transport.js:20` |
| `DSH_INSTALLER_TIMEOUT_MS` | `300000` | `src/remote-ssh-win-ops.js:1230` |
| `USER_INSTALLER_RESULT_OVERHEAD_MS` | `90000` | `src/remote-ssh-win-ops.js:1231` |
| `LOW_POWER_IDLE_PAUSE_MS` | `5000` | `src/renderer.js:21` |
| `SWAP_LOAD_FALLBACK_MS` | `visualSwapPolicy.SWAP_LOAD_FALLBACK_MS \|\| 3000` | `src/renderer.js:22` |
| `ACCESSORY_SETTLE_TIMEOUT_MS` | `visualSwapPolicy.ACCESSORY_SETTLE_TIMEOUT_MS \|\| 3000` | `src/renderer.js:23` |
| `SWAP_VISIBILITY_RESCUE_BUFFER_MS` | `visualSwapPolicy.SWAP_VISIBILITY_RESCUE_BUFFER_MS \|\| 750` | `src/renderer.js:24` |
| `EYE_ATTACH_RETRY_MS` | `16` | `src/renderer.js:25` |
| `DISCRETE_SAMPLING_RETRY_MS` | `16` | `src/renderer.js:29` |
| `DISPLAY_SCALE_RELOAD_DEBOUNCE_MS` | `400` | `src/renderer.js:42` |
| `POWER_SOURCE_READ_TIMEOUT_MS` | `5000` | `src/renderer.js:52` |
| `LOW_POWER_BOUNDARY_EPSILON_MS` | `80` | `src/renderer.js:54` |
| `JUGGLING_FRONT_LOAD_TIMEOUT_MS` | `3000` | `src/renderer.js:1387` |
| `RELEASE_CHECK_MS` | `250` | `src/renderer.js:2420` |
| `AUDIO_WARMUP_STALE_MS` | `10000` | `src/renderer.js:4027` |
| `AUDIO_WARMUP_DELAY_MS` | `50` | `src/renderer.js:4028` |
| `DEFAULT_EDGE_THRESHOLD` | `12` | `src/roam-fence-picker-geometry.js:8` |
| `STARTUP_TIMEOUT_MS` | `5000` | `src/roam-fence-picker.js:10` |
| `MAX_FENCE_FILE_BYTES` | `64 * 1024` | `src/roam-fence.js:46` |
| `ROAM_IDLE_DELAY_MS` | `8000` | `src/roam.js:26` |
| `ROAM_BETWEEN_DELAY_MS` | `4000` | `src/roam.js:28` |
| `ROAM_SPEED_PX_PER_MS` | `0.08` | `src/roam.js:29` |
| `ROAM_MARGIN_RATIO` | `0.15` | `src/roam.js:31` |
| `ROAM_FRAME_MS` | `16` | `src/roam.js:32` |
| `DETAIL_TEXT_MAX_BYTES` | `128 * 1024` | `src/server-permission-utils.js:8` |
| `ELICITATION_DETAIL_CONTENT_BYTES` | `DETAIL_TEXT_MAX_BYTES - (8 * 1024)` | `src/server-permission-utils.js:9` |
| `MAX_PERMISSION_BODY_BYTES` | `524288` | `src/server-route-permission.js:71` |
| `MAX_STATE_BODY_BYTES` | `16 * 1024` | `src/server-route-state.js:100` |
| `CLAUDE_HOOK_GUARD_NOTICE_TTL_MS` | `30 * 60 * 1000` | `src/server.js:164` |
| `LOCAL_HOOK_REJECT_LOG_INTERVAL_MS` | `30 * 1000` | `src/server.js:182` |
| `SESSION_ALIAS_TTL_MS` | `7 * 24 * 60 * 60 * 1000` | `src/session-alias.js:6` |
| `DEFAULT_CARD_WORK_LIMIT` | `64` | `src/session-automation-remote.js:4` |
| `DEFAULT_CARD_WORK_DEADLINE_MS` | `10_000` | `src/session-automation-remote.js:5` |
| `DSH_LAUNCH_CONFIRM_TIMEOUT_MS` | `15000` | `src/session-focus-handoff.js:11` |
| `DEFAULT_HISTORY_LIMIT` | `25` | `src/session-history-loader.js:16` |
| `RESUME_CONFIRMATION_MS` | `30_000` | `src/session-history-runtime.js:4` |
| `RECENT_DONE_UNREAD_MS` | `60 * 1000` | `src/session-hud-renderer.js:9` |
| `SESSION_ACTION_FEEDBACK_MS` | `4000` | `src/session-hud-renderer.js:10` |
| `HUD_WIDTH` | `240` | `src/session-hud.js:17` |
| `HUD_WIDTH_COMPACT` | `190` | `src/session-hud.js:18` |
| `HUD_WIDTH_LABELS` | `320` | `src/session-hud.js:19` |
| `HUD_CONTEXT_USAGE_WIDTH_BUMP` | `36` | `src/session-hud.js:21` |
| `HUD_LABELS_ONLY_WIDTH_TRIM` | `36` | `src/session-hud.js:22` |
| `HUD_TAGGED_FALLBACK_WIDTH_BUMP` | `72` | `src/session-hud.js:25` |
| `HUD_ROW_HEIGHT` | `28` | `src/session-hud.js:26` |
| `HUD_HEIGHT` | `HUD_ROW_HEIGHT + HUD_BORDER_Y` | `src/session-hud.js:29` |
| `HUD_PET_GAP` | `4` | `src/session-hud.js:36` |
| `BUBBLE_GAP` | `6` | `src/session-hud.js:37` |
| `EDGE_MARGIN` | `8` | `src/session-hud.js:38` |
| `MAC_FLOATING_TOPMOST_DELAY_MS` | `120` | `src/session-hud.js:41` |
| `AUTO_HIDE_POLL_MS` | `200` | `src/session-hud.js:43` |
| `HIDE_GRACE_MS` | `500` | `src/session-hud.js:44` |
| `HIDDEN_WINDOW_DESTROY_MS` | `30000` | `src/session-hud.js:45` |
| `HUD_WIDTH_GROWTH_RATIO` | `0.4` | `src/session-hud.js:46` |
| `STATUS_BADGE_WIDTH` | `20` | `src/session-status-badge-geometry.js:4` |
| `STATUS_BADGE_HEIGHT` | `20` | `src/session-status-badge-geometry.js:5` |
| `STATUS_BADGE_PET_GAP` | `2` | `src/session-status-badge-geometry.js:7` |
| `STATUS_BADGE_EDGE_MARGIN` | `8` | `src/session-status-badge-geometry.js:8` |
| `RECENT_DONE_UNREAD_MS` | `60_000` | `src/session-status-summary.js:5` |
| `ANIMATION_OVERRIDE_PREVIEW_POSTER_SIZE` | `{ width: 176, height: 144 }` | `src/settings-animation-overrides-main.js:12` |
| `ANIMATION_OVERRIDE_PREVIEW_POSTER_TIMEOUT_MS` | `30000` | `src/settings-animation-overrides-main.js:15` |
| `ASPECT_RATIO_WARN_THRESHOLD` | `0.15` | `src/settings-animation-overrides-main.js:16` |
| `PREVIEW_HOLD_MIN_MS` | `800` | `src/settings-animation-overrides-main.js:17` |
| `PREVIEW_HOLD_MAX_MS` | `3500` | `src/settings-animation-overrides-main.js:18` |
| `TRUSTED_SCRIPTED_PREVIEW_HOLD_MAX_MS` | `15000` | `src/settings-animation-overrides-main.js:19` |
| `FRAME_TIMED_PREVIEW_HOLD_MAX_MS` | `60000` | `src/settings-animation-overrides-main.js:22` |
| `DEFAULT_SIZE_UI` | `30` | `src/settings-companions.js:12` |
| `LEGACY_SIZE_UI` | `{ S: 20, M: 30, L: 45 }` | `src/settings-companions.js:14` |
| `AGENT_ATTENTION_NAME_LIMIT` | `3` | `src/settings-doctor-modal.js:46` |
| `SIZE_SLIDER_TRACK_HEIGHT` | `6` | `src/settings-size-slider.js:8` |
| `CUSTOM_TOOL_SCAN_STATUS_MIN_MS` | `1200` | `src/settings-tab-agents.js:15` |
| `MOBILE_INFO_RETRY_MS` | `200` | `src/settings-tab-mobile.js:4` |
| `BUBBLE_SECONDS_AUTO_COMMIT_DELAY_MS` | `600` | `src/settings-tab-notifications.js:39` |
| `FALLBACK_COLOR_COUNT` | `12` | `src/settings-tab-recap.js:33` |
| `FORMATTER_CACHE_LIMIT` | `64` | `src/settings-tab-recap.js:63` |
| `FORMATTED_DATE_CACHE_LIMIT` | `1024` | `src/settings-tab-recap.js:64` |
| `SCROLL_QUIET_MS` | `260` | `src/settings-tab-recap.js:263` |
| `REMOTE_FORWARD_PORTS` | `[23333, 23334, 23335, 23336, 23337]` | `src/settings-tab-remote-ssh.js:44` |
| `PREVIEW_TARGET_CONTENT_RATIO` | `0.55` | `src/settings-tab-theme.js:4` |
| `CATALOG_AUTO_RETRY_DELAYS_MS` | `[10000, 30000]` | `src/settings-tab-theme.js:5` |
| `MAX_THEME_ZIP_BYTES` | `80 * 1024 * 1024` | `src/settings-theme-importer.js:13` |
| `MAX_THEME_ZIP_ENTRY_BYTES` | `40 * 1024 * 1024` | `src/settings-theme-importer.js:15` |
| `MAX_THEME_UNZIPPED_BYTES` | `160 * 1024 * 1024` | `src/settings-theme-importer.js:16` |
| `MAX_THEME_JSON_BYTES` | `512 * 1024` | `src/settings-theme-importer.js:17` |
| `NUMBER_INPUT_COMMIT_DELAY_MS` | `600` | `src/settings-ui-core.js:1993` |
| `DEFAULT_WIDTH` | `800` | `src/settings-window.js:12` |
| `DEFAULT_HEIGHT` | `660` | `src/settings-window.js:14` |
| `MIN_WIDTH` | `640` | `src/settings-window.js:15` |
| `MIN_HEIGHT` | `480` | `src/settings-window.js:16` |
| `READY_TO_SHOW_FALLBACK_MS` | `2000` | `src/settings-window.js:17` |
| `SETTINGS_FRONT_LIFT_MS` | `200` | `src/settings-window.js:18` |
| `BOUNDS_SAVE_DEBOUNCE_MS` | `500` | `src/settings-window.js:19` |
| `RECAP_CHANGED_DEBOUNCE_MS` | `500` | `src/settings-window.js:20` |
| `PORTRAIT_MAX_WIDTH_RATIO` | `0.6` | `src/size-utils.js:7` |
| `DEFAULT_TIMEOUT_MS` | `10000` | `src/slack-notify-client.js:32` |
| `DEFAULT_RETRY_BASE_MS` | `1000` | `src/slack-notify-client.js:35` |
| `DEFAULT_MAX_RETRY_DELAY_MS` | `30000` | `src/slack-notify-client.js:36` |
| `PERSIST_DEBOUNCE_MS` | `2000` | `src/state-account-quota.js:52` |
| `MAX_RESET_AHEAD_MS` | `45 * 24 * 60 * 60 * 1000` | `src/state-account-quota.js:74` |
| `EXPIRED_BUCKET_DROP_AFTER_MS` | `48 * 60 * 60 * 1000` | `src/state-account-quota.js:80` |
| `PROVIDER_RETENTION_MS` | `14 * 24 * 60 * 60 * 1000` | `src/state-account-quota.js:85` |
| `SEEN_QUANTUM_MS` | `60 * 1000` | `src/state-account-quota.js:91` |
| `RECENT_EVENT_LIMIT` | `8` | `src/state-session-events.js:6` |
| `HUD_INTERRUPT_GRACE_MS` | `2200` | `src/state-session-snapshot.js:396` |
| `SHORT_SUBMIT_MAX_MS` | `30000` | `src/state-session-snapshot.js:397` |
| `SESSION_STALE_MS` | `600000` | `src/state-stale-cleanup.js:9` |
| `WORKING_STALE_MS` | `300000` | `src/state-stale-cleanup.js:11` |
| `DETACHED_IDLE_STALE_MS` | `30000` | `src/state-stale-cleanup.js:12` |
| `CODEX_LOCAL_WORKING_STALE_FLOOR_MS` | `20 * 60 * 1000` | `src/state-stale-cleanup.js:13` |
| `OPENCODE_LOCAL_WORKING_STALE_FLOOR_MS` | `20 * 60 * 1000` | `src/state-stale-cleanup.js:14` |
| `CODEX_COMPACTION_HOLD_MS` | `10 * 60 * 1000` | `src/state.js:152` |
| `CODEX_PROCESS_RECOVERY_TTL_MS` | `10 * 60 * 1000` | `src/state.js:248` |
| `CODEX_PROCESS_RECOVERY_LIMIT` | `200` | `src/state.js:249` |
| `CODEX_LIVE_PROCESS_FRESH_MS` | `30000` | `src/state.js:250` |
| `CODEX_EXIT_PROBE_DELAYS_MS` | `[1000, 3000, 8000, 15000]` | `src/state.js:389` |
| `CLAUDE_ELICITATION_COMPLETION_PROBE_DELAY_MS` | `2000` | `src/state.js:407` |
| `CLAUDE_ELICITATION_COMPLETION_PROBE_INTERVAL_MS` | `3000` | `src/state.js:408` |
| `CLAUDE_ELICITATION_COMPLETION_PROBE_MAX_MS` | `5 * 60 * 1000` | `src/state.js:409` |
| `STARTUP_RECOVERY_MAX_MS` | `300000` | `src/state.js:416` |
| `WAKE_POLL_START_DELAY_MS` | `500` | `src/state.js:491` |
| `WAKE_POLL_MS` | `200` | `src/state.js:495` |
| `KIMI_PULSE_MIN_GAP_MS` | `3000` | `src/state.js:531` |
| `QWEN_SELF_SUBMIT_WINDOW_DEFAULT_MS` | `2000` | `src/state.js:797` |
| `QWEN_SELF_SUBMIT_WINDOW_MAX_MS` | `10000` | `src/state.js:798` |
| `RETRY_DELAYS_MS` | `Object.freeze([0, 250, 1000, 2500])` | `src/system-wake-recovery.js:2` |
| `WAKE_DEDUPE_MS` | `500` | `src/system-wake-recovery.js:4` |
| `WAKE_TIMEOUT_MS` | `7500` | `src/system-wake-recovery.js:5` |
| `DEFAULT_STATUS_SESSION_LIMIT` | `5` | `src/telegram-approval-runtime-status.js:9` |
| `DEFAULT_MAPPING_TTL_MS` | `24 * 60 * 60 * 1000` | `src/telegram-direct-send.js:13` |
| `WINDOWS_PASTE_RESTORE_DELAY_MS` | `800` | `src/telegram-direct-send.js:18` |
| `WINDOWS_PASTE_READY_DELAY_MS` | `250` | `src/telegram-direct-send.js:19` |
| `WINDOWS_EDITOR_PASTE_READY_DELAY_MS` | `1200` | `src/telegram-direct-send.js:20` |
| `WINDOWS_PASTE_TIMEOUT_MS` | `1500` | `src/telegram-direct-send.js:21` |
| `DEFAULT_RESOLVE_TIMEOUT_MS` | `2000` | `src/telegram-fetch-transport.js:25` |
| `DEFAULT_APPROVAL_TIMEOUT_MS` | `90000` | `src/telegram-native-runner.js:56` |
| `DEFAULT_ELICITATION_TIMEOUT_MS` | `300000` | `src/telegram-native-runner.js:60` |
| `DEFAULT_NOTIFY_TIMEOUT_MS` | `10000` | `src/telegram-native-runner.js:65` |
| `DEFAULT_COMMAND_IDENTITY_TIMEOUT_MS` | `5000` | `src/telegram-native-runner.js:66` |
| `MAX_NOTIFY_RETRY_DELAY_MS` | `30000` | `src/telegram-native-runner.js:69` |
| `DEFAULT_POLL_RETRY_INITIAL_MS` | `1000` | `src/telegram-native-runner.js:70` |
| `DEFAULT_POLL_RETRY_MAX_MS` | `30000` | `src/telegram-native-runner.js:71` |
| `DEFAULT_SESSION_AUTOMATION_EDIT_TIMEOUT_MS` | `10000` | `src/telegram-native-runner.js:72` |
| `IDLE_EASTER_EGG_MAX_DURATION_MS` | `60000` | `src/theme-schema.js:79` |
| `IDLE_EASTER_EGG_MAX_COOLDOWN_MS` | `24 * 60 * 60 * 1000` | `src/theme-schema.js:80` |
| `SPIN_THRESHOLD` | `Math.PI * 4` | `src/tick.js:40` |
| `SPIN_IDLE_RESET_MS` | `500` | `src/tick.js:42` |
| `DIZZY_COOLDOWN_MS` | `12000` | `src/tick.js:44` |
| `FAST_TICK_MS` | `50` | `src/tick.js:45` |
| `BOOST_TICK_MS` | `100` | `src/tick.js:47` |
| `IDLE_TICK_MS` | `250` | `src/tick.js:48` |
| `LOW_POWER_IDLE_TICK_MS` | `1000` | `src/tick.js:50` |
| `LOW_POWER_MINI_IDLE_TICK_MS` | `2000` | `src/tick.js:51` |
| `REACTION_TICK_MS` | `500` | `src/tick.js:52` |
| `BACKGROUND_TICK_MS` | `750` | `src/tick.js:53` |
| `RECENT_MOUSE_MS` | `2000` | `src/tick.js:54` |
| `TOPMOST_WATCHDOG_MS` | `5_000` | `src/topmost-runtime.js:12` |
| `FOCUSABLE_POLL_MS` | `1_000` | `src/topmost-runtime.js:18` |
| `HWND_RECOVERY_DELAY_MS` | `1000` | `src/topmost-runtime.js:32` |
| `IME_EDIT_PET_FADE_MS` | `160` | `src/topmost-runtime.js:39` |
| `DEFAULT_BALLOON_TTL_MS` | `30_000` | `src/tray-balloon-owner.js:2` |
| `TRAY_PIXEL_SIZE` | `32` | `src/tray-flash-icon.js:11` |
| `DEFAULT_WIDTH` | `720` | `src/tutorial.js:11` |
| `DEFAULT_HEIGHT` | `700` | `src/tutorial.js:13` |
| `MIN_WIDTH` | `560` | `src/tutorial.js:14` |
| `MIN_HEIGHT` | `600` | `src/tutorial.js:15` |
| `EDGE_MARGIN` | `8` | `src/update-bubble.js:13` |
| `MAX_WORK_AREA_WIDTH_RATIO` | `0.9` | `src/update-bubble.js:15` |
| `MAC_FLOATING_TOPMOST_DELAY_MS` | `120` | `src/update-bubble.js:16` |
| `DEPENDENCY_INSTALL_TIMEOUT_MS` | `10 * 60 * 1000` | `src/updater.js:12` |
| `DOWNLOAD_PROGRESS_MIN_INTERVAL_MS` | `900` | `src/updater.js:17` |
| `FIRST_DELAY_MIN_MS` | `2 * 60 * 1000` | `src/updater.js:1430` |
| `FIRST_DELAY_MAX_MS` | `5 * 60 * 1000` | `src/updater.js:1431` |
| `RECURRING_BASE_MS` | `12 * 60 * 60 * 1000` | `src/updater.js:1432` |
| `RECURRING_JITTER_MS` | `30 * 60 * 1000` | `src/updater.js:1433` |
| `EDGE_PIN_TOP_RATIO` | `0.6` | `src/visible-margins.js:87` |
| `EDGE_PIN_BOTTOM_RATIO` | `0.25` | `src/visible-margins.js:88` |
| `OFF_RUBBER_BAND_TOP_CAP_RATIO` | `0.5` | `src/visible-margins.js:90` |
| `INITIAL_OBJECT_NAME_BUFFER_BYTES` | `512` | `src/win-auto-start-desktop-guard.js:12` |
| `MAX_OBJECT_NAME_BUFFER_BYTES` | `65536` | `src/win-auto-start-desktop-guard.js:13` |
| `FULLSCREEN_TOLERANCE_PX` | `2` | `src/win-fullscreen-detect.js:26` |
| `DEFAULT_TIMEOUT_MS` | `3000` | `src/windows-console-input.js:7` |
| `DEFAULT_TERMINATION_GRACE_MS` | `500` | `src/windows-console-input.js:8` |
| `DEFAULT_FORCE_KILL_GRACE_MS` | `1000` | `src/windows-console-input.js:9` |
| `DEFAULT_SAMPLE_LIMIT` | `200` | `src/windows-process-chain-shadow-log.js:4` |
| `DEFAULT_MAX_BYTES` | `1024 * 1024` | `src/windows-process-chain-shadow-log.js:6` |
| `TITLE_POLL_MS` | `2000` | `src/workbuddy-session-title.js:11` |
| `MAX_DB_TITLE_BYTES` | `4096` | `src/workbuddy-session-title.js:14` |
| `DEFAULT_TIMEOUT_MS` | `15000` | `src/wsl-utils.js:19` |

## Variáveis de ambiente (73)

| Variável | Usada em |
|---|---|
| `APPDATA` | `src/launch-claude.js` |
| `APPIMAGE` | `hooks/auto-start.js` `src/main.js` |
| `CLAWD_ANTIGRAVITY_HOOK_DEBUG` | `hooks/antigravity-hook.js` |
| `CLAWD_ANTIGRAVITY_HOOK_DEBUG_FILE` | `hooks/antigravity-hook.js` |
| `CLAWD_ANTIGRAVITY_HOOK_DEBUG_STDERR` | `hooks/antigravity-hook.js` |
| `CLAWD_ANTIGRAVITY_PERMISSION_TIMEOUT_MS` | `hooks/antigravity-hook.js` |
| `CLAWD_CODEX_DEBUG_LOG` | `hooks/codex-debug-hook.js` |
| `CLAWD_CODEX_PERMISSION_TIMEOUT_MS` | `hooks/codex-hook.js` |
| `CLAWD_COMPLETION_DEBOUNCE_MS` | `hooks/claude-stop-disposition.js` |
| `CLAWD_DEBUG` | `agents/gemini-log-monitor.js` |
| `CLAWD_DEBUG_GEMINI` | `agents/gemini-log-monitor.js` |
| `CLAWD_DISABLE_EDGE_VIRTUALIZATION` | `src/pet-window-runtime.js` |
| `CLAWD_DISABLE_SANDBOX` | `hooks/shared-process.js` |
| `CLAWD_DISCORD_GIF_BASE_URL` | `src/main.js` |
| `CLAWD_ENABLE_EXPERIMENTAL_REMOTE_ISOLATION` | `src/main.js` |
| `CLAWD_HOOK_PATH` | `hooks/json-utils.js` |
| `CLAWD_HOST_PREFIX_PATH` | `hooks/server-config.js` |
| `CLAWD_KIMI_DISABLE_PRETOOL_PERMISSION` | `hooks/kimi-hook.js` |
| `CLAWD_KIMI_HOOK_DEBUG` | `hooks/kimi-hook.js` |
| `CLAWD_KIMI_HOOK_DEBUG_MAX_BYTES` | `hooks/kimi-hook.js` |
| `CLAWD_KIMI_HOOK_DEBUG_PATH` | `hooks/kimi-hook.js` |
| `CLAWD_KIMI_PERMISSION_IMMEDIATE` | `hooks/kimi-hook.js` |
| `CLAWD_KIMI_PERMISSION_MAX_MS` | `src/state.js` |
| `CLAWD_KIMI_PERMISSION_MODE` | `hooks/kimi-hook.js` `hooks/kimi-install.js` |
| `CLAWD_KIMI_PERMISSION_SUSPECT` | `hooks/kimi-hook.js` |
| `CLAWD_KIMI_PERMISSION_SUSPECT_MS` | `src/state.js` |
| `CLAWD_KIMI_PERMISSION_TOOLS` | `hooks/kimi-hook.js` |
| `CLAWD_LOCAL_STATUSLINE_CHAIN_ACTIVE` | `hooks/claude-statusline.js` |
| `CLAWD_MOBILE_ROTATION_MS` | `src/main.js` |
| `CLAWD_NODE_BIN` | `hooks/json-utils.js` `src/server.js` |
| `CLAWD_OZONE_PLATFORM` | `src/linux-ozone.js` |
| `CLAWD_OZONE_RELAUNCHED` | `src/linux-ozone.js` `src/main.js` |
| `CLAWD_QWENWORK_HOOK_DEBUG` | `hooks/qwenwork-hook.js` |
| `CLAWD_QWENWORK_HOOK_DEBUG_MAX_BYTES` | `hooks/qwenwork-hook.js` |
| `CLAWD_QWENWORK_HOOK_DEBUG_PATH` | `hooks/qwenwork-hook.js` |
| `CLAWD_QWENWORK_HOOK_DEBUG_RAW` | `hooks/qwenwork-hook.js` |
| `CLAWD_QWEN_HOOK_DEBUG` | `hooks/qwen-code-hook.js` |
| `CLAWD_QWEN_HOOK_DEBUG_MAX_BYTES` | `hooks/qwen-code-hook.js` |
| `CLAWD_QWEN_HOOK_DEBUG_PATH` | `hooks/qwen-code-hook.js` |
| `CLAWD_QWEN_SELF_SUBMIT_FILTER` | `src/state.js` |
| `CLAWD_QWEN_SELF_SUBMIT_WINDOW_MS` | `src/state.js` |
| `CLAWD_REGISTER_PROTOCOL_DEV` | `src/codex-pet-main.js` |
| `CLAWD_REMOTE` | `hooks/antigravity-hook.js` `hooks/antigravity-statusline.js` `hooks/claude-statusline.js` `hooks/codebuddy-hook.js` `hooks/codewhale-hook.js` `hooks/codex-hook.js` `hooks/cursor-hook.js` `hooks/gemini-hook.js` `hooks/kimi-hook.js` `hooks/kiro-hook.js` `hooks/kirocrew-hook.js` `hooks/minimax-hook.js` `hooks/qoder-hook.js` `hooks/qoderwork-hook.js` `hooks/qwen-code-hook.js` `hooks/qwenwork-hook.js` `hooks/reasonix-hook.js` `hooks/server-config.js` `hooks/session-history.js` `hooks/session-recovery-lease.js` `hooks/traecode-hook.js` `hooks/workbuddy-hook.js` `hooks/zcode-hook.js` `src/remote-ssh-win-ops.js` |
| `CLAWD_REMOTE_IDENTITY_PATH` | `hooks/server-config.js` `src/remote-ssh-win-ops.js` |
| `CLAWD_REMOTE_LAST_LOG_PATH` | `hooks/server-config.js` |
| `CLAWD_SSH_REMOTE` | `hooks/copilot-install.js` `hooks/install.js` `hooks/server-config.js` `hooks/shared-process.js` `src/remote-ssh-win-ops.js` |
| `CLAWD_SSH_SECURE_MARKER_PATH` | `hooks/server-config.js` |
| `CLAWD_STATUSLINE_SIDECAR_PATH` | `hooks/claude-statusline.js` |
| `CLAWD_TG_PROXY` | `src/telegram-fetch-transport.js` |
| `CLAWD_WINDOW_DEBUG` | `src/pet-window-runtime.js` |
| `CLAWD_WSL_DISTRO` | `hooks/codex-hook.js` `hooks/install.js` `hooks/json-utils.js` |
| `CLAWD_ZCODE_HOOK_DEBUG` | `hooks/zcode-hook.js` |
| `CLAWD_ZCODE_HOOK_DEBUG_MAX_BYTES` | `hooks/zcode-hook.js` |
| `CLAWD_ZCODE_HOOK_DEBUG_PATH` | `hooks/zcode-hook.js` |
| `CODEX_HOME` | `hooks/codex-session-index.js` `src/codex-approval-routing.js` |
| `HERDR_ENV` | `hooks/shared-process.js` |
| `HOME` | `src/focus.js` `src/remote-ssh-deploy.js` |
| `KIMI_CODE_HOME` | `hooks/kimi-install.js` |
| `KIROCREW_HOME` | `hooks/kirocrew-install.js` |
| `KIROCREW_HOOK_EVENT` | `hooks/kirocrew-hook.js` |
| `LOCALAPPDATA` | `src/focus.js` `src/launch-claude.js` |
| `PATH` | `hooks/install.js` `src/remote-ssh-deploy.js` |
| `PATHEXT` | `hooks/install.js` |
| `READABLE_STREAM` | `hooks/remote-ssh-stdio-bridge.js` |
| `SHELL` | `hooks/dsh-install.js` `hooks/server-config.js` |
| `TEMP` | `src/discord-presence-rpc.js` |
| `TERMINAL` | `src/remote-ssh-ipc.js` |
| `TMP` | `src/discord-presence-rpc.js` |
| `TMPDIR` | `src/discord-presence-rpc.js` |
| `TMUX` | `hooks/opencode-family-plugin/core.mjs` `hooks/shared-process.js` |
| `TMUX_PANE` | `hooks/opencode-family-plugin/core.mjs` `hooks/shared-process.js` |
| `WSL_DISTRO_NAME` | `hooks/install.js` `hooks/json-utils.js` |
| `XDG_RUNTIME_DIR` | `src/discord-presence-rpc.js` |

## URLs (51)

| URL | Usada em |
|---|---|
| `http://schemas.microsoft.com/windows/2004/02/mit/task` | `src/remote-ssh-win-ops.js` |
| `http://www.w3.org/1999/xlink` | `src/quota-ring-renderer.js` |
| `http://www.w3.org/2000/svg` | `src/codex-pet-adapter.js` `src/mobile-pair-qr.js` `src/quota-ring-renderer.js` `src/renderer.js` `src/settings-icons.js` `src/settings-ui-core.js` |
| `https://api.deepseek.com/user/balance` | `src/deepseek-balance-client.js` |
| `https://api.kimi.com/coding/v1/usages` | `src/kimi-quota-client.js` |
| `https://api.telegram.org` | `src/telegram-fetch-transport.js` |
| `https://api.telegram.org/` | `src/telegram-fetch-transport.js` |
| `https://approval.corp.example/permission` | `hooks/server-config.js` |
| `https://approval.example.test/permission` | `src/settings-i18n.js` |
| `https://apt.clawdondesk.com/` | `src/updater.js` |
| `https://code.claude.com/docs/en/statusline` | `hooks/claude-rate-limits.js` `hooks/claude-statusline.js` |
| `https://devblogs.microsoft.com/oldnewthing/20080606-00/?p=22043` | `src/remote-process-metadata.js` |
| `https://discord.com/developers/applications` | `src/settings-i18n.js` |
| `https://docs.github.com/en/copilot/reference/hooks-configuration` | `hooks/copilot-hook.js` |
| `https://docs.trae.cn/ide/automate-actions-with-hooks` | `agents/traecode.js` |
| `https://github.com/` | `src/official-theme-catalog.js` `src/settings-tab-about.js` |
| `https://github.com/chrisdickinson/varint` | `hooks/remote-ssh-stdio-bridge.js` |
| `https://github.com/joyent/node` | `hooks/remote-ssh-stdio-bridge.js` |
| `https://github.com/maxogden/multiplex` | `hooks/remote-ssh-stdio-bridge.js` |
| `https://github.com/rullerzhou-afk` | `src/settings-ipc.js` |
| `https://github.com/rullerzhou-afk/clawd-on-desk` | `src/settings-ipc.js` |
| `https://github.com/rullerzhou-afk/clawd-on-desk/blob/main/docs/guides/telegram-approval.md` | `src/settings-tab-telegram-approval.js` |
| `https://github.com/rullerzhou-afk/clawd-on-desk/releases/latest` | `src/updater.js` |
| `https://github.com/weby-homelab/antigravity-cli-statusline` | `hooks/antigravity-context-usage.js` |
| `https://hooks.slack.com/` | `src/settings-i18n.js` `src/slack-notify-settings.js` |
| `https://hooks.slack.com/.` | `src/settings-i18n.js` |
| `https://hooks.slack.com/...` | `src/slack-notify-settings.js` |
| `https://hooks.slack.com/services/…` | `src/settings-i18n.js` |
| `https://kiro.dev/docs/cli/custom-agents/configuration-reference/` | `hooks/kiro-install.js` |
| `https://kiro.dev/docs/cli/hooks/` | `agents/kiro-cli.js` `hooks/kiro-install.js` |
| `https://mimo.xiaomi.com/mimocode/config.json` | `agents/opencode-family.js` |
| `https://open.feishu.cn/*` | `src/settings-tab-telegram-approval.js` |
| `https://open.feishu.cn/api-explorer?project=contact&resource=user&apiName=batch_get_id&version=v3` | `src/settings-tab-telegram-approval.js` |
| `https://open.feishu.cn/app` | `src/settings-tab-telegram-approval.js` |
| `https://open.larksuite.com/*` | `src/settings-tab-telegram-approval.js` |
| `https://open.larksuite.com/api-explorer?project=contact&resource=user&apiName=batch_get_id&version=v3` | `src/settings-tab-telegram-approval.js` |
| `https://open.larksuite.com/app` | `src/settings-tab-telegram-approval.js` |
| `https://opencode.ai/config.json` | `agents/opencode-family.js` |
| `https://platform.claude.com/docs/en/build-with-claude/context-windows` | `hooks/context-usage.js` |
| `https://platform.deepseek.com/api_keys` | `src/settings-tab-agents.js` |
| `https://qwenwork.cn/download` | `agents/qwenwork.js` `src/wsl-deploy.js` |
| `https://raw.githubusercontent.com/rullerzhou-afk/clawd-on-desk/main/assets/discord-presence` | `src/discord-presence-rpc.js` |
| `https://raw.githubusercontent.com/rullerzhou-afk/clawd-on-desk/main/assets/icon.png` | `src/discord-presence-rpc.js` |
| `https://raw.githubusercontent.com/rullerzhou-afk/clawd-themes/main/catalog-v1.json` | `src/official-theme-catalog.js` |
| `https://slack.com/api/chat.postMessage` | `src/slack-notify-client.js` |
| `https://t.me/*,` | `src/settings-tab-telegram-approval.js` |
| `https://t.me/botfather` | `src/settings-i18n.js` |
| `https://t.me/userinfobot` | `src/settings-i18n.js` |
| `https://www.codebuddy.ai/docs/zh/cli/hooks` | `agents/codebuddy.js` |
| `https://www.codebuddy.cn/docs/workbuddy/Overview` | `agents/workbuddy.js` |
| `https://www.kimi.com/code/console` | `src/settings-tab-agents.js` |
