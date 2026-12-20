# Agentes suportados

> Gerado por `tools/extract-catalog.cjs` a partir do clawd-on-desk 1.7.0 (commit `e911c8b0c147fa92ca093ed2f65662915cd2d77a`). Não edite à mão.

Total: **29**. Definições completas: `reference/agents/registry.json`.

| Agente | ID | Origem | Capacidades | Eventos | Padrões | Arquivos em hooks/ |
|---|---|---|---|---|---|---|
| Claude Code | `claude-code` | hook | httpHook, permissionApproval, mobilePermissionObservation, notificationHook, sessionEnd, subagent | 16 | instalado=true, balões=true | `hooks/auto-start.js` `hooks/claude-config-dirs.js` `hooks/claude-rate-limits.js` `hooks/claude-session-id.js` `hooks/claude-statusline-local-chain.js` `hooks/claude-statusline.js` `hooks/claude-stop-disposition.js` `hooks/claude-tool-batch.js` `hooks/clawd-hook.js` `hooks/install.js` `hooks/uninstall.js` |
| DeepSeek Harness (experimental) | `deepseek-harness` | plugin-event | httpHook, permissionApproval, interactiveBubble, sessionEnd | 8 | instalado=false, balões=true | `hooks/dsh-clawd-bridge/cordis.patch.yml` `hooks/dsh-clawd-bridge/lib/clawd-client.js` `hooks/dsh-clawd-bridge/lib/client.js` `hooks/dsh-clawd-bridge/lib/index.js` `hooks/dsh-clawd-bridge/package.json` `hooks/dsh-install.js` `hooks/dsh-notices.js` `hooks/dsh-remote-task.js` |
| Codex CLI | `codex` | hook+log-poll | permissionApproval, mobilePermissionObservation, interactiveBubble, sessionEnd, subagent | 10 | instalado=true, balões=true | `hooks/codex-assistant-output.js` `hooks/codex-debug-hook.js` `hooks/codex-debug-install.js` `hooks/codex-hook.js` `hooks/codex-install-utils.js` `hooks/codex-install.js` `hooks/codex-internal-worker.js` `hooks/codex-log-event.js` `hooks/codex-originator.js` `hooks/codex-plan-progress.js` `hooks/codex-rate-limits.js` `hooks/codex-remote-monitor.js` `hooks/codex-session-index.js` `hooks/codex-subagent-fields.js` `hooks/codex-user-input.js` |
| Copilot CLI | `copilot-cli` | hook | permissionApproval, interactiveBubble, notificationHook, terminalWaitReminder, sessionEnd, subagent | 12 | instalado=false, balões=true | `hooks/copilot-hook.js` `hooks/copilot-install.js` |
| Gemini CLI | `gemini-cli` | hook | notificationHook, sessionEnd | 8 | instalado=false, balões=true | `hooks/gemini-hook.js` `hooks/gemini-install.js` |
| Antigravity CLI | `antigravity-cli` | hook | sessionEnd, subagent | 4 | instalado=false, balões=false | `hooks/antigravity-context-usage.js` `hooks/antigravity-hook.js` `hooks/antigravity-install.js` `hooks/antigravity-statusline.js` `hooks/antigravity-stdout.js` |
| Cursor Agent | `cursor-agent` | hook | sessionEnd, subagent | 11 | instalado=false, balões=true | `hooks/cursor-hook.js` `hooks/cursor-install.js` `hooks/cursor-session-title.js` |
| CodeBuddy | `codebuddy` | hook | httpHook, customPermissionUrl, permissionApproval, mobilePermissionObservation, notificationHook, sessionEnd | 9 | instalado=false, balões=true | `hooks/codebuddy-hook.js` `hooks/codebuddy-install.js` |
| Kiro CLI | `kiro-cli` | hook |  | 5 | instalado=false, balões=true | `hooks/kiro-desktop-hook.js` `hooks/kiro-desktop-install.js` `hooks/kiro-hook.js` `hooks/kiro-install.js` |
| KiroCrew | `kirocrew` | hook |  | 4 | instalado=false, balões=false | `hooks/kirocrew-command.js` `hooks/kirocrew-hook-payload.js` `hooks/kirocrew-hook-session.js` `hooks/kirocrew-hook.js` `hooks/kirocrew-install.js` `hooks/kirocrew-store.js` |
| Kiro IDE | `kiro-desktop` | hook | approvalReminder | 5 | instalado=false, balões=true | `hooks/kiro-desktop-hook.js` `hooks/kiro-desktop-install.js` |
| Kimi Code | `kimi-cli` | hook | httpHook, permissionApproval, notificationHook, sessionEnd, subagent | 16 | instalado=false, balões=true | `hooks/kimi-hook.js` `hooks/kimi-install.js` `hooks/kimi-process-names.js` |
| Qwen Code | `qwen-code` | hook | permissionApproval, mobilePermissionObservation, notificationHook, interactiveBubble, sessionEnd | 7 | instalado=false, balões=true | `hooks/qwen-code-hook.js` `hooks/qwen-code-install.js` |
| ZCode | `zcode` | hook | permissionApproval, interactiveBubble | 7 | instalado=false, balões=true | `hooks/zcode-hook.js` `hooks/zcode-install.js` |
| CodeWhale | `codewhale` | hook | notificationHook, sessionEnd | 10 | instalado=false, balões=false | `hooks/codewhale-hook.js` `hooks/codewhale-install.js` |
| OpenCode | `opencode` | plugin-event | permissionApproval, sessionEnd | 10 | instalado=false, balões=true | `hooks/opencode-family-entry-ownership.js` `hooks/opencode-family-install.js` `hooks/opencode-family-jsonc.js` `hooks/opencode-family-managed-generation.js` `hooks/opencode-family-plugin/core.mjs` `hooks/opencode-family-plugin/session-ids.mjs` `hooks/opencode-family-v2-registration.js` `hooks/opencode-host-detect.js` `hooks/opencode-install.js` `hooks/opencode-plugin-v2/index.mjs` `hooks/opencode-plugin/index.mjs` `hooks/opencode-plugin/package.json` |
| MiMo Code | `mimocode` | plugin-event | permissionApproval, sessionEnd | 10 | instalado=false, balões=true | `hooks/mimocode-install.js` `hooks/mimocode-plugin/index.mjs` `hooks/mimocode-plugin/package.json` `hooks/opencode-family-entry-ownership.js` `hooks/opencode-family-install.js` `hooks/opencode-family-jsonc.js` `hooks/opencode-family-managed-generation.js` `hooks/opencode-family-plugin/core.mjs` `hooks/opencode-family-plugin/session-ids.mjs` `hooks/opencode-family-v2-registration.js` |
| Pi | `pi` | extension | sessionEnd | 9 | instalado=false, balões=false | `hooks/pi-extension-core.js` `hooks/pi-extension.ts` `hooks/pi-install.js` |
| OMP | `omp` | extension | sessionEnd | 9 | instalado=false, balões=false | `hooks/omp-extension-core.js` `hooks/omp-extension.ts` `hooks/omp-install.js` |
| OpenClaw | `openclaw` | plugin-event | sessionEnd | 10 | instalado=false, balões=false | `hooks/openclaw-install.js` `hooks/openclaw-plugin/index.js` `hooks/openclaw-plugin/openclaw.plugin.json` `hooks/openclaw-plugin/package.json` |
| Hermes Agent | `hermes` | plugin-event | permissionApproval, mobilePermissionObservation, interactiveBubble, sessionEnd | 8 | instalado=false, balões=true | `hooks/hermes-install.js` `hooks/hermes-plugin/__init__.py` `hooks/hermes-plugin/plugin.yaml` |
| Qoder | `qoder` | hook | notificationHook, sessionEnd | 10 | instalado=false, balões=false | `hooks/qoder-hook.js` `hooks/qoder-install.js` |
| Reasonix | `reasonix` | hook | notificationHook, sessionEnd, subagent | 9 | instalado=false, balões=false | `hooks/reasonix-hook.js` `hooks/reasonix-install.js` |
| QoderWork | `qoderwork` | hook | notificationHook, sessionEnd | 10 | instalado=false, balões=false | `hooks/qoderwork-hook.js` `hooks/qoderwork-install.js` |
| QwenWork | `qwenwork` | hook | notificationHook, sessionEnd | 10 | instalado=false, balões=false | `hooks/qwenwork-hook.js` `hooks/qwenwork-install.js` |
| WorkBuddy | `workbuddy` | hook | notificationHook, sessionEnd | 8 | instalado=false, balões=false | `hooks/workbuddy-hook.js` `hooks/workbuddy-install.js` |
| TraeCode | `traecode` | hook | notificationHook | 6 | instalado=false, balões=false | `hooks/traecode-hook.js` `hooks/traecode-install.js` |
| Grok Build | `grok-build` | hook | notificationHook, sessionEnd | 13 | instalado=false, balões=false | `hooks/grok-hook.js` `hooks/grok-install.js` |
| MiniMax Code | `minimax` | hook | sessionEnd | 10 | instalado=false, balões=false | `hooks/minimax-hook.js` `hooks/minimax-install.js` |

