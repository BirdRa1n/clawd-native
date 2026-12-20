# Textos de cada tela

> Gerado por `tools/extract-catalog.cjs` a partir do clawd-on-desk 1.7.0 (commit `e911c8b0c147fa92ca093ed2f65662915cd2d77a`). Não edite à mão.

Ordem de aparição no código, que em geral segue a ordem na tela. Serve como checklist de cada tela.

## `src/claude-hook-health-badge.js` (3 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `claudeHookHealthReasonManualFix` | Clawd's Claude hook needs attention: automatic repair couldn't restore it. Run Doctor → Fix, or reinstall the integration. | O hook do Claude do Clawd precisa de atenção: o reparo automático não conseguiu restaurá-lo. Rode Doctor → Corrigir ou reinstale a integração. |
| `claudeHookHealthReasonGuarded` | Clawd paused Claude hook auto-repair after settings.json shrank unexpectedly, to avoid clobbering other tools' hooks. Check ~/.claude/settings.json, then run Doctor → Fix. | O Clawd pausou o reparo automático do hook do Claude depois que o settings.json encolheu inesperadamente, para não sobrescrever hooks de outras ferramentas. Verifique ~/.claude/settings.json e rode Doctor → Corrigir. |
| `claudeHookHealthReasonSourceMissing` | Clawd's Claude hook script is missing from this Clawd installation, so it can't be repaired automatically. Reinstall or re-extract Clawd to restore it. | O script do hook do Claude está ausente nesta instalação do Clawd, então não pode ser reparado automaticamente. Reinstale ou extraia novamente o Clawd para restaurá-lo. |

## `src/codex-hook-health.js` (7 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `codexHookHealthReasonDisabled` | Codex hooks are turned off in config ([features].hooks=false), so Codex never runs the approval hook. Enable them, or run Doctor → Fix. | Os hooks do Codex estão desligados na configuração ([features].hooks=false), então o Codex nunca executa o hook de aprovação. Ative-os ou rode Doctor → Corrigir. |
| `codexHookHealthReasonNeedsReview` | Clawd's Codex hooks are registered but need approval in Codex — run /hooks in Codex, or use Doctor → Fix. | Os hooks do Codex do Clawd estão registrados, mas precisam de aprovação no Codex — rode /hooks no Codex ou use Doctor → Corrigir. |
| `codexHookHealthReasonInactive` | Clawd's Codex hook isn't active, so approval prompts won't appear. Reinstall the integration or run Doctor → Fix. | O hook do Codex do Clawd não está ativo, então os pedidos de aprovação não vão aparecer. Reinstale a integração ou rode Doctor → Corrigir. |
| `codexHookHealthOptionalNudgeTitle` | Codex has new Clawd hooks to review | O Codex tem novos hooks do Clawd para revisar |
| `codexHookHealthOptionalNudgeBody` | Approval prompts still work. Run /hooks in Codex to approve the new hooks. Until then, some Codex status updates may be missing, and finished chats can stay in the HUD. | Os pedidos de aprovação continuam funcionando. Execute /hooks no Codex para aprovar os novos hooks. Até lá, algumas atualizações de status do Codex podem faltar, e conversas encerradas podem continuar no HUD. |
| `codexHookHealthNudgeTitle` | Codex approval hook needs attention | O hook de aprovação do Codex precisa de atenção |
| `codexHookHealthNudgeBody` | Codex won't show approval prompts until its hook is fixed. Open Clawd Settings → AI Coding Tools. | O Codex não vai mostrar pedidos de aprovação enquanto o hook dele não for corrigido. Abra Configurações do Clawd → Ferramentas de IA para código. |

## `src/companion-pet-runtime.js` (2 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `companionManageInSettings` | Manage in Settings… | Gerenciar nas configurações… |
| `companionHide` | Hide This Pet | Ocultar este mascote |

## `src/dashboard-renderer.js` (91 textos)

Componentes: `buildQuotaGroupRow`×8, `buildQuotaSection`×7, `buildQuickFrozenGroup`×2

| Chave | Inglês | pt-BR |
|---|---|---|
| `dashboardQuickSelectHint` | Press 1–9 to jump · Esc / Tab to close | Pressione 1–9 · Esc / Tab para fechar |
| `dashboardQuickSelectBusy` | Finish editing first, then press the shortcut again. | Termine a edição e pressione o atalho novamente. |
| `dashboardQuickSelectEmpty` | No focusable sessions are available. | Não há sessões que possam receber foco. |
| `dashboardQuickSelectUnavailable` | This session is no longer available. | Esta sessão não está mais disponível. |
| `dashboardQuickSelectSubmitted` | Jump requested. Esc to close if the target does not open. | Mudança solicitada. Se o destino não abrir, pressione Esc para fechar. |
| `dashboardQuickSelectAlreadyRequested` | A jump to this session was already requested. | A mudança para esta sessão já foi solicitada. |
| `sessionJustNow` | just now | agora mesmo |
| `sessionHudElapsedSec` | {n}s ago | há {n}s |
| `sessionMinAgo` | {n}m ago | há {n}min |
| `sessionHrAgo` | {n}h ago | há {n}h |
| `dashboardContextUsage` | Context | Contexto |
| `dashboardContextUsageUnknownLimit` | Context: {used} | Contexto: {used} |
| `dashboardKimiQuotaRefreshing` | Refreshing Kimi… | Atualizando cota do Kimi… |
| `dashboardKimiQuotaRefresh` | Refresh Kimi quota | Atualizar cota do Kimi |
| `dashboardKimiQuotaRefreshShort` | Refresh | Atualizar |
| `dashboardKimiQuotaUpdated` | Kimi quota updated. | Cota do Kimi atualizada. |
| `dashboardKimiQuotaRefreshFailed` | Refresh failed: {reason} | Falha ao atualizar: {reason} |
| `dashboardQuotaResetHoursMinutes` | {h}h {m}m | {h}h {m}min |
| `dashboardQuotaResetMinutes` | {m}m | {m}min |
| `dashboardQuotaAsOf` | as of {time} ago | de {time} atrás |
| `dashboardQuotaSourceLocal` | Local | Local |
| `dashboardQuotaSectionCodex` | Codex | Codex |
| `dashboardQuotaSectionCodexSpark` | GPT-5.3-Codex-Spark | GPT-5.3-Codex-Spark |
| `dashboardDeepseekBalanceBaseline` | After last top-up {amount} | Após última recarga {amount} |
| `dashboardQuotaResetOn` | Resets {date} | Renova em {date} |
| `dashboardQuotaResetIn` | Resets in {time} | Renova em {time} |
| `dashboardQuotaFiveHour` | 5h | 5h |
| `dashboardQuotaWeekly` | Weekly | Semanal |
| `dashboardQuotaGroupGemini` | Gemini | Gemini |
| `dashboardQuotaGroupThirdParty` | Claude/GPT | Claude/GPT |
| `dashboardQuotaSectionAntigravity` | Antigravity | Antigravity |
| `dashboardQuotaSectionClaudeCode` | Claude Code | Claude Code |
| `dashboardKimiQuotaEmpty` | No quota data yet. Click refresh to fetch it. | Ainda não há dados de cota. Clique em atualizar para buscá-los. |
| `dashboardQuotaSectionKimiCode` | Kimi Code | Kimi Code |
| `dashboardQuotaSectionDeepseek` | DeepSeek | DeepSeek |
| `sessionBadgeRunning` | Running | Em execução |
| `sessionBadgeDone` | Done | Concluída |
| `sessionBadgeInterrupted` | Interrupted | Interrompida |
| `sessionBadgeIdle` | Idle | Ociosa |
| `dashboardUnknownAgent` | Unknown | Desconhecido |
| `sessionClaudeProfile` | Claude profile | Perfil do Claude |
| `dashboardHeadless` | Headless | Headless |
| `sessionRecovered` | Recovered | Recuperada |
| `dashboardNoPath` | No path | Sem caminho |
| `dashboardLastEventPrefix` | Last | Último |
| `dashboardModel` | Model | Modelo |
| `codexPlanProgress` | Plan {completed}/{total} · {percent}% | Plano {completed}/{total} · {percent}% |
| `dashboardHideSessionTitle` | Hide from Clawd. This does not close the terminal. | Ocultar do Clawd. Isso não fecha o terminal. |
| `sessionOpenFolderFailed` | Could not open folder: {reason} | Não foi possível abrir a pasta: {reason} |
| `sessionOpenFolderUnavailable` | This folder is no longer available. | Esta pasta não está mais disponível. |
| `sessionFocusUnavailableRemote` | This session is remote, so its terminal cannot be focused on this computer. | Esta sessão é remota, então o terminal dela não pode receber foco neste computador. |
| `dashboardOpenCodeBuddy` | Open CodeBuddy | Abrir o CodeBuddy |
| `dashboardOpenCodexApp` | Open Codex | Abrir Codex |
| `dashboardOpenCodexSession` | Open Codex Session | Abrir a sessão do Codex |
| `dashboardOpenDshDesktop` | Open DeepSeek Harness | Abrir o DeepSeek Harness |
| `dashboardJumpTerminal` | Jump to Terminal | Ir para o terminal |
| `dashboardOpenFolder` | Open Folder | Abrir pasta |
| `dashboardOpenInTerminal` | Open in new terminal | Abrir em novo terminal |
| `dashboardOpenTerminalDirectory` | The session directory is no longer available. | A pasta da sessão não está mais disponível. |
| `dashboardOpenTerminalOpencode` | OpenCode v1 native executable was not found. Check your installation and PATH. | Executável nativo do OpenCode v1 não encontrado. Verifique a instalação e o PATH. |
| `dashboardOpenTerminalUnavailable` | This session is no longer available for attach. | Esta sessão não pode mais ser aberta com attach. |
| `dashboardOpenTerminalFailed` | Could not start Windows Terminal. Check that it is installed and try again. | Não foi possível iniciar o Windows Terminal. Verifique a instalação e tente novamente. |
| `sessionAutomationUnavailableCodexDesktop` | Codex Desktop does not support per-session permission settings yet. | O Codex Desktop ainda não oferece configurações de permissão por sessão. |
| `sessionAutomationUnavailable` | Per-session permission settings are unavailable for this session. | As configurações de permissão por sessão não estão disponíveis para esta sessão. |
| `sessionAutomationLabel` | This session | Esta sessão |
| `sessionAutomationUnavailableValue` | Unavailable | Indisponível |
| `sessionAutomationFollowGlobal` | Follow global setting | Seguir a configuração global |
| `sessionAutomationAsk` | Ask every time | Perguntar sempre |
| `sessionAutomationAutoTools` | Auto-approve tool requests | Aprovar pedidos de ferramenta automaticamente |
| `sessionAutomationChangeFailed` | Could not change this session setting. | Não foi possível alterar esta configuração de sessão. |
| `dashboardMarkRead` | Mark read | Marcar como lida |
| `dashboardMarkReadTitle` | Acknowledge this remote session and let it age normally. | Dar ciência desta sessão remota e deixar que ela expire normalmente. |
| `dashboardEmpty` | No active sessions | Nenhuma sessão ativa |
| `dashboardEmptyHint` | Claude Code, Codex, and other agent sessions will appear here. | Sessões do Claude Code, do Codex e de outros agentes vão aparecer aqui. |
| `sessionAutomationRevoke` | Revoke | Revogar |
| `sessionAutomationOrphansTitle` | Session overrides without a visible session | Exceções de sessão sem sessão visível |
| `sessionAutomationOrphansHint` | These overrides remain active until revoked, the agent is disabled, Clawd restarts, or the session end is observed. | Estas exceções continuam ativas até serem revogadas, o agente ser desativado, o Clawd reiniciar ou o fim da sessão ser observado. |
| `dashboardHistoryInterrupted` | Interrupted | Interrompida |
| `dashboardHistoryTranscriptMissing` | Transcript gone | Transcrição ausente |
| `dashboardHistoryProfileUnverified` | Resume unavailable: profile could not be verified | Não é possível retomar: perfil não verificado |
| `dashboardHistoryResuming` | Resuming… | Retomando… |
| `dashboardHistoryResume` | Resume | Retomar |
| `dashboardHistoryResumeFailed` | Could not resume | Não foi possível retomar |
| `dashboardHistoryNotConfirmed` | Session not detected yet. Check the terminal before retrying. | Sessão ainda não detectada. Confira o terminal antes de tentar novamente. |
| `dashboardHistoryTitle` | Recent sessions | Sessões recentes |
| `dashboardHistoryHint` | Pick up a conversation that a restart interrupted. | Retome uma conversa interrompida por um reinício. |
| `dashboardHistoryHideOther` | Hide extra sessions | Ocultar sessões extras |
| `dashboardHistoryShowOther` | Show unverified sessions ({n}) | Mostrar sessões não verificadas ({n}) |
| `sessionLocal` | Local | Local |
| `dashboardWindowTitle` | Sessions | Sessões |
| `dashboardCount` | {n} active | {n} em atividade |

## `src/feishu-approval-client.js` (57 textos)

Componentes: `buildActionRows`×2, `buildQuestionInput`×2, `buildOtherInput`×2, `buildApprovalCard`×4, `buildSessionTrustConfirmCard`×2, `buildSessionTrustStatusCard`×4, `buildElicitationCard`×3, `buildStatusCard`×3, `buildElicitationStatusCard`×3

| Chave | Inglês | pt-BR |
|---|---|---|
| `feishuCardLine` | **{label}**: {value} | **{label}**: {value} |
| `feishuCardFieldAgent` | Agent | Agente |
| `feishuCardFieldTool` | Tool | Ferramenta |
| `feishuCardFieldFolder` | Folder | Pasta |
| `feishuCardFieldSummary` | Summary | Resumo |
| `feishuCardFieldDetail` | Details | Detalhes |
| `feishuCardQuestionTitle` | Question {n} | Pergunta {n} |
| `feishuCardQuestionHintMulti` | Pick one or more options, or type another answer. | Escolha uma ou mais opções, ou digite outra resposta. |
| `feishuCardQuestionHintSingle` | Pick one option, or type another answer. | Escolha uma opção, ou digite outra resposta. |
| `feishuCardQuestionHintInput` | Type your answer in the input box. | Digite sua resposta na caixa de entrada. |
| `feishuCardSelectPlaceholderMulti` | Select one or more options | Selecione uma ou mais opções |
| `feishuCardSelectPlaceholderSingle` | Select an option | Selecione uma opção |
| `feishuCardOtherPlaceholder` | Type another answer | Digite outra resposta |
| `feishuCardAnswerPlaceholder` | Type your answer | Digite sua resposta |
| `feishuCardStatusDeniedTitle` | Denied | Negado |
| `feishuCardStatusDeniedResult` | Denied | Negado |
| `feishuCardStatusTerminalTitle` | Moved to the terminal | Movido para o terminal |
| `feishuCardStatusTerminalResult` | Handled in the terminal | Resolvido no terminal |
| `feishuCardStatusCancelledTitle` | Cancelled | Cancelado |
| `feishuCardStatusCancelledResult` | No approval result was returned | Nenhum resultado de aprovação foi retornado |
| `feishuCardStatusSuggestionTitle` | Approved and permissions updated | Aprovado e permissões atualizadas |
| `feishuCardStatusSuggestionResult` | Permission suggestion applied | Sugestão de permissão aplicada |
| `feishuCardStatusApprovedTitle` | Approved | Aprovado |
| `feishuCardStatusApprovedResult` | Approved once | Aprovado uma vez |
| `feishuCardSourceDesktop` | Desktop bubble | Balão da área de trabalho |
| `feishuCardSourceLark` | Lark card | Card do Lark |
| `feishuCardSourceFeishu` | Feishu card | Card do Feishu |
| `feishuCardSourceRemote` | Remote approval | Aprovação remota |
| `feishuCardButtonAllow` | Approve once | Permitir uma vez |
| `feishuCardButtonDeny` | Deny | Negar |
| `feishuCardButtonTerminal` | Go to terminal | Ir para o terminal |
| `feishuSessionTrustButton` | Trust this session | Confiar nesta sessão |
| `feishuCardApprovalHeader` | Permission request: {name} | Pedido de permissão: {name} |
| `feishuSessionTrustConfirmTitle` | Trust this session? | Confiar nesta sessão? |
| `feishuSessionTrustConfirmDetail` | Supported tool requests in this exact session will be approved automatically. Questions and plan reviews still wait for you. | Os pedidos de ferramenta suportados nesta sessão específica serão aprovados automaticamente. Perguntas e revisões de plano continuam esperando por você. |
| `feishuSessionTrustConfirmButton` | Confirm session trust | Confirmar a confiança na sessão |
| `feishuSessionTrustCancelButton` | Cancel | Cancelar |
| `feishuSessionTrustPreparingStatus` | Enabling session trust… You can revoke it from this card. | Ativando a confiança na sessão… Você pode revogá-la por este card. |
| `feishuSessionTrustRevokeButton` | Revoke session trust | Revogar a confiança na sessão |
| `feishuSessionTrustTerminalTitle` | Session trust ended | Confiança na sessão encerrada |
| `feishuSessionTrustActiveTitle` | Session trust | Confiança na sessão |
| `feishuCardButtonSubmit` | Submit answers | Enviar as respostas |
| `feishuCardButtonNext` | Next | Próxima |
| `feishuCardButtonBack` | Previous | Anterior |
| `feishuCardElicitationHeader` | Input needed: {name} | Entrada necessária: {name} |
| `feishuCardResultLabel` | Result | Resultado |
| `feishuCardSourceLabel` | Handled via | Resolvido por |
| `feishuCardStatusSubmittedTitle` | Input submitted | Entrada enviada |
| `feishuCardStatusSubmittedResult` | Answers submitted | Respostas enviadas |
| `feishuCardStatusInputCancelledResult` | No input was returned | Nenhuma entrada foi retornada |
| `feishuSessionTrustFailedStatus` | Session trust was not enabled. | A confiança na sessão não foi ativada. |
| `feishuSessionTrustRevokedStatus` | Session trust was revoked. | A confiança na sessão foi revogada. |
| `feishuSessionTrustResolvedStatus` | This request was handled elsewhere. | Este pedido foi resolvido em outro lugar. |
| `feishuSessionTrustAlreadyActiveStatus` | Session trust was already active. This request was approved automatically. | A confiança na sessão já estava ativa. Este pedido foi aprovado automaticamente. |
| `feishuSessionTrustActiveStatus` | Session trust is active. This request was approved automatically. | A confiança na sessão está ativa. Este pedido foi aprovado automaticamente. |
| `feishuSessionTrustExpiredStatus` | Session trust expired. | A confiança na sessão expirou. |
| `feishuSessionTrustStaleStatus` | This session-trust card is no longer current. | Este card de confiança na sessão não está mais atualizado. |

## `src/main.js` (48 textos)

Componentes: `buildTrayMenu`×4, `buildContextMenu`×5, `buildFeishuApprovalBindingSignatureFields`×3

| Chave | Inglês | pt-BR |
|---|---|---|
| `claudeStatuslineCoexistTitle` | Keep your existing Claude statusline and collect usage? | Manter a linha de status do Claude e coletar o uso? |
| `claudeStatuslineCoexistDetail` | Clawd will preserve the current statusline and forward the same input to it while collecting Claude usage locally. Its display stays in charge. Turning collection off restores the original configuration. Cancel leaves everything unchanged. | O Clawd preserva a configuração atual e encaminha a mesma entrada para ela enquanto coleta o uso do Claude localmente. A exibição continua sob controle da linha original. Desativar a coleta restaura a configuração original. Cancelar não altera nada. |
| `settingsWindowTitle` | Clawd Settings | Configurações do Clawd |
| `sessionAutomationConfirmTitle` | Trust this session? | Confiar nesta sessão? |
| `sessionAutomationConfirmMessage` | Stop asking for tool permissions in this session? | Parar de pedir permissões de ferramenta nesta sessão? |
| `sessionAutomationConfirmDetail` | Supported tool requests in this exact session will be approved automatically. Questions and plan reviews still wait for you. This ends when the session ends, the agent is disabled, or Clawd restarts. | Os pedidos de ferramenta suportados nesta sessão específica serão aprovados automaticamente. Perguntas e revisões de plano continuam esperando por você. Isso termina quando a sessão acaba, o agente é desativado ou o Clawd reinicia. |
| `permissionAutomationAutoToolsDontShowAgain` | I understand the risks. Don’t remind me when enabling this again. | Entendo os riscos. Não avisar novamente ao ativar esta opção. |
| `sessionAutomationConfirmEnable` | Trust this session | Confiar nesta sessão |
| `permissionAutomationCancel` | Cancel | Cancelar |
| `claudeHookGuardNudgeTitle` | Claude hook auto-repair paused | Reparo automático do hook do Claude pausado |
| `claudeHookGuardNudgeBody` | Something shrank Claude's settings.json, so Clawd paused auto-repair to protect third-party hooks. Open Clawd Settings → AI Coding Tools. | Algo reduziu o settings.json do Claude, então o Clawd pausou o reparo automático para proteger hooks de terceiros. Abra Configurações do Clawd → Ferramentas de IA para código. |
| `feishuCardTestTitle` | Clawd remote approval test | Teste de aprovação remota do Clawd |
| `feishuCardTestDetail` | This is a settings test card. It is not attached to any agent permission request. | Este é um card de teste das configurações. Ele não está vinculado a nenhum pedido de permissão de agente. |
| `telegramMigrationNudgeTitle` | Telegram approval needs attention | A aprovação pelo Telegram precisa de atenção |
| `telegramMigrationNudgeLegacyBody` | The legacy Telegram sidecar is retired. Open Settings → Permissions & approval → IM channels and verify the native connection to continue. | O sidecar antigo do Telegram foi descontinuado. Abra Configurações → Permissões e aprovação → Canais de mensageria e verifique a conexão nativa para continuar. |
| `telegramMigrationNudgeNativeBody` | The native Telegram connection is not verified. Open Settings → Permissions & approval → IM channels; approvals and completion notifications stay disabled until verification succeeds. | A conexão nativa com o Telegram não foi verificada. Abra Configurações → Permissões e aprovação → Canais de mensageria; as aprovações e as notificações de conclusão ficam desativadas até a verificação dar certo. |
| `telegramApprovalDisabledMessage` | Telegram approval is disabled | A aprovação pelo Telegram está desativada |
| `telegramApprovalMissingTokenMessage` | Telegram bot token is not configured | O token do bot do Telegram não está configurado |
| `telegramApprovalIncompleteConfigMessage` | Telegram approval config is incomplete | A configuração da aprovação pelo Telegram está incompleta |
| `telegramApprovalNativeInactiveMessage` | Native Telegram approval is not active | A aprovação nativa pelo Telegram não está ativa |
| `telegramApprovalNativeTestingMessage` | Native Telegram approval test is already in progress | Já existe um teste de aprovação nativa pelo Telegram em andamento |
| `telegramSettingsTestTitle` | Clawd Telegram approval test | Teste de aprovação do Clawd pelo Telegram |
| `telegramSettingsTestDetail` | This is a settings test message. It is not attached to any agent permission request. | Esta é uma mensagem de teste das configurações. Ela não está vinculada a nenhum pedido de permissão de agente. |
| `telegramApprovalNoButtonResponseMessage` | Telegram test did not receive a button response | O teste do Telegram não recebeu resposta de botão |
| `dangerousConfirmTitle` | Confirm Dangerous Mode | Confirmar o modo perigoso |
| `dangerousConfirmMessage` | Dangerous mode skips ALL permission checks. Only use in sandboxed environments. | O modo perigoso pula TODAS as verificações de permissão. Use apenas em ambientes isolados. |
| `newSession` | New Claude Session | Nova sessão do Claude |
| `launchFailed` | Failed to launch Claude Code. No supported terminal was found. | Não foi possível iniciar o Claude Code. Nenhum terminal compatível foi encontrado. |
| `resumeSessionTitle` | Resume Session | Retomar sessão |
| `resumeSessionHint` | Enter Session ID | Informe o ID da sessão |
| `selectFolder` | Select Project Folder | Selecionar a pasta do projeto |
| `newSessionNormal` | Normal Mode | Modo normal |
| `newSessionDangerous` | Dangerous Mode (--dangerously-skip-permissions) | Modo perigoso (--dangerously-skip-permissions) |
| `newSessionContinue` | Continue Last Session (-c) | Continuar a última sessão (-c) |
| `newSessionResume` | Resume Session (--resume) | Retomar uma sessão (--resume) |
| `modeNormal` | Normal | Normal |
| `modeDangerous` | Dangerous | Perigoso |
| `feishuApprovalMigrationNudgeTitle` | Feishu/Lark approval needs attention | A aprovação Feishu/Lark precisa de atenção |
| `feishuApprovalMigrationNudgeBody` | This saved setup predates platform binding. Open Settings → Permissions & approval → IM channels, select Feishu or Lark, save App ID/App Secret again, then save the approver again. | Esta configuração salva é anterior à vinculação de plataforma. Abra Configurações → Permissões e aprovação → Canais de mensageria, escolha Feishu ou Lark, salve novamente o App ID/App Secret e depois o aprovador. |
| `autoUpdateCheck` | Automatically check for updates | Verificar atualizações automaticamente |
| `companionDeleteConfirm` | Delete “{name}”? | Excluir “{name}”? |
| `companionDelete` | Delete | Excluir |
| `prefsRecoveryBackupFailedNudgeTitle` | Clawd could not back up damaged preferences | O Clawd não conseguiu salvar as preferências danificadas |
| `prefsReadFailureNudgeTitle` | Clawd preferences could not be read | As preferências do Clawd não puderam ser lidas |
| `prefsRecoveredNudgeTitle` | Clawd recovered damaged preferences | O Clawd recuperou preferências danificadas |
| `prefsRecoveryBackupFailedNudgeBody` | The original file was kept unchanged. Settings writes, agent events, and approvals are paused. Repair or move clawd-prefs.json, then restart Clawd. | O arquivo original foi mantido sem alterações. Gravações de configurações, eventos e aprovações de agentes estão pausados. Repare ou mova clawd-prefs.json e reinicie o Clawd. |
| `prefsReadFailureNudgeBody` | Agent events and approvals are paused to protect your existing settings. Restore access to clawd-prefs.json, then restart Clawd. | Eventos e aprovações de agentes foram pausados para proteger suas configurações. Restaure o acesso a clawd-prefs.json e reinicie o Clawd. |
| `prefsRecoveredNudgeBody` | The original was backed up as clawd-prefs.json.bak. Agent events and approvals are paused for this launch. Review Settings, then restart Clawd. | O arquivo original foi salvo como clawd-prefs.json.bak. Eventos e aprovações de agentes ficam pausados nesta execução. Revise as Configurações e reinicie o Clawd. |

## `src/menu.js` (37 textos)

Componentes: `buildMiniModeMenuItem`×3, `buildPermissionAutomationMenuItem`×3, `buildBringToPrimaryDisplayMenuItem`×2, `buildTrayMenu`×3, `buildMeetingModeMenuItem`×3, `buildContextMenu`×4

| Chave | Inglês | pt-BR |
|---|---|---|
| `exitMiniMode` | Exit Mini Mode | Sair do modo mini |
| `miniMode` | Mini Mode | Modo mini |
| `permissionAutomationAutoTools` | Question prompts only | Somente perguntas |
| `permissionAutomationUnattended` | Auto-approve | Aprovar automaticamente |
| `permissionAutomationOff` | Ask every time | Perguntar sempre |
| `menuPermissionAutomation` | Permission handling | Tratamento de permissões |
| `permissionAutomationUnattendedConfirmTitle` | Automate tools and decisions? | Automatizar ferramentas e decisões? |
| `permissionAutomationAutoToolsConfirmTitle` | Auto-approve tool requests? | Aprovar pedidos de ferramenta automaticamente? |
| `permissionAutomationUnattendedConfirmDetail` | When enabled, supported requests are handled automatically: tools are approved, questions are answered, and plans are approved. CodeBuddy questions and plans still return to its native flow. Use this only if you are comfortable letting the agent decide for you. After Clawd restarts, this resets to Question prompts only. | Quando ativado, os pedidos suportados são tratados automaticamente: ferramentas são aprovadas, perguntas são respondidas e planos são aprovados. Perguntas e planos do CodeBuddy continuam voltando para o fluxo nativo dele. Use isso só se você estiver à vontade para deixar o agente decidir por você. Depois que o Clawd reiniciar, esta opção volta para Somente perguntas. |
| `permissionAutomationAutoToolsConfirmDetail` | When enabled, supported tool requests such as terminal commands, file writes, and deletions are approved without asking each time. Questions and plan reviews still wait for you. CodeBuddy questions and plan reviews return to its native approval flow. | Quando ativado, pedidos de ferramenta suportados — como comandos de terminal, escrita e exclusão de arquivos — são aprovados sem perguntar toda vez. Perguntas e revisões de plano continuam esperando por você. Perguntas e revisões de plano do CodeBuddy voltam para o fluxo de aprovação nativo dele. |
| `permissionAutomationUnattendedDontShowAgain` | I understand the risks. Don’t remind me when enabling this again. | Entendo os riscos. Não avisar novamente ao ativar esta opção. |
| `permissionAutomationAutoToolsDontShowAgain` | I understand the risks. Don’t remind me when enabling this again. | Entendo os riscos. Não avisar novamente ao ativar esta opção. |
| `permissionAutomationEnableUnattended` | Handle all automatically | Tratar tudo automaticamente |
| `permissionAutomationEnableAutoTools` | Auto-approve tools | Aprovar ferramentas automaticamente |
| `permissionAutomationCancel` | Cancel | Cancelar |
| `bringPetToPrimaryDisplay` | Bring Pet to Primary Display | Trazer o pet para a tela principal |
| `meetingModeEnd` | End Meeting Mode (until {time}) | Encerrar modo reunião (até {time}) |
| `meetingMode` | Meeting Mode | Modo reunião |
| `meetingModeTooltip` | Clawd: meeting mode until {time} | Clawd: modo reunião até {time} |
| `hideBubbles` | Hide Bubbles | Ocultar balões |
| `soundEffects` | Sound Effects | Efeitos sonoros |
| `openDashboard` | Open Dashboard | Abrir o painel |
| `showInMenuBar` | Show in Menu Bar | Mostrar na barra de menus |
| `showInDock` | Show in Dock | Mostrar no Dock |
| `startOnLogin` | Start on Login | Iniciar ao fazer login |
| `showPet` | Show Pet | Mostrar o pet |
| `hidePet` | Hide Pet | Ocultar o pet |
| `companionsManage` | Manage Multiple Pets… | Gerenciar vários mascotes… |
| `companionsTitle` | Multiple Pets | Vários mascotes |
| `displayLabel` | Display {n} | Tela {n} |
| `displayLabelPrimary` | Display {n} (Primary) | Tela {n} (principal) |
| `displayResolution` | {w}×{h} | {w}×{h} |
| `openRecap` | Open Footprints | Abrir rastros |
| `newSession` | New Claude Session | Nova sessão do Claude |
| `newSessionSelectFolder` | Select Folder... | Selecionar pasta... |
| `newSessionHomeDir` | Home Directory | Diretório home |
| `sendToDisplay` | Send to Display | Enviar para a tela |

## `src/permission.js` (21 textos)

Componentes: `buildElicitationUpdatedInput`×6, `buildRemoteSuggestionButtons`×2

| Chave | Inglês | pt-BR |
|---|---|---|
| `approvalUnknownTool` | Unknown | Desconhecida |
| `approvalSummaryFallbackDetail` | Details: {detail} | Detalhes: {detail} |
| `approvalSummaryUnavailable` | No description available — check the Clawd bubble on your desktop before deciding. | Nenhuma descrição disponível — confira o balão do Clawd na sua área de trabalho antes de decidir. |
| `approvalSuggestionAutoEdits` | Auto edits | Edições automáticas |
| `approvalSuggestionPlanMode` | Plan mode | Modo plano |
| `approvalSuggestionModePrefix` | Mode: {mode} | Modo: {mode} |
| `approvalSuggestionAlwaysDenyTool` | Always deny {tool} | Sempre negar {tool} |
| `approvalSuggestionAlwaysAllowTool` | Always {tool} | Sempre {tool} |
| `approvalSuggestionAlwaysDeny` | Always deny | Sempre negar |
| `approvalSuggestionAlwaysAllow` | Always allow | Sempre permitir |
| `approvalDetailReminderValue` | Automatic approval paused: {reason} | A aprovação automática foi pausada: {reason} |
| `approvalDetailIrreversibleValue` | Potentially destructive action: {reason} | Ação potencialmente destrutiva: {reason} |
| `approvalDetailReviewValue` | Automatic approval paused: external review | A aprovação automática foi pausada: revisão externa |
| `approvalDetailAgent` | Agent | Agente |
| `approvalDetailTool` | Tool | Ferramenta |
| `approvalDetailFolder` | Folder | Pasta |
| `approvalDetailSummary` | Summary | Resumo |
| `approvalDetailReminder` | Reminder | Lembrete |
| `approvalDetailReview` | External review | Revisão externa |
| `approvalRequestsTitle` | {agent} requests {tool} | {agent} está pedindo {tool} |
| `sessionAutomationFailedRetry` | Session automation failed. Please try again. | A automação de sessão falhou. Tente de novo. |

## `src/pet-customization-catalog.js` (16 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `tintNone` | Default | Padrão |
| `tintMidnight` | 🌙 Midnight | 🌙 Meia-noite |
| `tintGold` | 🥇 Gold | 🥇 Dourado |
| `tintVaporwave` | 🌸 Vaporwave | 🌸 Vaporwave |
| `tintMatcha` | 🍵 Matcha | 🍵 Matchá |
| `tintMono` | ⬜ Monochrome | ⬜ Monocromático |
| `accessoryNone` | None | Nenhum |
| `accessoryCowboyHat` | Cowboy hat | Chapéu de caubói |
| `accessoryWesternCowboyHat` | Western cowboy hat | Chapéu de caubói do oeste |
| `accessoryPartyHat` | Party hat | Chapéu de festa |
| `accessoryWizardHat` | Wizard hat | Chapéu de mago |
| `accessoryTopHat` | Top hat | Cartola |
| `accessorySantaHat` | Santa hat | Gorro de Papai Noel |
| `accessoryPumpkinHat` | Pumpkin hat | Chapéu de abóbora |
| `accessoryHalo` | Halo | Auréola |
| `accessoryCigarette` | Cigarette | Cigarro |

## `src/quota-ring-renderer.js` (7 textos)

Componentes: `buildCoinRow`×2

| Chave | Inglês | pt-BR |
|---|---|---|
| `dashboardQuotaGroupGemini` | Gemini | Gemini |
| `dashboardQuotaGroupThirdParty` | Claude/GPT | Claude/GPT |
| `dashboardQuotaSectionCodex` | Codex | Codex |
| `dashboardQuotaSourceLocal` | Local | Local |
| `quotaRingBalance` | Balance | Saldo |
| `quotaRingReset` | reset | renova |
| `quotaRingRemainingWord` | remaining | restante |

