# 02. Telas e componentes visuais

Todos os textos, por tela e nos dois idiomas, estão em [telas-textos.md](catalogo/telas-textos.md). Cores, fontes, raios e animações estão em [estilos.md](catalogo/estilos.md). Tamanhos e opções de janela estão em [janelas-e-ipc.md](catalogo/janelas-e-ipc.md).

> Não há capturas de tela aqui. Para comparar a aparência, rode o projeto original lado a lado, em um perfil separado.

## Superfícies flutuantes

| Tela | Conteúdo | Origem | Área |
|---|---|---|---|
| Pet | Animação, acessórios, partículas | `index.html`, `renderer.js` | ANIM |
| Área de clique | Invisível; clique, arraste, menu, soltar pasta | `hit.html`, `hit-renderer.js` | WIN |
| Pets extras | Um pet por registro | `companion-pet.html` | COMP |
| HUD | Linhas de sessão, fixar, recolher | `session-hud.html` | HUD |
| Marcador de atenção | `!` ou `✓` | `session-status-badge.html` | HUD |
| Anéis de cota | Até 3 provedores | `quota-ring.html` | QUOTA |
| Balão | Resumo (~340 px) e detalhe (~500 px): permissão, pergunta, plano e aviso | `bubble.html` | PERM |
| Fila de balões | Entrada "mais N" e lista para escolher | `permission-queue.html` | PERM |
| Balão de atualização | Disponível, progresso, pronto e erro | `update-bubble.html` | UPD |
| Seleção da área de passeio | Desenho da área no monitor | `roam-fence-picker.html` | MOVE |

## Janelas

| Tela | Conteúdo | Origem | Área |
|---|---|---|---|
| Configurações | 13 abas, descritas abaixo | `settings.html` | SET |
| Painel | Sessões, cotas, histórico e seleção rápida | `dashboard.html` | DASH |
| Primeiros passos | 5 passos e seletor de idioma | `tutorial.html` | TUT |
| Aviso de automação | Risco, caixa "não lembrar" e confirmação | `permission-automation-confirmation.html` | REVIEW |
| Retomar sessão | Campo com ID da sessão | criada em `main.js` | HIST |
| Doctor | Janela modal dentro de Configurações | `settings-doctor-modal.js` | DOC |
| Página do celular | Pareamento, sessões e permissões somente leitura | `pwa/` | MOB |

## Abas de Configurações

1. **Geral:** idioma, tamanho do texto, iniciar com o sistema, baixo consumo, sono na tomada, impedir suspensão, barra/Dock, aceleração gráfica, reabrir o guia.
2. **Pet:** tamanho, manter tamanho entre telas, comportamento em repouso, estilo e área de passeio, gravidade, bordas, mini automático, tela cheia, topo, olhos, reação a testes e vários pets.
3. **Notificações:** som, volume, piscar bandeja, posição e duração dos balões, lembrete de pergunta sem resposta.
4. **Sessões:** painel, HUD, estilo do rótulo, marcador, anéis, lembretes de cota e tempos de limpeza.
5. **Permissões e aprovação:** *Nesta máquina*, *Canais* (Telegram, Feishu/Lark, Slack) e *Aprovação na rede local*.
6. **Ferramentas de IA:** conectadas, descobertas, instalar todas, busca, pasta personalizada, WSL e cartão de cada agente (aprovações, alertas, conexão, cota, avançado e remoção).
7. **Hosts SSH:** perfis, conectar, instalar/reparar, autenticar, identidade, diagnóstico e transporte.
8. **Discord Presence:** ligar, ID do aplicativo, espelhar animação e mostrar projeto.
9. **Tema:** embutidos, oficiais, comunidade, Codex Pets e do usuário. O detalhe traz aparência, cor, acessórios e roupa de feriado.
10. **Animação e som:** *Ligar/desligar*, *Animações* e *Sons*; seletor de arquivo, tempos, área de clique, importar e exportar.
11. **Atalhos:** gravar, limpar, restaurar e atalhos fixos.
12. **Rastros:** hoje, semana, mês e ano; agentes, grade, gravação e limpeza.
13. **Sobre:** versão, atualização, repositório, licença, autores e remoção das integrações.

O Doctor aparece como indicador na barra lateral.

## Menus

- **Pet (botão direito):** modo mini, dormir/acordar, reunião · painel, Rastros, nova sessão, automação · enviar para monitor · configurações, atualização, mostrar/ocultar · sair.
- **Bandeja:** os itens de estado e painel, mais trazer ao monitor principal, vários pets, ocultar balões, sons, ícone na barra/Dock e iniciar com o sistema.

## Comportamentos comuns

- Tema claro e escuro; escala de texto por monitor; respeito à redução de movimento.
- Abas: setas movem o foco e Enter/Espaço ativam. Botões de opção mudam direto com as setas.
- Em redesenhos, foco, rolagem e rascunhos são preservados.
- Cada controle tem estados normal, foco, carregando, erro (com retorno ao valor anterior) e desativado.
- Balões, HUD, marcador, anéis e aviso de atualização não podem se sobrepor nem sair da área útil.