## Evento → estado

### Claude Code

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `SessionEnd` | sleeping |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `PostToolBatch` | thinking |
| `PostToolUseFailure` | error |
| `Stop` | attention |
| `StopFailure` | error |
| `SubagentStart` | juggling |
| `SubagentStop` | working |
| `PreCompact` | sweeping |
| `PostCompact` | attention |
| `Notification` | notification |
| `Elicitation` | notification |
| `WorktreeCreate` | carrying |

### DeepSeek Harness (experimental)

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `PostToolUseFailure` | error |
| `Stop` | attention |
| `StopFailure` | error |
| `SessionEnd` | sleeping |

### Codex CLI

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PermissionRequest` | notification |
| `PostToolUse` | working |
| `PreCompact` | sweeping |
| `PostCompact` | sweeping |
| `Interrupt` | idle |
| `Stop` | codex-turn-end |
| `SessionEnd` | sleeping |

Log:

| Evento | Estado |
|---|---|
| `session_meta` | "idle" |
| `event_msg:task_started` | "thinking" |
| `event_msg:user_message` | "thinking" |
| `event_msg:agent_message` | null |
| `event_msg:guardian_assessment` | "working" |
| `event_msg:exec_command_end` | "working" |
| `event_msg:patch_apply_end` | "working" |
| `event_msg:custom_tool_call_output` | "working" |
| `response_item:function_call` | "working" |
| `response_item:custom_tool_call` | "working" |
| `response_item:web_search_call` | "working" |
| `event_msg:task_complete` | "codex-turn-end" |
| `event_msg:context_compacted` | "sweeping" |
| `event_msg:turn_aborted` | "idle" |

### Copilot CLI

| Evento | Estado |
|---|---|
| `sessionStart` | idle |
| `sessionEnd` | sleeping |
| `userPromptSubmitted` | thinking |
| `preToolUse` | working |
| `postToolUse` | working |
| `postToolUseFailure` | working |
| `errorOccurred` | error |
| `agentStop` | attention |
| `subagentStart` | juggling |
| `subagentStop` | working |
| `preCompact` | sweeping |
| `notification` | notification |

### Gemini CLI

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `SessionEnd` | sleeping |
| `BeforeAgent` | thinking |
| `BeforeTool` | working |
| `AfterTool` | working |
| `AfterAgent` | idle |
| `Notification` | notification |
| `PreCompress` | idle |

### Antigravity CLI

| Evento | Estado |
|---|---|
| `PreInvocation` | thinking |
| `PostToolUse` | working |
| `PostInvocation` | idle |
| `Stop` | attention |

### Cursor Agent

| Evento | Estado |
|---|---|
| `sessionStart` | idle |
| `sessionEnd` | sleeping |
| `beforeSubmitPrompt` | thinking |
| `preToolUse` | working |
| `postToolUse` | working |
| `postToolUseFailure` | working |
| `stop` | attention |
| `subagentStart` | juggling |
| `subagentStop` | working |
| `preCompact` | sweeping |
| `afterAgentThought` | thinking |

### CodeBuddy

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `SessionEnd` | sleeping |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `Stop` | attention |
| `PermissionRequest` | notification |
| `Notification` | notification |
| `PreCompact` | sweeping |

### Kiro CLI

| Evento | Estado |
|---|---|
| `agentSpawn` | idle |
| `userPromptSubmit` | thinking |
| `preToolUse` | working |
| `postToolUse` | working |
| `stop` | attention |

### KiroCrew

| Evento | Estado |
|---|---|
| `AgentSpawn` | idle |
| `UserPromptSubmit` | thinking |
| `PostToolUse` | working |
| `Stop` | attention |

### Kiro IDE

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `Stop` | attention |

### Kimi Code

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `SessionEnd` | sleeping |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `PostToolUseFailure` | error |
| `Stop` | attention |
| `StopFailure` | error |
| `SubagentStart` | juggling |
| `SubagentStop` | working |
| `PreCompact` | sweeping |
| `PostCompact` | attention |
| `Notification` | notification |
| `PermissionRequest` | notification |
| `PermissionResult` | working |
| `Interrupt` | idle |

### Qwen Code

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `SessionEnd` | sleeping |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `Stop` | attention |
| `PermissionRequest` | notification |

### ZCode

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `PostToolUseFailure` | error |
| `Stop` | attention |
| `PermissionRequest` | notification |

### CodeWhale

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `SessionEnd` | sleeping |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `PostToolUseFailure` | error |
| `Notification` | attention |
| `StopFailure` | error |
| `PreCompact` | sweeping |
| `PostCompact` | attention |

### OpenCode

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `SessionEnd` | sleeping |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `PostToolUseFailure` | error |
| `Stop` | attention |
| `StopFailure` | error |
| `PreCompact` | sweeping |
| `PostCompact` | attention |

### MiMo Code

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `SessionEnd` | sleeping |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `PostToolUseFailure` | error |
| `Stop` | attention |
| `StopFailure` | error |
| `PreCompact` | sweeping |
| `PostCompact` | attention |

### Pi

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `PostToolUseFailure` | error |
| `Stop` | attention |
| `PreCompact` | sweeping |
| `PostCompact` | attention |
| `SessionEnd` | sleeping |

### OMP

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `PostToolUseFailure` | error |
| `Stop` | attention |
| `PreCompact` | sweeping |
| `PostCompact` | attention |
| `SessionEnd` | sleeping |

### OpenClaw

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `PostToolUseFailure` | error |
| `Stop` | attention |
| `StopFailure` | error |
| `PreCompact` | sweeping |
| `PostCompact` | attention |
| `SessionEnd` | sleeping |

### Hermes Agent

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `PostToolUseFailure` | error |
| `Stop` | attention |
| `StopFailure` | error |
| `SessionEnd` | sleeping |

### Qoder

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `PostToolUseFailure` | working |
| `Stop` | attention |
| `Notification` | notification |
| `PermissionRequest` | notification |
| `PermissionDenied` | notification |
| `SessionEnd` | sleeping |

### Reasonix

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `SessionEnd` | sleeping |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `Stop` | attention |
| `SubagentStop` | working |
| `Notification` | notification |
| `PreCompact` | sweeping |

### QoderWork

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `PostToolUseFailure` | error |
| `Stop` | attention |
| `Notification` | notification |
| `PermissionRequest` | working |
| `PermissionDenied` | working |
| `SessionEnd` | sleeping |

### QwenWork

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `PostToolUseFailure` | error |
| `Stop` | attention |
| `Notification` | notification |
| `PermissionRequest` | working |
| `PermissionDenied` | working |
| `SessionEnd` | sleeping |

### WorkBuddy

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `SessionEnd` | sleeping |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `Stop` | attention |
| `Notification` | notification |
| `PreCompact` | sweeping |

### TraeCode

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `Stop` | attention |
| `Notification` | notification |

### Grok Build

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `SessionEnd` | sleeping |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `PostToolUseFailure` | error |
| `Stop` | attention |
| `StopFailure` | error |
| `StopCancelled` | idle |
| `Notification` | notification |
| `PreCompact` | sweeping |
| `PostCompact` | thinking |
| `PermissionDenied` | notification |

### MiniMax Code

| Evento | Estado |
|---|---|
| `SessionStart` | idle |
| `SessionEnd` | sleeping |
| `UserPromptSubmit` | thinking |
| `PreToolUse` | working |
| `PostToolUse` | working |
| `Stop` | attention |
| `SubagentStart` | juggling |
| `SubagentStop` | working |
| `PreCompact` | sweeping |
| `PostCompact` | thinking |