## `src/remote-ssh-deploy.js` (7 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `remoteSshErrWindowsCmdShell` | The legacy deployment path cannot use this Windows shell. Run Deploy / Repair Hooks in Settings to use native Windows support. | O caminho de implantação antigo não aceita este shell Windows. Execute Implantar / Reparar Hooks em Configurações para usar o suporte nativo ao Windows. |
| `remoteSshErrWindowsNodeChanged` | The Node.js executable on the remote PATH has changed. Run Deploy / Repair Hooks again. | O executável Node.js no PATH remoto mudou. Execute Implantar / Reparar Hooks novamente. |
| `remoteSshWindowsQuotaUnsupported` | The Claude quota ring is not yet supported on Windows remote hosts. | O anel de cota do Claude ainda não é compatível com hosts Windows remotos. |
| `remoteSshWindowsHermesSkipped` | Hermes Agent is not yet supported on Windows remote hosts; skipped. | O Hermes Agent ainda não é compatível com hosts Windows remotos; ignorado. |
| `remoteSshWarnDshDiscoveryIncomplete` | Could not fully check whether DeepSeek Harness is installed. Other integrations were deployed; DeepSeek Harness was skipped. Check its installation on the remote computer, then run Deploy / Repair Hooks if needed. | Não foi possível verificar completamente se o DeepSeek Harness está instalado. As outras integrações foram instaladas; o DeepSeek Harness foi ignorado. Confira a instalação remota e, se necessário, execute Instalar / reparar hooks. |
| `remoteSshGatewayHelp` | If this connection uses a jump host that blocks ssh -R or rejects multiline commands, select Jump host mode, save, then Deploy / Repair Hooks again. Windows remotes and single-session transports are unsupported. | Se a conexão passa por um bastion que bloqueia ssh -R ou comandos com várias linhas, selecione o modo de bastion, salve e execute Instalar / reparar hooks novamente. Hosts Windows e transportes de sessão única não são compatíveis. |
| `remoteSshWindowsPlatform` | Remote platform: Windows | Plataforma remota: Windows |

## `src/remote-ssh-ipc.js` (2 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `remoteSshGatewayHelp` | If this connection uses a jump host that blocks ssh -R or rejects multiline commands, select Jump host mode, save, then Deploy / Repair Hooks again. Windows remotes and single-session transports are unsupported. | Se a conexão passa por um bastion que bloqueia ssh -R ou comandos com várias linhas, selecione o modo de bastion, salve e execute Instalar / reparar hooks novamente. Hosts Windows e transportes de sessão única não são compatíveis. |
| `remoteSshErrGatewayUnsupported` | Jump host mode does not support Codespaces, forced single SSH sessions, or Windows remotes. Select Automatic (recommended) instead. | O modo de bastion não é compatível com Codespaces, sessão SSH única forçada ou hosts Windows. Selecione Automático (recomendado). |

## `src/remote-ssh-node.js` (2 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `remoteSshErrWindowsNodeMissing` | Node.js was not found on remote Windows. Node.js 14+ must be on PATH. | node não foi encontrado no Windows remoto. O Node.js 14 ou superior deve estar no PATH. |
| `remoteSshErrWindowsNodeChanged` | The Node.js executable on the remote PATH has changed. Run Deploy / Repair Hooks again. | O executável Node.js no PATH remoto mudou. Execute Implantar / Reparar Hooks novamente. |

## `src/remote-ssh-platform.js` (27 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `remoteSshErrWindowsNodeMissing` | Node.js was not found on remote Windows. Node.js 14+ must be on PATH. | node não foi encontrado no Windows remoto. O Node.js 14 ou superior deve estar no PATH. |
| `remoteSshErrWindowsLocalClawdRunning` | Clawd is running on that Windows computer. Remote deployment and local Clawd cannot run together. Quit Clawd on that computer, then deploy again. | O Clawd está em execução naquele computador Windows. A implantação remota e o Clawd local não podem funcionar juntos. Feche o Clawd naquele computador e implante novamente. |
| `remoteSshErrWindowsLocalClawdUnknown` | Could not confirm whether Clawd is running on that Windows computer. Quit Clawd there and check its runtime.json before deploying again. | Não foi possível confirmar se o Clawd está em execução naquele Windows. Feche o Clawd e verifique o runtime.json antes de implantar novamente. |
| `remoteSshErrWindowsProfileIsolatedUnsupported` | Profile-isolated mode is not supported on Windows remote hosts. Use account-default mode. | O modo profile-isolated não é compatível com hosts Windows remotos. Use account-default. |
| `remoteSshErrWindowsNodeChanged` | The Node.js executable on the remote PATH has changed. Run Deploy / Repair Hooks again. | O executável Node.js no PATH remoto mudou. Execute Implantar / Reparar Hooks novamente. |
| `remoteSshErrIdentityTxnPlatformMismatch` | The unfinished identity transaction belongs to another platform. Use Emergency reset remote identity, then deploy again. | A transação de identidade incompleta pertence a outra plataforma. Use Reset de emergência da identidade remota e implante novamente. |
| `remoteSshErrCopilotConfigBom` | The Copilot hooks.json still contains a BOM after repair. Check file access, then run Deploy / Repair Hooks again. | O hooks.json do Copilot ainda contém BOM após o reparo. Verifique as permissões e execute Implantar / Reparar Hooks novamente. |
| `remoteSshErrWindowsPowerShellPath` | The remote path contains $, backtick or double quotes, which PowerShell would interpret. Use a path without these characters or a Claude version that supports exec-form hooks. | O caminho remoto contém $, crase ou aspas duplas que o PowerShell interpretaria. Use um caminho sem esses caracteres ou uma versão do Claude com hooks exec-form. |
| `remoteSshErrWindowsCodexPowerShellPath` | The remote path contains characters PowerShell would interpret ($, backtick, or double quotes). Use a path without them, then run Deploy / Repair Hooks again. | O caminho remoto contém caracteres que o PowerShell interpretaria ($, crase ou aspas duplas). Use um caminho sem esses caracteres e execute Implantar / Reparar Hooks novamente. |
| `remoteSshErrWindowsCodexOwnershipConflict` | The remote ~/.codex/hooks.json contains a Clawd entry whose owner cannot be confirmed. Resolve or remove that entry manually, then run Deploy / Repair Hooks again. | O ~/.codex/hooks.json remoto contém uma entrada do Clawd cuja propriedade não pode ser confirmada. Resolva ou remova essa entrada manualmente e execute Implantar / Reparar Hooks novamente. |
| `remoteSshErrWindowsCodexHooksDisabled` | Codex hooks are disabled in the remote ~/.codex/config.toml ([features].hooks = false). Enable them, then run Deploy / Repair Hooks again. | Os hooks do Codex estão desativados no ~/.codex/config.toml remoto ([features].hooks = false). Ative-os e execute Implantar / Reparar Hooks novamente. |
| `remoteSshErrWindowsCodexCleanupIncomplete` | Codex hooks could not be fully cleaned up: ~/.codex/hooks.json still contains an entry pointing at this deployment or the file cannot be read. Resolve those entries manually (or run Deploy / Repair Hooks when the file is repairable) before cleaning up. | Não foi possível limpar totalmente os hooks do Codex: o ~/.codex/hooks.json ainda contém uma entrada apontando para esta implantação ou o arquivo não pode ser lido. Resolva essas entradas manualmente (ou execute Implantar / Reparar Hooks quando o arquivo for reparável) antes de limpar. |
| `remoteSshErrWindowsDshDesktopSessionRequired` | Sign in to the desktop on that Windows computer before deploying. The DeepSeek Harness plugin must be installed with ordinary user permissions in your desktop session. | Entre na área de trabalho desse computador Windows antes de instalar. O plugin do DeepSeek Harness precisa ser instalado com permissões de usuário comum na sua sessão da área de trabalho. |
| `remoteSshErrDshLocalMigrationRequired` | Local Clawd on that computer already connects to DeepSeek Harness. Continuing deployment will switch DeepSeek Harness to a remote connection. To switch back later, open Clawd on that computer and repair its DeepSeek Harness integration in Settings. | O Clawd local nesse computador já está conectado ao DeepSeek Harness. Continuar a instalação fará o DeepSeek Harness usar uma conexão remota. Para voltar ao uso local, abra o Clawd nesse computador e repare a integração do DeepSeek Harness em Configurações. |
| `remoteSshErrWindowsDshCleanupIncomplete` | DeepSeek Harness plugin files or references in its settings remain, or could not be checked. Run Deploy / Repair Hooks first, then try cleanup again. | Ainda há arquivos do plugin do DeepSeek Harness ou referências nas configurações, ou não foi possível verificá-los. Execute Instalar / reparar hooks primeiro e tente a limpeza novamente. |
| `remoteSshErrDshBridgeOwnershipConflict` | An existing DeepSeek Harness plugin could not be confirmed as belonging to Clawd. Check that plugin on the remote computer before running Deploy / Repair Hooks again. | Não foi possível confirmar se um plugin existente do DeepSeek Harness pertence ao Clawd. Confira esse plugin no computador remoto antes de executar Instalar / reparar hooks novamente. |
| `remoteSshErrDshHomeChanged` | The DeepSeek Harness data folder has changed since deployment. Restore the previous folder, or clean up the previous deployment before deploying to the new folder. | A pasta de dados do DeepSeek Harness mudou desde a instalação. Restaure a pasta anterior ou remova a instalação anterior antes de instalar na nova pasta. |
| `remoteSshErrDshInspectionRequired` | The previous DeepSeek Harness installation could not be confirmed. Check the integration on the remote computer, use the installer's --remote-clear-latch option to lift the pause, then run Deploy / Repair Hooks. | Não foi possível confirmar a conclusão da instalação anterior do DeepSeek Harness. Confira a integração remota, use a opção --remote-clear-latch do script de instalação para retomar e execute Instalar / reparar hooks. |
| `remoteSshErrDshVersionUnsupported` | This DeepSeek Harness version is not supported. Upgrade or downgrade to a version supported by Clawd's local DeepSeek Harness integration (see the DSH setup guide), then run Deploy / Repair Hooks again. | Esta versão do DeepSeek Harness não é compatível. Atualize ou volte para uma versão compatível com a integração local do DeepSeek Harness no Clawd (consulte o guia de configuração do DSH) e execute Instalar / reparar hooks novamente. |
| `remoteSshErrDshDesktopAmbiguous` | More than one DeepSeek Harness desktop installation was found. Keep the one you want to use, then run Deploy / Repair Hooks again. | Foi encontrada mais de uma instalação do DeepSeek Harness para desktop. Mantenha a que deseja usar no computador remoto e execute Instalar / reparar hooks novamente. |
| `remoteSshErrDshDesktopUnreadable` | Could not check the DeepSeek Harness desktop installation. Check access to its installation folder, then run Deploy / Repair Hooks again. | Não foi possível verificar a instalação do DeepSeek Harness para desktop. Confira o acesso à pasta de instalação e execute Instalar / reparar hooks novamente. |
| `remoteSshErrDshProfileUnreadable` | Could not read the DeepSeek Harness desktop settings. Check file access and package.json in its desktop data folder, then run Deploy / Repair Hooks again. | Não foi possível ler as configurações do DeepSeek Harness para desktop. Confira o conteúdo e o acesso ao package.json na pasta de dados do desktop e execute Instalar / reparar hooks novamente. |
| `remoteSshErrDshHomeAmbiguous` | More than one possible DeepSeek Harness data folder was found. Check DSH_HOME and the default .dsh folder on the remote computer, then run Deploy / Repair Hooks again. | Foi encontrada mais de uma possível pasta de dados do DeepSeek Harness. Confira DSH_HOME e a pasta padrão .dsh no computador remoto e execute Instalar / reparar hooks novamente. |
| `remoteSshErrDshAssetUploadFailed` | Could not upload the DeepSeek Harness connection files. Check the SSH connection and remote folder permissions, then run Deploy / Repair Hooks again. | Não foi possível enviar os arquivos de conexão do DeepSeek Harness. Verifique a conexão SSH e as permissões da pasta remota e execute Instalar / reparar hooks novamente. |
| `remoteSshErrDshInstallFailed` | Could not install the DeepSeek Harness connection. Check the deployment log and remote file permissions, then run Deploy / Repair Hooks again. | Não foi possível instalar a conexão do DeepSeek Harness. Confira o registro da instalação e as permissões dos arquivos remotos e execute Instalar / reparar hooks novamente. |
| `remoteSshErrDshReadbackFailed` | The DeepSeek Harness installer has finished running, but it is not yet clear whether the connection works. Check the remote integration, then run Deploy / Repair Hooks again. | O processo de instalação do DeepSeek Harness terminou, mas não foi possível confirmar se a conexão funciona. Confira a integração remota e execute Instalar / reparar hooks novamente. |
| `remoteSshErrDshInstallerResultUnknown` | The DeepSeek Harness installer did not return a confirmed result. Check the remote integration before retrying. If a later deployment reports that installation is paused, use the installer's --remote-clear-latch option after confirming everything is correct. | O instalador do DeepSeek Harness não retornou um resultado confirmado. Confira a integração remota antes de tentar novamente. Se uma instalação posterior informar que está pausada, confirme que está tudo correto e use a opção --remote-clear-latch do script de instalação para retomar. |

## `src/remote-ssh-runtime.js` (31 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `remoteSshErrAuthDenied` | Authentication failed. Click Authenticate to complete first-time host key confirmation or load your SSH key. | A autenticação falhou. Clique em Autenticar para concluir a confirmação inicial da host key ou carregar a sua chave SSH. |
| `remoteSshErrHostKey` | Host key not yet trusted. Click Authenticate to confirm the fingerprint in a terminal. | A host key ainda não é confiável. Clique em Autenticar para confirmar a impressão digital em um terminal. |
| `remoteSshErrForwardFailed` | Remote port unavailable. Try again later. If you change the Remote Forward Port (23333-23337), run Deploy / Repair Hooks before connecting. If this connection uses a jump host that blocks ssh -R or rejects multiline commands, select Jump host mode, save, then Deploy / Repair Hooks again. Windows remotes and single-session transports are unsupported. | Porta remota indisponível. Tente mais tarde. Se você mudar a porta de encaminhamento remoto (23333-23337), rode Instalar / reparar hooks antes de conectar. Se a conexão passa por um bastion que bloqueia ssh -R ou comandos com várias linhas, selecione o modo de bastion, salve e execute Instalar / reparar hooks novamente. Hosts Windows e transportes de sessão única não são compatíveis. |
| `remoteSshErrBadConfig` | ssh refused the configuration. Check the profile fields. | O ssh recusou a configuração. Confira os campos do perfil. |
| `remoteSshErrIdentityMissing` | Identity file not accessible. Check the path and permissions. | Arquivo de identidade inacessível. Verifique o caminho e as permissões. |
| `remoteSshErrDns` | Could not resolve hostname. | Não foi possível resolver o nome do host. |
| `remoteSshErrNetTimeout` | Network timeout. Will retry shortly. | Tempo limite de rede. Vamos tentar de novo em instantes. |
| `remoteSshErrNetUnreachable` | Network unreachable. Will retry shortly. | Rede inacessível. Vamos tentar de novo em instantes. |
| `remoteSshErrBrokenPipe` | Connection dropped. Will retry shortly. | A conexão caiu. Vamos tentar de novo em instantes. |
| `remoteSshProbeLocalUnhealthy` | Tunnel established but local Clawd server is not healthy. | O túnel foi estabelecido, mas o servidor local do Clawd não está saudável. |
| `remoteSshProbeUnresponsive` | Tunnel established but Clawd is not responding. Make sure Clawd is running. | O túnel foi estabelecido, mas o Clawd não está respondendo. Confirme se o Clawd está rodando. |
| `remoteSshProbePortHijack` | Remote port is occupied by another HTTP service. Try a different Remote Forward Port. | A porta remota está ocupada por outro serviço HTTP. Tente outra porta de encaminhamento remoto. |
| `remoteSshProbeHttpTimeout` | Remote HTTP timed out. Will retry shortly. | O HTTP remoto expirou. Vamos tentar de novo em instantes. |
| `remoteSshErrSecureIdentityMissing` | Clawd's secure Remote SSH deployment identity is missing or invalid; this is not SSH key authentication. If you changed the port or target, run Deploy / Repair Hooks before connecting. | A identidade segura de instalação do SSH remoto do Clawd está faltando ou é inválida; isso não é autenticação por chave SSH. Se você mudou a porta ou o destino, rode Instalar / reparar hooks antes de conectar. |
| `remoteSshErrRemoteHooksTakenOver` | The remote hooks are missing, inactive, or no longer owned by this deployment; local Clawd may have taken them over. Quit Clawd on that computer, then run Deploy / Repair Hooks. | Os hooks remotos estão ausentes, inativos ou não pertencem mais a esta implantação; o Clawd local pode tê-los assumido. Feche o Clawd naquele computador e execute Implantar / Reparar Hooks. |
| `remoteSshErrWindowsNodeChanged` | The Node.js executable on the remote PATH has changed. Run Deploy / Repair Hooks again. | O executável Node.js no PATH remoto mudou. Execute Implantar / Reparar Hooks novamente. |
| `remoteSshErrRemoteHooksUnverified` | Could not read or verify the remote hook configuration. Check file access and JSON, then reconnect or run Deploy / Repair Hooks. | Não foi possível ler ou verificar a configuração dos hooks remotos. Verifique as permissões e o JSON, depois reconecte ou execute Implantar / Reparar Hooks. |
| `remoteSshProbeNodeNotExec` | Remote node binary is not executable. Check permissions. | O binário do node remoto não é executável. Verifique as permissões. |
| `remoteSshProbeNodeMissing` | Remote node not found. Run Deploy first or install Node on the remote. | Node remoto não encontrado. Rode Instalar primeiro ou instale o Node na máquina remota. |
| `remoteSshProbeSignal` | Probe interrupted. Will retry shortly. | Sondagem interrompida. Vamos tentar de novo em instantes. |
| `remoteSshErrDeploymentRequired` | This target is not ready to connect. Run Deploy / Repair Hooks first. | Este destino não está pronto para conexão. Rode Instalar / reparar hooks primeiro. |
| `remoteSshErrIsolatedInactive` | This isolated Remote SSH profile is not fully activated. Resume the mode switch or deploy again. | Este perfil isolado de SSH remoto não está totalmente ativado. Retome a troca de modo ou instale de novo. |
| `remoteSshErrNoLocalPort` | Local Clawd server is not yet running. | O servidor local do Clawd ainda não está rodando. |
| `remoteSshErrSpawnFailed` | Could not spawn ssh process. | Não foi possível iniciar o processo ssh. |
| `remoteSshErrSshMissing` | OpenSSH client not found. On Windows, install via Settings → Apps → Optional Features → Add OpenSSH Client. | Cliente OpenSSH não encontrado. No Windows, instale em Configurações → Aplicativos → Recursos opcionais → Adicionar Cliente OpenSSH. |
| `remoteSshErrGatewayUnsupported` | Jump host mode does not support Codespaces, forced single SSH sessions, or Windows remotes. Select Automatic (recommended) instead. | O modo de bastion não é compatível com Codespaces, sessão SSH única forçada ou hosts Windows. Selecione Automático (recomendado). |
| `remoteSshErrStdioBridgeUnavailable` | The remote jump host bridge is unavailable. Run Deploy / Repair Hooks again. | A ponte remota do modo de bastion está indisponível. Execute Instalar / reparar hooks novamente. |
| `remoteSshErrWindowsOpenSshLegacy` | This Windows OpenSSH version is too old for reliable Remote SSH. Upgrade OpenSSH to 8.x or newer. | Esta versão do OpenSSH do Windows é antiga demais para um SSH remoto confiável. Atualize o OpenSSH para a 8.x ou mais recente. |
| `remoteSshErrForwardRetrying` | The previous tunnel may still be releasing the remote port. Retrying the same port automatically… | O túnel anterior pode ainda estar liberando a porta remota. Tentando a mesma porta automaticamente… |
| `remoteSshErrStdioPortInUse` | The selected remote jump host bridge port is already in use. Choose another port, run Deploy / Repair Hooks, then connect again. | A porta da ponte remota do modo de bastion já está em uso. Escolha outra porta, execute Instalar / reparar hooks e conecte novamente. |
| `remoteSshErrUnknownStrikes` | Multiple unrecognized errors in a row — please check the profile and logs. | Vários erros não reconhecidos em sequência — confira o perfil e os logs. |

## `src/session-automation-coordinator.js` (4 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `sessionAutomationRequestUnavailable` | Session automation is no longer available for this request. | A automação de sessão não está mais disponível para este pedido. |
| `sessionAutomationLimitReached` | Session automation limit reached. Revoke an old session override in Dashboard. | Limite de automação de sessão atingido. Revogue uma exceção antiga no painel. |
| `sessionAutomationChangedRetry` | The session automation setting changed. Please try again. | A configuração de automação da sessão mudou. Tente de novo. |
| `sessionAutomationRequestExpired` | This permission request is no longer active. | Este pedido de permissão não está mais ativo. |

## `src/session-focus-unavailable.js` (5 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `sessionFocusUnavailableWebui` | This WebUI session does not have a local terminal window to focus. | Esta sessão de WebUI não tem uma janela de terminal local para focar. |
| `sessionFocusUnavailableCodexProfile` | Clawd cannot select a Codex account for this session. Switch to this profile in Codex first. | O Clawd não pode selecionar a conta do Codex desta sessão. Troque para este perfil no Codex primeiro. |
| `sessionFocusUnavailableRemote` | This session is remote, so its terminal cannot be focused on this computer. | Esta sessão é remota, então o terminal dela não pode receber foco neste computador. |
| `sessionFocusUnavailableLinuxWayland` | Clawd cannot bring terminal windows to the front on this Wayland desktop. | O Clawd não consegue trazer janelas de terminal para a frente neste desktop Wayland. |
| `sessionFocusUnavailableMissingTerminalInfo` | This session did not provide terminal window information. | Esta sessão não informou os dados da janela de terminal. |

## `src/session-hud-renderer.js` (27 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `sessionJustNow` | just now | agora mesmo |
| `sessionHudElapsedSec` | {n}s ago | há {n}s |
| `sessionHudElapsedMinSec` | {m}m {s}s ago | há {m}min {s}s |
| `sessionMinAgo` | {n}m ago | há {n}min |
| `sessionHrAgo` | {n}h ago | há {n}h |
| `sessionThinking` | Thinking | Pensando |
| `sessionWorking` | Working | Trabalhando |
| `sessionExecuting` | Handling tools | Processando ferramentas |
| `sessionJuggling` | Juggling | Fazendo malabarismo |
| `sessionSweeping` | Compacting | Compactando |
| `sessionNotification` | Waiting | Aguardando |
| `sessionWorktree` | Worktree | Worktree |
| `sessionRecovered` | Recovered | Recuperada |
| `sessionBadgeInterrupted` | Interrupted | Interrompida |
| `sessionBadgeRunning` | Running | Em execução |
| `sessionBadgeDone` | Done | Concluída |
| `sessionBadgeIdle` | Idle | Ociosa |
| `sessionHudContextUsageTooltip` | Context: {used} / {limit} tokens ({percent}%) | Contexto: {used} / {limit} tokens ({percent}%) |
| `sessionHudContextUsageTooltipUnknownLimit` | Context: {used} tokens | Contexto: {used} tokens |
| `sessionOpenFolderFailed` | Could not open folder: {reason} | Não foi possível abrir a pasta: {reason} |
| `sessionOpenFolderUnavailable` | This folder is no longer available. | Esta pasta não está mais disponível. |
| `dashboardOpenFolder` | Open Folder | Abrir pasta |
| `sessionClaudeProfile` | Claude profile | Perfil do Claude |
| `codexPlanProgress` | Plan {completed}/{total} · {percent}% | Plano {completed}/{total} · {percent}% |
| `sessionHudOtherActive` | {n} other active | mais {n} em atividade |
| `sessionHudUnpinTooltip` | Unpin HUD | Desafixar o HUD |
| `sessionHudPinTooltip` | Pin HUD | Fixar o HUD |

## `src/session-status-badge-renderer.js` (2 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `sessionHudStatusAttention` | Input needed. Open the Dashboard | Uma sessão precisa de resposta. Abrir painel |
| `sessionStatusBadgeDoneTooltip` | New completion. Open the Dashboard | Uma sessão foi concluída. Abrir painel |

## `src/settings-actions.js` (3 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `miniMode` | Mini Mode | Modo mini |
| `hideBubbles` | Hide Bubbles | Ocultar balões |
| `autoUpdateCheck` | Automatically check for updates | Verificar atualizações automaticamente |

## `src/settings-agent-order.js` (5 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `eventSourceLogPoll` | Log poll | Leitura de log |
| `eventSourcePlugin` | Plugin | Plugin |
| `eventSourceExtension` | Extension | Extensão |
| `eventSourceCustomHttp` | Custom HTTP | HTTP personalizado |
| `eventSourceHook` | Hook | Hook |

## `src/settings-companions.js` (12 textos)

Componentes: `buildSettingsSelect`×2, `buildTextInput`×2, `buildSizeSliderSubrow`×2, `buildPetRows`×2, `buildButton`×3, `buildSwitch`×2, `buildSection`×1

| Chave | Inglês | pt-BR |
|---|---|---|
| `toastSaveFailed` | Couldn't save: | Não foi possível salvar: |
| `companionDisplayOn` | Display on | Exibir em |
| `companionPrimary` | Main Pet | Mascote principal |
| `companionName` | Pet Name | Nome do mascote |
| `rowSize` | Size | Tamanho |
| `rowSizeResetTitle` | Reset to default size | Voltar ao tamanho padrão |
| `themeTitle` | Theme | Tema |
| `companionVisible` | Show pet | Mostrar mascote |
| `companionDelete` | Delete | Excluir |
| `companionsTitle` | Multiple Pets | Vários mascotes |
| `companionsDesc` | Place extra pets on your desk to show working, done, and waiting states per tool. | Adicione mascotes à área de trabalho para ver quando cada ferramenta está trabalhando, terminou ou está aguardando. |
| `companionCreate` | Add Pet | Adicionar mascote |

## `src/settings-doctor-modal.js` (61 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `doctorStatusUnknown` | Unknown | Desconhecido |
| `doctorStatusCritical` | Critical | Crítico |
| `doctorStatusWarning` | Warning | Aviso |
| `doctorStatusPass` | OK | OK |
| `doctorCheckPrefsReadability` | Preferences readability | Leitura das preferências |
| `doctorCheckLocalServer` | Local server | Servidor local |
| `doctorCheckAgentIntegrations` | Agent integrations | Integrações de agentes |
| `doctorCheckPermissionBubbles` | Permission bubbles | Balões de permissão |
| `doctorCheckFeishuApproval` | Feishu/Lark remote approval | Aprovação remota Feishu/Lark |
| `doctorCheckTheme` | Theme | Tema |
| `doctorCheckRemoteSshIngress` | Remote SSH ingress | Ingress do SSH remoto |
| `doctorCheckRemoteSshIsolation` | Remote SSH isolation boundary | Fronteira de isolamento do SSH remoto |
| `doctorCheckUnknown` | Check | Verificação |
| `doctorStatusInfo` | Info | Info |
| `doctorConnectionTesting` | Waiting {seconds}s | Aguardando {seconds}s |
| `doctorConnectionIdle` | Not tested | Não testada |
| `doctorConnectionHttpVerified` | HTTP path verified | Caminho HTTP verificado |
| `doctorConnectionHttpDropped` | HTTP works, events dropped | O HTTP funciona, mas os eventos foram descartados |
| `doctorConnectionHttpBlocked` | HTTP blocked | HTTP bloqueado |
| `doctorConnectionHooksNeedReview` | Codex hooks need review | Os hooks do Codex precisam de revisão |
| `doctorConnectionNoActivity` | No activity | Nenhuma atividade |
| `doctorConnectionError` | Connection test failed | O teste de conexão falhou |
| `doctorConnectionHooksNeedReviewHint` | Codex activity was detected, but Clawd's Codex hooks have not been reviewed yet, so the HTTP path cannot be evaluated. Run /hooks in Codex CLI, review the Clawd hooks, then run the test again. A separate firewall or proxy issue can only be checked after that. | Foi detectada atividade de uma sessão do Codex, mas os hooks do Codex do Clawd ainda não foram revisados, então não é possível avaliar o caminho HTTP. No Codex CLI, execute /hooks, revise os hooks do Clawd e rode o teste de novo. Um possível problema separado de firewall ou proxy só poderá ser verificado depois disso. |
| `doctorConnectionNoActivityHint` | No agent hook traffic reached Clawd during the test. If you haven't enabled an agent yet, enable or install one in Settings, then send a message from that agent and run the test again. | Nenhum tráfego de hook de agente chegou ao Clawd durante o teste. Se você ainda não ativou nenhum agente, ative ou instale um nas configurações, envie uma mensagem por ele e rode o teste de novo. |
| `doctorConnectionInstruction` | Send a message in any AI coding agent, then come back after the countdown. | Envie uma mensagem em qualquer agente de programação com IA e volte aqui depois da contagem regressiva. |
| `doctorRestarting` | Restarting | Reiniciando |
| `doctorFixing` | Fixing | Corrigindo |
| `doctorRestartButton` | Restart Clawd | Reiniciar o Clawd |
| `doctorFix` | Fix | Corrigir |
| `doctorRestartConfirmTitle` | Restart Clawd? | Reiniciar o Clawd? |
| `doctorFixConfirmCodexTitle` | Enable Codex hooks? | Ativar os hooks do Codex? |
| `doctorRestartConfirmDetail` | Clawd will close and reopen. In-flight requests from your AI coding agents will be dropped. The Doctor window will close as part of the restart. | O Clawd vai fechar e abrir de novo. Os pedidos em andamento dos seus agentes de programação com IA serão descartados. A janela do Doctor fecha junto com o reinício. |
| `doctorFixConfirmCodexDetail` | This repair will change your Codex config and set [features].hooks = true. Clawd will not make that change unless you confirm it here. | Este reparo vai alterar a sua configuração do Codex e definir [features].hooks = true. O Clawd não faz essa mudança sem a sua confirmação aqui. |
| `doctorRestartConfirmAction` | Restart now | Reiniciar agora |
| `doctorFixConfirmCodexAction` | Enable and repair | Ativar e reparar |
| `doctorFixConfirmCancel` | Cancel | Cancelar |
| `doctorLastCheckedAt` | fn:(time) => `Checked ${time}` | fn:(time) => `Verificado ${time}` |
| `doctorAgentSummaryAttention` | fn:(count) => `${count} need attention` | fn:(count) => `${count} ${count === 1 ? "precisa" : "precisam"} de atenção` |
| `doctorAgentSummaryNeedsAttention` | need attention | precisa(m) de atenção |
| `doctorAgentSummaryOk` | fn:(count) => `${count} OK` | fn:(count) => `${count} OK` |
| `doctorAgentSummarySkipped` | fn:(count) => `${count} skipped` | fn:(count) => `${count} ${count === 1 ? "ignorado" : "ignorados"}` |
| `doctorAgentSummaryNoneActive` | No active integrations | Nenhuma integração ativa |
| `doctorNoResult` | No diagnostic result yet. | Nenhum resultado de diagnóstico ainda. |
| `doctorConnectionTitle` | Test connection | Testar a conexão |
| `doctorTitle` | Clawd Doctor | Clawd Doctor |
| `doctorIssueCount` | {count} issues | {count} problema(s) |
| `doctorClose` | Close | Fechar |
| `doctorPrivacy` | Privacy notice: this report is generated locally. Clawd does not upload data. User paths and secrets are redacted before copying. | Aviso de privacidade: este relatório é gerado localmente. O Clawd não envia dados para lugar nenhum. Caminhos de usuário e segredos são omitidos antes da cópia. |
| `doctorCopyReport` | Copy diagnostic report | Copiar o relatório de diagnóstico |
| `doctorOpenLog` | Open debug log | Abrir o log de depuração |
| `doctorTestConnection` | Test connection | Testar a conexão |
| `doctorRerun` | Re-run checks | Rodar as verificações de novo |
| `doctorCopied` | Diagnostic report copied | Relatório de diagnóstico copiado |
| `doctorCopyFailed` | Could not copy diagnostic report. | Não foi possível copiar o relatório de diagnóstico. |
| `doctorOpenLogFailed` | Could not open debug log. | Não foi possível abrir o log de depuração. |
| `doctorOpenLogOpened` | Debug log opened | Log de depuração aberto |
| `doctorFixFailed` | Could not repair this issue. | Não foi possível reparar este problema. |
| `doctorFixApplied` | Repair finished. | Reparo concluído. |
| `codexHookReviewReminder` | Next step: open Codex CLI and run /hooks to review and activate the new hooks (Codex requires this before they fire). | Próximo passo: abra o Codex CLI e rode /hooks para revisar e ativar os novos hooks (o Codex exige isso antes de eles dispararem). |
| `doctorRunFailed` | Could not run diagnostic checks. | Não foi possível rodar as verificações de diagnóstico. |
| `doctorSidebarLabel` | Doctor | Doctor |

## `src/settings-renderer.js` (17 textos)

Componentes: `buildTabs`×1

| Chave | Inglês | pt-BR |
|---|---|---|
| `sidebarGeneral` | General | Geral |
| `sidebarPet` | Pet | Pet |
| `sidebarNotifications` | Notifications | Notificações |
| `sidebarSessions` | Sessions | Sessões |
| `sidebarPermissions` | Permissions & approval | Permissões e aprovação |
| `sidebarAgents` | AI Coding Tools | Ferramentas de IA para código |
| `sidebarRemoteSsh` | SSH Hosts | Hosts SSH |
| `sidebarDiscordPresence` | Discord Presence | Presença no Discord |
| `sidebarTheme` | Theme | Tema |
| `sidebarAnimOverrides` | Animation & Sound | Animação e som |
| `sidebarShortcuts` | Shortcuts | Atalhos |
| `sidebarRecap` | Footprints | Rastros |
| `sidebarAbout` | About | Sobre |
| `settingsWindowTitle` | Clawd Settings | Configurações do Clawd |
| `sidebarSoon` | Soon | Em breve |
| `placeholderTitle` | Coming soon | Em breve |
| `placeholderDesc` | This panel will land in a future Clawd release. The plan lives in docs/plans/plan-settings-panel.md. | Este painel vai chegar numa versão futura do Clawd. O plano está em docs/plans/plan-settings-panel.md. |

## `src/settings-tab-about.js` (35 textos)

Componentes: `buildUpdateErrorCard`×2, `buildButton`×1, `buildAboutLinkRow`×3, `buildSwitch`×1

