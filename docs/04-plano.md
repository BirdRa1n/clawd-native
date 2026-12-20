# 04. Plano por etapas

Cada etapa termina com algo que funciona e pode ser testado. A ordem reduz primeiro o maior risco: um pet nativo leve.

**Regra:** antes de começar uma etapa, crie `docs/etapas/etapa-NN.md` com tarefas pequenas e testes, no formato da [etapa 1](etapas/etapa-01.md). Os IDs levam às [funcionalidades](01-funcionalidades.md) e à [matriz de paridade](05-paridade.md).

| Etapa | Resultado | Áreas | Depende de |
|---|---|---|---|
| 0 | Levantamento, plano e repositório | todas | - |
| 1 | Pet de teste nativo no macOS, medido | WIN | 0 |
| 2 | Pet reage ao Claude Code e ao Codex | SRV, STATE, AG-BASE, AG-CLAUDE, AG-CODEX | 1 |
| 3 | Pet completo: temas, mini, passeio, reações | ANIM, THEME, MOVE, ACC e o restante de WIN no macOS | 1 |
| 4 | Permissões, HUD, foco, menus e atalhos | PERM, REVIEW, HUD, FOCUS, SYS, SHORT | 2, 3 |
| 5 | Configurações, painel, guia e idiomas | SET, DASH, OVER, TUT, I18N | 4 |
| 6 | Windows no mesmo nível; primeira versão de uso diário | WIN e telas 1–5 no Windows | 5 |
| 7 | Demais agentes e Doctor | AG-OUTROS, DOC | 5 |
| 8 | Canais remotos e celular | TG, FEISHU, SLACK, NTFY, MOB, DISC | 5 |
| 9 | SSH remoto e WSL | RSSH, WSL | 6, 7 |
| 10 | Cotas, rastros, histórico, vários pets, temas externos | QUOTA, RECAP, HIST, COMP, CPET, OTHEME | 5 |
| 11 | Linux | todas, no Linux | 6 |
| 12 | Instaladores, atualização e auditoria final | PKG, UPD | 6–11 |

Etapas 2 e 3 podem ser feitas em paralelo. O mesmo vale para 7, 8 e 10.

## Pronto em qualquer etapa

- [ ] Todas as regras das áreas foram comparadas com o código e os testes originais.
- [ ] Testes originais relevantes foram portados ou marcados como não aplicáveis, com motivo.
- [ ] Textos existem em inglês e pt-BR.
- [ ] Consumo medido e registrado em `docs/medicoes.md`.
- [ ] Testes, `cargo fmt --check` e `cargo clippy -- -D warnings` passam.
- [ ] Teste manual feito no sistema real, com o resultado registrado.
- [ ] [CONTINUAR-AQUI.md](../CONTINUAR-AQUI.md) atualizado.

## Etapas

### 1. Pet de teste nativo
Plano detalhado: [etapa-01.md](etapas/etapa-01.md).
**Aceite:** pet transparente, sempre no topo, sem roubar foco, clicável só no corpo, arrastável, com olhos seguindo o cursor e dentro das metas de consumo.
**Se falhar:** rever a arquitetura antes de continuar.

### 2. Núcleo, Claude Code e Codex
1. Estados, prioridades, tempos e sono. 2. Sessões, subagentes e limpeza. 3. Servidor e `runtime.json`. 4. Hooks do Claude com instalar, reparar e remover. 5. Hooks do Codex e leitura de logs. 6. Ligar ao pet.
**Aceite:** uma sessão real de cada ferramenta muda o pet corretamente; as configurações do usuário continuam intactas após instalar e remover; a mesma sequência de eventos gera os mesmos estados que o original.

### 3. Pet completo
1. `theme.json` e alternativas. 2. Conversor completo e APNG/GIF/WebP. 3. Troca visual por geração. 4. Olhos, cliques e arraste. 5. Mini, passeio, cerca e gravidade. 6. Cores, acessórios e feriados. 7. Sons e baixo consumo. 8. Tela cheia, tamanho entre monitores, bordas e topo opcional. 9. Arte própria ou autorizada.
**Aceite:** um tema próprio cobre todos os estados; tema inválido não derruba o app; SVG malicioso não executa nada.