| Chave | Inglês | pt-BR |
|---|---|---|
| `aboutUpdateErrorTitle` | Update check failed | A verificação de atualizações falhou |
| `aboutUpdateErrorClose` | Close error | Fechar o erro |
| `aboutUpdateErrorFallback` | Clawd could not check for updates. | O Clawd não conseguiu verificar as atualizações. |
| `aboutUpdateErrorNextStep` | Suggested fix (for reference only): | Sugestão de correção (apenas para referência): |
| `aboutUpdateErrorDetails` | Technical details | Detalhes técnicos |
| `aboutUpdateErrorCode` | Error code | Código do erro |
| `aboutUpdateErrorPhase` | Phase | Fase |
| `aboutUpdateErrorCopy` | Copy error information | Copiar as informações do erro |
| `aboutUpdateErrorCopied` | Copied | Copiado |
| `aboutUpdateErrorCopyFailed` | Copy failed | Falha ao copiar |
| `aboutEasterEggToast` | 🦀 Coding shouldn't feel lonely. — Ruller_Lulu / 鹿鹿 | 🦀 Programar não deveria ser solitário. — Ruller_Lulu / 鹿鹿 |
| `aboutCleanupSuccess` | Removed {removed} item(s) from {affected} integration(s). Failed: {failed}. | {removed} item(ns) removido(s) de {affected} integração(ões). Falhas: {failed}. |
| `aboutCleanupKiroNote` | Kiro clawd.json is kept; only hook entries were removed. | O clawd.json do Kiro foi mantido; só as entradas de hook foram removidas. |
| `aboutCleanupButton` | Remove Clawd integrations… | Remover as integrações do Clawd… |
| `aboutCleanupRunning` | Removing integrations… | Removendo as integrações… |
| `aboutCleanupFailed` | Integration cleanup failed | A limpeza das integrações falhou |
| `aboutCleanupConfirmTitle` | Remove Clawd integrations? | Remover as integrações do Clawd? |
| `aboutCleanupConfirmDetail` | This removes Clawd hooks/plugins from local agents and marks all agent integrations as uninstalled and disabled in Clawd. Agent apps and user configs are not deleted. | Isso remove os hooks e plugins do Clawd dos agentes locais e marca todas as integrações de agente como desinstaladas e desativadas no Clawd. Os apps dos agentes e as configurações do usuário não são apagados. |
| `aboutCleanupConfirmCancel` | Cancel | Cancelar |
| `aboutCleanupConfirmAction` | Remove integrations | Remover as integrações |
| `aboutTagline` | A desktop companion for your AI coding journey. | Um companheiro de mesa para a sua jornada de programação com IA. |
| `aboutMaintainersLabel` | Maintainers | Mantenedores |
| `aboutContributorsLabel` | Contributors | Contribuidores |
| `aboutFooter` | Clawd is open source. Built with care by the community. | O Clawd é open source. Feito com carinho pela comunidade. |
| `aboutVersionLabel` | Version | Versão |
| `aboutUpdateAvailableHint` | Update available: v{version} | Atualização disponível: v{version} |
| `aboutCheckingForUpdates` | Checking... | Verificando... |
| `aboutCheckForUpdates` | Check for Updates | Verificar atualizações |
| `aboutDownloadingUpdate` | Downloading {percent}% | Baixando {percent}% |
| `autoUpdateCheck` | Automatically check for updates | Verificar atualizações automaticamente |
| `autoUpdateCheckDescription` | Quietly checks GitHub every 12 hours. Only notifies you when a new version is available. | Consulta o GitHub silenciosamente a cada 12 horas. Só avisa quando há uma versão nova. |
| `toastSaveFailed` | Couldn't save: | Não foi possível salvar: |
| `aboutRepositoryLabel` | Repository | Repositório |
| `aboutLicenseLabel` | License | Licença |
| `aboutAuthorLabel` | Made by | Feito por |

## `src/settings-tab-agents.js` (228 textos)

Componentes: `buildButton`×34, `buildAgentSubtabRow`×2, `buildSection`×4, `buildAgentRows`×3, `buildDetectedSection`×2, `buildUnavailableSection`×2, `buildCustomToolsSection`×2, `buildEmptyDetectedRow`×2, `buildAgentGroup`×3, `buildTextInput`×5, `buildCollapsibleGroup`×2, `buildTabs`×1, `buildCustomToolResultRows`×2, `buildCustomToolResultRow`×2, `buildClaudeHookManagementRows`×2, `buildSwitchRow`×5, `buildClaudeConfigDirRows`×2, `buildSettingRow`×7, `buildClaudeConfigDirRow`×1, `buildAgentMasterRow`×2, `buildAgentDetailRows`×2, `buildAgentDiscoverRows`×2, `buildAgentSwitchRow`×8, `buildAgentInstanceRows`×3, `buildDshNoticeRow`×2, `buildAgentIntegrationActionButton`×3, `buildCustomAgentInfoRows`×2, `buildCodexApprovalRoutingRow`×2, `buildCodexInterceptApprovalsRow`×2, `buildAgentTextInputRow`×2, `buildKimiQuotaRows`×2, `buildDeepseekBalanceRows`×2, `buildAgentDetailGroup`×8, `buildCustomRemoveButton`×2, `buildKimiQuotaCard`×2, `buildWslInstanceRow`×2, `buildSwitch`×2

| Chave | Inglês | pt-BR |
|---|---|---|
| `agentInstallSkippedDetectorGeneric` | local files | arquivos locais |
| `agentInstallSkippedDetectorDesktopApp` | desktop app installation | instalação do app de desktop |
| `agentInstallSkippedDetectorCommand` | CLI command on PATH | comando CLI no PATH |
| `agentInstallSkippedDetectorParentDir` | local data folder | pasta de dados local |
| `agentInstallSkippedDetectorCustomPath` | configured path | caminho configurado |
| `agentInstallSkippedTargetWebNotUsed` | not in use | não utilizado |
| `agentInstallSkippedTargetDesktopUninitialized` | profile not initialized | perfil não inicializado |
| `agentInstallSkippedTargetDesktopNotInstalled` | app not installed | aplicativo não instalado |
| `dshNoticeLine` | {profile}: {text} | {profile}: {text} |
| `agentInstallSkippedDshDesktopUninitialized` | Open the DeepSeek Harness desktop app once to initialize its profile, then try Install again. | Abra o aplicativo de desktop DeepSeek Harness uma vez para inicializar o perfil dele e tente instalar novamente. |
| `agentInstallSkippedInstallerNotFound` | Clawd detected this tool locally, but the installer did not find an active profile or CLI to attach to. | O Clawd detectou esta ferramenta localmente, mas o instalador não encontrou um perfil ativo ou CLI para conectar. |
| `agentInstallSkippedDetectedSource` | Detected via: {source} | Detectado via: {source} |
| `agentIntegrationInstallSkipped` | No local installation was found for {agents}. Nothing changed. | Nenhuma instalação local foi encontrada para {agents}. Nada foi alterado. |
| `agentIntegrationInstallSkippedDetectorConflict` | Detected locally, but installer skipped {agents}: {detail} | Detectado localmente, mas o instalador ignorou {agents}: {detail} |
| `agentIntegrationInstallSkippedWithReason` | {agents} skipped: {detail} | {agents} ignorado: {detail} |
| `dshNoticeAcknowledge` | Got it | Entendi |
| `agentsTitle` | AI Coding Tools | Ferramentas de IA para código |
| `agentsSubtitle` | Once connected, the pet follows the tool's work and shows its approvals. Expand a card to tune it. | Depois de conectado, o pet acompanha o trabalho da ferramenta e mostra as aprovações dela. Expanda um cartão para ajustar. |
| `agentsEmpty` | No agents registered. | Nenhum agente registrado. |
| `agentsConnectedEmpty` | No AI is connected yet. Pick one under Discover and add. | Nenhuma IA conectada ainda. Escolha uma em Descobrir e adicionar. |
| `agentSectionRecommended` | Detected locally | Detectados localmente |
| `agentIntegrationWorking` | Working... | Processando... |
| `agentInstallAllDetected` | Install all | Instalar tudo |
| `agentDetectedEmpty` | No unconnected tools detected. | Nenhuma ferramenta não conectada detectada. |
| `agentSearchPlaceholder` | Search | Buscar |
| `agentSectionUnavailable` | More supported tools | Outras ferramentas compatíveis |
| `agentListSeparator` | , | , |
| `customToolDetectionNotExecutable` | Not executable | Não executável |
| `customToolDetectionNotFile` | Not a file | Não é um arquivo |
| `customToolDetectionMissing` | Path missing | Caminho inexistente |
| `agentsSubtabConnected` | Connected | Conectados |
| `agentsSubtabDiscover` | Discover and add | Descobrir e adicionar |
| `customToolRescan` | Rescan | Varrer de novo |
| `customToolScanStatusScanning` | Scanning... | Varrendo... |
| `customToolScanStatusFailed` | Scan failed | A varredura falhou |
| `customToolDiscoveryTitle` | Add a tool Clawd doesn't know yet | Adicionar uma ferramenta que o Clawd ainda não conhece |
| `rowCustomToolsDiscoveryPathsDesc` | Pick its install folder; once recognized it is registered as a state-only tool: the pet follows it, but cannot handle its approvals. | Escolha a pasta de instalação; quando reconhecida, ela é registrada como ferramenta somente de estado: o pet acompanha, mas não trata as aprovações. |
| `customToolManualAdd` | Choose install folder… | Escolher pasta de instalação… |
| `agentInstanceScanWsl` | Scan WSL | Varrer o WSL |
| `agentInstanceScanWslDesc` | Re-scan WSL distros for agent installations | Varre de novo as distros do WSL em busca de instalações do agente |
| `agentInstanceScanning` | Scanning... | Varrendo... |
| `customToolScanStatusIdle` | Not scanned | Não varrido |
| `customToolScanStatusComplete` | Last scanned at {time} | Última varredura às {time} |
| `toastSaveFailed` | Couldn't save: | Não foi possível salvar: |
| `customToolNotRecognized` | No launchable application found | Nenhuma aplicação executável encontrada |
| `customToolDetectionPending` | Detection will update after the next scan. | A detecção será atualizada na próxima varredura. |
| `customToolAdd` | Register | Registrar |
| `customToolAdded` | Registered | Registrado |
| `customToolRemovePath` | Remove path | Remover caminho |
| `agentCleanupHintTitle` | Review missing local agents | Revisar os agentes locais ausentes |
| `agentCleanupHintDesc` | Clawd is connected to {agents}, but no matching local installation was detected. Remove the Clawd-managed integration to stop startup sync and event entry for those agents. | O Clawd está conectado a {agents}, mas nenhuma instalação local correspondente foi detectada. Remova a integração gerenciada pelo Clawd para interromper a sincronização na inicialização e a entrada de eventos desses agentes. |
| `agentCleanupHintRemove` | Uninstall these integrations | Desinstalar estas integrações |
| `agentCleanupHintDismiss` | Keep for now | Manter por enquanto |
| `toastAgentInstallHintPartial` | {success} installed, {failed} failed: {message} | {success} instalada(s), {failed} com falha: {message} |
| `toastAgentInstallHintPartialSkippedDetailed` | {success} installed. Skipped {agents} (see details below). | {success} instalada(s). {agents} ignorado(s) (veja os detalhes abaixo). |
| `toastAgentInstallHintPartialSkipped` | {success} installed. Skipped {agents} because no local installation was found. | {success} instalada(s). {agents} ignorado(s) porque nenhuma instalação local foi encontrada. |
| `toastAgentInstallHintInstalled` | Recommended integrations installed. | Integrações recomendadas instaladas. |
| `toastAgentInstallHintSkippedDetailed` | Skipped {agents}. See details under each tool. | {agents} ignorado(s). Veja os detalhes abaixo de cada ferramenta. |
| `toastAgentInstallHintSkipped` | No local installation was found for {agents}. Nothing changed. | Nenhuma instalação local foi encontrada para {agents}. Nada foi alterado. |
| `toastAgentCleanupHintPartial` | {success} removed, {failed} failed: {message} | {success} removida(s), {failed} com falha: {message} |
| `toastAgentCleanupHintRemoved` | Missing integrations removed. | Integrações ausentes removidas. |
| `claudeHooksDisableConfirmTitle` | Turn off automatic Claude hook management? | Desligar o gerenciamento automático dos hooks do Claude? |
| `claudeHooksDisableConfirmDetail` | If you only turn management off, the Claude hooks already installed in ~/.claude/settings.json will stay in place. Start with Claude Code will be kept for later re-enable. | Se você apenas desligar o gerenciamento, os hooks do Claude já instalados no ~/.claude/settings.json continuam no lugar. A opção Iniciar com o Claude Code será mantida para você reativar depois. |
| `claudeHooksDisableConfirmKeep` | Keep automatic management | Manter o gerenciamento automático |
| `claudeHooksDisableConfirmDisableOnly` | Disable automatic management only | Desativar apenas o gerenciamento automático |
| `claudeHooksDisableConfirmDisconnect` | Disable and remove installed hooks | Desativar e remover os hooks instalados |
| `rowManageClaudeHooks` | Manage hooks automatically | Gerenciar hooks automaticamente |
| `rowManageClaudeHooksDesc` | Checks at launch and restores the hooks if another tool overwrote a Claude settings.json. Turning it off only stops the automatic management; installed hooks stay until you uninstall. | Verifica na inicialização e restaura os hooks se outra ferramenta sobrescrever Claude settings.json. Desligar só interrompe o gerenciamento automático; os hooks instalados permanecem até você desinstalar. |
| `rowStartWithClaude` | Start with Claude Code | Iniciar com o Claude Code |
| `rowStartWithClaudeDesc` | Launches Clawd when a Claude Code session starts. | Inicia o Clawd quando uma sessão do Claude Code começa. |
| `rowStartWithClaudeDisabledDesc` | Requires automatic Claude hook management. Port changes and overwritten settings will not be reconciled while management is off. | Exige o gerenciamento automático dos hooks do Claude. Mudanças de porta e configurações sobrescritas não serão reconciliadas enquanto o gerenciamento estiver desligado. |
| `toastClaudeConfigDirAdded` | Hooks installed in the Claude config folder | Hooks instalados na pasta de configuração do Claude |
| `toastClaudeConfigDirListed` | Config folder added; hooks will be installed when the Claude Code integration is enabled | Pasta de configuração adicionada; os hooks serão instalados ao ativar a integração com o Claude Code |
| `rowClaudeConfigDirs` | Claude config folders | Pastas de configuração do Claude |
| `rowClaudeConfigDirsDesc` | Claude Code keeps each profile in its own folder (CLAUDE_CONFIG_DIR, for example ~/.claude-work). Clawd installs its hooks in every folder listed here, so sessions from all your profiles reach this pet. When more than one folder is listed, the label appears next to each session. | O Claude Code guarda cada perfil em uma pasta própria (CLAUDE_CONFIG_DIR, por exemplo ~/.claude-work). O Clawd instala os hooks em todas as pastas listadas aqui, então as sessões de todos os perfis chegam a este pet. Com mais de uma pasta, o rótulo aparece ao lado de cada sessão. |
| `claudeConfigDirAdd` | Add folder… | Adicionar pasta… |
| `claudeConfigDirPrimary` | Folder Clawd was started with | Pasta com que o Clawd foi iniciado |
| `claudeConfigDirMissing` | Folder not found | Pasta não encontrada |
| `claudeConfigDirLabelPlaceholder` | Label | Rótulo |
| `claudeConfigDirLabelAria` | Label for {dir} | Rótulo de {dir} |
| `claudeConfigDirRemove` | Remove | Remover |
| `agentDiscoverBodyNote` | Once installed, its approval and alert settings appear here. | Depois de instalado, as configurações de aprovação e alerta aparecem aqui. |
| `rowAgentEnableWithoutInstall` | Open the intake without installing local files | Abrir a entrada sem instalar arquivos locais |
| `rowAgentEnableWithoutInstallDesc` | Only for when it runs on an SSH host or in WSL and you installed the hooks yourself. | Só para quando ele roda em um host SSH ou no WSL e você mesmo instalou os hooks. |
| `dshNoticeProfileDesktop` | Desktop | Desktop |
| `dshNoticeProfileWeb` | Web | Web |
| `dshNoticeRestartRequired` | The Clawd plugin was updated. Restart DeepSeek Harness desktop to load it. | O plugin do Clawd foi atualizado. Reinicie o DeepSeek Harness desktop para carregá-lo. |
| `dshNoticeFirstInstall` | Installed in DeepSeek Harness desktop. It loads automatically while the app is open; no restart needed. | Instalado no DeepSeek Harness desktop. Ele carrega automaticamente enquanto o aplicativo está aberto; não é preciso reiniciar. |
| `dshNoticeManualCommand` | Run this in a terminal to finish. Clawd will not run it for you: | Execute isto no terminal para concluir. O Clawd não vai executar por você: |
| `dshNoticeGenerationConflict` | DeepSeek Harness moved to a new version family. The Clawd plugin keeps working. To switch it to the new family, click Uninstall and then Install here, then restart any running dsh web. | O DeepSeek Harness passou para uma nova família de versões. O plugin do Clawd continua funcionando. Para mudar para a nova família, clique em Desinstalar e depois em Instalar aqui, e reinicie qualquer dsh web em execução. |
| `dshNoticeUninstallFailed` | Not fully removed: {message} | Não foi totalmente removido: {message} |
| `dshNoticeInstallFailed` | Not installed: {message} | Não instalado: {message} |
| `dshNoticeOpenDoctor` | Open Doctor and click {fix}. | Abra o Doctor e clique em {fix}. |
| `doctorFix` | Fix | Corrigir |
| `dshNoticeCopy` | Copy | Copiar |
| `dshNoticeCopied` | Copied | Copiado |
| `traecodeEnableHint` | Enable hooks in Trae before they fire: Settings → Hooks → Enable (run mode: Sandbox). | É necessário ativar no Trae: Configurações → Hooks → Ativar (modo de execução: Sandbox). |
| `kiroDesktopEnableHint` | Kiro runs hooks only in trusted workspaces. Confirm requests in Kiro. | O Kiro executa hooks apenas em espaços de trabalho confiáveis. Confirme no Kiro. |
| `minimaxEnableHint` | If hooks do not fire, enable the Clawd plugin in MiniMax Code: run mcode plugin enable clawd-state@local or enable it in the app's plugin panel. | Se os hooks não dispararem, ative o plugin Clawd no MiniMax Code: execute mcode plugin enable clawd-state@local ou ative-o no painel de plugins do aplicativo. |
| `eventSourceLogPoll` | Log poll | Leitura de log |
| `eventSourcePlugin` | Plugin | Plugin |
| `eventSourceExtension` | Extension | Extensão |
| `eventSourceHook` | Hook | Hook |
| `agentStatusReceivesPlugin` | Receives state via plugin | Recebe o estado via plugin |
| `agentStatusReceivesExtension` | Receives state via extension | Recebe o estado via extensão |
| `agentStatusReceivesLogPoll` | Receives state by log polling | Recebe o estado por polling de log |
| `agentStatusReceivesHook` | Receives state via Hook | Recebe o estado via Hook |
| `agentStatusCustomMissing` | Executable problem: {reason} | Problema no executável: {reason} |
| `agentStatusCustom` | Registered HTTP tool · state only | Ferramenta HTTP registrada · apenas estado |
| `agentStatusPaused` | Paused · the pet no longer reacts to it | Pausado · o pet não reage mais a ele |
| `agentStatusApprovalByPet` | approvals handled by the pet | aprovações tratadas pelo pet |
| `agentStatusStateOnly` | state only, no approvals | apenas estado, sem aprovações |
| `agentStatusFixLink` | Fix it | Corrigir |
| `rowCodexNativeNotificationSound` | Sound when Codex shows its own prompt | Som quando o Codex mostra o próprio prompt |
| `rowCodexNativeNotificationSoundDesc` | Off: animation only, no sound; the completion sound still plays. | Desligado: só animação, sem som; o som de conclusão continua. |
| `rowCodexNativeNotificationSoundNote` | Off when Clawd handles all | Indisponível com tudo no Clawd |
| `rowKiroReminder` | Show a reminder when confirmation is needed | Mostrar lembrete ao precisar de confirmação |
| `rowKiroReminderDesc` | Turning this off hides reminders. Pet animation and the waiting badge still show pending confirmations. | Desativar oculta lembretes. A animação e o indicador de espera continuam ativos. |
| `rowAgentPermissions` | Permission prompts as Clawd bubbles | Pedidos de permissão como balões do Clawd |
| `rowAgentPermissionsDesc` | Off: approve in the tool's own terminal instead. | Desligado: aprove no terminal da própria ferramenta. |
| `rowAgentSubagentPermissions` | Bubbles for subagent requests too | Balões também para pedidos de subagentes |
| `rowAgentSubagentPermissionsDesc` | Off: only the main thread's requests bubble. | Desligado: só os pedidos da thread principal aparecem em balões. |
| `rowCodeBuddyCompatiblePermissionUrl` | Compatible permission Hook URL | URL de hook de permissão compatível |
| `rowCodeBuddyCompatiblePermissionUrlDesc` | Optional. Leave empty for Clawd's local endpoint. Custom URLs delegate allow/deny decisions to that endpoint; prefer https because http sends command details in clear text. | Opcional. Deixe em branco para usar o endpoint local do Clawd. URLs personalizadas delegam as decisões de permitir/negar para aquele endpoint; prefira https, porque o http envia os detalhes do comando em texto puro. |
| `rowCodeBuddyCompatiblePermissionUrlPlaceholder` | https://approval.example.test/permission | https://approval.example.test/permission |
| `rowAgentIdleAlerts` | Alert me when it waits for input | Avisar quando ele espera entrada |
| `rowAgentIdleAlertsDesc` | Bell animation + sound when the tool stops to wait for you (Claude Code fires it after ~60s idle). Permission bubbles are unaffected. | Animação de sino + som quando a ferramenta para para esperar você (o Claude Code dispara após ~60s ocioso). Os balões de permissão não são afetados. |
| `rowClaudeQuotaCollection` | Read local Claude quota and context usage | Ler cota e uso de contexto do Claude local |
| `rowClaudeQuotaCollectionDesc` | Off by default. Reads the context window and available subscription quota reported by Claude Code's statusline. If a custom statusline exists, Clawd asks for confirmation to preserve its display and collect alongside it. Turning this off restores the saved original (or removes Clawd's own statusline) and clears cached local Claude quota, while preserving Remote SSH and other providers. | Vem desativado. Lê a janela de contexto e a cota de assinatura disponível informadas pela statusline do Claude Code. Se houver uma statusline personalizada, pede confirmação para preservar sua exibição e coletar em paralelo. Ao desativar, restaura a configuração original salva (ou remove a statusline do Clawd) e limpa a cota local do Claude em cache, preservando o SSH remoto e os demais provedores |
| `rowStartWithCodex` | Start with Codex | Iniciar com o Codex |
| `rowStartWithCodexDesc` | Launches Clawd when a local Codex session starts (not SSH / WSL). | Inicia o Clawd quando uma sessão local do Codex começa (SSH / WSL não contam). |
| `rowCodexHookHealthNotify` | Warn me when the approval hook stops working | Avisar quando o hook de aprovação parar de funcionar |
| `rowCodexHookHealthNotifyDesc` | One tray notification at launch if the official approval hook is disabled or needs review; once per issue. | Uma notificação na bandeja ao iniciar se o hook oficial de aprovação estiver desativado ou precisar de revisão; uma vez por problema. |
| `agentGroupApproval` | Approvals | Aprovações |
| `agentGroupAlerts` | Alerts | Alertas |
| `agentGroupConnection` | Connection | Conexão |
| `agentGroupWsl` | WSL | WSL |
| `agentGroupQuota` | Quota | Cota |
| `agentGroupAdvanced` | Advanced | Avançado |
| `agentGroupInfo` | Info | Informações |
| `customAgentRegisteredDesc` | Connection type | Tipo de conexão |
| `customAgentRegisteredExternal` | Registered external HTTP agent (state-only) | Agente HTTP externo registrado (somente estado) |
| `customToolAgentId` | Agent ID | ID do agente |
| `customAgentStateEndpoint` | State endpoint | Endpoint de estado |
| `customAgentPayloadExample` | Minimum JSON payload | Payload JSON mínimo |
| `customAgentActivity` | Connection activity | Atividade da conexão |
| `customToolExecutable` | Executable | Executável |
| `customToolSourcePath` | Discovery source | Origem da descoberta |
| `customAgentCopy` | Copy | Copiar |
| `customAgentCopied` | Copied | Copiado |
| `agentRemoveCustomLink` | Remove {agent}… | Remover {agent}… |
| `agentDisconnectLink` | Disconnect {agent}… | Desconectar {agent}… |
| `agentRemoveCustomDetail` | Deletes this registration; Clawd stops receiving its state. | Exclui este registro; o Clawd deixa de receber o estado dele. |
| `agentDisconnectDetail` | Removes the hooks / plugin Clawd wrote into {agent}'s config; the card moves back to Discover and add. | Remove os hooks / plugin que o Clawd gravou na configuração de {agent}; o cartão volta para Descobrir e adicionar. |
| `customToolRemove` | Remove | Remover |
| `deepseekBalanceStatusError` | Balance check failed: {reason} | Falha ao consultar saldo: {reason} |
| `deepseekBalanceTitle` | Prepaid balance | Saldo pré-pago |
| `deepseekBalanceDesc` | Off by default. With your own DeepSeek key and this agent enabled, check your balance every 5 minutes. | Desativado por padrão. Com sua chave DeepSeek e esta ferramenta ativada, consulta o saldo a cada 5 minutos. |
| `deepseekBalanceManage` | Manage balance… | Gerenciar saldo… |
| `deepseekBalanceSecurity` | Clawd encrypts your key locally with the system vault and only queries api.deepseek.com. This key can also spend money through model calls. | A chave é criptografada localmente pelo cofre do sistema. O Clawd só consulta api.deepseek.com. A chave também permite gastar saldo em chamadas de modelos. |
| `deepseekBalanceKeyPlaceholder` | Paste your DeepSeek API key | Cole sua chave de API DeepSeek |
| `deepseekBalanceConnect` | Connect | Conectar |
| `deepseekBalanceReconnect` | Reconnect | Reconectar |
| `deepseekBalanceDisconnect` | Disconnect | Desconectar |
| `deepseekBalanceForget` | Forget local key | Esquecer chave local |
| `deepseekBalanceDisconnectDesc` | Disconnect stops polling and removes the coin, keeping the key. Disconnect before forgetting. Revoke the key separately in DeepSeek Console. | Desconectar interrompe as consultas e remove a moeda, mantendo a chave. Desconecte antes de esquecê-la. Revogue a chave no console DeepSeek. |
| `deepseekBalanceConsole` | Open DeepSeek API keys | Abrir chaves de API DeepSeek |
| `deepseekBalanceStatusLoading` | Checking local connection… | Verificando conexão local… |
| `deepseekBalanceReplace` | Replace key | Substituir chave |
| `deepseekBalanceForgetConfirm` | Forget the local encrypted copy? This does not revoke your key in DeepSeek Console. | Esquecer a cópia local criptografada? Isso não revoga a chave no console DeepSeek. |
| `kimiQuotaStatusUnconfigured` | Not connected. | Não conectado. |
| `kimiQuotaStatusConfiguredDisabled` | Key saved locally; quota connection is disconnected. | Key salva localmente; a conexão de cota está desativada. |
| `kimiQuotaStatusAgentDisabled` | Key connected; enable Kimi Code above to refresh quota. | Key conectada; ative o Kimi Code acima para atualizar a cota. |
| `kimiQuotaStatusSecureStorageUnavailable` | The system credential vault is unavailable, so Clawd cannot use this key. | O cofre de credenciais do sistema está indisponível; o Clawd não pode usar esta Key. |
| `kimiQuotaStatusRefreshing` | Checking Kimi quota... | Consultando a cota do Kimi... |
| `kimiQuotaStatusFresh` | Quota refreshed {time}. | Cota atualizada em {time}. |
| `kimiQuotaStatusReady` | Connected. Click Refresh for current quota. | Conectado. Clique em Atualizar para consultar a cota atual. |
| `kimiQuotaStatusError` | Kimi quota: {reason} | Cota do Kimi: {reason} |
| `kimiQuotaStatusLoading` | Checking local connection... | Verificando conexão local... |
| `kimiQuotaTitle` | Subscription quota | Cota da assinatura |
| `kimiQuotaDesc` | Connect a dedicated Kimi Code API Key to show the connected Key account's rolling 5-hour and weekly usage in Orbit and Dashboard. The usage endpoint is experimental. | Conecte uma API Key dedicada do Kimi Code para mostrar no Orbit e no Dashboard o uso móvel de 5 horas e semanal da conta dessa Key. O endpoint de uso é experimental. |
| `kimiQuotaRowConnect` | Connect Kimi key… | Conectar chave Kimi… |
| `kimiQuotaRowUnconfigured` | Not connected | Não conectado |
| `kimiQuotaRowConnected` | Connected | Conectado |
| `kimiQuotaRowDisconnected` | Disconnected, key kept locally | Desconectado, chave mantida localmente |
| `kimiQuotaRowManage` | Manage… | Gerenciar… |
| `kimiQuotaApiKeyPlaceholder` | Paste a dedicated Kimi Code API Key | Cole uma API Key dedicada do Kimi Code |
| `kimiQuotaOpenConsole` | Open Kimi Console | Abrir Kimi Console |
| `kimiQuotaConnect` | Connect | Conectar |
| `kimiQuotaSecurityWarning` | This is not a read-only key: it can call models, consume subscription quota, and may spend Extra Usage. Clawd encrypts it with the system credential vault. | Esta Key não é somente leitura: ela pode chamar modelos, consumir a cota da assinatura e gerar cobrança de Extra Usage. O Clawd a criptografa no cofre de credenciais do sistema. |
| `kimiQuotaManualOnly` | Manual-only: Clawd contacts Kimi only when you click Connect, Replace, Reconnect, or Refresh. It never refreshes in the background. | Somente manual: o Clawd acessa o Kimi apenas ao clicar em Conectar, Trocar Key, Reconectar ou Atualizar. Não há atualização em segundo plano. |
| `kimiQuotaConnectedBadge` | Connected to the Key's account | Conectado à conta da Key |
| `kimiQuotaManualOnlyBadge` | Manual-only | Somente manual |
| `kimiQuotaReplace` | Replace key | Trocar Key |
| `kimiQuotaReplaceConfirm` | Confirm replacement | Confirmar troca |
| `kimiQuotaCancel` | Cancel | Cancelar |
| `kimiQuotaDisconnect` | Disconnect | Desconectar |
| `kimiQuotaDisconnectDesc` | Stops quota checks. The encrypted Key stays stored locally for reconnecting later. | Interrompe as consultas de cota. A Key criptografada fica salva localmente para reconectar depois. |
| `kimiQuotaForgetLocal` | Forget local key | Excluir Key local |
| `kimiQuotaForgetDesc` | Deletes only Clawd's local copy. The remote Key stays valid until you revoke it in Kimi Console. | Exclui apenas a cópia local do Clawd. A Key remota continua válida até ser revogada no Kimi Console. |
| `kimiQuotaRevokeNote` | Disconnecting or forgetting only removes Clawd's local access. Revoke the still-valid key separately in Kimi Console. | Desconectar ou excluir remove apenas o acesso local do Clawd. Revogue separadamente a Key ainda válida no Kimi Console. |
| `kimiQuotaRefresh` | Refresh quota now | Atualizar cota agora |
| `kimiQuotaReconnect` | Reconnect | Reconectar |
| `kimiQuotaKeyRequired` | Paste a Kimi Code API Key first. | Cole primeiro uma API Key do Kimi Code. |
| `kimiQuotaForgetConfirm` | Forget Clawd's local encrypted copy? This does not revoke the API Key in Kimi Console. | Excluir a cópia criptografada local do Clawd? Isso não revoga a API Key no Kimi Console. |
| `customAgentLastState` | Last state event: {event} at {time} | Último evento de estado: {event} às {time} |
| `customAgentWaiting` | Waiting for first state event this run | Aguardando o primeiro evento de estado nesta execução |
| `agentInstanceDeployedBadge` | Hooks deployed | Hooks instalados |
| `agentInstancePair` | Pair | Parear |
| `agentInstancePairing` | Pairing... | Pareando... |
| `agentInstancePairedNoConnectivity` | Paired, but this distro cannot reach Clawd — WSL NAT networking does not share localhost. Set networkingMode=mirrored in .wslconfig and restart WSL. | Pareado, mas esta distro não alcança o Clawd — a rede NAT do WSL não compartilha o localhost. Defina networkingMode=mirrored no .wslconfig e reinicie o WSL. |
| `agentInstancePaired` | Paired successfully | Pareado com sucesso |
| `agentInstanceUnpair` | Unpair | Desparear |
| `agentInstanceUnpairing` | Unpairing... | Despareando... |
| `agentInstanceUnpaired` | Unpaired | Despareado |
| `rowCodexApprovalRouting` | Approval handling | Como as aprovações são tratadas |
| `rowCodexApprovalRoutingAutoDesc` | Codex keeps what it can handle itself. Local requests that need you show up in Clawd. On a remote machine, requests your "Permission request handling" setting can approve right away are approved by Clawd. The rest go back to Codex on that machine, with a heads-up in Clawd. | O Codex cuida do que consegue resolver sozinho. Pedidos locais que precisam da sua confirmação aparecem no Clawd. Em outro computador, o Clawd aprova o que a configuração "Tratamento dos pedidos de permissão" puder liberar de imediato. O restante volta ao Codex daquele computador, com um aviso no Clawd. |
| `rowCodexApprovalRoutingInterceptDesc` | All Codex approvals now go to Clawd first (see Advanced below). | Agora todas as aprovações do Codex passam primeiro pelo Clawd (veja Avançado abaixo). |
| `rowCodexInterceptApprovals` | Send every approval to Clawd | Enviar todas as aprovações ao Clawd |
| `rowCodexInterceptApprovalsDesc` | Clawd answers first, which can block Codex's "Approve for me". Bubble switches and "Permission request handling" still apply. Switching mid-chat may leave pending prompts in Codex. A new chat picks it up. | O Clawd responde primeiro, o que pode bloquear o "Approve for me" do Codex. Os controles de balões e a configuração "Tratamento dos pedidos de permissão" continuam valendo. Ao mudar durante uma conversa, pedidos pendentes podem continuar no Codex. A mudança passa a valer em uma nova conversa. |
| `agentIntegrationUninstall` | Uninstall | Desinstalar |
| `agentIntegrationInstall` | Install | Instalar |
| `agentIntegrationUninstallConfirmTitle` | Uninstall integration | Desinstalar integração |
| `agentIntegrationUninstallConfirm` | Uninstall this Clawd-managed integration? Only Clawd-managed hooks, plugins, or extensions will be removed. | Desinstalar esta integração gerenciada pelo Clawd? Só serão removidos os hooks, plugins ou extensões gerenciados pelo Clawd. |
| `agentIntegrationUninstallCancel` | Cancel | Cancelar |
| `toastAgentIntegrationUninstalled` | Integration uninstalled. | Integração desinstalada. |
| `toastAgentIntegrationInstalled` | Integration installed. | Integração instalada. |
| `toastAgentCustomSaved` | Custom agent setting saved. | Configuração de agente personalizado salva. |

## `src/settings-tab-anim-map.js` (14 textos)

Componentes: `buildAnimMapRow`×2, `buildSwitch`×1, `buildSection`×1

| Chave | Inglês | pt-BR |
|---|---|---|
| `animMapErrorLabel` | Error flash | Piscada de erro |
| `animMapErrorDesc` | The shake animation when a tool call fails. | A animação de tremida quando uma chamada de ferramenta falha. |
| `animMapNotificationLabel` | Notification | Notificação |
| `animMapNotificationDesc` | The bell animation for permission requests and elicitations. | A animação do sino para pedidos de permissão e perguntas. |
| `animMapSweepingLabel` | Context sweep | Varrida de contexto |
| `animMapSweepingDesc` | The broom animation during PreCompact / context clearing. | A animação da vassoura durante o PreCompact / a limpeza de contexto. |
| `animMapAttentionLabel` | Task complete (happy) | Tarefa concluída (feliz) |
| `animMapAttentionDesc` | The happy bounce when the agent finishes a turn (Stop). | O pulinho feliz quando o agente termina um turno (Stop). |
| `animMapCarryingLabel` | Worktree carry | Carregando worktree |
| `animMapCarryingDesc` | The carrying animation when a worktree is created. | A animação de carregar quando uma worktree é criada. |
| `animMapSubtitle` | Silence individual interrupt animations. Events still fire — Clawd just skips the visual and sound for the selected states. | Silencie animações de interrupção individuais. Os eventos continuam disparando — o Clawd só pula o visual e o som dos estados selecionados. |
| `animMapSemanticsNote` | Disable = no visual + no sound. Permission bubbles, sessions, and terminal focus still work. | Desativar = sem visual e sem som. Os balões de permissão, as sessões e o foco do terminal continuam funcionando. |
| `animMapResetAll` | Reset all | Redefinir tudo |
| `toastAnimMapResetOk` | Animation and sound overrides cleared. | Personalizações de animação e som limpas. |

## `src/settings-tab-anim-overrides.js` (73 textos)

Componentes: `buildIdleVisualPickerRow`×2, `buildSettingsSelect`×1, `buildAnimOverrideSection`×2, `buildAnimOverrideRow`×2, `buildSoundOverridesSection`×2, `buildSubtabSwitcher`×2, `buildTabs`×1, `buildSoundOverrideRow`×2, `buildAnimOverrideSliderRow`×5

| Chave | Inglês | pt-BR |
|---|---|---|
| `animOverridesOverriddenTooltip` | Modified from default | Alterado em relação ao padrão |
| `toastSaveFailed` | Couldn't save: | Não foi possível salvar: |
| `animReactionDrag` | Drag (held) | Arrastar (segurando) |
| `animReactionClickLeft` | Poke (left) | Cutucar (esquerda) |
| `animReactionClickRight` | Poke (right) | Cutucar (direita) |
| `animReactionAnnoyed` | Annoyed (rapid poke) | Irritado (cutucadas rápidas) |
| `animReactionDouble` | Double-tap | Toque duplo |
| `animOverridesSectionIdle` | Idle | Ocioso |
| `animOverridesSectionWork` | Work | Trabalho |
| `animOverridesSectionInterrupts` | Interrupts | Interrupções |
| `animOverridesSectionSleep` | Sleep | Sono |
| `animOverridesSectionMini` | Mini Mode | Modo mini |
| `animOverridesSectionReactions` | Reactions | Reações |
| `animOverridesSectionIdleTracked` | Cursor-follow idle | Ocioso seguindo o cursor |
| `animOverridesSectionIdleAnimated` | Idle random pool | Pool aleatório de ociosidade |
| `animOverridesSectionIdleStatic` | Single static idle | Ociosidade estática única |
| `animOverridesSectionSleepFull` | Full sleep sequence | Sequência completa de sono |
| `animOverridesSectionSleepDirect` | Direct sleep only | Apenas sono direto |
| `animIdleVisualThemeDefault` | Theme default | Padrão do tema |
| `animIdleVisualLabel` | Default idle animation | Animação de ociosidade padrão |
| `animIdleVisualDesc` | Which look the pet rests in while idle. Agent activity, sleep, and reactions still take over as usual. Non-default visuals do not track the cursor with their eyes or get dizzy when you circle the cursor around the pet. | Com que aparência o pet descansa enquanto está ocioso. A atividade do agente, o sono e as reações continuam assumindo normalmente. Visuais que não são o padrão não seguem o cursor com os olhos nem ficam tontos quando você gira o cursor em volta do pet. |
| `themeThumbMissing` | 🎭 | 🎭 |
| `animOverridesLoading` | Loading animation and sound overrides… | Carregando as personalizações de animação e som… |
| `animOverridesTitle` | Animation & Sound | Animação e som |
| `animOverridesSubtitle` | Swap per-card animation files, adjust fade / return timing, and replace the theme's sound effects. | Troque os arquivos de animação de cada card, ajuste os tempos de fade e retorno e substitua os efeitos sonoros do tema. |
| `animOverridesSubtabMap` | On / off | Liga / desliga |
| `animOverridesSubtabAnimations` | Animations | Animações |
| `animOverridesSubtabSounds` | Sounds | Sons |
| `soundOverridesLabelComplete` | Task complete (complete) | Tarefa concluída (complete) |
| `soundOverridesLabelConfirm` | Permission prompt (confirm) | Pedido de permissão (confirm) |
| `soundOverridesOverriddenTooltip` | Overridden | Substituído |
| `soundOverridesPreview` | Play | Tocar |
| `soundOverridesChangeFile` | Choose file… | Escolher arquivo… |
| `soundOverridesReset` | Reset to default | Voltar ao padrão |
| `soundOverridesSectionTitle` | Sound effects | Efeitos sonoros |
| `soundOverridesSectionSubtitle` | Replace the theme's audio files. Picked files are copied into a per-theme overrides folder. | Substitua os arquivos de áudio do tema. Os arquivos escolhidos são copiados para uma pasta de personalizações por tema. |
| `soundOverridesEmpty` | This theme declares no sound effects. | Este tema não declara efeitos sonoros. |
| `soundOverridesOpenDir` | Open overrides folder | Abrir a pasta de personalizações |
| `animOverridesCurrentTheme` | Current theme | Tema atual |
| `animOverridesReplacementConfig` | Animation override settings | Configurações de substituição de animação |
| `animOverridesOpenThemeTab` | Open Theme tab | Abrir a aba Tema |
| `animOverridesOpenAssets` | Open assets folder | Abrir a pasta de assets |
| `animOverridesImport` | Import config… | Importar configuração… |
| `animOverridesExport` | Export config… | Exportar configuração… |
| `animOverridesResetAll` | Restore theme defaults | Restaurar os padrões do tema |
| `toastAnimMapResetOk` | Animation and sound overrides cleared. | Personalizações de animação e som limpas. |
| `animOverridesPreview` | Preview once | Pré-visualizar uma vez |
| `animOverridesDisplayHintWarning` | displayHintMap can override this slot at runtime. | O displayHintMap pode sobrepor este slot em tempo de execução. |
| `animOverridesUseOwnFile` | Use own file | Usar arquivo próprio |
| `animOverridesChangeFile` | Change file | Trocar o arquivo |
| `animOverridesWideHitboxToggle` | Wide hitbox | Área de clique ampla |
| `animOverridesWideHitboxDesc` | Use a wider click zone for this frame. Helpful when the visual reaches beyond the default pet silhouette. | Usa uma zona de clique mais larga neste frame. Útil quando o visual passa da silhueta padrão do pet. |
| `animOverridesWideHitboxResetToTheme` | Reset to theme default | Voltar ao padrão do tema |
| `animOverridesAspectWarning` | This asset's aspect ratio differs from the original by {pct}% — the hitbox and positioning may need manual tuning. | A proporção deste asset difere da original em {pct}% — a área de clique e o posicionamento podem precisar de ajuste manual. |
| `animOverridesAssetCycle` | Asset cycle | Ciclo de assets |
| `animOverridesDurationIdle` | Pool hold | Duração no pool |
| `animOverridesSuggestedTiming` | Suggested timing | Tempo sugerido |
| `animOverridesContinuousHint` | Continuous state: no auto-return editor here. | Estado contínuo: não há editor de retorno automático aqui. |
| `animOverridesFadeIn` | Fade in on enter | Fade in ao entrar |
| `animOverridesFadeOut` | Fade out on exit | Fade out ao sair |
| `animOverridesDuration` | Auto-return | Retorno automático |
| `animOverridesReset` | Reset slot | Redefinir o slot |
| `animOverridesTimingUnavailable` | unavailable | indisponível |
| `animOverridesTimingEstimated` | estimated | estimado |
| `animOverridesTimingFallback` | theme default | padrão do tema |
| `animOverridesFallbackHint` | This slot currently falls back to {state}. | No momento, este slot recorre a {state}. |
| `animOverridesModalSelected` | Selected file | Arquivo selecionado |
| `animOverridesModalTitle` | Choose an asset file | Escolha um arquivo de asset |
| `animOverridesModalSubtitle` | Add files to the current theme assets folder, then refresh the list here. | Adicione arquivos à pasta de assets do tema atual e atualize a lista aqui. |
| `animOverridesRefresh` | Refresh list | Atualizar a lista |
| `animOverridesModalEmpty` | No supported assets found in this theme yet. | Nenhum asset compatível encontrado neste tema ainda. |
| `animOverridesModalCancel` | Cancel | Cancelar |
| `animOverridesModalUse` | Use this file | Usar este arquivo |

## `src/settings-tab-discord-presence.js` (21 textos)

Componentes: `buildSection`×1, `buildEnabledRow`×2, `buildMirrorAnimationRow`×2, `buildProjectPrivacyRow`×2, `buildCollapsibleGroup`×1, `buildAppIdRow`×2, `buildSettingRow`×1, `buildTextInput`×1, `buildButton`×1, `buildSwitch`×3