### 4. Interação diária
1. Balão de permissão. 2. Perguntas e planos. 3. Pilha e fila. 4. Automação, revisão e confiança por sessão. 5. HUD e marcador. 6. Foco de terminal. 7. Menus, bandeja, reunião e energia. 8. Atalhos.
**Aceite:** permitir, negar, perguntar e planejar testados com Claude e Codex reais; nenhuma falha aprova ou nega; rascunho e IME preservados.

### 5. Telas
1. Motor das 124 preferências. 2. Componentes e estilos. 3. As 13 abas. 4. Painel e seleção rápida. 5. Troca de animações e sons. 6. Guia. 7. Importação das preferências do original.
**Aceite:** todas as chaves de [configuracoes.md](catalogo/configuracoes.md) têm controle ou justificativa; leitor de tela e teclado funcionam; memória volta após fechar. Áreas de etapas futuras ficam ocultas, não quebradas.

### 6. Windows
1. Pet com Windows Composition. 2. Clique sem ativar, tela cheia e vários monitores. 3. Foco de terminais. 4. Bandeja e início automático. 5. Todas as telas.
**Aceite:** roteiro das etapas 1 a 5 repetido em Windows x64 e ARM64.

### 7. Demais agentes
Portar em grupos: família OpenCode; Kiro; Qwen e Qoder; Pi e OMP; Copilot, Cursor, Gemini e Antigravity; restantes; HTTP personalizado. Por fim, Doctor.
**Aceite por agente:** instalar, reparar, pausar e remover sem tocar em dados alheios; eventos conferidos; indicar se foi testado na ferramenta real.

### 8. Canais remotos
Telegram, Feishu/Lark, Slack, ntfy, celular e Discord.
**Aceite:** queda e tempo esgotado não decidem; chaves no cofre; celular segue [o protocolo v1](../reference/upstream-docs/mobile-protocol-v1.md) e é somente leitura.

### 9. SSH e WSL
Perfis, transportes, identidade, instalação, recuperação e diagnóstico. Leia antes [remote-ssh.md](../reference/upstream-docs/project/remote-ssh.md).
**Aceite:** roteiro manual do original executado em Linux, macOS, Windows, Codespaces e WSL; pendências registradas.

### 10. Informações e extras
Cotas, saldo, lembretes, rastros, histórico, vários pets, Codex Pets e catálogo de temas.
**Aceite:** nenhum conteúdo de conversa é gravado; não medido aparece como `—`; pacotes adulterados são recusados.

### 11. Linux
X11, XWayland, GNOME e KDE; foco, bandeja, início automático e cursor no KWin.
**Aceite:** tabela pública do que funciona em cada ambiente.

### 12. Lançamento
Instaladores, assinatura, atualização, remoção limpa, auditoria da matriz e comparação final de consumo com o original.
**Aceite:** todas as áreas concluídas ou com exceção aprovada pelo dono do projeto. Publicar exige resolver [licenças e arte](06-licencas-e-arte.md).

## Riscos

| Risco | Resposta |
|---|---|
| Original muda rápido (147 commits em 30 dias) | Manter a versão fixada; atualizar só entre etapas |
| Arte sem autorização | Arte própria como padrão |
| GPUI muda ou gasta demais | Isolada em `ui`; alternativa já prevista |
| Volume de regras (17 mil casos de teste catalogados) | Portar por área, nunca "tudo de uma vez" |
| Configuração do usuário corrompida por hooks | Testar em pasta temporária; cópia e gravação atômica |

## Atualizar a referência

1. Anote o commit novo em `reference/UPSTREAM` ao rodar o extrator.
2. Rode `tools/extract-catalog.cjs` e `tools/coverage.cjs`.
3. Se sobrar arquivo sem área, o comando falha. Classifique em `tools/areas.json`.
4. Revise as diferenças e ajuste o plano.