| Chave | Inglês | pt-BR |
|---|---|---|
| `toastSaveFailed` | Couldn't save: | Não foi possível salvar: |
| `discordPresenceConfigSaved` | Discord presence settings saved. | Configurações de presença no Discord salvas. |
| `discordPresenceTitle` | Discord Rich Presence | Rich Presence do Discord |
| `discordPresenceSubtitle` | Show your current agent and a coarse status on your Discord profile. Read-only and off by default — only the agent type and a coarse state (idle / thinking / working / waiting) are shared. | Mostre o agente atual e um status genérico no seu perfil do Discord. É somente leitura e vem desativado — só o tipo de agente e um estado genérico (ocioso / pensando / trabalhando / aguardando) são compartilhados. |
| `discordPresenceDesktopRequiredNote` | Requires the Discord Desktop app to be running and signed in. No bot, token, or server invite — and nothing to configure. | Exige o app de desktop do Discord aberto e com login feito. Sem bot, sem token, sem convite de servidor — e nada para configurar. |
| `discordPresenceActivityTitle` | Activity | Atividade |
| `discordPresenceAppIdAdvancedTitle` | Custom Application ID (optional) | Application ID personalizado (opcional) |
| `discordPresenceAppIdAdvancedDesc` | Presence uses the official Clawd on Desk application by default — nothing to fill in here. | Por padrão, a presença usa a aplicação oficial do Clawd on Desk — não há nada para preencher aqui. |
| `discordPresenceAppIdLabel` | Application ID | Application ID |
| `discordPresenceAppIdHintHtml` | Only if you want your profile card to show a custom app name: create a free app in the [Discord Developer Portal](https://discord.com/developers/applications) and paste its Application ID. Leave empty to use the official default. | Só se você quiser que o card do seu perfil mostre um nome de app personalizado: crie um app gratuito no [Discord Developer Portal](https://discord.com/developers/applications) e cole o Application ID dele. Deixe em branco para usar o padrão oficial. |
| `discordPresenceInvalidAppId` | Application ID must be a 17–20 digit number. | O Application ID precisa ser um número de 17 a 20 dígitos. |
| `discordPresenceAppIdPlaceholder` | e.g. 123456789012345678 | ex.: 123456789012345678 |
| `discordPresenceSaving` | Saving… | Salvando… |
| `discordPresenceSaveAppId` | Save | Salvar |
| `discordPresenceEnableLabel` | Enable Discord presence | Ativar a presença no Discord |
| `discordPresenceEnableDesc` | Push your agent status to Discord while Clawd is running. | Envia o status do seu agente para o Discord enquanto o Clawd estiver rodando. |
| `discordPresenceEnableNeedsAppId` | Save an Application ID above to enable. | Salve um Application ID acima para poder ativar. |
| `discordPresenceMirrorAnimation` | Mirror the pet's animation | Espelhar a animação do pet |
| `discordPresenceMirrorAnimationDesc` | Use the supported Clawd state animation currently shown by the pet as your status image. Status text stays coarse; the image is more detailed, and some animations reveal how many sessions are running. Unsupported animations and other themes use state-based Clawd sprites. | Usa como imagem de status a animação de estado do Clawd que o pet estiver exibindo, quando suportada. O texto do status continua genérico; a imagem é mais detalhada, e algumas animações revelam quantas sessões estão rodando. Animações não suportadas e outros temas usam sprites do Clawd baseados no estado. |
| `discordPresencePrivacyProject` | Show project name | Mostrar o nome do projeto |
| `discordPresencePrivacyProjectDesc` | Add the current project's folder name to your status. Off by default; only the folder name is shared, never the full path. | Adiciona ao seu status o nome da pasta do projeto atual. Vem desativado; só o nome da pasta é compartilhado, nunca o caminho completo. |

## `src/settings-tab-general.js` (35 textos)

Componentes: `buildMacAppPresenceRows`×2, `buildSwitchRow`×6, `buildHardwareAccelerationRow`×2, `buildLanguageRow`×2, `buildSettingsSelect`×1, `buildTextScaleRow`×2, `buildSection`×2

| Chave | Inglês | pt-BR |
|---|---|---|
| `rowShowInMenuBar` | Show in menu bar | Mostrar na barra de menus |
| `rowShowInMenuBarDesc` | Keep a Clawd icon in the macOS menu bar. Either the menu bar or Dock must remain enabled. | Mantém um ícone do Clawd na barra de menus do macOS. Pelo menos uma entrada, na barra de menus ou no Dock, deve permanecer ativa. |
| `rowShowInDock` | Show in Dock | Mostrar no Dock |
| `rowShowInDockDesc` | Show Clawd in the macOS Dock. Either the menu bar or Dock must remain enabled. | Mostra o Clawd no Dock do macOS. Pelo menos uma entrada, na barra de menus ou no Dock, deve permanecer ativa. |
| `rowDisableHardwareAcceleration` | Disable hardware acceleration | Desativar aceleração de hardware |
| `rowDisableHardwareAccelerationDesc` | Draw Clawd without the GPU. Turn this on if the pet shows as a black square near a screen edge. Uses a bit more CPU. Takes effect after you restart Clawd. Windows only. | Desenha o Clawd sem a GPU. Ative se o pet aparecer como um quadrado preto perto da borda da tela. Usa um pouco mais de CPU. Entra em vigor depois de reiniciar o Clawd. Somente Windows. |
| `rowDisableHardwareAccelerationRestartPending` | Not applied yet. Restart Clawd to switch. | Ainda não aplicado. Reinicie o Clawd para alternar. |
| `doctorRestartButton` | Restart Clawd | Reiniciar o Clawd |
| `settingsTutorialReplayLink` | Show getting started guide | Mostrar o guia de primeiros passos |
| `settingsTutorialReplayFailed` | Couldn't open the guide | Não foi possível abrir o guia |
| `langEnglish` | English | English |
| `langChinese` | 简体中文 | 简体中文 |
| `langTraditionalChinese` | 繁體中文 | 繁體中文 |
| `langKorean` | 한국어 | 한국어 |
| `langJapanese` | 日本語 | 日本語 |
| `langPortugueseBrazil` | Português (Brasil) | Português (Brasil) |
| `langSpanish` | Español | Español |
| `rowLanguage` | Language | Idioma |
| `rowLanguageDesc` | Interface language for menus and bubbles. | Idioma da interface para menus e balões. |
| `toastSaveFailed` | Couldn't save: | Não foi possível salvar: |
| `rowTextScale` | Text size | Tamanho do texto |
| `rowTextScaleDesc` | Scale text in bubbles, HUD, dashboard, and settings on this display. Each display remembers its own value; the pet itself is not affected. | Ajusta o texto dos balões, do HUD, do painel e das configurações nesta tela. Cada tela guarda o próprio valor; o pet em si não é afetado. |
| `textScaleResetTitle` | Reset to 100% | Voltar para 100% |
| `generalTitle` | General | Geral |
| `generalSubtitle` | Language, startup and power. Things you set once and leave alone. | Idioma, inicialização e energia. Coisas que você define uma vez e esquece. |
| `sectionInterface` | Interface | Interface |
| `sectionStartupSystem` | Startup & system | Inicialização e sistema |
| `rowOpenAtLogin` | Open at login | Abrir ao fazer login |
| `rowOpenAtLoginDesc` | Start Clawd automatically when you log in. | Inicia o Clawd automaticamente quando você faz login. |
| `rowLowPowerIdleMode` | Low power idle | Ociosidade em baixo consumo |
| `rowLowPowerIdleModeDesc` | Pause the idle, Mini Mode idle and dozing animations after Clawd has been still for a few seconds; activity resumes them immediately. Deep sleep has its own switch below. | Pausa as animações de ociosidade, de espera no Modo mini e de cochilo depois de alguns segundos com o Clawd parado; qualquer atividade as retoma na hora. O sono profundo tem a própria opção abaixo. |
| `rowDeepSleepAnimationOnAc` | Play deep sleep animation on AC power | Animar o sono profundo na tomada |
| `rowDeepSleepAnimationOnAcDesc` | Deep sleep animation normally pauses to save power. With this on, it keeps playing while the computer is plugged in and Clawd is visible, and pauses again on battery. A computer without a battery counts as always plugged in. Only applies to deep sleep in normal mode, on themes that can pause it. | A animação de sono profundo normalmente fica pausada para economizar energia. Com esta opção, ela continua tocando enquanto o computador está na tomada e o Clawd está visível, e volta a pausar na bateria. Um computador sem bateria conta como sempre na tomada. Vale só para o sono profundo no modo normal, em temas que conseguem pausá-lo. |
| `rowKeepAwakeWhileWorking` | Block sleep while working | Impedir suspensão enquanto trabalha |
| `rowKeepAwakeWhileWorkingDesc` | Prevent the computer from sleeping while an agent task is in progress; sleep is allowed again once tasks finish. | Impede que o computador entre em suspensão enquanto uma tarefa de agente está em andamento; a suspensão volta a ser permitida quando as tarefas terminam. |

## `src/settings-tab-mobile.js` (46 textos)

Componentes: `buildChannelHeaderRow`×1, `buildSwitchRow`×2, `buildConnectionRow`×6, `buildButton`×4, `buildDeviceRow`×3, `buildDetailGroup`×3

| Chave | Inglês | pt-BR |
|---|---|---|
| `mobileStatusRunning` | Bridge running · the phone can only watch for now, not approve | Ponte em execução · por enquanto o celular só pode acompanhar, não aprovar |
| `mobileStatusOff` | Off · turning it on lets phones on the same Wi-Fi see session status | Desligado · ao ativar, celulares na mesma Wi-Fi podem ver o status das sessões |
| `mobileChannelName` | LAN Approval | Aprovação na rede local |
| `mobileCopy` | Copy | Copiar |
| `mobileCopied` | Copied | Copiado |
| `mobilePartialResetFailure` | The old shared token is now invalid, but paired devices could not be reset. Please try again. | O token compartilhado antigo foi invalidado, mas não foi possível redefinir os dispositivos pareados. Tente novamente. |
| `mobileError` | Unable to load connection info. | Não foi possível carregar as informações de conexão. |
| `mobileDismiss` | Close | Fechar |
| `mobileDevicePending` | Waiting for first connection | Aguardando a primeira conexão |
| `mobileDeviceLastSeen` | Last seen {time} | Visto por último {time} |
| `mobilePartialRevokeFailure` | The old shared token is now invalid, but the record could not be saved. Please try again. | O token compartilhado antigo foi invalidado, mas não foi possível salvar o registro. Tente novamente. |
| `mobileDevicesError` | Unable to load paired devices. | Não foi possível carregar os dispositivos pareados. |
| `mobileRevokeLegacy` | Revoke old token | Revogar token antigo |
| `mobileRevokeLegacyConfirm` | All phones still using old links will disconnect and need to pair again. Paired devices will not be affected, including devices already migrated from an old link. To clear those too, revoke them one by one or use “Reset phone access”. | Todos os celulares que ainda usam links antigos serão desconectados e precisarão ser pareados novamente. Os dispositivos pareados não serão afetados, incluindo os já migrados de um link antigo. Para limpá-los também, revogue-os um a um ou use “Redefinir o acesso do celular”. |
| `permissionAutomationCancel` | Cancel | Cancelar |
| `mobileRevokeDevice` | Revoke | Revogar |
| `mobileRevokeDeviceConfirm` | Revoke access for {name}? This device will need to pair again. | Revogar o acesso de {name}? Este dispositivo precisará ser pareado novamente. |
| `mobileDeviceMayHoldLegacy` | This phone may still have the old shared token. To disconnect it completely, revoke the old token too. | Este celular ainda pode ter o token compartilhado antigo. Para desconectá-lo completamente, revogue também o token antigo. |
| `mobileRevokeLater` | Not now | Agora não |
| `mobileLegacyDevices` | Devices paired before the update (old shared token) | Dispositivos pareados antes da atualização (token compartilhado antigo) |
| `mobileDevicePairedAt` | Paired {time} | Pareado em {time} |
| `mobileDeviceMigrated` | Migrated from the old version | Migrado da versão anterior |
| `mobileLegacyDevicesDesc` | This old link no longer changes automatically. Anyone who has it can keep connecting until you revoke it. | Este link antigo não é mais trocado automaticamente. Quem o tiver pode continuar se conectando até você revogá-lo. |
| `mobileDevicesEmpty` | No paired devices yet | Nenhum dispositivo pareado ainda |
| `mobileRefreshPairCode` | Refresh pairing code | Atualizar código de pareamento |
| `mobileReset` | Reset phone access | Redefinir o acesso do celular |
| `mobileResetConfirm` | Reset mobile access? All device credentials and the old shared token will be revoked. Devices will need to pair again. | Redefinir o acesso do celular? Todas as credenciais dos dispositivos e o token compartilhado antigo serão revogados. Será necessário parear novamente. |
| `mobileConnQrHint` | Scan the QR code with your phone camera to pair | Escaneie o código QR com a câmera do celular para parear |
| `mobileLoading` | Loading connection info… | Carregando as informações de conexão… |
| `mobileConnLanIp` | LAN IP | LAN IP |
| `mobileConnPort` | Port | Porta |
| `mobileConnPairCode` | Pairing code | Código de pareamento |
| `mobileConnPairExpires` | Expires at | Expira às |
| `mobileConnUrl` | URL | URL |
| `mobilePermissionToggle` | Show permission summaries on mobile | Mostrar resumos de permissões no celular |
| `mobilePermissionToggleDesc` | Read-only permission cards; your phone cannot approve or deny. Best-effort-redacted summaries use plaintext WebSocket. All paired devices (including those awaiting their first connection) and devices still holding the old shared token are authorized. | Cartões de permissão somente leitura; o celular não pode aprovar nem negar. Resumos com ocultação de melhor esforço são enviados por WebSocket sem criptografia. Todos os dispositivos pareados, inclusive os que aguardam a primeira conexão, e os que ainda possuem o token compartilhado antigo estão autorizados. |
| `mobilePermissionConsentTitle` | Enable mobile permission summaries? | Ativar resumos de permissões no celular? |
| `mobilePermissionConsentDetail` | Phones receive tool names, best-effort-redacted operation summaries, project folder names, and generic notifications over plaintext WebSocket. This authorizes all paired devices (including those awaiting their first connection) and devices still holding the old shared token. | Os celulares recebem nomes de ferramentas, resumos de operações ocultados por melhor esforço, nomes de pastas de projeto e notificações genéricas por WebSocket sem criptografia. A autorização inclui todos os dispositivos pareados, inclusive os que aguardam a primeira conexão, e os que ainda possuem o token compartilhado antigo. |
| `mobilePermissionConsentReset` | Reset access and enable (recommended) | Redefinir acesso e ativar (recomendado) |
| `mobilePermissionConsentKeep` | Keep access and enable | Manter acesso e ativar |
| `mobilePermissionPartialResetFailure` | The old shared token is now invalid, but paired devices could not be reset. Please try again. Permission preview was not enabled. | O token compartilhado antigo foi invalidado, mas não foi possível redefinir os dispositivos pareados. Tente novamente. A pré-visualização de permissões não foi ativada. |
| `mobilePermissionTokenResetFailure` | Mobile access was reset, but permission preview could not be enabled. Re-pair your devices. | O acesso do celular foi redefinido, mas não foi possível ativar a pré-visualização de permissões. Pareie os dispositivos novamente. |
| `mobileGroupPhoneShows` | Shows | Mostra |
| `mobileGroupPairing` | Pairing | Pareamento |
| `mobileGroupDevices` | Paired devices | Dispositivos pareados |
| `mobilePairingHint` | Turn the switch on to show the pairing link and code here. | Ative o interruptor para mostrar o link e o código de pareamento. |

## `src/settings-tab-notifications.js` (54 textos)

Componentes: `buildBubblePlacementRow`×4, `buildBubblePlacementGroup`×2, `buildSegmentedRadio`×3, `buildSoundEnabledRow`×2, `buildSwitch`×2, `buildTextInput`×1, `buildVolumeSliderRow`×2, `buildSection`×3, `buildSwitchRow`×3, `buildNumberInputRow`×3

| Chave | Inglês | pt-BR |
|---|---|---|
| `hideBubbles` | Hide Bubbles | Ocultar balões |
| `toastSaveFailed` | Couldn't save: | Não foi possível salvar: |
| `rowBubblePlacement` | Bubble placement | Posição dos balões |
| `bubblePlacementFollow` | Follow Clawd | Acompanhar Clawd |
| `bubblePlacementFixed` | Fixed on screen | Fixar na tela |
| `rowBubbleFollowPreference` | Preferred side | Lado preferido |
| `bubbleFollowAuto` | Automatic | Automático |
| `bubbleFollowLeft` | Prefer left | Preferir esquerda |
| `bubbleFollowRight` | Prefer right | Preferir direita |
| `rowBubbleFixedCorner` | Fixed corner | Canto fixo |
| `bubbleCornerTopLeft` | Top left | Superior esquerdo |
| `bubbleCornerTopRight` | Top right | Superior direito |
| `bubbleCornerBottomLeft` | Bottom left | Inferior esquerdo |
| `bubbleCornerBottomRight` | Bottom right | Inferior direito |
| `rowBubblePlacementDesc` | Keep bubbles near Clawd or pin them to a corner of the primary screen. | Mantenha os balões perto do Clawd ou fixe-os em um canto da tela principal. |
| `rowBubbleFollowPreferenceDesc` | Used while following Clawd. If space is tight, bubbles move to the next safe side. | Usado ao acompanhar o Clawd. Sem espaço, o balão passa para a próxima posição segura. |
| `rowBubbleFixedCornerDesc` | Used when bubbles are fixed on the primary screen. | Usado quando os balões ficam fixos na tela principal. |
| `rowSoundEnabled` | Enable sound effects | Ativar os efeitos sonoros |
| `bubbleSecondsInvalid` | Seconds must be an integer from 0 to 3600 | Os segundos precisam ser um número inteiro de 0 a 3600 |
| `bubbleSecondsPrefix` | Stay | Durar |
| `bubbleSecondsUnit` | s | s |
| `updateBubbleDisableConfirmTitle` | Hide update bubbles? | Ocultar os balões de atualização? |
| `updateBubbleDisableConfirmDetail` | You may miss update failures, download-complete messages, and restart prompts. The update flow itself will still run, but Clawd will not show update bubbles. | Você pode perder falhas de atualização, avisos de download concluído e pedidos de reinício. O fluxo de atualização continua rodando, mas o Clawd não vai mostrar balões de atualização. |
| `updateBubbleDisableConfirmCancel` | Keep showing them | Continuar mostrando |
| `updateBubbleDisableConfirmAction` | Hide update bubbles | Ocultar os balões de atualização |
| `rowVolume` | Volume | Volume |
| `rowVolumeDesc` | Adjust sound effect volume. Disabled when sound effects are off. | Ajusta o volume dos efeitos sonoros. Fica desativado quando os efeitos sonoros estão desligados. |
| `notificationsTitle` | Notifications | Notificações |
| `notificationsSubtitle` | How the pet gets your attention: sound, tray flash and bubbles. | Como o pet chama sua atenção: som, piscar da bandeja e balões. |
| `sectionSound` | Sound | Som |
| `sectionTrayFlash` | Tray flash | Piscar da bandeja |
| `rowFlashTaskbarOnComplete` | Flash tray icon on complete | Piscar o ícone da bandeja ao concluir |
| `rowFlashTaskbarOnCompleteDesc` | Flash the system tray icon when an AI task completes, so you notice even when working in another window. | Pisca o ícone da bandeja do sistema quando uma tarefa de IA termina, para você notar mesmo trabalhando em outra janela. |
| `rowFlashInterval` | Flash interval | Intervalo do piscar |
| `rowFlashIntervalDesc` | How fast the tray icon toggles between normal and highlight. | Com que rapidez o ícone da bandeja alterna entre o normal e o destaque. |
| `unitMilliseconds` | ms | ms |
| `rowFlashDuration` | Flash duration | Duração do piscar |
| `rowFlashDurationDesc` | How long the flashing lasts. Set to 0 to flash until manually dismissed. | Quanto tempo o piscar dura. Defina 0 para piscar até ser dispensado manualmente. |
| `valueAlways` | Always | Sempre |
| `sectionBubbles` | Bubbles | Balões |
| `rowHideBubbles` | Hide bubbles | Ocultar os balões |
| `rowHideBubblesDesc` | Hide permission, notification, and update bubbles across Clawd. | Oculta os balões de permissão, de notificação e de atualização em todo o Clawd. |
| `bubblePermissionLabel` | Permission / interaction bubbles | Balões de permissão / interação |
| `bubblePermissionDesc` | Off sends approval prompts back to the agent terminal/TUI. Plan review and AskUserQuestion prompts stay visible to avoid agent hangs. Seconds is an optional auto-dismiss for stuck bubbles when the hook connection stays half-alive (0 = off). | Desligado, devolve os pedidos de aprovação ao terminal/TUI do agente. Revisões de plano e perguntas do AskUserQuestion continuam visíveis para o agente não travar. Os segundos são um fechamento automático opcional para balões travados quando a conexão do hook fica semiviva (0 = desligado). |
| `bubbleNotificationLabel` | Notification bubbles | Balões de notificação |
| `bubbleNotificationDesc` | Switch controls Codex / Kimi Code passive notices. Seconds sets the auto-close upper bound; later session states may dismiss it earlier. 0 hides them. | A chave controla os avisos passivos do Codex / Kimi Code. Os segundos definem o limite máximo do fechamento automático; estados posteriores da sessão podem fechá-lo antes. 0 oculta esses balões. |
| `rowClaudeTurnAskReminder` | Remind me about unanswered Claude questions | Lembrar de perguntas do Claude sem resposta |
| `rowClaudeTurnAskReminderDesc` | When Claude Desktop ends a turn with a question and you haven't replied within the set time, the question card pops up again with a sound. Once per question. | Quando o Claude Desktop termina um turno com uma pergunta e você não responde dentro do tempo definido, o cartão da pergunta aparece de novo com um som. Uma vez por pergunta. |
| `rowClaudeTurnAskReminderMinutes` | Remind after | Lembrar após |
| `rowClaudeTurnAskReminderMinutesDesc` | How long an unanswered question waits before the reminder. | Quanto tempo uma pergunta sem resposta espera antes do lembrete. |
| `unitMinutes` | min | min |
| `bubbleUpdateLabel` | Update bubbles | Balões de atualização |
| `bubbleUpdateDesc` | Switch controls update checking, download, success, failure, and restart prompts. Seconds controls how long they stay visible. | A chave controla os avisos de verificação, download, sucesso, falha e reinício da atualização. Os segundos definem por quanto tempo eles ficam visíveis. |
| `bubbleUpdateWarning` | Hiding update bubbles is not recommended; you may miss errors or restart prompts. | Ocultar os balões de atualização não é recomendado; você pode perder erros ou pedidos de reinício. |

## `src/settings-tab-permissions.js` (31 textos)

Componentes: `buildCodexApprovalOwnerRow`×2, `buildButton`×1, `buildPermissionAutomationRow`×2, `buildSegmentedRadio`×1, `buildSubtabSwitcher`×2, `buildSwitchRow`×1, `buildSection`×2, `buildTabs`×1

| Chave | Inglês | pt-BR |
|---|---|---|
| `permissionAutomationOff` | Ask every time | Perguntar sempre |
| `permissionAutomationAutoTools` | Question prompts only | Somente perguntas |
| `permissionAutomationUnattended` | Auto-approve | Aprovar automaticamente |
| `permissionsSubtabLocal` | On this machine | Nesta máquina |
| `permissionsSubtabChannels` | IM channels | Canais de mensageria |
| `permissionsSubtabLan` | LAN approval | Aprovação na rede local |
| `permissionAutomationUnattendedConfirmTitle` | Automate tools and decisions? | Automatizar ferramentas e decisões? |
| `permissionAutomationAutoToolsConfirmTitle` | Auto-approve tool requests? | Aprovar pedidos de ferramenta automaticamente? |
| `permissionAutomationUnattendedConfirmDetail` | When enabled, supported requests are handled automatically: tools are approved, questions are answered, and plans are approved. CodeBuddy questions and plans still return to its native flow. Use this only if you are comfortable letting the agent decide for you. After Clawd restarts, this resets to Question prompts only. | Quando ativado, os pedidos suportados são tratados automaticamente: ferramentas são aprovadas, perguntas são respondidas e planos são aprovados. Perguntas e planos do CodeBuddy continuam voltando para o fluxo nativo dele. Use isso só se você estiver à vontade para deixar o agente decidir por você. Depois que o Clawd reiniciar, esta opção volta para Somente perguntas. |
| `permissionAutomationAutoToolsConfirmDetail` | When enabled, supported tool requests such as terminal commands, file writes, and deletions are approved without asking each time. Questions and plan reviews still wait for you. CodeBuddy questions and plan reviews return to its native approval flow. | Quando ativado, pedidos de ferramenta suportados — como comandos de terminal, escrita e exclusão de arquivos — são aprovados sem perguntar toda vez. Perguntas e revisões de plano continuam esperando por você. Perguntas e revisões de plano do CodeBuddy voltam para o fluxo de aprovação nativo dele. |
| `permissionAutomationUnattendedDontShowAgain` | I understand the risks. Don’t remind me when enabling this again. | Entendo os riscos. Não avisar novamente ao ativar esta opção. |
| `permissionAutomationAutoToolsDontShowAgain` | I understand the risks. Don’t remind me when enabling this again. | Entendo os riscos. Não avisar novamente ao ativar esta opção. |
| `permissionAutomationCancel` | Cancel | Cancelar |
| `permissionAutomationEnableUnattended` | Handle all automatically | Tratar tudo automaticamente |
| `permissionAutomationEnableAutoTools` | Auto-approve tools | Aprovar ferramentas automaticamente |
| `rowCodexApprovalOwner` | Who handles Codex approvals | Quem trata as aprovações do Codex |
| `rowCodexApprovalOwnerInterceptDesc` | Clawd now handles approvals first. To restore the default behavior, turn off "Send every approval to Clawd" in AI Coding Tools → Codex → Advanced. | O Clawd agora trata as aprovações primeiro. Para voltar ao comportamento padrão, desative "Enviar todas as aprovações ao Clawd" em Ferramentas de IA para código → Codex → Avançado. |
| `rowCodexApprovalOwnerAutoDesc` | Codex handles what it can. Local requests that need you appear in Clawd. Clawd approves remote requests immediately when "Permission request handling" allows it. The rest return to Codex on that machine, with a heads-up in Clawd. | O Codex resolve o que pode sozinho. Pedidos locais que precisam de você aparecem no Clawd. Nos pedidos remotos, o Clawd aprova o que "Tratamento dos pedidos de permissão" puder liberar de imediato. O restante volta ao Codex daquele computador, com um aviso no Clawd. |
| `codexApprovalSettingsLink` | Change | Alterar |
| `rowPermissionAutomation` | Permission request handling | Tratamento dos pedidos de permissão |
| `permissionAutomationAutoToolsDesc` | Recommended. Supported tool requests—including terminal commands, file writes, and deletions—are approved automatically; questions and plan reviews still wait for you. CodeBuddy questions and plan reviews return to its native approval flow. | Recomendado. Os pedidos de ferramenta suportados — incluindo comandos de terminal, escrita e exclusão de arquivos — são aprovados automaticamente; perguntas e revisões de plano continuam esperando por você. Perguntas e revisões de plano do CodeBuddy voltam para o fluxo de aprovação nativo dele. |
| `permissionAutomationUnattendedDesc` | Supported requests are handled automatically: tools are approved, questions are answered, and plans are approved. CodeBuddy questions and plans still return to its native flow. Enable only if you are comfortable letting the agent decide for you. After Clawd restarts, this resets to Question prompts only. | Os pedidos suportados são tratados automaticamente: ferramentas são aprovadas, perguntas são respondidas e planos são aprovados. Perguntas e planos do CodeBuddy continuam voltando para o fluxo nativo dele. Ative só se você estiver à vontade para deixar o agente decidir por você. Depois que o Clawd reiniciar, esta opção volta para Somente perguntas. |
| `permissionAutomationOffDesc` | Clawd asks you before handling every permission request. | O Clawd pergunta antes de tratar cada pedido de permissão. |
| `toastSaveFailed` | Couldn't save: | Não foi possível salvar: |
| `permissionsTitle` | Permissions & approval | Permissões e aprovação |
| `permissionsSubtitle` | Permissions start on this machine first; then decide whether to send them to IM or your phone as well. | Os pedidos de permissão começam nesta máquina; depois você decide se também envia para o IM ou o celular. |
| `rowDestructiveActionReminder` | Ask me before auto-allowing destructive commands | Perguntar antes de permitir automaticamente comandos destrutivos |
| `rowDestructiveActionReminderDesc` | Only applies to “Question prompts only / Auto-approve”: force-push, history rewrite, bulk delete, or publish waits for your confirmation instead. Never denies on its own. | Só vale para “Somente perguntas / Aprovar automaticamente”: em push forçado, reescrita de histórico, exclusão em massa ou publicação, espera a tua confirmação. Nunca nega por ti. |
| `rowDestructiveActionReminderNote` | Best effort: scripts and long text may be missed. An unmatched quote, backtick, or (#123) in a heredoc pauses as “not understood” (except git commit / gh messages written as $(cat <<'EOF'…)). Sessions using --dangerously-skip-permissions skip this. | Melhor esforço: scripts e textos longos podem escapar. Uma aspa, crase ou (#123) sem par num heredoc pausa como “não entendido” (exceto mensagens git commit / gh escritas como $(cat <<'EOF'…)). Sessões com --dangerously-skip-permissions não passam aqui. |
| `sectionPermissionLocal` | On this machine | Nesta máquina |
| `sectionPermissionPerTool` | Per tool | Por ferramenta |

## `src/settings-tab-pet.js` (57 textos)

Componentes: `buildPetAlwaysOnTopRow`×2, `buildSwitchRow`×8, `buildRoamMovementStyleRow`×2, `buildSegmentedRadio`×3, `buildIdleActivityFrequencyRow`×2, `buildRoamAreaRow`×2, `buildButton`×2, `buildIdleBehaviorGroup`×2, `buildSizeSliderRow`×2, `buildSection`×5

| Chave | Inglês | pt-BR |
|---|---|---|
| `rowPetAlwaysOnTop` | Keep the pet on top of other windows | Manter o pet acima das outras janelas |
| `rowPetAlwaysOnTopDescMac` | The pet floats above normal windows and fullscreen apps. Turn this off to let other windows cover it and to hide it and the session HUD while a fullscreen app is in front; permission bubbles still appear. Takes effect after you restart Clawd. | O pet flutua acima das janelas normais e dos apps em tela cheia. Desative para que outras janelas possam cobri-lo e para ocultar o pet e o HUD de sessões enquanto um app em tela cheia estiver em primeiro plano; os balões de permissão continuam aparecendo. Entra em vigor após reiniciar o Clawd. |
| `rowPetAlwaysOnTopDesc` | The pet floats above normal windows. Turn this off to let other windows, including fullscreen video, cover it. Permission bubbles and the session HUD are not affected. | O pet flutua acima das janelas normais. Desative para que outras janelas, incluindo vídeo em tela cheia, possam cobri-lo. Os balões de permissão e o HUD de sessões não são afetados. |
| `rowDisableHardwareAccelerationRestartPending` | Not applied yet. Restart Clawd to switch. | Ainda não aplicado. Reinicie o Clawd para alternar. |
| `doctorRestartButton` | Restart Clawd | Reiniciar o Clawd |
| `toastSaveFailed` | Couldn't save: | Não foi possível salvar: |
| `rowRoamMovementStyle` | Movement style | Estilo de movimento |
| `rowRoamMovementStyleDesc` | Choose how Free roam plots each walk. | Escolha como o passeio livre traça cada caminhada. |
| `roamMovementNatural` | Natural | Natural |
| `roamMovementAxis` | Horizontal / vertical | Horizontal / vertical |
| `rowIdleActivityFrequency` | How often | Frequência |
| `rowIdleActivityFrequencyDesc` | Choose how often an idle animation may play. | Escolha com que frequência uma ação ociosa pode aparecer. |
| `idleActivityFrequencyLow` | Rarely | Raramente |
| `idleActivityFrequencyMedium` | Sometimes | Às vezes |
| `idleActivityFrequencyHigh` | Often | Frequentemente |
| `rowRoamArea` | Activity area | Área de atividade |
| `roamAreaLoading` | Checking the current area… | Verificando a área atual… |
| `roamAreaReset` | Remove custom area | Remover área personalizada |
| `roamAreaChoose` | Choose area… | Escolher área… |
| `roamAreaUnavailable` | The area file is invalid or still loading; roaming stays paused. | O arquivo da área é inválido ou ainda está carregando; o passeio livre permanece pausado. |
| `roamAreaCustom` | Custom area · {width}% × {height}% of each display | Área personalizada · {width}% × {height}% de cada tela |
| `roamAreaEntire` | Default roam area | Área de passeio padrão |
| `roamAreaSaved` | Activity area saved. | Área de atividade salva. |
| `roamAreaPetTooLarge` | Clawd is larger than this display's work area. Reduce the pet size before choosing an activity area. | O Clawd é maior que a área de trabalho desta tela. Reduza o tamanho do pet antes de escolher uma área de atividade. |
| `roamAreaResetDone` | Free roam now uses the default roam area. | O passeio livre voltou a usar a área padrão. |
| `rowIdleBehavior` | When idle | Quando ocioso |
| `idleBehaviorNone` | Stay put | Ficar parado |
| `idleBehaviorRoam` | Free roam | Passeio livre |
| `idleBehaviorActivities` | Idle activities | Ações ociosas |
| `idleBehaviorNoneDesc` | Stay in place, look around, and doze. | Fica no lugar, olha ao redor e cochila. |
| `idleBehaviorRoamDesc` | Wander freely around the desktop when idle. Movement stops when you move the mouse. | Passeia livremente pela área de trabalho quando está ocioso. Para quando você mexe o mouse. |
| `idleBehaviorActivitiesDesc` | While no agent is active, occasionally play another animation from the theme. | Quando nenhum agente está ativo, reproduz ocasionalmente outra animação do tema. |
| `rowSize` | Size | Tamanho |
| `rowSizeDesc` | Drag to resize the pet. | Arraste para redimensionar o pet. |
| `rowSizeOverMaxHint` | The pet is larger than the slider's maximum. Dragging will bring it within range. | O pet está maior que o limite do controle. Ao arrastar, ele será reduzido para caber no intervalo. |
| `rowSizeResetTitle` | Reset to default size | Voltar ao tamanho padrão |
| `petTitle` | Pet | Pet |
| `petSubtitle` | Size, roaming and screen edges for the pet itself. | Tamanho, movimentação e bordas da tela para o próprio pet. |
| `sectionPetSize` | Size | Tamanho |
| `rowKeepSizeAcrossDisplays` | Keep size across displays | Manter o tamanho entre telas |
| `rowKeepSizeAcrossDisplaysDesc` | Don't auto-resize when moving to another monitor. The slider still adjusts the pet on whichever display it's on. | Não redimensiona automaticamente ao mudar de monitor. O controle deslizante continua ajustando o pet na tela em que ele estiver. |
| `sectionPetMovement` | Movement & position | Movimento e posição |
| `rowGravity` | Gravity | Gravidade |
| `rowGravityDesc` | When released in mid-air, the pet falls to the floor of its display. While this is on, Free roam only moves sideways. | Quando solto no ar, o pet cai até o chão da tela em que está. Com a gravidade ativada, o pet só se move na horizontal durante o passeio livre. |
| `rowAllowEdgePinning` | Allow pinning to screen edges | Permitir encostar nas bordas da tela |
| `rowAllowEdgePinningDesc` | Top/bottom decorations (sparkles, buildings, bubbles, …) may be clipped by the screen edge | Enfeites de cima e de baixo (brilhos, construções, balões, …) podem ser cortados pela borda da tela |
| `rowDisableMiniMode` | Auto-collapse when dragged to side edges | Recolher automaticamente ao arrastar para as laterais |
| `rowDisableMiniModeDesc` | When on, dragging Clawd to the left or right edge collapses it to the side (the same "Mini Mode" in the context and tray menus). Turning this off exits it right away and disables that menu item. | Quando ativado, soltar o Clawd na borda esquerda ou direita da tela o recolhe para o lado (o mesmo "Modo mini" do menu de contexto e da bandeja). Ao desativar, ele sai imediatamente e esse item do menu fica desabilitado. |
| `rowFullscreenAutoHide` | Auto-hide in fullscreen | Ocultar automaticamente em tela cheia |
| `rowFullscreenAutoHideDesc` | Hide the pet and its floating panels while a fullscreen app — a game, a video — is in the foreground, and bring them back when it ends. Choosing Show Pet keeps the pet visible until the next fullscreen app. | Oculta o pet e seus painéis flutuantes enquanto um app em tela cheia — um jogo, um vídeo — está em primeiro plano, e os traz de volta quando ela termina. Escolher Mostrar o pet o mantém visível até o próximo app em tela cheia. |
| `sectionPetTopmost` | Always on top | Sempre no topo |
| `sectionPetGaze` | Eye tracking | Movimento dos olhos |
| `rowEyeTracking` | Follow the mouse cursor | Seguir o cursor do mouse |
| `rowEyeTrackingDesc` | While idle, the pet's eyes follow your cursor. Turn off to keep the eyes looking forward. | Ativado, os olhos do pet seguem o cursor do mouse enquanto ele está ocioso. Desativado, os olhos ficam voltados para a frente. |
| `sectionPetReactions` | Reactions | Reações |
| `rowTestReactions` | Test result reactions | Reações a resultados de teste |
| `rowTestReactionsDesc` | Celebrate recognized Claude Code or Cursor test passes with confetti and shake the pet on failures. | Comemora com confete os testes reconhecidos que passam no Claude Code ou no Cursor, e sacode o pet nas falhas. |

## `src/settings-tab-recap.js` (58 textos)

Componentes: `buildSegmentedRadio`×1, `buildAgentRows`×2, `buildDataCard`×2, `buildSwitch`×1, `buildSection`×1

| Chave | Inglês | pt-BR |
|---|---|---|
| `recapScopeWsl` | WSL | WSL |
| `recapScopeRemote` | Remote | Remoto |
| `recapPeriodLabel` | Footprint range | Período dos rastros |
| `recapMetricUnavailable` | — | — |
| `recapMetricTurns` | Turns completed | Turnos concluídos |
| `recapMetricTools` | Tool calls | Chamadas de ferramenta |
| `recapMetricSignals` | Activity signals | Sinais de atividade |
| `recapMetricUnavailableReason` | This agent does not provide a reliable boundary for this metric. | Este agente não fornece um limite confiável para esta métrica. |
| `recapAgentHighlightAria` | {agent}: highlight its activity | {agent}: destacar sua atividade |
| `recapEmptyBody` | Starting today. Earlier activity won't be filled in. | O registro começa hoje. Atividades anteriores não serão preenchidas. |
| `recapCellActivity` | {when}: {count} recorded activity signals | {when}: {count} sinais de atividade registrados |
| `recapDayCovered` | {date}: Clawd was recording and saw no activity | {date}: o Clawd estava registrando e não viu atividade |
| `recapDayPartial` | {date}: Clawd recorded only part of this time | {date}: o Clawd registrou apenas parte deste período |
| `recapDayUncovered` | {date}: activity was not recorded | {date}: a atividade não foi registrada |
| `recapCellFuture` | {when}: not happened yet | {when}: ainda não aconteceu |
| `recapCellNotStarted` | {when}: footprint recording had not started | {when}: o registro dos rastros ainda não havia começado |
| `recapCellGap` | {when}: this local hour did not exist because the clock changed | {when}: esta hora local não existiu por causa da mudança do relógio |
| `recapCellFold` | This local hour occurred twice because the clock changed. | Esta hora local ocorreu duas vezes por causa da mudança do relógio. |
| `recapStatusCovered` | Clawd was recording and saw no activity | o Clawd estava registrando e não viu atividade |
| `recapStatusPartial` | Clawd recorded only part of this time | o Clawd registrou apenas parte deste período |
| `recapStatusUncovered` | activity was not recorded | a atividade não foi registrada |
| `recapStatusFuture` | not happened yet | ainda não aconteceu |
| `recapStatusNotStarted` | footprint recording had not started | o registro dos rastros ainda não havia começado |
| `recapStatusGap` | this local hour did not exist because the clock changed | esta hora local não existiu por causa da mudança do relógio |
| `recapTooltipTotal` | {count} signals total | {count} sinais no total |
| `recapTimelineLabel` | Activity timeline | Linha do tempo de atividade |
| `recapTimelineTodayBars` | Activity by hour | Atividade por hora |
| `recapTimelineHours` | 24 hours per row | 24 horas por linha |
| `recapTimelineDays` | Darker means more activity | Quanto mais escuro, mais atividade |
| `recapGridInstructions` | Activity grid. Use the arrow keys to inspect cells. | Grade de atividade. Use as setas para inspecionar as células. |
| `recapRecordingSince` | Recording since {date} | Registrando desde {date} |
| `recapHeadline` | I recorded activity from {count} agents. | Registrei atividade de {count} agentes. |
| `recapInteractionHint` | Hover an agent row to see its pattern. Click to lock it; press Esc to clear. | Passe o mouse sobre um agente para ver seu padrão. Clique para fixar; Esc para limpar. |
| `recapCellUnitHour` | hour cells | células de hora |
| `recapCellUnitDay` | day cells | células de dia |
| `recapLookingAt` | Looking at {agent}: it appears in {count} {unit}. | Vendo {agent}: aparece em {count} {unit}. |
| `recapTooltipAgent` | {count} · {percent}% | {count} · {percent}% |
| `recapRecordingLabel` | Record footprints | Registrar rastros |
| `recapRecordingPaused` | Recording is paused. Review your settings, then turn this switch off and on to resume. If settings cannot be changed, resolve the startup warning and restart Clawd first. | A gravação está pausada. Revise as configurações e desligue e ligue este controle para retomar. Se não for possível alterar as configurações, resolva o aviso de inicialização e reinicie o Clawd primeiro. |
| `recapRecordingDesc` | On by default. Stores only local, minimized activity counters — never prompts, replies, commands, paths, or project names. | Ativado por padrão. Salva apenas contadores mínimos no dispositivo, nunca prompts, respostas, comandos, caminhos ou nomes de projeto. |
| `recapToggleFailed` | Couldn't change footprint recording. | Não foi possível alterar o registro de rastros. |
| `recapClearLabel` | Clear footprint data | Limpar dados dos rastros |
| `recapClearDesc` | Permanently deletes the local activity journal, summaries, and coverage history. | Exclui permanentemente o diário local, os resumos e o histórico de cobertura. |
| `recapClearing` | Clearing… | Limpando… |
| `recapClearAction` | Clear data | Limpar dados |
| `recapClearConfirmTitle` | Clear all footprint data? | Limpar todos os dados dos rastros? |
| `recapClearConfirmDetail` | This cannot be undone. Recording will continue from now if it is enabled. | Isso não pode ser desfeito. Se ativado, o registro continua a partir de agora. |
| `recapCancel` | Cancel | Cancelar |
| `recapClearConfirmAction` | Clear permanently | Limpar permanentemente |
| `recapClearDone` | Footprint data cleared. | Dados dos rastros apagados. |
| `recapClearFailed` | Couldn't clear footprint data. | Não foi possível limpar os dados dos rastros. |
| `recapPrivacyTitle` | Recording & privacy | Registro e privacidade |
| `recapTitle` | Footprints | Rastros |
| `recapSubtitle` | Look back on your work trail. | Relembre os rastros do seu trabalho. |
| `recapLoading` | Gathering your footprints… | Organizando seus rastros… |
| `recapUnavailable` | Footprint data is unavailable. Recording is paused to protect the existing files. | Os dados dos rastros estão indisponíveis. A gravação foi pausada para proteger os arquivos existentes. |
| `recapLoadFailed` | Couldn't load your footprints. | Não foi possível carregar seus rastros. |
| `recapRetry` | Try again | Tentar novamente |

## `src/settings-tab-remote-ssh.js` (92 textos)

Componentes: `buildButton`×13, `buildTextInput`×1, `buildSettingsSelect`×1, `buildSwitch`×1

| Chave | Inglês | pt-BR |
|---|---|---|
| `remoteSshReconnectAt` | (retry at {time}) | (nova tentativa às {time}) |
| `remoteSshHooksDeployedJustNow` | Deployed just now | Instalados agora mesmo |
| `remoteSshHooksDeployedAgoMin` | Deployed {n} min ago | Instalados há {n} min |
| `remoteSshHooksDeployedAgoHr` | Deployed {n} hr ago | Instalados há {n} h |
| `remoteSshHooksDeployedAgoDay` | Deployed {n} day(s) ago | Instalados há {n} dia(s) |
| `toastSaveFailed` | Couldn't save: | Não foi possível salvar: |
| `remoteSshErrDeploymentRequired` | This target is not ready to connect. Run Deploy / Repair Hooks first. | Este destino não está pronto para conexão. Rode Instalar / reparar hooks primeiro. |
| `remoteSshStatus_failed` | Failed | Falhou |
| `remoteSshTitle` | SSH Hosts | Hosts SSH |
| `remoteSshSubtitle` | Manage one-click SSH tunnels for remote AI coding sessions. Profiles never store passwords or passphrases — Clawd relies on your existing ssh-agent / SSH keys. | Gerencie túneis SSH de um clique para sessões remotas de programação com IA. Os perfis nunca guardam senhas nem passphrases — o Clawd usa o seu ssh-agent e as suas chaves SSH. |
| `remoteSshWeakBindingWarning` | Installation identity storage is using {backend}. Remote profiles are still excluded from prefs export, but this device cannot detect a full user-data or machine clone. | O armazenamento da identidade de instalação está usando {backend}. Os perfis remotos continuam fora da exportação de preferências, mas este dispositivo não consegue detectar uma cópia completa dos dados do usuário ou da máquina. |
| `remoteSshSectionProfiles` | Profiles | Perfis |
| `remoteSshAddProfile` | + Add profile | + Adicionar perfil |
| `remoteSshEmpty` | No profiles yet. Click "Add profile" to set up your first remote SSH tunnel. | Nenhum perfil ainda. Clique em "Adicionar perfil" para configurar seu primeiro túnel SSH remoto. |
| `remoteSshConnectWarnNoDeploy` | Hooks are not deployed for this target. Run Deploy / Repair Hooks first; Connect stays disabled until deployment is ready. | Os hooks não estão instalados para este destino. Rode Instalar / reparar hooks primeiro; Conectar fica desativado até a instalação estar pronta. |
| `remoteSshDisconnect` | Disconnect | Desconectar |
| `remoteSshConnect` | Connect | Conectar |
| `remoteSshEdit` | Edit | Editar |
| `remoteSshDelete` | Delete | Excluir |
| `remoteSshDeleteConfirm` | Delete profile "{label}"? This cannot be undone. | Excluir o perfil "{label}"? Isso não pode ser desfeito. |
| `remoteSshDeleteCleanupFailedConfirm` | Remote cleanup failed. Delete the profile anyway? Clawd hooks or the statusline may remain on the remote. | A limpeza remota falhou. Excluir o perfil mesmo assim? Os hooks ou a statusline do Clawd podem continuar na máquina remota. |
| `remoteSshHooksLabel` | Hooks: | Hooks: |
| `remoteSshHooksNever` | Never deployed | Nunca instalados |
| `remoteSshRuntimeModeLabel` | Runtime mode | Modo de execução |
| `remoteSshIsolatedActive` | Experimental isolation checks passed | As verificações de isolamento experimental passaram |
| `remoteSshIsolatedPrepared` | Experimental isolated root prepared — CLI evidence pending | Raiz isolada experimental preparada — falta a comprovação pela CLI |
| `remoteSshAccountDefault` | Account default (shared paths) | Padrão da conta (caminhos compartilhados) |
| `remoteSshDisableIsolation` | Use account-default paths | Usar os caminhos padrão da conta |
| `remoteSshEnableIsolation` | Prepare experimental isolated runtime | Preparar o runtime isolado experimental |
| `remoteSshDisableIsolationConfirm` | Switch back to account-default paths? Clawd will ownership-check and remove managed components from the isolated root, while preserving its config, auth, and sessions. | Voltar para os caminhos padrão da conta? O Clawd vai conferir a titularidade e remover os componentes gerenciados da raiz isolada, preservando a configuração, a autenticação e as sessões dela. |
| `remoteSshEnableIsolationConfirm` | Switch this profile to a fresh isolated runtime? Clawd will ownership-check and clean its old managed hooks first. Existing default CLI data will not be copied. | Trocar este perfil para um runtime isolado novo? Antes disso, o Clawd vai conferir a titularidade e limpar os hooks gerenciados antigos. Os dados atuais da CLI padrão não serão copiados. |
| `remoteSshRuntimeModeChanged` | Runtime mode changed. Deploy / Repair Hooks is required. | O modo de execução mudou. É preciso rodar Instalar / reparar hooks. |
| `remoteSshTunnelModeLabel` | Tunnel transport | Transporte do túnel |
| `remoteSshTunnelModeStdio` | Jump host mode | Modo de bastion |
| `remoteSshTunnelModeReverse` | Reverse forwarding (ssh -R) | Encaminhamento reverso (ssh -R) |
| `remoteSshIngressLabel` | Local ingress | Ingresso local |
| `remoteSshIngressCounts` | {port} · {accepted} accepted · {rejected} rejected | {port} · {accepted} aceitos · {rejected} rejeitados |
| `remoteSshIsolationBoundary` | Experimental, not released as supported shared-account isolation until the real SSH/CLI matrix passes. Use only the profile wrappers. The mode separates CLI config/sessions and Clawd routing, but one Unix UID can still read every profile; macOS Claude subscription auth remains shared through Keychain. | Experimental: não é oferecido como isolamento suportado de conta compartilhada enquanto a matriz real de SSH/CLI não passar. Use apenas os wrappers do perfil. O modo separa a configuração e as sessões da CLI e o roteamento do Clawd, mas um mesmo UID Unix ainda consegue ler todos os perfis; no macOS, a autenticação da assinatura do Claude continua compartilhada pelo Keychain. |
| `remoteSshRuntimeRoot` | Runtime root | Raiz do runtime |
| `remoteSshCopyWrapper` | Copy {name} command | Copiar o comando {name} |
| `remoteSshWrapperCopied` | Wrapper command copied. | Comando do wrapper copiado. |
| `remoteSshForceRevokeSecondConfirm` | This emergency security action interrupts remote reporting. Confirm once more to continue. | Esta ação emergencial de segurança interrompe o envio de dados remotos. Confirme mais uma vez para continuar. |
| `remoteSshForceRevokeSuccess` | Remote identity revoked. Deploy / Repair Hooks is required. | Identidade remota revogada. É preciso rodar Instalar / reparar hooks. |
| `remoteSshForceRevokeOld` | Revoke old remote identity | Revogar a identidade remota antiga |
| `remoteSshForceRevokeOldConfirm` | Immediately reject the old remote identity? Components that still use it will stop reporting until repaired. | Rejeitar imediatamente a identidade remota antiga? Os componentes que ainda a usam vão parar de reportar até serem reparados. |
| `remoteSshForceRevokeAll` | Emergency reset remote identity | Reset de emergência da identidade remota |
| `remoteSshForceRevokeAllConfirm` | Reject both current identity generations and create a fresh identity? Remote reporting will stop until Deploy / Repair Hooks completes. | Rejeitar as duas gerações de identidade atuais e criar uma identidade nova? O envio de dados remotos vai parar até Instalar / reparar hooks terminar. |
| `remoteSshAuthenticate` | Authenticate | Autenticar |
| `remoteSshAuthenticateHint` | Open a system terminal to complete first-time host key confirmation or load your SSH key. | Abre um terminal do sistema para concluir a confirmação inicial da host key ou carregar a sua chave SSH. |
| `remoteSshOpenTerminal` | Open Terminal | Abrir terminal |
| `remoteSshDeploying` | Deploying… | Instalando… |
| `remoteSshDeploy` | Deploy / Repair Hooks | Instalar / reparar hooks |
| `remoteSshLegacyMigrationConfirm` | This account contains a legacy Clawd deployment with no verifiable owner. Migrating it will replace its managed hooks and route future sessions to this desktop. Continue? | Esta conta tem uma instalação antiga do Clawd sem dono verificável. Migrá-la vai substituir os hooks gerenciados dela e encaminhar as sessões futuras para este desktop. Continuar? |
| `remoteSshDeployDriftWarning` | Deploy ran against the previous configuration — please redeploy | A instalação rodou com a configuração anterior — instale de novo |
| `remoteSshDeploySuccess` | Hook files deployed. | Arquivos de hook instalados. |
| `codexHookReviewReminder` | Next step: open Codex CLI and run /hooks to review and activate the new hooks (Codex requires this before they fire). | Próximo passo: abra o Codex CLI e rode /hooks para revisar e ativar os novos hooks (o Codex exige isso antes de eles dispararem). |
| `remoteSshDshBridgeInstalledRestartRequired` | DeepSeek Harness is set up; restart its desktop app on the remote computer to activate the new connection. | O DeepSeek Harness está configurado; reinicie o app para desktop no computador remoto para ativar a nova conexão. |
| `remoteSshDshBridgeInstalled` | Clawd is set up for DeepSeek Harness desktop on the remote computer. | A integração remota do DeepSeek Harness para desktop está configurada. |
| `remoteSshDshRestartRequired` | Restart DeepSeek Harness desktop on the remote computer for the new connection to take effect. | Reinicie o DeepSeek Harness para desktop no computador remoto para ativar a nova conexão. |
| `remoteSshWarnDshDiscoveryIncomplete` | Could not fully check whether DeepSeek Harness is installed. Other integrations were deployed; DeepSeek Harness was skipped. Check its installation on the remote computer, then run Deploy / Repair Hooks if needed. | Não foi possível verificar completamente se o DeepSeek Harness está instalado. As outras integrações foram instaladas; o DeepSeek Harness foi ignorado. Confira a instalação remota e, se necessário, execute Instalar / reparar hooks. |
| `remoteSshCopyDiagnostics` | Copy diagnostics | Copiar diagnóstico |
| `remoteSshDiagnosticsCopied` | Remote SSH diagnostics copied. | Diagnóstico do Remote SSH copiado. |
| `remoteSshDiagnosticsCopyFailed` | Could not copy diagnostics | Não foi possível copiar o diagnóstico |
| `remoteSshAddTitle` | Add Remote SSH Profile | Adicionar perfil de SSH remoto |
| `remoteSshEditTitle` | Edit Remote SSH Profile | Editar perfil de SSH remoto |
| `remoteSshFieldLabel` | Label | Rótulo |
| `remoteSshFieldHost` | Host | Host |
| `remoteSshFieldPort` | SSH Port (default 22) | Porta SSH (padrão 22) |
| `remoteSshFieldIdentityFile` | Identity File (optional) | Arquivo de identidade (opcional) |
| `remoteSshFieldIdentityFileHint` | Absolute path to a private key. Leave empty to use ssh-agent or ~/.ssh/config. | Caminho absoluto de uma chave privada. Deixe em branco para usar o ssh-agent ou o ~/.ssh/config. |
| `remoteSshFieldTransportMode` | SSH transport compatibility | Compatibilidade do transporte SSH |
| `remoteSshTransportModeAuto` | Automatic (recommended) | Automático (recomendado) |
| `remoteSshTransportModeSerialized` | Force single SSH session | Forçar uma única sessão SSH |
| `remoteSshTransportModeGateway` | Jump host mode | Modo de bastion |
| `remoteSshTransportModeDisconnectHint` | Disconnect this profile before changing its SSH transport mode. | Desconecte este perfil antes de alterar o modo de transporte SSH. |
| `remoteSshTransportModeGatewayHint` | Use only for POSIX jump hosts that block ssh -R or reject multiline commands. Requires parallel SSH sessions. Save, then Deploy / Repair Hooks again. | Use apenas em bastions POSIX que bloqueiam ssh -R ou comandos com várias linhas. Requer sessões SSH paralelas. Salve e execute Instalar / reparar hooks novamente. |
| `remoteSshTransportModeHint` | Codespaces ProxyCommand transports are detected automatically. Force serialization only for another host that cannot tolerate overlapping SSH sessions. | O ProxyCommand do Codespaces é detectado automaticamente. Force a serialização apenas em outro host que não aceite sessões SSH simultâneas. |
| `remoteSshFieldRemoteForwardPort` | Remote bridge port | Porta da ponte remota |
| `remoteSshFieldRemoteForwardPortHint` | Loopback port on the remote host used by reverse forwarding or Jump host mode. It is not exposed publicly; choose another value if it is occupied. | Porta loopback no host remoto usada pelo encaminhamento reverso ou pelo modo de bastion. Ela não é exposta publicamente; escolha outro valor se estiver em uso. |
| `remoteSshFieldHostPrefix` | Host Prefix (optional) | Prefixo do host (opcional) |
| `remoteSshFieldHostPrefixHint` | Short name shown in Sessions menu. Avoid control characters, quotes, backslash, $, `, and !. | Nome curto exibido no menu Sessões. Evite caracteres de controle, aspas, barra invertida, $, ` e !. |
| `remoteSshFieldAutoStartCodex` | Start Codex fallback monitoring on connect | Iniciar o monitoramento fallback do Codex ao conectar |
| `remoteSshFieldAutoStartCodexDesc` | Watch remote Codex session logs when official hook events are unavailable. | Acompanha os logs de sessão do Codex remoto quando os eventos do hook oficial não estão disponíveis. |
| `remoteSshFieldChainStatusline` | Chain the existing remote statusline on deploy | Encadear a statusline remota existente ao instalar |
| `remoteSshFieldChainStatuslineDesc` | Collect context-window data and available quota while preserving the statusline's original output. | Coleta dados da janela de contexto e da cota disponível, preservando a saída original da statusline. |
| `remoteSshFieldConnectOnLaunch` | Connect when Clawd starts | Conectar quando o Clawd iniciar |
| `remoteSshFieldConnectOnLaunchDesc` | Automatically open this SSH profile after the desktop app launches. | Abre automaticamente este perfil SSH depois que o app de desktop inicia. |
| `remoteSshCancel` | Cancel | Cancelar |
| `remoteSshSave` | Save | Salvar |
| `remoteSshAddSuccess` | Profile added. | Perfil adicionado. |
| `remoteSshUpdateSuccess` | Profile updated. | Perfil atualizado. |
| `remoteSshTransportModeRedeploy` | Transport mode changed. Run Deploy / Repair Hooks again before connecting. | O modo de transporte mudou. Execute Instalar / reparar hooks novamente antes de conectar. |

## `src/settings-tab-sessions.js` (74 textos)

Componentes: `buildDashboardRow`×2, `buildButton`×3, `buildQuotaRingGroup`×2, `buildSwitchRow`×12, `buildQuotaRingDisplayModeRow`×2, `buildQuotaAlertThresholdsRow`×2, `buildQuotaNotificationTestRow`×2, `buildProviderRow`×2, `buildSwitch`×1, `buildSegmentedRadio`×1, `buildSettingsSelect`×2, `buildOptionList`×2, `buildHudLabelStyleRow`×2, `buildSettingRow`×1, `buildSessionHudOptionsList`×2, `buildSessionCleanupGroup`×2, `buildNumberInputRow`×4, `buildCollapsibleGroup`×1, `buildSection`×4

| Chave | Inglês | pt-BR |
|---|---|---|
| `rowSessionDashboard` | Sessions dashboard | Painel de sessões |
| `rowSessionDashboardDesc` | Open a window listing every active Claude Code, Codex, and other agent session. | Abre uma janela listando todas as sessões ativas do Claude Code, do Codex e dos outros agentes. |
| `actionOpenDashboard` | Open | Abrir |
| `rowQuotaRingEnabled` | Show quota ring | Mostrar o anel de cota |
| `rowQuotaRingEnabledDesc` | On a pet click, show per-source quota rings (rolling + weekly windows) beside the pet. Independent of the Session HUD; details stay in the Dashboard. | Ao clicar no pet, mostra os anéis de cota por origem (janelas contínua e semanal) ao lado dele. É independente do HUD de sessões; os detalhes ficam no painel. |
| `rowQuotaMergeSources` | Merge quota across machines | Unificar a cota entre máquinas |
| `rowQuotaMergeSourcesDesc` | When the same subscription runs on more than one machine (this machine + WSL / SSH remotes), collapse the per-machine rings into one (freshest report wins). No effect on a single machine. | Quando a mesma assinatura roda em mais de uma máquina (esta + WSL / remotos por SSH), junta os anéis de cada máquina em um só (vale o relatório mais recente). Não muda nada com uma máquina só. |
| `quotaEnabled` | Remind me when quota runs low | Avisar quando a cota estiver acabando |
| `quotaDescription` | Shows a system notification when remaining quota drops below your chosen level. Uses only the quota data Clawd already collects. | Mostra uma notificação do sistema quando a cota restante fica abaixo do nível escolhido. Usa apenas os dados de cota que o Clawd já coleta. |
| `quotaRecovery` | Also remind when quota recovers | Avisar também quando a cota se recuperar |
| `quotaRecoveryDesc` | Once per window, when remaining quota rises above your highest reminder level. | Uma vez por janela, quando a cota restante volta a ficar acima do maior nível de aviso. |
| `rowQuotaRingProviders` | Show beside the pet | Mostrar ao lado do pet |
| `rowQuotaRingProvidersDesc` | Show up to 3. The Dashboard still shows all providers. | Exibe até 3. O Dashboard continua mostrando todos. |
| `quotaRingProvidersLimit` | Show up to 3. Turn one off first. | Exibe até 3. Desative um primeiro. |
| `quotaRingProviderNoData` | No quota data right now. | Nenhum dado de cota no momento. |
| `toastSaveFailed` | Couldn't save: | Não foi possível salvar: |
| `rowQuotaRingDisplayMode` | Quota display | Exibição da cota |
| `rowQuotaRingDisplayModeDesc` | Choose whether the ring and percentage show quota already used or quota still remaining. | Escolha se o anel e a porcentagem mostram a cota já usada ou a cota restante. |
| `quotaRingDisplayUsed` | Used | Usada |
| `quotaRingDisplayRemaining` | Remaining | Restante |
| `quotaThresholds` | When to remind | Quando avisar |
| `quotaThresholdHelp` | Each level reminds you once per quota window. | Cada nível avisa uma vez por janela de cota. |
| `quotaPreset10` | 10% left | 10% restante |
| `quotaPreset20_10` | 20% and 10% left | 20% e 10% restantes |
| `quotaPreset30_20_10` | 30%, 20%, 10% left | 30%, 20%, 10% restantes |
| `quotaPreset50_20_10` | 50%, 20%, 10% left | 50%, 20%, 10% restantes |
| `quotaListSeparator` | , | , |
| `quotaPresetCustom` | Custom: {list} left | Personalizado: {list} restantes |
| `notificationTest` | Test notification | Testar notificação |
| `notificationTestDescMac` | If nothing shows up, allow Clawd in System Settings → Notifications. | Se nada aparecer, permita o Clawd em Ajustes do Sistema → Notificações. |
| `notificationTestDescWin` | If nothing shows up, allow Clawd in Windows Settings → System → Notifications. | Se nada aparecer, permita o Clawd em Configurações do Windows → Sistema → Notificações. |
| `notificationTestDescLinux` | If nothing shows up, check your desktop's notification settings. | Se nada aparecer, verifique as configurações de notificação da sua área de trabalho. |
| `notificationTestSend` | Send | Enviar |
| `notificationTestSent` | Test notification sent. If you didn't see it, check that Clawd is allowed in your system notification settings. | Notificação de teste enviada. Se você não a viu, verifique se o Clawd está permitido nas configurações de notificação do sistema. |
| `notificationTestFailed` | Notification was not shown. Check Do Not Disturb and your system notification settings. | A notificação não apareceu. Confira o modo Não Perturbe e as configurações de notificações do sistema. |
| `rowSessionHudStateLabelStyle` | Label style | Estilo dos rótulos |
| `rowSessionHudStateLabelStyleDesc` | Classic keeps the current layout. Both text styles also label completed and idle sessions. | O estilo clássico mantém o layout atual. Os dois estilos com texto também identificam sessões concluídas e ociosas. |
| `sessionHudStyleClassic` | Classic | Clássico |
| `sessionHudStyleText` | Text only | Só texto |
| `sessionHudStyleDotText` | Dot and text | Ponto e texto |
| `rowSessionHudMaster` | Enable | Ativar |
| `rowSessionStatusBadge` | Show an attention marker | Mostrar indicador de atenção |
| `rowSessionStatusBadgeDesc` | A small marker appears when a session needs input or finishes. Open the session list to clear seen reminders. Click the marker to open the Dashboard. | Um pequeno indicador aparece ao lado do pet quando uma sessão pede uma resposta ou termina. Ver a lista dispensa os avisos exibidos. Clique no indicador para abrir o painel. |
| `rowSessionHudStateLabels` | Show state labels | Mostrar os rótulos de estado |
| `rowSessionHudStateLabelsDesc` | Show a label for each active session. Unread completions keep their bell. | Mostra o estado das sessões ativas. O sino continua indicando conclusões não lidas. |
| `rowSessionHudElapsed` | Show HUD time | Mostrar o tempo no HUD |
| `rowSessionHudElapsedDesc` | Display elapsed time in the Session HUD. Turning this off makes the HUD narrower. | Exibe o tempo decorrido no HUD de sessões. Desligar isso deixa o HUD mais estreito. |
| `rowSessionHudContextUsage` | Show context usage | Mostrar o uso de contexto |
| `rowSessionHudContextUsageDesc` | Display compact token usage when a session reports context-window data. | Exibe o uso de tokens de forma compacta quando a sessão informa dados da janela de contexto. |
| `rowSessionHudCleanupDetached` | Auto-clear detached sessions | Limpar automaticamente as sessões desligadas |
| `rowSessionHudCleanupDetachedDesc` | Hide ended sessions after their terminal closes, then remove them from the session list shortly after. | Oculta as sessões encerradas depois que o terminal delas fecha e as remove da lista de sessões logo em seguida. |
| `rowSessionHudHideCompletedCodexEphemeral` | Collapse completed Codex temporary chats | Recolher conversas temporárias concluídas do Codex |
| `rowSessionHudHideCompletedCodexEphemeralDesc` | Hide completed Codex temporary chats without a saved record from the HUD, including ordinary side chats. Working chats and approval requests stay visible. All sessions remain available in the Dashboard. Completion sounds and animations still play, and phone previews are not affected. | Oculta no HUD as conversas temporárias concluídas do Codex sem registro salvo, incluindo chats laterais comuns. Conversas em andamento ou aguardando aprovação continuam visíveis. Todas as sessões permanecem no Dashboard. O som de conclusão e as animações continuam sendo reproduzidos, e a pré-visualização no celular não é afetada. |
| `rowSessionHudHideActiveCodexEphemeral` | Collapse active Codex temporary chats | Recolher conversas temporárias ativas do Codex |
| `rowSessionHudHideActiveCodexEphemeralDesc` | Hide thinking and working Codex temporary chats without a saved record from the HUD, including active side chats, and stop them from driving the pet's thinking or working animation. This does not end tasks. Approval requests, questions and known subagents stay visible; all sessions remain in the Dashboard. Completion sounds and animations still play, and phone previews are not affected. Turn this | Oculta no HUD as conversas temporárias do Codex sem registro salvo que estão pensando ou trabalhando, incluindo chats laterais ativos, e impede que acionem a animação de pensamento ou trabalho do mascote. Isso não encerra tarefas. Pedidos de aprovação, perguntas e subagentes conhecidos continuam visíveis; todas as sessões permanecem no Dashboard. O som de conclusão e as animações continuam sendo r |
| `rowStaleSession` | Session timeout (idle) | Tempo limite de sessão (ociosa) |
| `rowStaleSessionDesc` | Remote SSH sessions are removed after this much idle time. Local sessions whose terminal is still open are not removed — they just dim to idle. Default 10 min. 0 = never remove by time. Must be at least as long as Working timeout. | As sessões de SSH remoto são removidas depois desse tempo de ociosidade. Sessões locais com o terminal ainda aberto não são removidas — elas só ficam esmaecidas como ociosas. Padrão: 10 min. 0 = nunca remover por tempo. Precisa ser pelo menos igual ao tempo limite de trabalho. |
| `unitMinutes` | min | min |
| `valueDisabled` | Disabled | Desativado |
| `rowStaleWorking` | Working timeout | Tempo limite de trabalho |
| `rowStaleWorkingDesc` | If a session is stuck in working/thinking, mark it idle after this long. Default 5 min. Capped at the Session timeout when that is non-zero. | Se uma sessão travar em trabalhando/pensando, marca-a como ociosa depois desse tempo. Padrão: 5 min. Fica limitado ao tempo limite de sessão quando esse valor não é zero. |
| `unitSeconds` | s | s |
| `rowCodexStaleWorking` | Codex active timeout | Tempo limite do turno ativo do Codex |
| `rowCodexStaleWorkingDesc` | Local Codex only. If an active turn emits no lifecycle activity for this long, mark it idle. Default 20 min. 0 = never time out an active turn by silence; task completion and process exit still apply. | Somente para o Codex local. Se um turno ativo não emitir atividade de ciclo de vida por esse tempo, marca-o como ocioso. Padrão: 20 min. 0 = nunca expirar por silêncio; conclusão da tarefa e saída do processo continuam valendo. |
| `rowStaleDetached` | Cleanup delay after terminal closes | Atraso da limpeza após o terminal fechar |
| `rowStaleDetachedDesc` | Only active when 'Auto-clear detached sessions' is on. After a session's terminal window closes, wait this many seconds before removing it from the HUD. Default 30 s. | Só vale quando 'Limpar automaticamente as sessões desligadas' está ligado. Depois que a janela de terminal de uma sessão fecha, espera esses segundos antes de removê-la do HUD. Padrão: 30 s. |
| `actionResetSessionCleanup` | Reset to defaults | Restaurar os padrões |
| `rowSessionCleanupGroup` | Timeouts | Tempos limite |
| `rowSessionCleanupGroupDesc` | How long Clawd waits before clearing inactive sessions. Mainly affects remote SSH sessions where the terminal isn't visible — raise the limit for long-running remote work, or set Session timeout to 0 to never clear by time. You rarely need to change these. | Quanto tempo o Clawd espera antes de limpar as sessões inativas. Afeta principalmente sessões de SSH remoto, em que o terminal não fica visível — aumente o limite para trabalhos remotos longos ou defina o tempo limite de sessão como 0 para nunca limpar por tempo. Você raramente precisa alterar isto. |
| `sessionsTitle` | Sessions | Sessões |
| `sessionsSubtitle` | The session HUD and quota rings under the pet, plus the session dashboard. | O HUD de sessões e os anéis de cota sob o pet, além do painel de sessões. |
| `sectionSessionHud` | Session HUD | HUD de sessões |
| `sectionQuotaRing` | Quota ring & reminders | Anel de cota e lembretes |
| `sectionAdvanced` | Advanced | Avançado |

## `src/settings-tab-shortcuts.js` (17 textos)

Componentes: `buildShortcutRow`×2, `buildShortcutButton`×7, `buildFixedKeyRow`×7, `buildSection`×1

| Chave | Inglês | pt-BR |
|---|---|---|
| `toastSaveFailed` | Couldn't save: | Não foi possível salvar: |
| `shortcutErrorRegistrationFailed` | Saved, but currently not active due to system conflict. Rebind or try again later. | Salvo, mas inativo no momento por conflito com o sistema. Refaça o atalho ou tente de novo mais tarde. |
| `shortcutRecordingHint` | Press keys (Esc) | Pressione as teclas (Esc) |
| `shortcutUnassigned` | — unassigned — | — sem atalho — |
| `shortcutRecordButton` | Change | Alterar |
| `shortcutClearButton` | Clear | Limpar |
| `shortcutResetButton` | Reset | Redefinir |
| `shortcutsTitle` | Shortcuts | Atalhos |
| `shortcutsSubtitle` | Set global shortcuts for pet visibility and permission actions. Leave a field empty to unbind it. | Defina atalhos globais para a visibilidade do pet e as ações de permissão. Deixe um campo vazio para remover o atalho. |
| `shortcutResetAllButton` | Reset All | Redefinir tudo |
| `shortcutLabelBubbleNextOption` | Bubble: Next option | Balão: próxima opção |
| `shortcutLabelBubblePrevOption` | Bubble: Previous option | Balão: opção anterior |
| `shortcutLabelBubbleToggleOption` | Bubble: Toggle option | Balão: marcar/desmarcar opção |
| `shortcutLabelBubbleSubmit` | Bubble: Submit answer | Balão: enviar resposta |
| `shortcutLabelPetReveal` | Click pet: Show pet overlays | Clicar no pet: mostrar as sobreposições do pet |
| `shortcutLabelOpenDashboard` | Ctrl/Cmd + Click pet: Open Dashboard | Ctrl/Cmd + clique no pet: abrir o painel |
| `shortcutBuiltinKeyTooltip` | Built-in key, not customizable | Tecla nativa, não personalizável |

## `src/settings-tab-telegram-approval.js` (226 textos)

Componentes: `buildTelegramChannelCard`×2, `buildFeishuChannelCard`×2, `buildSlackChannelCard`×2, `buildMobileChannelCard`×2, `buildTokenRow`×3, `buildRecipientRow`×3, `buildCompletionOutputRow`×2, `buildDirectSendRow`×2, `buildDetailGroup`×6, `buildCollapsibleGroup`×6, `buildTelegramEnabledSwitch`×2, `buildButton`×16, `buildFeishuPlatformRow`×3, `buildFeishuSecretsRow`×3, `buildFeishuApproverRow`×3, `buildFeishuEventSubRow`×3, `buildFeishuTimeoutRow`×2, `buildFeishuEnabledSwitch`×2, `buildChannelHeaderRow`×1, `buildTokenStoredRow`×2, `buildTokenEditRow`×2, `buildSettingRow`×7, `buildTextInput`×6, `buildSwitch`×5, `buildSegmentedRadio`×3, `buildFeishuSecretsStoredRow`×2, `buildFeishuSecretsEditRow`×2, `buildFeishuSecretInput`×5, `buildSettingsSelect`×1, `buildSlackSecretsRow`×3, `buildSlackChannelIdRow`×3, `buildSlackSwitchRow`×5, `buildSlackEnabledSwitch`×2, `buildSlackSecretInput`×3

| Chave | Inglês | pt-BR |
|---|---|---|
| `telegramApprovalVerificationInvalidToken` | Telegram rejected the bot token (401). Verify or replace the token, then retry. | O Telegram rejeitou o token do bot (401). Verifique ou substitua o token e tente novamente. |
| `telegramApprovalVerificationForbidden` | Telegram could not message this user (403). Send /start to the bot, make sure it is not blocked, and verify the recipient. | O Telegram não conseguiu enviar mensagem a este usuário (403). Envie /start ao bot, confirme que ele não está bloqueado e verifique o destinatário. |
| `telegramApprovalVerificationInvalidRecipient` | Telegram rejected the recipient or request (400). Verify the numeric user ID and start a private chat with the bot. | O Telegram rejeitou o destinatário ou a solicitação (400). Verifique o ID numérico do usuário e inicie uma conversa privada com o bot. |
| `telegramApprovalVerificationPollingConflict` | Another process is polling this bot (409). Stop the bot integration on the other machine or in the other Clawd profile, wait a few seconds, then retry. | Outro processo está consultando este bot (409). Pare a integração que usa este bot em outra máquina ou perfil do Clawd, aguarde alguns segundos e tente novamente. |
| `telegramApprovalVerificationWebhookConflict` | This bot still has a webhook (409). Use a dedicated bot or remove the webhook manually, then retry. | Este bot ainda tem um webhook (409). Use um bot dedicado ou remova o webhook manualmente e tente novamente. |
| `telegramApprovalVerificationRateLimited` | Telegram is rate limiting this bot (429). Wait a moment, then retry. | O Telegram está limitando este bot (429). Aguarde um momento e tente novamente. |
| `telegramApprovalVerificationNetwork` | Clawd could not reach Telegram. Check the network, system proxy, and any CLAWD_TG_PROXY override, then retry. | O Clawd não conseguiu acessar o Telegram. Verifique a rede, o proxy do sistema e qualquer substituição de CLAWD_TG_PROXY e tente novamente. |
| `telegramApprovalVerificationTimeout` | Verification timed out. Tap the test card within 60 seconds; if you already did, check the network or proxy. | A verificação expirou. Toque no cartão de teste em até 60 segundos; se já tocou, verifique a rede ou o proxy. |
| `telegramApprovalVerificationTokenMissing` | Clawd could not read the saved bot token. Save the token again, then retry. | O Clawd não conseguiu ler o token salvo do bot. Salve o token novamente e tente outra vez. |
| `telegramApprovalVerificationApplyFailed` | Native verification could not start, finish, or save its result. Retry; if it continues, check permission-debug.log. | Não foi possível iniciar ou concluir a verificação nativa nem salvar o resultado. Tente novamente; se persistir, consulte permission-debug.log. |
| `feishuApprovalLookupMissingCredentials` | Save the {brand} App ID and App Secret before looking up an approver. | Salve o App ID e o App Secret do {brand} antes de consultar um aprovador. |
| `feishuApprovalLookupInvalidAppId` | The saved {brand} App ID must start with cli_. | O App ID salvo do {brand} deve começar com cli_. |
| `feishuApprovalLookupCredentialProvenanceUnknown` | Confirm which platform owns the saved {brand} credentials, then save them again. | Confirme a qual plataforma pertencem as credenciais salvas do {brand} e salve-as novamente. |
| `feishuApprovalLookupCredentialPlatformMismatch` | The saved credentials belong to the other {brand} platform. Replace them before continuing. | As credenciais salvas pertencem à outra plataforma do {brand}. Substitua-as antes de continuar. |
| `feishuApprovalApproverNotConfigured` | No approver is configured yet. | Nenhum aprovador foi configurado ainda. |
| `feishuApprovalLookupApproverProvenanceUnknown` | Confirm and save the {brand} approver again for this app. | Confirme e salve novamente o aprovador do {brand} para este app. |
| `feishuApprovalLookupApproverBindingIncomplete` | The saved {brand} approver is missing its app binding. Confirm it again. | O aprovador salvo do {brand} está sem a vinculação ao app. Confirme-o novamente. |
| `feishuApprovalLookupApproverPlatformMismatch` | The saved {brand} approver belongs to the other platform. Confirm it again. | O aprovador salvo do {brand} pertence à outra plataforma. Confirme-o novamente. |
| `feishuApprovalLookupApproverAppMismatch` | The saved {brand} approver belongs to a different app. Confirm it again. | O aprovador salvo do {brand} pertence a outro app. Confirme-o novamente. |
| `feishuApprovalLookupRequiresOpenId` | Email lookup results must be saved as open_id. | Os resultados da consulta por e-mail devem ser salvos como open_id. |
| `feishuApprovalTestNoResponse` | The test card was sent, but no button press came back within 60 seconds. This usually means the card.action.trigger callback is not subscribed in the {brand} Open Platform. Expand the card callback guide and check the callback subscription. | O card de teste foi enviado, mas nenhum clique em botão voltou em 60 segundos. Isso normalmente significa que o callback card.action.trigger não está assinado na Open Platform do {brand}. Expanda o guia do callback de card e confira a assinatura do callback. |
| `feishuApprovalTestNotConnected` | The {brand} long connection is not established. Check the App ID / App Secret, confirm the platform above matches your app, check your network, then try again. | A long connection do {brand} não foi estabelecida. Verifique o App ID / App Secret, confirme se a plataforma acima corresponde ao seu app, verifique a rede e tente de novo. |
| `feishuApprovalTestSendFailed` | Sending the test card failed — check the approver user id and the bot's messaging permission. | O envio do card de teste falhou — verifique o user id do aprovador e a permissão de mensagens do bot. |
| `feishuApprovalErrorDisabled` | {brand} approval is turned off. | A aprovação pelo {brand} está desligada. |
| `feishuApprovalErrorMissingSecret` | App ID and App Secret are not saved yet. | O App ID e o App Secret ainda não foram salvos. |
| `feishuApprovalErrorInvalidConfig` | The {brand} approval config is incomplete — check the approver user id. | A configuração de aprovação pelo {brand} está incompleta — confira o user id do aprovador. |
| `feishuApprovalErrorInvalidSecret` | That App ID does not look like a self-built app id — {brand} self-built app ids start with cli_. | Esse App ID não parece ser de um app self-built — os ids de app self-built do {brand} começam com cli_. |
| `feishuApprovalErrorNotRunning` | The {brand} approval client is not running. | O cliente de aprovação do {brand} não está rodando. |
| `feishuApprovalApproverEmpty` | Enter the {brand} approver user id first. | Informe primeiro o user id do aprovador no {brand}. |
| `feishuApprovalApproverInvalidId` | Enter a valid approver user ID without spaces. | Digite um user ID de aprovador válido, sem espaços. |
| `feishuApprovalLookupInvalidPlatform` | Choose the correct Feishu or Lark platform first. | Escolha primeiro a plataforma correta: Feishu ou Lark. |
| `feishuApprovalLookupInvalidEmail` | Enter a valid approver email address. | Digite um endereço de e-mail válido para o aprovador. |
| `feishuApprovalLookupUnsavedCredentials` | Save or discard the pending {brand} credential edits before looking up an approver. | Salve ou descarte as edições pendentes das credenciais do {brand} antes de consultar um aprovador. |
| `feishuApprovalLookupIncompleteCredentials` | Enter both the {brand} App ID and App Secret. | Informe o App ID e o App Secret do {brand}. |
| `feishuApprovalLookupMissingContactScope` | The {brand} app needs contact access to look up an approver by email. | O app do {brand} precisa de acesso aos contatos para consultar um aprovador por e-mail. |
| `feishuApprovalLookupApproverNotFound` | No {brand} user was found for that email address. | Nenhum usuário do {brand} foi encontrado para esse endereço de e-mail. |
| `feishuApprovalLookupCancelled` | The approver lookup was cancelled. | A consulta do aprovador foi cancelada. |
| `feishuApprovalLookupSuperseded` | A newer approver lookup replaced this one. Try again. | Uma consulta mais recente substituiu esta. Tente novamente. |
| `feishuApprovalLookupCredentialsChanged` | Credentials changed after the lookup. Run it again. | As credenciais mudaram após a consulta. Execute-a novamente. |
| `feishuApprovalLookupFailed` | Could not look up the {brand} approver by email. | Não foi possível consultar o aprovador do {brand} por e-mail. |
| `feishuApprovalErrorConnectionTimeout` | Could not reach {brand} within {seconds}s. Check that the platform above matches your app, then the App ID / App Secret and your network. | Não foi possível alcançar o {brand} em {seconds}s. Verifique se a plataforma acima corresponde ao seu app e depois o App ID / App Secret e a sua rede. |
| `feishuApprovalErrorReconnectTimeout` | Lost the {brand} long connection and could not reconnect within {seconds}s. Clawd keeps retrying in the background. | A long connection do {brand} caiu e não foi possível reconectar em {seconds}s. O Clawd continua tentando em segundo plano. |
| `feishuApprovalErrorWrongPlatform` | The selected platform does not match your app — this App ID is registered on the other platform. Switch the platform above. | A plataforma selecionada não corresponde ao seu app — este App ID está registrado na outra plataforma. Troque a plataforma acima. |
| `feishuApprovalCardFailed` | {brand} approval reported a failure. Check the message below or restart. | A aprovação pelo {brand} relatou uma falha. Veja a mensagem abaixo ou reinicie. |
| `telegramApprovalCardFailed` | Native Telegram verification failed. Correct the configuration or retry. | A verificação nativa do Telegram falhou. Corrija a configuração ou tente novamente. |
| `feishuApprovalBrandLark` | Lark | Lark |
| `feishuApprovalBrandFeishu` | Feishu | Feishu |
| `toastSaveFailed` | Couldn't save: | Não foi possível salvar: |
| `permissionsChannelsIntro` | Local permission bubbles still appear; once a channel is connected, the same request is sent there too and the first answer wins. Secrets stay on this machine, outside prefs. | Os balões locais de permissão continuam aparecendo; ao conectar um canal, o mesmo pedido também é enviado para lá e a primeira resposta vale. Os segredos ficam nesta máquina, fora das preferências. |
| `telegramMigrationErrorToast` | Telegram migration: {code} | Migração do Telegram: {code} |
| `telegramApprovalChannelName` | Telegram | Telegram |
| `telegramSetupFoot` | After both steps are saved, a switch appears in the card header. Turning it on sends a verification card to Telegram; tap it within 60 seconds to connect. | Depois de salvar as duas etapas, um interruptor aparece no cabeçalho do cartão. Ao ativá-lo, um cartão de verificação é enviado ao Telegram; toque nele em até 60 segundos para conectar. |
| `settingsGroupConnection` | Connection | Conexão |
| `settingsGroupNotifications` | Notifications | Notificações |
| `telegramApprovalTestAfterEnable` | Can send a test card after enabling | É possível enviar um cartão de teste depois de ativar |
| `telegramApprovalSendTest` | Send test card | Enviar cartão de teste |
| `telegramApprovalTesting` | Waiting… | Aguardando… |
| `telegramNativeMigrationEyebrow` | Migration required | Migração necessária |
| `telegramNativeReverifyTitle` | Telegram native connection needs verification | A conexão nativa com o Telegram precisa ser verificada |
| `telegramLegacyRetiredTitle` | Telegram legacy mode has been retired | O modo antigo do Telegram foi descontinuado |
| `telegramNativeReverifyBody` | Your existing settings are ready. Verify this connection before Telegram approval can run. | Suas configurações atuais estão prontas. Verifique esta conexão antes que a aprovação pelo Telegram possa rodar. |
| `telegramLegacyRetiredBody` | Your existing bot token and recipient settings will be reused. Verify the native connection to continue using Telegram approval. | Seu token de bot e as configurações de destinatário atuais serão reaproveitados. Verifique a conexão nativa para continuar usando a aprovação pelo Telegram. |
| `telegramNativeMigrationTimeout` | Your settings were kept, and Telegram remains off until verification succeeds. | Suas configurações foram mantidas, e o Telegram continuará desativado até a verificação ser concluída. |
| `telegramNativeMigrationStartFailed` | Your settings were kept. Resolve the issue above, then retry. | Suas configurações foram mantidas. Resolva o problema acima e tente novamente. |
| `telegramNativeMigrationFailed` | Your settings were kept. Correct the issue above, then retry. | Suas configurações foram mantidas. Corrija o problema acima e tente novamente. |
| `telegramNativeMigrationWaiting` | Waiting for Telegram confirmation… | Aguardando a confirmação do Telegram… |
| `telegramNativeMigrationVerify` | Verify native and switch | Verificar a nativa e trocar |
| `telegramNativeMigrationDisable` | Turn off Telegram | Desligar o Telegram |
| `telegramNativeMigrationGuide` | Migration guide | Guia de migração |
| `feishuApprovalChannelName` | Feishu / Lark | Feishu / Lark |
| `feishuSetupFoot` | Save, then turn on the switch in the card header. Once the long connection is online, subscribe to the “card.action.trigger” callback in the {brand} console, or Clawd never receives button presses. | Salve e ative o interruptor no cabeçalho do cartão. Quando a conexão longa estiver online, assine o callback “card.action.trigger” no console do {brand}, senão o Clawd nunca recebe os cliques nos botões. |
| `settingsGroupAdvanced` | Advanced | Avançado |
| `mobileChannelName` | LAN Approval | Aprovação na rede local |
| `channelSetupTitle` | Start setup | Começar a configurar |
| `telegramApprovalCardMissingBoth` | Not configured · needs a bot token and your user ID | Não configurado · precisa de um token de bot e do seu user ID |
| `telegramApprovalCardMissingToken` | Still needs a bot token | Ainda falta o token do bot |
| `telegramApprovalCardMissingRecipient` | Still needs your Telegram user ID | Ainda falta o seu user ID do Telegram |
| `telegramApprovalCardRunning` | Telegram approval is live. Approvals will route to your bot. | A aprovação pelo Telegram está ativa. As aprovações serão encaminhadas ao seu bot. |
| `telegramApprovalCardStarting` | Connecting native Telegram approval… | Conectando a aprovação nativa pelo Telegram… |
| `telegramApprovalCardReadyToEnable` | Token and recipient are saved, not enabled yet · the switch on the right sends a verification card first | Token e destinatário salvos, ainda não ativado · o interruptor à direita envia primeiro um cartão de verificação |
| `feishuApprovalCardRunning` | {brand} approval is live. Approval cards will route to your bot. | A aprovação pelo {brand} está ativa. Os cards de aprovação serão encaminhados ao seu bot. |
| `feishuApprovalCardStarting` | Connecting to the {brand} long connection… | Conectando à long connection do {brand}… |
| `feishuApprovalCardReadyToEnable` | App credentials and approver are saved, not enabled yet · the switch on the right opens the long connection | Credenciais do app e aprovador salvos, ainda não ativado · o interruptor à direita abre a conexão longa |
| `feishuApprovalCardMissingBoth` | Not configured · needs app credentials and an approver | Não configurado · precisa das credenciais do app e de um aprovador |
| `feishuApprovalCardMissingSecrets` | Still needs {brand} app credentials | Ainda faltam as credenciais do app {brand} |
| `feishuApprovalCardMissingApprover` | Still needs an approver | Ainda falta um aprovador |
| `telegramApprovalTokenConfiguredLabel` | Bot token | Token do bot |
| `telegramApprovalTokenConfiguredNoMask` | (stored) | (guardado) |
| `telegramApprovalTokenConfiguredDesc` | Stored on this machine, never in prefs. Click “Replace” if you changed bots. | Guardado nesta máquina, nunca nas preferências. Clique em “Substituir” se trocou de bot. |
| `telegramApprovalReplaceToken` | Replace | Substituir |
| `telegramApprovalTokenReplaceHintHtml` | Pasting a new token replaces the saved one. Get a fresh one from [@BotFather](https://t.me/botfather) if needed. | Colar um token novo substitui o que está salvo. Se precisar, pegue um novo com o [@BotFather](https://t.me/botfather). |
| `telegramApprovalBotTokenHintHtml` | Create a dedicated bot with [@BotFather](https://t.me/botfather) using /newbot, then paste the token here. | Crie um bot dedicado com o [@BotFather](https://t.me/botfather) usando /newbot e cole o token aqui. |
| `telegramApprovalBotToken` | Bot token | Token do bot |
| `telegramApprovalTokenCurrent` | Current: {masked} | Atual: {masked} |
| `telegramApprovalBotTokenPlaceholder` | Paste new bot token | Cole o novo token do bot |
| `telegramApprovalSaving` | Saving… | Salvando… |
| `telegramApprovalSaveToken` | Save | Salvar |
| `telegramApprovalTokenEmpty` | Paste a Telegram bot token first. | Cole primeiro um token de bot do Telegram. |
| `telegramApprovalTokenSaveFailed` | Could not save Telegram bot token. | Não foi possível salvar o token do bot do Telegram. |
| `telegramApprovalTokenSaved` | Token saved. | Token salvo. |
| `telegramApprovalCancel` | Cancel | Cancelar |
| `telegramApprovalRecipientLabel` | Recipient (your Telegram user ID) | Destinatário (seu user ID do Telegram) |
| `telegramApprovalRecipientHintHtml` | Find [@userinfobot](https://t.me/userinfobot) and send /start to get your numeric ID; then send /start to your own bot once, or it cannot message you. | Encontre o [@userinfobot](https://t.me/userinfobot) e envie /start para obter seu ID numérico; depois envie /start ao seu próprio bot uma vez, senão ele não consegue falar com você. |
| `telegramApprovalRecipientPlaceholder` | e.g. 123456789 | ex.: 123456789 |
| `telegramApprovalSaveRecipient` | Save | Salvar |
| `telegramApprovalRecipientEmpty` | Enter your Telegram user id first. | Informe primeiro o seu user id do Telegram. |
| `telegramApprovalRecipientInvalid` | Telegram user id must be a number with at least 5 digits. | O user id do Telegram precisa ser um número com pelo menos 5 dígitos. |
| `telegramApprovalToggle` | Enable Telegram approval | Ativar a aprovação pelo Telegram |
| `telegramApprovalTestSent` | Telegram test completed. | Teste do Telegram concluído. |
| `telegramApprovalTestFailed` | Telegram test failed. | O teste do Telegram falhou. |
| `telegramApprovalDirectSend` | Reply to completion notifications | Responder às notificações de conclusão |
| `telegramApprovalDirectSendDesc` | Reply directly to that completion notification to send one line to that session. Known Codex Desktop and Codex CLI sessions use the Codex thread queue; other supported Windows sessions write straight into the terminal; unsupported targets are copied to the clipboard. After a restart or a Telegram settings change, reply to a newly delivered notification. | Responda diretamente à notificação de conclusão para enviar uma linha à sessão correspondente. Sessões conhecidas do Codex Desktop e do Codex CLI usam a fila de threads do Codex; as outras sessões compatíveis no Windows escrevem direto no terminal; destinos sem suporte são copiados para a área de transferência. Depois de reiniciar ou mudar as configurações do Telegram, responda a uma nova notifica |
| `telegramApprovalCompletionOutput` | Completion notification | Notificação de conclusão |
| `telegramApprovalCompletionOutputDesc` | Send a Telegram message when a task finishes. “Include full response” also sends the assistant’s last reply, which may contain code, paths, or other sensitive content. | Envie uma mensagem no Telegram quando uma tarefa terminar. “Incluir resposta completa” também envia a última resposta do assistente, que pode conter código, caminhos ou outros dados sensíveis. |
| `telegramApprovalCompletionOutputFullConfirmTitle` | Send full responses to Telegram? | Enviar a resposta completa ao Telegram? |
| `telegramApprovalCompletionOutputFullConfirm` | Clawd will include the assistant's complete final response in Telegram completion notifications. Responses may contain code, file contents, paths, or other sensitive information. | O Clawd incluirá a resposta final completa do assistente nas notificações de conclusão do Telegram. A resposta pode conter código, conteúdo de arquivos, caminhos ou outras informações sensíveis. |
| `telegramApprovalCompletionOutputFullConfirmAction` | Send full response | Enviar resposta completa |
| `feishuApprovalPlatformLabel` | Platform | Plataforma |
| `feishuApprovalPlatformDesc` | Pick where the app is registered; the two sides do not share credentials. | Escolha onde o app está registrado; os dois lados não compartilham credenciais. |
| `feishuApprovalSecretsConfiguredLabel` | App credentials | Credenciais do app |
| `feishuApprovalSecretsConfiguredNoMask` | (stored) | (guardados) |
| `feishuApprovalSecretsConfiguredDesc` | Stored on this machine, never in prefs. Click “Replace” if you switch apps. | Guardadas nesta máquina, nunca nas preferências. Clique em “Substituir” se trocar de app. |
| `feishuApprovalReplaceSecrets` | Replace | Substituir |
| `feishuApprovalSecretsReplaceHintHtml` | For the same App, blank Verification Token and Encrypt Key fields keep their saved values. Replacing the App clears those blank fields after confirmation. | No mesmo app, deixar o Verification Token e a Encrypt Key em branco mantém os valores salvos. Ao substituir o app, esses campos em branco serão limpos após a confirmação. |
| `feishuApprovalSecretsHintHtml` | The App ID and App Secret of your {brand} self-built app. Verification Token and Encrypt Key are only needed if you enabled them in the app's event settings. | O App ID e o App Secret do seu app self-built do {brand}. O Verification Token e a Encrypt Key só são necessários se você os ativou nas configurações de eventos do app. |
| `feishuApprovalSecretsLabel` | {brand} app credentials | Credenciais do app do {brand} |
| `feishuApprovalSecretsCurrent` | Current App ID: {masked} | App ID atual: {masked} |
| `feishuApprovalAppIdPlaceholder` | App ID, e.g. cli_xxx | App ID, ex.: cli_xxx |
| `feishuApprovalAppSecretPlaceholder` | App Secret | App Secret |
| `feishuApprovalVerificationTokenPlaceholder` | Verification Token (optional) | Verification Token (opcional) |
| `feishuApprovalEncryptKeyPlaceholder` | Encrypt Key (optional) | Encrypt Key (opcional) |
| `feishuApprovalSaving` | Saving… | Salvando… |
| `feishuApprovalSaveSecrets` | Save | Salvar |
| `feishuApprovalSecretsRequired` | Enter App ID and App Secret first. | Informe primeiro o App ID e o App Secret. |
| `feishuApprovalSecretsEmpty` | Enter at least one {brand} secret to update. | Informe pelo menos um segredo do {brand} para atualizar. |
| `feishuApprovalSecretsSaveFailed` | Could not save {brand} secrets. | Não foi possível salvar os segredos do {brand}. |
| `feishuApprovalSecretsSaved` | {brand} secrets saved. | Segredos do {brand} salvos. |
| `feishuApprovalClearSecretsDraft` | Clear | Limpar |
| `feishuApprovalEventSubStep1Html` | 1. Open [{brand} Open Platform]({consoleUrl}) → your app → Events & Callbacks. | 1. Abra a [Open Platform do {brand}]({consoleUrl}) → seu app → Events & Callbacks. |
| `feishuApprovalEventSubStep2` | 2. Turn on the switch in this card's header and wait for the long connection to come online, then select long connection as the subscription method in {brand}. | 2. Ative o interruptor no cabeçalho deste cartão e aguarde a long connection ficar online. Depois, escolha long connection como método de assinatura no {brand}. |
| `feishuApprovalEventSubStep3` | 3. Add the "card.action.trigger" callback — not the legacy card.action.trigger_v1, which cannot use long connections. | 3. Adicione o callback "card.action.trigger" — e não o antigo card.action.trigger_v1, que não funciona com long connections. |
| `feishuApprovalEventSubStep4` | 4. If {brand} asks for a release, publish a new app version, then send a test card below. | 4. Se o {brand} pedir uma publicação, publique uma nova versão do app e depois envie um card de teste abaixo. |
| `feishuApprovalEventSubLabel` | Card callback guide (4 steps) | Guia do callback de card (4 passos) |
| `feishuApprovalEventSubDesc` | Once the long connection is online, subscribe to the “card.action.trigger” callback in the {brand} console, or Clawd never receives button presses. | Quando a conexão longa estiver online, assine o callback “card.action.trigger” no console do {brand}, senão o Clawd nunca recebe os cliques nos botões. |
| `feishuApprovalApproverLabel` | {brand} approver email or user ID | Aprovador ({brand} e-mail ou user ID) |
| `feishuApprovalApproverHintHtml` | Enter an email to look up open_id automatically; or pick a type and paste an ID. | Digite um e-mail para consultar o open_id automaticamente; ou escolha um tipo e cole um ID. |
| `feishuApprovalIdTypeUserIdNote` | user_id also needs the "Get user user ID" permission on your app. open_id and union_id do not. | O user_id também exige a permissão "Get user user ID" no seu app. O open_id e o union_id não exigem. |
| `feishuApprovalApproverReconfirmationWarning` | This saved {brand} approver predates app-identity binding. Confirm and save it again before enabling or testing. | Este aprovador do {brand} foi salvo antes da vinculação à identidade do app. Confirme e salve novamente antes de ativar ou testar. |
| `feishuApprovalIdTypeLabel` | ID type | Tipo de ID |
| `feishuApprovalApproverPlaceholder` | e.g. ou_xxx or name@example.com | ex.: ou_xxx ou nome@exemplo.com |
| `feishuApprovalLookupCancelling` | Cancelling… | Cancelando… |
| `feishuApprovalLookupCancel` | Cancel lookup | Cancelar consulta |
| `feishuApprovalSaveApprover` | Save | Salvar |
| `feishuApprovalPersistenceFailed` | Could not save remote approval settings. Try again. | Não foi possível salvar as configurações de aprovação remota. Tente novamente. |
| `feishuApprovalConfigSaved` | {brand} approval config saved. | Configuração de aprovação pelo {brand} salva. |
| `feishuApprovalApiExplorerGuideDesc` | {brand} open_id values are app-specific. Automatic email lookup requires contact:user.id:readonly. | Os valores de open_id do {brand} são específicos de cada app. A consulta automática por e-mail exige contact:user.id:readonly. |
| `feishuApprovalApiExplorerGuideLinkHtml` | Open the [{brand} API Explorer: batch_get_id]({apiExplorerUrl}). | Abra o [API Explorer do {brand}: batch_get_id]({apiExplorerUrl}). |
| `feishuApprovalApiExplorerGuideManual` | Run the endpoint for the approver, then paste the returned ou_... value above. | Execute o endpoint para o aprovador e cole acima o valor ou_... retornado. |
| `feishuApprovalApiExplorerGuideTitle` | Get open_id manually | Obter o open_id manualmente |
| `feishuApprovalToggle` | Enable {brand} approval | Ativar a aprovação pelo {brand} |
| `feishuApprovalTestAfterEnable` | Can send a test card after enabling and connecting | É possível enviar um cartão de teste depois de ativar e conectar |
| `feishuApprovalSendTest` | Send test card | Enviar cartão de teste |
| `feishuApprovalTesting` | Waiting… | Aguardando… |
| `feishuApprovalTestSent` | {brand} test completed. | Teste do {brand} concluído. |
| `feishuApprovalTestFailed` | {brand} test failed. | O teste do {brand} falhou. |
| `feishuApprovalConnectionTimeout` | Long connection timeout | Tempo limite da long connection |
| `feishuApprovalConnectionTimeoutDesc` | If the connection is not up after this delay, show failed; {brand} keeps reconnecting underneath. | Se a conexão não subir depois deste tempo, mostre falha; o {brand} continua tentando reconectar por baixo. |
| `feishuApprovalConnectionTimeoutOption` | {seconds}s | {seconds}s |
| `feishuApprovalLookupCancelFailed` | Could not cancel the approver lookup. Try again. | Não foi possível cancelar a consulta do aprovador. Tente novamente. |
| `telegramApprovalConfigSaved` | Telegram approval config saved. | Configuração de aprovação pelo Telegram salva. |
| `feishuApprovalCredentialsReplaceConfirmTitle` | Replace the saved app credentials? | Substituir as credenciais salvas do app? |
| `feishuApprovalCredentialsReplaceConfirmDetail` | This changes the saved App identity. Blank Verification Token and Encrypt Key fields will be cleared. Continue? | Isso altera a identidade salva do app. Os campos Verification Token e Encrypt Key deixados em branco serão limpos. Deseja continuar? |
| `feishuApprovalCredentialsReplaceConfirmAction` | Replace credentials | Substituir credenciais |
| `slackNotifyCardRunning` | Running · notifications only, no approvals in Slack | Em execução · somente notificações, sem aprovações no Slack |
| `slackNotifyCardReadyToEnable` | Configured, not enabled yet · notifications only, no approvals in Slack | Configurado, ainda não ativado · somente notificações, sem aprovações no Slack |
| `slackNotifyCardMissingSecret` | Not configured · notifications only, no approvals · needs a webhook or bot token | Não configurado · somente notificações, sem aprovações · precisa de webhook ou token de bot |
| `mobileStatusRunning` | Bridge running · the phone can only watch for now, not approve | Ponte em execução · por enquanto o celular só pode acompanhar, não aprovar |
| `mobileStatusOff` | Off · turning it on lets phones on the same Wi-Fi see session status | Desligado · ao ativar, celulares na mesma Wi-Fi podem ver o status das sessões |
| `slackNotifyTransportWebhook` | Sending through the Incoming Webhook. | Enviando pelo Incoming Webhook. |
| `slackNotifyTransportBot` | Sending through the bot token. | Enviando pelo token do bot. |
| `slackNotifyTransportNone` | No usable credential yet. | Nenhuma credencial utilizável ainda. |
| `slackNotifyChannelName` | Slack | Slack |
| `slackSetupFoot` | Save, then turn on the switch in the card header. Slack can only send notifications; approvals still happen on the desktop. | Salve e ative o interruptor no cabeçalho do cartão. O Slack só envia notificações; as aprovações continuam no desktop. |
| `slackNotifyEventDone` | Task done | Tarefa concluída |
| `slackNotifyEventDoneDesc` | Notify when a session completes. | Notificar quando uma sessão terminar. |
| `slackNotifyEventError` | Errors & interruptions | Erros e interrupções |
| `slackNotifyEventErrorDesc` | Notify when a session ends with an error or is interrupted. | Notificar quando uma sessão terminar com erro ou for interrompida. |
| `slackNotifyEventPermission` | Permission requests | Solicitações de permissão |
| `slackNotifyEventPermissionDesc` | Post a read-only heads-up when a tool needs approval; Slack cannot answer it, so decide on the desktop. | Envia um aviso somente leitura quando uma ferramenta precisa de aprovação; o Slack não pode respondê-lo, então decida no desktop. |
| `slackNotifyOutputMode` | Include the last reply in completion notifications | Incluir a última resposta nas notificações de conclusão |
| `slackNotifyOutputModeDesc` | Append the assistant’s last output to completion messages. | Anexa a última saída do assistente às mensagens de conclusão. |
| `slackNotifySendTest` | Send test message | Enviar mensagem de teste |
| `slackNotifyTesting` | Sending… | Enviando… |
| `slackNotifySecretsLabel` | Webhook / Bot token | Webhook / token de bot |
| `slackNotifySecretsReplaceHint` | Blank fields keep the saved value. Messages land in that channel and may include the session title, folder name, and host name — use a private channel. | Campos em branco mantêm o valor salvo. As mensagens vão para esse canal e podem incluir o título da sessão, o nome da pasta e o nome do host — use um canal privado. |
| `slackNotifySecretsHint` | Paste an Incoming Webhook URL (recommended), or a Bot token starting with xoxb- that has chat:write. The webhook wins when both are set. Messages land in that channel and may include the session title, folder name, and host name — use a private channel. | Cole uma URL de Incoming Webhook (recomendado) ou um token de bot que comece com xoxb- e tenha chat:write. O webhook vence quando os dois estiverem definidos. As mensagens vão para esse canal e podem incluir o título da sessão, o nome da pasta e o nome do host — use um canal privado. |
| `slackNotifyClearedWebhook` | Webhook URL removed. | URL do webhook removida. |
| `slackNotifyClearedToken` | Bot token removed. | Token do bot removido. |
| `slackNotifySecretsCurrent` | Saved: {masked} | Salvo: {masked} |
| `slackNotifyClear` | Remove | Remover |
| `slackNotifyRevokeNote` | Removing a credential here does not revoke it at Slack — delete the webhook or revoke the token in your Slack app as well. | Remover aqui não revoga no Slack — apague o webhook ou revogue o token no seu app do Slack também. |
| `slackNotifyWebhookPlaceholder` | https://hooks.slack.com/services/… | https://hooks.slack.com/services/… |
| `slackNotifyBotTokenPlaceholder` | xoxb-… (optional) | xoxb-… (opcional) |
| `slackNotifySaving` | Saving… | Salvando… |
| `slackNotifySaveSecrets` | Save | Salvar |
| `slackNotifySecretsRequired` | Enter a webhook URL or a bot token. | Informe uma URL de webhook ou um token de bot. |
| `slackNotifySecretsEmpty` | Enter a value to update, or leave as-is. | Informe um valor para atualizar ou mantenha como está. |
| `slackNotifySecretsSaved` | Slack credentials saved. | Credenciais do Slack salvas. |
| `slackNotifyErrNotFound` | That Slack webhook no longer exists — it may have been deleted. | Este webhook do Slack não existe mais — ele pode ter sido excluído. |
| `slackNotifyErrUnauthorized` | Slack rejected the bot token — it may be invalid or revoked. | O Slack recusou o token do bot — ele pode ser inválido ou ter sido revogado. |
| `slackNotifyErrRateLimited` | Slack is rate limiting this workspace. It will retry shortly. | O Slack está limitando este workspace. Haverá nova tentativa em breve. |
| `slackNotifyErrNetwork` | Could not reach Slack. Check your network connection. | Não foi possível conectar ao Slack. Verifique sua conexão. |
| `slackNotifyErrInvalidWebhook` | That is not a Slack webhook URL — it must start with https://hooks.slack.com/. | Isso não é uma URL de webhook do Slack — precisa começar com https://hooks.slack.com/. |
| `slackNotifyErrInvalidToken` | That is not a bot token — it must start with xoxb-. | Isso não é um token de bot — precisa começar com xoxb-. |
| `slackNotifyErrMissingScope` | The bot token is missing the chat:write scope. | O token do bot não tem o escopo chat:write. |
| `slackNotifyErrChannelNotFound` | The channel ID is wrong, or the bot cannot see that channel. | O ID do canal está errado ou o bot não consegue ver esse canal. |
| `slackNotifyErrNotInChannel` | The bot has not joined that channel. | O bot ainda não entrou nesse canal. |
| `slackNotifySecretsSaveFailed` | Could not save Slack credentials. | Não foi possível salvar as credenciais do Slack. |
| `slackNotifyTestFailed` | Could not send the test message. | Não foi possível enviar a mensagem de teste. |
| `slackNotifyChannelIdLabel` | Channel ID (bot token only) | ID do canal (somente token de bot) |
| `slackNotifyChannelIdHint` | Only needed when using a bot token instead of a webhook. | Necessário apenas ao usar um token de bot em vez de webhook. |
| `slackNotifyChannelIdPlaceholder` | C0123ABCDEF | C0123ABCDEF |
| `slackNotifySaveChannel` | Save channel | Salvar canal |
| `slackNotifyToggle` | Enable Slack notifications | Ativar notificações do Slack |
| `slackNotifyTestSent` | Test message sent. | Mensagem de teste enviada. |
| `slackNotifyConfigSaved` | Slack settings saved. | Configurações do Slack salvas. |

## `src/settings-tab-theme.js` (86 textos)

Componentes: `buildThemeCard`×2, `buildThemeAppearanceRow`×2, `buildThemeTintRow`×2, `buildThemeAccessoryRow`×2, `buildThemeMouthAccessoryRow`×2, `buildHolidayAccessoryRow`×2, `buildSettingsSelect`×4, `buildSwitch`×1, `buildThemeActionGroup`×3, `buildButton`×5

| Chave | Inglês | pt-BR |
|---|---|---|
| `themeTitle` | Theme | Tema |
| `themeSubtitle` | Choose and customize your desktop pet. | Escolha e personalize o seu pet de mesa. |
| `themeEmpty` | No themes available. | Nenhum tema disponível. |
| `themeGroupBuiltIn` | Built-in | Nativos |
| `themeGroupOfficialThemes` | Official themes | Temas oficiais |
| `themeGroupCommunityThemes` | Community themes | Temas da comunidade |
| `themeGroupImportedCodexPets` | Imported Codex Pets | Codex Pets importados |
| `themeGroupUserThemes` | User Themes | Temas do usuário |
| `themeOfficialRetrying` | Reconnecting… | Reconectando… |
| `themeOfficialRetry` | Retry | Repetir |
| `themeOfficialOfflineWithList` | Can't reach GitHub right now. This list may be out of date. | Não foi possível acessar o GitHub agora. Esta lista pode estar desatualizada. |
| `themeOfficialOfflineNoList` | Can't reach GitHub right now, so official themes can't be loaded. | Não foi possível acessar o GitHub agora, então os temas oficiais não podem ser carregados. |
| `themeCapabilityTracked` | Tracked idle | Ociosidade com rastreio |
| `themeCapabilityAnimated` | Animated idle | Ociosidade animada |
| `themeCapabilityStatic` | Static theme | Tema estático |
| `themeCapabilityMini` | Mini | Mini |
| `themeCapabilityDirectSleep` | Direct sleep | Sono direto |
| `themeCapabilityFineMotion` | Fine motion | Movimento fino |
| `themeCapabilityNoReactions` | No reactions | Sem reações |
| `toastSaveFailed` | Couldn't save: | Não foi possível salvar: |
| `themeBackToPets` | Back to pets | Voltar aos pets |
| `themeThumbMissing` | 🎭 | 🎭 |
| `themeActiveIndicator` | ✓ Active | ✓ Ativo |
| `themeAppearanceTitle` | Appearance | Aparência |
| `rowThemeAppearance` | Color scheme | Esquema de cores |
| `themeAppearanceDesc` | Dark suits dark wallpapers. With Follow system, switching the system between light and dark updates the pet automatically. | O escuro combina com papéis de parede escuros. Com Seguir sistema, alternar o sistema entre claro e escuro atualiza o pet automaticamente. |
| `themeAppearanceFollowSystem` | Follow system | Seguir sistema |
| `themeAppearanceLight` | Light | Claro |
| `themeAppearanceDark` | Dark | Escuro |
| `rowPetColor` | Pet color | Cor do pet |
| `themePetColorDesc` | Saved for this pet and applied immediately. | Salvo para este pet e aplicado na hora. |
| `tintNone` | Default | Padrão |
| `rowPetAccessory` | Head accessory | Acessório de cabeça |
| `themePetAccessoryDesc` | Saved as this pet's head accessory and applied immediately. | Salvo como acessório de cabeça deste pet e aplicado na hora. |
| `accessoryNone` | None | Nenhum |
| `rowPetMouthAccessory` | Mouth accessory | Acessório de boca |
| `themePetMouthAccessoryDesc` | Saved as this pet's mouth accessory and applied immediately. | Salvo como acessório de boca deste pet e aplicado na hora. |
| `rowHolidayAccessory` | Holiday auto outfit | Look automático de data comemorativa |
| `themeHolidayAccessoryDesc` | Temporarily replaces the head accessory above around Halloween, Christmas, and New Year, then restores it. | Substitui temporariamente o acessório de cabeça acima perto do Halloween, do Natal e do Ano-Novo e depois o restaura. |
| `themeActionGroupCodexPets` | Codex Pets | Codex Pets |
| `themeImportPetZip` | Import Codex Pet package (.zip) | Importar pacote de Codex Pet (.zip) |
| `themeRefreshImportedPets` | Refresh Codex Pets | Atualizar os Codex Pets |
| `themeActionGroupUserThemes` | User themes | Temas do usuário |
| `themeImportUserThemeZip` | Import Clawd theme package (.zip) | Importar pacote de tema do Clawd (.zip) |
| `themeImportUserThemeZipHint` | Clawd theme zip: root or one top-level folder must contain theme.json. Put SVG, GIF, APNG, PNG, WebP, JPG, or JPEG assets in assets/. Use Codex Pet import for Codex Pet packages. | Zip de tema do Clawd: a raiz ou uma única pasta de primeiro nível precisa conter theme.json. Coloque os arquivos SVG, GIF, APNG, PNG, WebP, JPG ou JPEG em assets/. Para pacotes de Codex Pet, use a importação de Codex Pet. |
| `themeOpenUserThemesFolder` | Open themes folder | Abrir a pasta de temas |
| `themeRefreshThemes` | Refresh themes | Atualizar os temas |
| `toastOfficialThemeCatalogUnavailable` | Can't reach GitHub right now, so this theme can't be installed. Please try again later. | Não foi possível acessar o GitHub agora, então este tema não pode ser instalado. Tente novamente mais tarde. |
| `toastOfficialThemeInstallFailed` | fn:(message) => `Couldn't install theme: ${message}` | fn:(message) => `Não foi possível instalar o tema: ${message}` |
| `themeOfficialViewAnimations` | View animations | Ver animações |
| `themeOfficialDownloading` | fn:(pct) => `Downloading\u2026 ${pct}%` | fn:(pct) => `Baixando\u2026 ${pct}%` |
| `themeOfficialVerifying` | Verifying… | Verificando… |
| `themeOfficialInstalling` | Installing… | Instalando… |
| `themeOfficialCancel` | Cancel | Cancelar |
| `themeOfficialDownloadLabel` | fn:(mib) => `Download \u00b7 ${mib} MB` | fn:(mib) => `Baixar \u00b7 ${mib} MB` |
| `themeOfficialInstalledVersion` | fn:(version) => `Installed v${version}` | fn:(version) => `Instalado v${version}` |
| `themeOfficialUpdateAvailable` | fn:(version) => `v${version} available \u00b7 uninstall, then download again` | fn:(version) => `v${version} disponível \u00b7 desinstale e baixe de novo` |
| `themeOfficialUninstall` | Uninstall | Desinstalar |
| `themeOfficialRepairRequired` | This theme's files failed verification. Uninstall it and download again. | Os arquivos deste tema falharam na verificação. Desinstale e baixe novamente. |
| `themeOfficialUpdateApp` | fn:(version) => `Requires Clawd v${version}` | fn:(version) => `Requer Clawd v${version}` |
| `themeOfficialConflict` | A non-managed theme already uses this id. It is not claimed or removed here. | Um tema não gerenciado já usa este id. O gerenciador oficial não o assume nem o remove. |
| `themeOfficialError` | fn:(message) => `Download failed: ${message}` | fn:(message) => `Falha no download: ${message}` |
| `toastOfficialThemeInstallOk` | fn:(name) => `Installed "${name}".` | fn:(name) => `"${name}" instalado.` |
| `toastOfficialThemeCancelled` | Download cancelled. | Download cancelado. |
| `toastOfficialThemeUninstallFailed` | fn:(message) => `Couldn't uninstall theme: ${message}` | fn:(message) => `Não foi possível desinstalar o tema: ${message}` |
| `toastOfficialThemeUninstallRetry` | fn:(name) => `Switched back to Clawd, but "${name}" could not be removed yet. Retry after restarting Clawd.` | fn:(name) => `Voltou para o Clawd, mas "${name}" ainda não pôde ser removido. Tente de novo após reiniciar o Clawd.` |
| `toastOfficialThemeUninstallOk` | fn:(name) => `Uninstalled "${name}".` | fn:(name) => `"${name}" desinstalado.` |
| `themeBadgeBuiltin` | Built-in | Nativo |
| `themeBadgeCodexPet` | Codex Pet | Codex Pet |
| `themeBadgeCommunity` | Community | Comunidade |
| `themeBadgeOfficial` | Official | Oficial |
| `themeAuthor` | fn:(author) => `By ${author}` | fn:(author) => `Por ${author}` |
| `themeCustomize` | Customize | Personalizar |
| `themeDeleteLabel` | Delete theme | Excluir o tema |
| `themeUninstallPetLabel` | Uninstall | Desinstalar |
| `toastCodexPetsRefreshOk` | fn:(imported, updated, unchanged, removed, invalid, switched) => `Codex Pets refreshed: ${imported} new, ${updated} updated, ${unchanged} unchanged, ${removed} removed${invalid ? `, ${invalid} invalid` : ""}${switched ? "; active theme reset to Clawd" : ""}.` | fn:(imported, updated, unchanged, removed, invalid, switched) => `Codex Pets atualizados: ${imported} ${imported === 1 ? "novo" : "novos"}, ${updated} ${updated === 1 ? "atualizado" : "atualizados"}, ${unchanged} sem mudança, ${removed} ${removed === 1 ? "removido" : "removidos"}${invalid ? `, ${invalid} ${invalid === 1 ? "inválido" : "inválidos"}` : ""}${switched ? "; o tema ativo voltou |
| `toastCodexPetsRefreshFailed` | fn:(message) => `Couldn't refresh Codex Pets: ${message}` | fn:(message) => `Não foi possível atualizar os Codex Pets: ${message}` |
| `toastUserThemesFolderFailed` | Couldn't open themes folder: | Não foi possível abrir a pasta de temas: |
| `toastUserThemeZipImportOk` | fn:(name) => `Imported theme "${name}".` | fn:(name) => `Tema "${name}" importado.` |
| `toastUserThemeZipImportFailed` | fn:(message) => `Couldn't import theme (.zip): ${message}` | fn:(message) => `Não foi possível importar o tema (.zip): ${message}` |
| `toastCodexPetZipImportOk` | fn:(name) => `Imported "${name}" and switched to it.` | fn:(name) => `"${name}" importado e ativado.` |
| `toastCodexPetZipImportFailed` | fn:(message) => `Couldn't import Codex Pet (.zip): ${message}` | fn:(message) => `Não foi possível importar o Codex Pet (.zip): ${message}` |
| `toastCodexPetRemoveOk` | fn:(name, switched) => `Uninstalled "${name}"${switched ? " and switched back to Clawd" : ""}.` | fn:(name, switched) => `"${name}" desinstalado${switched ? " e o tema voltou para o Clawd" : ""}.` |
| `toastCodexPetRemoveFailed` | fn:(message) => `Couldn't uninstall imported pet: ${message}` | fn:(message) => `Não foi possível desinstalar o pet importado: ${message}` |
| `toastThemeDeleteFailed` | Couldn't delete theme: | Não foi possível excluir o tema: |
| `toastThemeDeleted` | Theme deleted. | Tema excluído. |

## `src/settings-ui-core.js` (12 textos)

Componentes: `buildSwitch`×2, `buildSection`×1, `buildButton`×4, `buildDetailGroup`×1, `buildSettingRow`×2, `buildFormField`×2, `buildTextInput`×2, `buildSettingsSelect`×1, `buildTabs`×1, `buildSegmentedRadio`×1, `buildCollapsibleGroup`×1, `buildSwitchRow`×1, `buildShortcutButton`×1, `buildNumberInputRow`×1

| Chave | Inglês | pt-BR |
|---|---|---|
| `toastSaveFailed` | Couldn't save: | Não foi possível salvar: |
| `rowDescToggle` | Details | Detalhes |
| `collapsibleCollapse` | Collapse section | Recolher a seção |
| `collapsibleExpand` | Expand section | Expandir a seção |
| `aboutOpenExternalFailed` | Couldn't open the link in your browser. | Não foi possível abrir o link no seu navegador. |
| `shortcutErrorConflict` | Conflict with {other}. Try another key. | Conflito com {other}. Tente outra tecla. |
| `shortcutErrorReserved` | This combination is reserved. Try another key. | Esta combinação é reservada. Tente outra tecla. |
| `shortcutErrorInvalid` | That key combination is not supported. | Essa combinação de teclas não é suportada. |
| `shortcutErrorNeedsModifier` | Shortcut must include at least one modifier key. | O atalho precisa incluir pelo menos uma tecla modificadora. |
| `shortcutErrorSystemConflict` | Already in use by system or another app. | Já está em uso pelo sistema ou por outro app. |
| `shortcutToastSaved` | Shortcut updated | Atalho atualizado |
| `shortcutErrorRegistrationFailed` | Saved, but currently not active due to system conflict. Rebind or try again later. | Salvo, mas inativo no momento por conflito com o sistema. Refaça o atalho ou tente de novo mais tarde. |

## `src/shortcut-actions.js` (4 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `shortcutLabelTogglePet` | Toggle pet visibility | Mostrar/ocultar o pet |
| `shortcutLabelQuickSelectSession` | Quick-select a session | Seleção rápida de sessão |
| `shortcutLabelPermissionAllow` | Permission: Allow | Permissão: permitir |
| `shortcutLabelPermissionDeny` | Permission: Deny | Permissão: negar |

## `src/state-session-snapshot.js` (21 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `eventLabelPostToolBatch` | Tool batch finished | Lote de ferramentas concluído |
| `eventLabelSessionStart` | Session started | Sessão iniciada |
| `eventLabelSessionEnd` | Session ended | Sessão encerrada |
| `eventLabelUserPromptSubmit` | Prompt submitted | Prompt enviado |
| `eventLabelPreToolUse` | Tool started | Ferramenta iniciada |
| `eventLabelPostToolUse` | Tool finished | Ferramenta concluída |
| `eventLabelPostToolUseFailure` | Tool failed | Ferramenta falhou |
| `eventLabelAfterAgent` | Agent turn ended | Turno do agente encerrado |
| `eventLabelStop` | Response complete | Resposta concluída |
| `eventLabelStopFailure` | Response failed | Resposta falhou |
| `eventLabelApiError` | API error | Erro de API |
| `eventLabelSubagentStart` | Subagent started | Subagente iniciado |
| `eventLabelSubagentStop` | Subagent finished | Subagente concluído |
| `eventLabelPreCompress` | Context compression pending | Compressão de contexto pendente |
| `eventLabelPreCompact` | Context compacting | Compactando o contexto |
| `eventLabelPostCompact` | Context compacted | Contexto compactado |
| `eventLabelNotification` | Notification | Notificação |
| `eventLabelElicitation` | Question asked | Pergunta feita |
| `eventLabelWorktreeCreate` | Worktree created | Worktree criada |
| `eventLabelStaleCleanup` | Session cleaned up | Sessão limpa |
| `sessionCodexUntitled` | Codex chat · {tag} | Conversa do Codex · {tag} |

## `src/state.js` (8 textos)

Componentes: `buildContextMenu`×2, `buildTrayMenu`×2

| Chave | Inglês | pt-BR |
|---|---|---|
| `sessionWorking` | Working | Trabalhando |
| `sessionThinking` | Thinking | Pensando |
| `sessionJuggling` | Juggling | Fazendo malabarismo |
| `sessionIdle` | Idle | Ociosa |
| `sessionSleeping` | Sleeping | Dormindo |
| `sessionJustNow` | just now | agora mesmo |
| `sessionMinAgo` | {n}m ago | há {n}min |
| `sessionHrAgo` | {n}h ago | há {n}h |

## `src/telegram-direct-send.js` (15 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `directSendAckSent` | Sent to terminal for session {session}. | Enviado ao terminal da sessão {session}. |
| `directSendAckQueued` | Queued in Codex session {session}. | Enfileirado na sessão Codex {session}. |
| `directSendAckPastedRestored` | Pasted text into session {session}; press Enter locally to send it. Your previous clipboard text was restored. | Texto colado na sessão {session}; pressione Enter localmente para enviá-lo. O conteúdo anterior da sua área de transferência foi restaurado. |
| `directSendAckPastedManual` | Pasted text into session {session}; press Enter locally to send it. The text is still on this computer's clipboard for manual retry. | Texto colado na sessão {session}; pressione Enter localmente para enviá-lo. O texto continua na área de transferência deste computador para uma nova tentativa manual. |
| `directSendAckCopied` | Copied text to this computer's clipboard for session {session}. Paste and send it locally when ready. | Texto copiado para a área de transferência deste computador, referente à sessão {session}. Cole e envie localmente quando quiser. |
| `directSendPermissionPending` | That session appears to be waiting for a permission decision, so the reply was not submitted. | Essa sessão parece estar aguardando uma decisão de permissão, então a resposta não foi enviada. |
| `directSendSessionChanged` | That session changed after the completion notification, so the reply was not submitted. | Essa sessão mudou depois da notificação de conclusão, então a resposta não foi enviada. |
| `directSendAckFailed` | Direct Send could not confirm complete Console delivery. No text was pasted from the clipboard; check the target terminal before retrying. | O envio direto não confirmou a entrega completa pelo Console. Nenhum texto foi colado pela área de transferência; verifique o terminal de destino antes de tentar novamente. |
| `directSendAckFocusOnlyDogfood` | Focused session {session} on your computer. Direct Send is in focus-only dogfood mode; no text was pasted. | A sessão {session} recebeu foco no seu computador. O envio direto está no modo somente foco para testes internos; nenhum texto foi colado. |
| `directSendAckFocusOnly` | Focused session {session} on your computer. Direct Send did not send text. | A sessão {session} recebeu foco no seu computador. O envio direto não enviou texto. |
| `directSendSessionNotLive` | That session is no longer live on this computer. | Essa sessão não está mais ativa neste computador. |
| `directSendNotFocusable` | That session is not an interactive local terminal on this computer. | Essa sessão não é um terminal local interativo neste computador. |
| `directSendEmptyText` | Send text as a reply to a Clawd completion notification. | Envie um texto respondendo a uma notificação de conclusão do Clawd. |
| `directSendUnmapped` | Reply to a newly delivered Clawd completion notification sent after Direct Send was enabled. Older notifications may no longer select a session after a restart or Telegram settings change. | Responda a uma nova notificação de conclusão do Clawd enviada depois de ativar as respostas. Após reiniciar o Clawd ou alterar as configurações do Telegram, notificações antigas podem deixar de selecionar uma sessão. |
| `directSendFocusUnconfirmed` | I could not confirm that terminal was foregrounded. Direct Send stayed in focus-only fallback; no text was pasted. | Não consegui confirmar que o terminal foi trazido para a frente. O envio direto ficou no modo somente foco; nenhum texto foi colado. |

## `src/telegram-native-runner.js` (49 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `telegramApprovalStatusResolvedElsewhere` | ✅ Resolved outside Telegram | ✅ Resolvido fora do Telegram |
| `telegramApprovalStatusTimedOut` | ⏳ Timed out | ⏳ Expirou |
| `telegramApprovalStatusSessionEnded` | ⏹️ Session ended | ⏹️ Sessão encerrada |
| `telegramApprovalStatusAllowed` | ✅ Allowed | ✅ Permitido |
| `telegramApprovalStatusDenied` | ❌ Denied | ❌ Negado |
| `telegramApprovalStatusApplied` | ✅ Applied | ✅ Aplicado |
| `telegramElicitationProgress` | Question {current}/{total} | Pergunta {current}/{total} |
| `telegramElicitationOtherPrompt` | Reply to this message with your answer. | Responda a esta mensagem com a sua resposta. |
| `telegramElicitationOtherButton` | Other | Outra |
| `telegramElicitationConfirmButton` | Confirm selection | Confirmar a seleção |
| `telegramElicitationBackButton` | ◀ Back | ◀ Voltar |
| `telegramElicitationTerminalButton` | Go to terminal | Ir para o terminal |
| `telegramSessionTrustConfirmButton` | Confirm | Confirmar |
| `telegramSessionTrustCancelButton` | Cancel | Cancelar |
| `telegramApprovalButtonAllowOnce` | Allow once | Permitir uma vez |
| `telegramApprovalButtonDeny` | Deny | Negar |
| `telegramSessionTrustButton` | Trust this session | Confiar nesta sessão |
| `telegramApprovalToastNotAllowed` | Not allowed | Não permitido |
| `telegramApprovalToastExpired` | Expired | Expirado |
| `telegramSessionTrustConfirmText` | Confirm: supported tool requests in this exact session will be approved automatically. Questions and plan reviews still wait for you. | Confirme: os pedidos de ferramenta suportados nesta sessão específica serão aprovados automaticamente. Perguntas e revisões de plano continuam esperando por você. |
| `telegramSessionTrustConfirmToast` | Confirm session trust | Confirme a confiança na sessão |
| `telegramApprovalToastUnavailable` | Unavailable | Indisponível |
| `telegramSessionTrustPreparingToast` | Enabling session trust… | Ativando a confiança na sessão… |
| `telegramSessionTrustStaleToast` | This session trust is no longer current | Esta confiança na sessão não está mais atualizada |
| `telegramSessionTrustRevokedToast` | Session trust revoked | Confiança na sessão revogada |
| `telegramSessionTrustStaleStatus` | This session-trust card is no longer current. | Este card de confiança na sessão não está mais atualizado. |
| `telegramApprovalToastAck` | OK | OK |
| `telegramApprovalToastAllowed` | Allowed | Permitido |
| `telegramApprovalToastDenied` | Denied | Negado |
| `telegramApprovalToastApplied` | Applied | Aplicado |
| `telegramTestMessage` | Clawd: test native Telegram bot. Tap to confirm. | Clawd: teste do bot nativo do Telegram. Toque para confirmar. |
| `telegramTestConfirmButton` | Confirm | Confirmar |
| `telegramSessionTrustRevokeButton` | Revoke session trust | Revogar a confiança na sessão |
| `telegramSessionTrustFailedStatus` | Session trust was not enabled. Use the remaining one-time approval controls if they are still available. | A confiança na sessão não foi ativada. Use os controles de aprovação avulsa que ainda estiverem disponíveis. |
| `telegramSessionTrustRevokedStatus` | Session trust was revoked. | A confiança na sessão foi revogada. |
| `telegramSessionTrustResolvedStatus` | This request was handled elsewhere. | Este pedido foi resolvido em outro lugar. |
| `telegramSessionTrustPreparingStatus` | Enabling session trust… You can revoke it from this card. | Ativando a confiança na sessão… Você pode revogá-la por este card. |
| `telegramSessionTrustAlreadyActiveStatus` | Session trust was already active. This request was approved automatically. | A confiança na sessão já estava ativa. Este pedido foi aprovado automaticamente. |
| `telegramSessionTrustActiveStatus` | Session trust is active. This request was approved automatically. | A confiança na sessão está ativa. Este pedido foi aprovado automaticamente. |
| `telegramSessionTrustExpiredStatus` | Session trust expired. | A confiança na sessão expirou. |
| `telegramElicitationCancelOtherButton` | Cancel | Cancelar |
| `telegramElicitationTerminalStatus` | 🖥️ Continuing in terminal | 🖥️ Continuando no terminal |
| `telegramElicitationSubmittedStatus` | ✅ Submitted | ✅ Enviada |
| `telegramElicitationToastExpired` | Expired | Expirada |
| `telegramElicitationToastNotAllowed` | Not allowed | Não permitida |
| `telegramElicitationToastTerminal` | Continuing in terminal | Continuando no terminal |
| `telegramElicitationToastUnavailable` | Unavailable | Indisponível |
| `telegramElicitationToastAnswered` | Answered | Respondida |
| `telegramElicitationToastPickAtLeastOne` | Pick at least one | Escolha pelo menos uma |

## `src/tutorial-renderer.js` (76 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `tutorialAgentsSelectNone` | Select at least one item first. | Selecione pelo menos um item primeiro. |
| `tutorialAgentsActionFailed` | Could not update every selected item: {message} | Não foi possível atualizar todos os itens selecionados: {message} |
| `tutorialAgentsCleanupDone` | Done. The selected Clawd connections were disconnected. | Pronto. As conexões selecionadas do Clawd foram desfeitas. |
| `tutorialAgentsInstallDone` | Done. Clawd is listening to the selected tools. | Pronto. O Clawd está ouvindo as ferramentas selecionadas. |
| `tutorialWelcomeLangLabel` | Language | Idioma |
| `tutorialWelcomeTitle` | Welcome to Clawd on Desk | Boas-vindas ao Clawd on Desk |
| `tutorialWelcomeBody` | Clawd follows the AI tools you choose, then reacts on your desktop when they work, wait for approval, or finish. | O Clawd acompanha as ferramentas de IA que você escolher e reage na sua área de trabalho quando elas trabalham, esperam aprovação ou terminam. |
| `tutorialAgentsActiveTag` | On | Ativa |
| `tutorialAgentsInstallTag` | Found | Encontrada |
| `tutorialAgentsCleanupTag` | Tool not found | Ferramenta não encontrada |
| `tutorialAgentsActiveRowDesc` | Clawd can listen when this tool sends activity. | O Clawd pode ouvir quando esta ferramenta enviar atividade. |
| `tutorialAgentsInstallRowDesc` | Found on this computer. Let Clawd follow its activity. | Encontrada neste computador. Deixe o Clawd acompanhar a atividade dela. |
| `tutorialAgentsCleanupRowDesc` | A Clawd connection exists, but the tool was not found. | Existe uma conexão do Clawd, mas a ferramenta não foi encontrada. |
| `tutorialWorking` | Working… | Processando… |
| `tutorialAgentsTitle` | Let Clawd follow your AI tools | Deixe o Clawd acompanhar suas ferramentas de IA |
| `tutorialAgentsSub` | This only changes Clawd's connection. It won't install or remove the tools themselves. | Isso muda apenas a conexão do Clawd. Não instala nem remove as ferramentas em si. |
| `tutorialAgentsEmpty` | No AI tools were found yet. You can connect them anytime in Settings → AI Coding Tools. | Nenhuma ferramenta de IA foi encontrada ainda. Você pode conectá-las quando quiser em Configurações → Ferramentas de IA para código. |
| `tutorialAgentsOpenSettings` | Open Settings to manage agents | Abrir as configurações para gerenciar os agentes |
| `tutorialAgentsInstallLabel` | Recommended to enable | Recomendado ativar |
| `tutorialAgentsInstallDesc` | Clawd found these tools on this computer. Select the ones it should follow. | O Clawd encontrou estas ferramentas neste computador. Selecione as que ele deve acompanhar. |
| `tutorialAgentsInstallAction` | Enable selected | Ativar as selecionadas |
| `tutorialAgentsInstallingSelected` | Enabling… | Ativando… |
| `tutorialAgentsCleanupLabel` | Recommended cleanup | Limpeza recomendada |
| `tutorialAgentsCleanupDesc` | These Clawd connections still exist, but the tools were not found. Disconnect the ones you no longer use. | Estas conexões do Clawd ainda existem, mas as ferramentas não foram encontradas. Desconecte as que você não usa mais. |
| `tutorialAgentsCleanupAction` | Disconnect selected | Desconectar as selecionadas |
| `tutorialAgentsDisconnectingSelected` | Disconnecting… | Desconectando… |
| `tutorialAgentsActiveLabel` | Already on | Já ativas |
| `tutorialAgentsActiveDesc` | Clawd is set up to listen to these tools. | O Clawd está configurado para ouvir estas ferramentas. |
| `shortcutUnassigned` | — unassigned — | — sem atalho — |
| `shortcutErrorConflict` | Conflict with {other}. Try another key. | Conflito com {other}. Tente outra tecla. |
| `shortcutErrorReserved` | This combination is reserved. Try another key. | Esta combinação é reservada. Tente outra tecla. |
| `shortcutErrorInvalid` | That key combination is not supported. | Essa combinação de teclas não é suportada. |
| `shortcutErrorNeedsModifier` | Shortcut must include at least one modifier key. | O atalho precisa incluir pelo menos uma tecla modificadora. |
| `shortcutErrorSystemConflict` | Already in use by system or another app. | Já está em uso pelo sistema ou por outro app. |
| `shortcutToastSaved` | Shortcut updated | Atalho atualizado |
| `shortcutRecordingHint` | Press keys (Esc) | Pressione as teclas (Esc) |
| `tutorialShortcutChecking` | Checking… | Verificando… |
| `tutorialShortcutRecordingHelp` | Press a new shortcut. Esc cancels. | Pressione um novo atalho. Esc cancela. |
| `shortcutRecordButton` | Change | Alterar |
| `shortcutResetButton` | Reset | Redefinir |
| `shortcutLabelBubbleNextOption` | Bubble: Next option | Balão: próxima opção |
| `shortcutLabelBubblePrevOption` | Bubble: Previous option | Balão: opção anterior |
| `shortcutLabelBubbleToggleOption` | Bubble: Toggle option | Balão: marcar/desmarcar opção |
| `shortcutLabelBubbleSubmit` | Bubble: Submit answer | Balão: enviar resposta |
| `shortcutLabelPetReveal` | Click pet: Show pet overlays | Clicar no pet: mostrar as sobreposições do pet |
| `tutorialShortcutClickPet` | Click pet | Clicar no pet |
| `shortcutLabelOpenDashboard` | Ctrl/Cmd + Click pet: Open Dashboard | Ctrl/Cmd + clique no pet: abrir o painel |
| `tutorialShortcutsTitle` | Set your shortcuts | Defina seus atalhos |
| `tutorialShortcutsSub` | Change the shortcuts you will actually use. Built-in keys are listed below for reference. | Altere os atalhos que você realmente vai usar. As teclas nativas estão listadas abaixo para referência. |
| `tutorialShortcutsEditableTitle` | Can change now | Dá para mudar agora |
| `tutorialShortcutsEditableDesc` | Pick the shortcuts you want. Clawd checks conflicts when you save. | Escolha os atalhos que quiser. O Clawd verifica conflitos quando você salva. |
| `tutorialShortcutsFixedTitle` | Built in | Nativos |
| `tutorialShortcutsFixedDesc` | These keys and gestures work as-is, so there is nothing to configure. | Estas teclas e gestos funcionam como estão, então não há nada para configurar. |
| `tutorialShortcutsHint` | You can always click the bubble with the mouse too. Shortcuts are just there when you want to stay in the keyboard. | Você sempre pode clicar no balão com o mouse. Os atalhos existem para quando você quiser continuar no teclado. |
| `tutorialFeaturesTitle` | Useful things to try later | Coisas úteis para testar depois |
| `tutorialFeaturesSub` | Nothing here is required for setup. These are handy once Clawd is running. | Nada aqui é obrigatório na configuração. São recursos práticos para quando o Clawd já estiver rodando. |
| `tutorialFeatureDashboard` | Session dashboard | Painel de sessões |
| `tutorialFeatureDashboardDesc` | See live sessions, aliases, and recent activity in one place. | Veja as sessões ao vivo, os apelidos e a atividade recente em um só lugar. |
| `tutorialFeatureDrag` | Drop a project folder | Solte uma pasta de projeto |
| `tutorialFeatureDragDesc` | Drop a folder on Clawd to open a terminal in that directory. | Solte uma pasta sobre o Clawd para abrir um terminal naquele diretório. |
| `tutorialFeatureDragPlatform` | Windows / Linux | Windows / Linux |
| `tutorialFeatureThemes` | Themes and mini mode | Temas e modo mini |
| `tutorialFeatureThemesDesc` | Switch character themes, or tuck Clawd against a screen edge. | Troque os temas do personagem ou encoste o Clawd na borda da tela. |
| `tutorialFeatureMobile` | Phone / Telegram approval | Aprovação por celular / Telegram |
| `tutorialFeatureMobileDesc` | Handle permission requests from your phone when you are away. | Resolva os pedidos de permissão pelo celular quando estiver longe. |
| `tutorialFeatureAuto` | Auto-approve requests | Aprovar pedidos automaticamente |
| `tutorialFeatureAutoDesc` | Enable only when you fully trust the agent; every request is allowed automatically. | Ative apenas quando confiar totalmente no agente; todos os pedidos são permitidos automaticamente. |
| `tutorialDoneTitle` | You're all set | Tudo pronto |
| `tutorialDoneBody` | Start a connected AI tool and Clawd will react on your desktop. You can reopen this guide from Settings → General. | Inicie uma ferramenta de IA conectada e o Clawd vai reagir na sua área de trabalho. Você pode reabrir este guia em Configurações → Geral. |
| `tutorialDoneOpenSettings` | Open Settings | Abrir as configurações |
| `tutorialGetStarted` | Get started | Começar |
| `tutorialFinish` | Finish | Concluir |
| `tutorialContinue` | Continue | Continuar |
| `tutorialBack` | Back | Voltar |
| `tutorialSkip` | Skip setup | Pular a configuração |
| `tutorialWindowTitle` | Welcome to Clawd on Desk | Boas-vindas ao Clawd on Desk |

## `src/updater.js` (32 textos)

| Chave | Inglês | pt-BR |
|---|---|---|
| `updateErrorSuggestionLabel` | Repair suggestion (for reference only): | Sugestão de correção (apenas para referência): |
| `updateError` | Update Error | Erro na atualização |
| `updateErrorCopied` | Copied | Copiado |
| `updateErrorCopyFailed` | Copy failed | Falha ao copiar |
| `updateErrorCopy` | Copy Error | Copiar erro |
| `updateNotAvailable` | You're Up to Date | Tudo em dia |
| `updateNotAvailableMsg` | Clawd v{version} is the latest version. | O Clawd v{version} é a versão mais recente. |
| `updateAvailable` | Update Available | Atualização disponível |
| `restartLater` | Later | Depois |
| `updateWithApt` | Update with APT | Atualizar com APT |
| `updateAptMsg` | v{version} is released. Open the APT guide, quit Clawd, then update and reopen it. The APT source may take a few minutes to catch up. | A v{version} foi lançada. Abra o guia APT, feche o Clawd, atualize e abra novamente. O repositório pode levar alguns minutos para receber a versão. |
| `openUpdateDownloads` | Open Downloads | Abrir downloads |
| `updateManualLinuxMsg` | v{version} is released. Open the downloads page to update this installation manually. | A v{version} foi lançada. Abra a página de downloads para atualizar esta instalação manualmente. |
| `updateNow` | Update Now | Atualizar agora |
| `updateAvailableMsg` | v{version} is available. Download and install now? | A v{version} está disponível. Baixar e instalar agora? |
| `updateReady` | Update Ready | Atualização pronta |
| `updateReadyMsg` | v{version} has been downloaded. Restart now to finish updating, or choose Later to finish after you quit and reopen Clawd. | A v{version} foi baixada. Reinicie agora para concluir ou escolha Depois para concluir ao fechar e abrir o Clawd novamente. |
| `restartNow` | Restart Now | Reiniciar agora |
| `updateInstalling` | Installing Update… | Instalando a atualização… |
| `updateInstallingMsg` | Preparing the update. Clawd will restart when it is ready. | Preparando a atualização. O Clawd será reiniciado quando estiver pronta. |
| `nativeArm64Available` | Native ARM64 Build Available | Build nativo ARM64 disponível |
| `nativeArm64AvailableMsg` | Clawd v{version} has a native Windows ARM64 installer. Install it for better performance and battery life? | O Clawd v{version} tem um instalador nativo para Windows ARM64. Instalar para ganhar desempenho e autonomia de bateria? |
| `nativeArm64DownloadOpened` | Opened the ARM64 installer download in your browser. | O download do instalador ARM64 foi aberto no seu navegador. |
| `updateDownloading` | Downloading Update… | Baixando a atualização… |
| `gitUpdateRestarting` | Update complete. Restarting Clawd now... | Atualização concluída. Reiniciando o Clawd... |
| `checkForUpdates` | Check for Updates | Verificar atualizações |
| `checkingForUpdates` | Checking for Updates… | Verificando atualizações… |
| `autoUpdateCheck` | Automatically check for updates | Verificar atualizações automaticamente |
| `updatePreparing` | Preparing Update… | Preparando a atualização… |
| `updateDownloadProgress` | {percent}% downloaded | {percent}% baixado |
| `updateDownloadingPercent` | Downloading Update… {percent}% | Baixando a atualização… {percent}% |
| `checkForUpdatesPending` | Update available · v{version} | Atualização disponível · v{version} |

## Chaves sem uso literal encontrado (162)

Montadas dinamicamente ou usadas em HTML.

| Chave | Inglês | pt-BR |
|---|---|---|
| `size` | Size | Tamanho |
| `small` | Small (S) | Pequeno (S) |
| `medium` | Medium (M) | Médio (M) |
| `large` | Large (L) | Grande (L) |
| `sleep` | Sleep (Do Not Disturb) | Dormir (Não Perturbe) |
| `wake` | Wake Clawd | Acordar o Clawd |
| `meetingModeFor30` | Hide for 30 Minutes | Ocultar por 30 minutos |
| `meetingModeFor60` | Hide for 1 Hour | Ocultar por 1 hora |
| `meetingModeFor120` | Hide for 2 Hours | Ocultar por 2 horas |
| `startWithClaude` | Start with Claude Code | Iniciar com o Claude Code |
| `language` | Language | Idioma |
| `updateErrorMsg` | Failed to check for updates. Please try again later. | Não foi possível verificar as atualizações. Tente de novo mais tarde. |
| `updateErrorNetworkOfflineMsg` | Clawd could not reach the update service because the network appears to be offline. | O Clawd não conseguiu acessar o serviço de atualização porque a rede parece estar offline. |
| `updateErrorNetworkOfflineNext` | Reconnect to the internet, then check for updates again. | Reconecte à internet e verifique as atualizações de novo. |
| `updateErrorDnsFailedMsg` | The update service address could not be resolved. | Não foi possível resolver o endereço do serviço de atualização. |
| `updateErrorDnsFailedNext` | Check DNS, VPN, or proxy settings, then try again. | Verifique as configurações de DNS, VPN ou proxy e tente de novo. |
| `updateErrorConnectionTimeoutMsg` | The update request timed out before the service responded. | O pedido de atualização expirou antes de o serviço responder. |
| `updateErrorConnectionTimeoutNext` | Check the connection or proxy and retry in a moment. | Verifique a conexão ou o proxy e tente de novo em instantes. |
| `updateErrorTlsOrProxyMsg` | A TLS certificate or proxy prevented a secure connection to the update service. | Um certificado TLS ou um proxy impediu a conexão segura com o serviço de atualização. |
| `updateErrorTlsOrProxyNext` | Review proxy and certificate settings, then try again. | Revise as configurações de proxy e certificado e tente de novo. |
| `updateErrorRateLimitMsg` | GitHub temporarily limited update requests. | O GitHub limitou temporariamente os pedidos de atualização. |
| `updateErrorRateLimitNext` | Wait a few minutes before checking again. | Espere alguns minutos antes de verificar de novo. |
| `updateErrorServiceMsg` | The update service returned a temporary server error. | O serviço de atualização retornou um erro temporário de servidor. |
| `updateErrorServiceNext` | Try again later or open the releases page manually. | Tente de novo mais tarde ou abra a página de releases manualmente. |
| `updateErrorDirtyWorktreeMsg` | Local files have uncommitted changes, so the source checkout cannot be updated safely. | Há alterações não commitadas nos arquivos locais, então o checkout do código não pode ser atualizado com segurança. |
| `updateErrorDirtyWorktreeNext` | Commit or stash your changes, then try the update again. | Faça commit ou stash das suas alterações e tente atualizar de novo. |
| `updateErrorGitFetchMsg` | Clawd could not fetch the latest source revision. | O Clawd não conseguiu buscar a revisão mais recente do código. |
| `updateErrorGitFetchNext` | Check the Git remote and network connection, then try again. | Verifique o remote do Git e a conexão de rede e tente de novo. |
| `updateErrorGitRemoteMsg` | The configured Git remote or branch is unavailable. | O remote ou a branch do Git configurados estão indisponíveis. |
| `updateErrorGitRemoteNext` | Verify the current branch and its origin remote before retrying. | Confirme a branch atual e o remote origin dela antes de tentar de novo. |
| `updateErrorGitUpdateMsg` | The source checkout could not apply the latest update. | O checkout do código não conseguiu aplicar a atualização mais recente. |
| `updateErrorGitUpdateNext` | Resolve the reported Git error, then try again. | Resolva o erro do Git informado e tente de novo. |
| `updateErrorUpdaterUnavailableMsg` | The packaged updater is unavailable in this installation. | O atualizador empacotado não está disponível nesta instalação. |
| `updateErrorUpdaterUnavailableNext` | Restart Clawd or reinstall it from the latest official package. | Reinicie o Clawd ou reinstale a partir do pacote oficial mais recente. |
| `updateErrorNoAssetMsg` | A newer release exists, but it has no compatible package for this platform and architecture. | Existe uma versão mais nova, mas ela não tem pacote compatível com esta plataforma e arquitetura. |
| `updateErrorNoAssetNext` | Open the releases page and check whether a matching installer is available. | Abra a página de releases e veja se há um instalador correspondente. |
| `updateErrorDownloadMsg` | The update package could not be downloaded. | Não foi possível baixar o pacote de atualização. |
| `updateErrorDownloadNext` | Check the network and available disk space, then try again. | Verifique a rede e o espaço em disco disponível e tente de novo. |
| `updateErrorIntegrityMsg` | The downloaded update failed its integrity check. | A atualização baixada não passou na verificação de integridade. |
| `updateErrorIntegrityNext` | Retry the download. If it repeats, install the release manually. | Baixe de novo. Se o erro se repetir, instale a versão manualmente. |
| `updateErrorDiskPermissionMsg` | Clawd could not write the update because of disk space or file permissions. | O Clawd não conseguiu gravar a atualização por falta de espaço em disco ou por permissões de arquivo. |
| `updateErrorDiskPermissionNext` | Free disk space or check install-folder permissions, then retry. | Libere espaço em disco ou verifique as permissões da pasta de instalação e tente de novo. |
| `updateErrorDependencyMsg` | Updated dependencies could not be installed. | Não foi possível instalar as dependências atualizadas. |
| `updateErrorDependencyNext` | Run npm install in the Clawd repository, then restart Clawd. | Rode npm install no repositório do Clawd e reinicie o Clawd. |
| `updateErrorUnknownMsg` | Clawd encountered an unexpected error while updating. | O Clawd encontrou um erro inesperado durante a atualização. |
| `updateErrorUnknownNext` | Copy the error details and try again later. | Copie os detalhes do erro e tente de novo mais tarde. |
| `updateDirtyMsg` | Local files have been modified. Please commit or stash your changes before updating. | Os arquivos locais foram modificados. Faça commit ou stash das suas alterações antes de atualizar. |
| `updating` | Updating… | Atualizando… |
| `download` | Download | Baixar |
| `dismiss` | Dismiss | Dispensar |
| `bubbleFollow` | Bubble Follow Pet | Balão acompanha o pet |
| `dashboardQuickSelectTitle` | Quick Select | Seleção rápida de sessão |
| `dashboardQuickSelectClose` | Close Quick Select | Fechar seleção rápida |
| `dashboardQuickSelectGoneTitle` | No longer available | Não está mais disponível |
| `sessionHudActive` | {n} active | {n} em atividade |
| `sessionHudLast` | last | último |
| `theme` | Theme | Tema |
| `openThemeDir` | Open Theme Folder… | Abrir a pasta de temas… |
| `settings` | Settings… | Configurações… |
| `toggleShortcut` | Toggle Shortcut: {shortcut} | Atalho de exibição: {shortcut} |
| `settingsTabShortcuts` | Shortcuts | Atalhos |
| `confirm` | Confirm | Confirmar |
| `cancel` | Cancel | Cancelar |
| `quit` | Quit | Sair |
| `deepseekBalanceStatusRateLimited` | Too many requests. Clawd will retry automatically at the next check. | Muitas solicitações. O Clawd tentará novamente na próxima consulta. |
| `deepseekBalanceStatusPaymentRequired` | The balance service requires payment. Clawd will retry automatically at the next check. | O serviço de saldo exige pagamento. O Clawd tentará novamente na próxima consulta. |
| `deepseekBalanceStatusTimeout` | The balance check timed out. Clawd will retry automatically at the next check. | A consulta de saldo expirou. O Clawd tentará novamente na próxima consulta. |
| `deepseekBalanceStatusNetworkError` | Could not connect to DeepSeek. Clawd will retry automatically at the next check. | Não foi possível conectar ao DeepSeek. O Clawd tentará novamente na próxima consulta. |
| `deepseekBalanceStatusServerError` | DeepSeek is temporarily unavailable. Clawd will retry automatically at the next check. | O DeepSeek está temporariamente indisponível. O Clawd tentará novamente na próxima consulta. |
| `deepseekBalanceStatusMalformedResponse` | DeepSeek returned an invalid balance response. Clawd will retry automatically at the next check. | O DeepSeek retornou um saldo inválido. O Clawd tentará novamente na próxima consulta. |
| `deepseekBalanceStatusHttpError` | DeepSeek could not complete the balance check. Clawd will retry automatically at the next check. | O DeepSeek não concluiu a consulta. O Clawd tentará novamente na próxima consulta. |
| `deepseekBalanceStatusUnconfigured` | Not connected. | Não conectado. |
| `deepseekBalanceStatusConfiguredDisabled` | Disconnected; key kept locally. | Desconectado; chave mantida localmente. |
| `deepseekBalanceStatusAgentDisabled` | Enable DeepSeek Harness to resume balance polling. | Ative o DeepSeek Harness para retomar as consultas. |
| `deepseekBalanceStatusRejected` | Key rejected. Replace the key or reconnect to retry. | Chave rejeitada. Substitua a chave ou reconecte para tentar novamente. |
| `deepseekBalanceStatusStorageUnavailable` | Secure system storage is unavailable or the key cannot be decrypted. | Armazenamento seguro indisponível ou chave não pode ser descriptografada. |
| `deepseekBalanceStatusRefreshing` | Checking balance… | Consultando saldo… |
| `deepseekBalanceStatusFresh` | Balance updated. Checks every 5 minutes. | Saldo atualizado. Consulta a cada 5 minutos. |
| `deepseekBalanceStatusReady` | Ready to check balance. | Pronto para consultar o saldo. |
| `deepseekBalanceStatusPaused` | Balance checks paused during sleep. | Consultas pausadas durante a suspensão. |
| `recapPeriod_today` | Today | Hoje |
| `recapPeriod_week` | This week | Esta semana |
| `recapPeriod_month` | This month | Este mês |
| `recapPeriod_year` | This year | Este ano |
| `telegramApprovalCompletionOutput_off` | Notification only | Somente aviso |
| `telegramApprovalCompletionOutput_full` | Include full response | Incluir resposta completa |
| `remoteSshStatus_idle` | Idle | Ocioso |
| `remoteSshStatus_connecting` | Connecting… | Conectando… |
| `remoteSshStatus_connected` | Connected | Conectado |
| `remoteSshStatus_reconnecting` | Reconnecting… | Reconectando… |
| `remoteSshStep_verify` | Verify local files | Verificar os arquivos locais |
| `remoteSshStep_mkdir` | Create remote hooks directory | Criar o diretório de hooks remoto |
| `remoteSshStep_check-node` | Check remote Node | Verificar o Node remoto |
| `remoteSshStep_scp` | Copy hook files | Copiar os arquivos de hook |
| `remoteSshStep_host-prefix` | Write host prefix | Gravar o prefixo do host |
| `remoteSshStep_install-claude` | Register Claude hooks | Registrar os hooks do Claude |
| `remoteSshStep_install-codex` | Register Codex hooks | Registrar os hooks do Codex |
| `remoteSshStep_install-copilot` | Register Copilot hooks | Registrar os hooks do Copilot |
| `remoteSshStep_hermes-files` | Upload Hermes plugin files | Enviar arquivos do plugin Hermes |
| `remoteSshStep_install-hermes` | Register Hermes plugin | Registrar o plugin Hermes |
| `remoteSshStep_remote-shell` | Probe remote shell | Sondar o shell remoto |
| `remoteSshStep_claude-permission` | Verify Claude approval setup | Verificar a configuração de aprovação do Claude |
| `remoteSshStep_cli-probe` | Probe remote CLI capabilities | Sondar os recursos da CLI remota |
| `remoteSshStep_codex-monitor` | Restart Codex monitor | Reiniciar o monitor do Codex |
| `remoteSshStep_connect` | Connect to remote host | Conectar ao host remoto |
| `remoteSshStep_deployment-stamp` | Record deployment result | Registrar o resultado da instalação |
| `remoteSshStep_dsh-files` | Upload DSH plugin files | Enviar arquivos do plugin DSH |
| `remoteSshStep_hook-files` | Upload and verify hook files | Enviar e verificar os arquivos de hook |
| `remoteSshStep_identity` | Write deployment identity | Gravar a identidade da instalação |
| `remoteSshStep_identity-commit` | Commit deployment identity | Confirmar a identidade da instalação |
| `remoteSshStep_install-dsh` | Register DSH plugin | Registrar o plugin DSH |
| `remoteSshStep_isolated-artifacts` | Verify isolated CLI files | Verificar os arquivos da CLI isolada |
| `remoteSshStep_isolated-wrappers` | Create isolated CLI wrappers | Criar os wrappers da CLI isolada |
| `remoteSshStep_layout` | Resolve remote paths | Resolver os caminhos remotos |
| `remoteSshStep_legacy-monitor` | Clean up legacy Codex monitor | Limpar o monitor antigo do Codex |
| `remoteSshStep_lock` | Acquire deployment lock | Obter o bloqueio de instalação |
| `remoteSshStep_lock-release` | Release deployment lock | Liberar o bloqueio de instalação |
| `remoteSshStep_preflight` | Check deployment prerequisites | Verificar os pré-requisitos da instalação |
| `remoteSshStep_secure-marker` | Write secure deployment marker | Gravar o marcador de instalação segura |
| `doctorFixConfirmCodex` | Clawd will set [features].hooks = true in your Codex config. Continue? | O Clawd vai definir [features].hooks = true na sua configuração do Codex. Continuar? |
| `agentSectionConnected` | Connected | Conectados |
| `customToolDetectionFound` | Path exists | O caminho existe |
| `customToolDetectionPendingShort` | Pending | Pendente |
| `customToolAddExecutable` | Add executable | Adicionar executável |
| `customToolAddFolder` | Add folder | Adicionar pasta |
| `customToolRegistered` | Registered HTTP agent | Agente HTTP registrado |
| `rowCustomToolsDiscoveryPathsPlaceholder` | D:\AI\MyTool.exe; D:\AI\MyTool | D:\IA\MinhaFerramenta.exe; D:\IA\MinhaFerramenta |
| `rowAgentDiscoveryPaths` | Discovery path overrides | Caminhos extras de descoberta |
| `rowAgentDiscoveryPathsDesc` | Additional executable or installation paths used as user-provided evidence when the default scan cannot find this agent. | Caminhos adicionais de executável ou instalação usados como evidência fornecida por você quando a varredura padrão não encontra este agente. |
| `rowAgentDiscoveryPathsPlaceholder` | Additional executable or installation path; separate multiple paths with semicolons | Caminho adicional de executável ou instalação; separe vários caminhos com ponto e vírgula |
| `quotaLowTitle` | Quota running low | Cota quase esgotada |
| `quotaRecoveredTitle` | Quota recovered | Cota recuperada |
| `quotaLowBody` | {provider} · {window}: {remaining}% remaining. | {provider} · {window}: {remaining}% restante. |
| `quotaRecoveredBody` | {provider} · {window}: quota recovered to {remaining}% remaining. | {provider} · {window}: cota recuperada, com {remaining}% restante. |
| `quotaWindowHours` | {n}-hour window | Janela de {n} horas |
| `quotaWindowDays` | {n}-day window | Janela de {n} dias |
| `quotaWindowMinutes` | {n}-minute window | Janela de {n} minutos |
| `notificationTestTitle` | Clawd notification test | Teste de notificação do Clawd |
| `notificationTestBody` | Quota reminders can use this notification channel. No quota data or alert history was changed. | Os alertas de cota podem usar este canal. Nenhum dado de cota ou histórico de alertas foi alterado. |
| `rowFullscreenOverlay` | Float over fullscreen games | Flutuar sobre jogos em tela cheia |
| `rowFullscreenOverlayDesc` | On Windows, keep the pet usable over fullscreen games — it stays on top, stays draggable, and won't steal the game's focus. Off restores the unoptimized default. A borderless-fullscreen game always keeps the pet on top; to remove it use Hide Pet. (Behavior over exclusive-fullscreen games may vary.) | No Windows, mantém o pet utilizável sobre jogos em tela cheia — ele fica por cima, continua arrastável e não rouba o foco do jogo. Desligado, volta ao padrão sem otimização. Um jogo em tela cheia sem bordas sempre mantém o pet por cima; para tirá-lo, use Ocultar o pet. (O comportamento sobre jogos e |
| `themeBadgeActive` | Active | Ativo |
| `themeOpenCodexPetsFolder` | Open Codex Pet folder | Abrir a pasta dos Codex Pets |
| `themeVariantStripLabel` | Variants | Variantes |
| `toastCodexPetsFolderFailed` | Couldn't open Codex Pet folder: | Não foi possível abrir a pasta dos Codex Pets: |
| `animMapTitle` | Animation Map | Mapa de animações |
| `toastAnimOverridesExportOk` | fn:(count, path) => `Exported overrides for ${count} theme${count === 1 ? "" : "s"} → ${path}` | fn:(count, path) => `Personalizações de ${count} tema${count === 1 ? "" : "s"} exportadas → ${path}` |
| `toastAnimOverridesImportOk` | fn:(count) => `Imported overrides for ${count} theme${count === 1 ? "" : "s"}.` | fn:(count) => `Personalizações de ${count} tema${count === 1 ? "" : "s"} importadas.` |
| `toastAnimOverridesExportEmpty` | No overrides to export yet. | Ainda não há personalizações para exportar. |
| `toastAnimOverridesExportFailed` | fn:(message) => `Export failed: ${message}` | fn:(message) => `A exportação falhou: ${message}` |
| `toastAnimOverridesImportFailed` | fn:(message) => `Import failed: ${message}` | fn:(message) => `A importação falhou: ${message}` |
| `animOverridesFade` | Fade | Fade |
| `animOverridesSaveFade` | Save fade | Salvar o fade |
| `animOverridesSaveDuration` | Save timing | Salvar o tempo |
| `animOverridesExpandRow` | Expand | Expandir |
| `toastSoundOverrideSetOk` | fn:(name, file) => `Replaced '${name}' with ${file}` | fn:(name, file) => `'${name}' substituído por ${file}` |
| `toastSoundOverrideResetOk` | fn:(name) => `Reset '${name}' to theme default` | fn:(name) => `'${name}' redefinido para o padrão do tema` |
| `toastSoundOverrideFailed` | fn:(message) => `Sound override failed: ${message}` | fn:(message) => `A substituição de som falhou: ${message}` |
| `aboutTitle` | About Clawd | Sobre o Clawd |
| `aboutSubtitle` | The pixel crab that watches your AI coding sessions. | O caranguejo pixelado que fica de olho nas suas sessões de programação com IA. |
| `mobileToggle` | Enable mobile preview | Ativar a pré-visualização no celular |
| `mobileToggleDesc` | Start a LAN WebSocket bridge so a phone on the same network can view session state in real time. | Inicia uma ponte WebSocket na rede local para que um celular na mesma rede veja o estado das sessões em tempo real. |
