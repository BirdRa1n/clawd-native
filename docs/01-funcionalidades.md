# 01. Funcionalidades

Levantamento do clawd-on-desk 1.7.0. Cada área tem um ID usado no [plano](04-plano.md) e na [matriz de paridade](05-paridade.md), que lista os arquivos e testes originais. Valores exatos ficam no [catálogo](catalogo/README.md). Regras longas ficam em [`reference/upstream-docs/`](../reference/upstream-docs/) (parte em chinês).

**Como usar:** ao portar uma área, leia o item aqui, os arquivos da área na matriz e os testes correspondentes. Se este resumo divergir do código original, o código vence.

## Pet

### WIN. Janelas, posição e telas
- Duas janelas sobrepostas: uma só desenha e ignora o mouse; outra, do tamanho do corpo, recebe os cliques. Áreas transparentes deixam o clique passar.
- Não rouba o foco do teclado. Fica fora da barra de tarefas e aparece em todas as áreas de trabalho.
- Sempre no topo por padrão, com opção de desligar. No macOS essa troca exige reiniciar.
- Lembra posição, tamanho e monitor. Se o monitor sumir, volta para uma área visível.
- Tamanho proporcional ao monitor, com ajuste para telas verticais e opção de manter o tamanho ao trocar de tela.
- Enviar para outro monitor, trazer ao principal, permitir encostar nas bordas.
- Ocultar em tela cheia é opcional (Windows e macOS). Capturadores de tela reconhecidos têm tratamento próprio.
- Windows: cliques sem ativar a janela, recuperação de janela invisível, vigia de arraste e reafirmação periódica do topo.
- Linux: X11, XWayland e cursor via KWin no Plasma Wayland.
- Opção de desligar a aceleração gráfica (afeta o Windows; exige reiniciar).

### ANIM. Renderização, estados visuais e reações
- Estado lógico e imagem exibida são separados. Toda troca tem um número de geração e só vale depois que a imagem realmente apareceu.
- Olhos seguem o cursor no repouso, com inclinação do corpo e sombra. Passo de 0,5 px. Pode ser desligado.
- Transições de entrada e saída, reinício de animação e imagem alternativa em caso de falha.
- Formatos: SVG (CSS, SMIL e script só nos temas embutidos), GIF, APNG, WebP, PNG e JPG.
- Amostragem a 24 passos por segundo em 23 animações do tema Clawd.
- Clique duplo cutuca, 4 cliques irritam, arrastar tem animação própria. Janela entre cliques: 400 ms; arraste começa após 3 px.
- Girar o cursor duas voltas ao redor do pet o deixa tonto; espera 12 s para repetir.
- Resultado de testes (opcional): confete quando passam, tremor quando falham.
- Atividades em repouso (opcional): toca outras animações, com frequência baixa, média ou alta.
- Easter egg Outlaw: com chapéu western e cigarro, 50% de chance em um sorteio elegível, com intervalo de 30 min.
- Sons de conclusão e de confirmação, volume, mudo e intervalo de 10 s entre sons.
- Baixo consumo: pausa repouso e cochilo. O sono profundo já pausa por padrão, com opção de animar na tomada.

### MOVE. Mini, passeio, cerca e gravidade
- Modo mini na borda esquerda ou direita: encaixe a 30 px, entrada com passo de caranguejo e salto, espiada ao passar o mouse, alertas e comemoração próprios.
- Passeio livre: começa após 8 s parado, depois a cada 4 s, a 80 px/s. Pode andar só em um eixo.
- Área personalizada de passeio, escolhida em uma tela de seleção.
- Gravidade opcional: cai, achata ao pousar, pode ser arremessado, gira e bate nas paredes.
- Passeio e atividades em repouso são mutuamente exclusivos. Passeio para quando o pet está oculto ou há balão visível.

### ACC. Aparência
- 5 filtros de cor, além do padrão: Midnight, Gold, Vaporwave, Matcha e Monochrome.
- 8 acessórios de cabeça e 1 de boca, em posições independentes. Acompanham o corpo e não recebem o filtro de cor.
- Roupa automática de Halloween, Natal e Ano-Novo, sem apagar a escolha do usuário.
- Cores, acessórios e aparência clara/escura são salvos por tema.

### THEME. Temas
- Embutidos: Clawd, Calico e Cloudling. Há um modelo para criar outros.
- `theme.json` define estados, níveis por quantidade de sessões, mini, sono, reações, tempos, sons, áreas de clique, olhos e variantes.
- Estados obrigatórios: `idle`, `working`, `thinking`. O que faltar usa uma cadeia de alternativas.
- Importa tema em `.zip`, abre a pasta de temas, valida e exclui. SVG externo é higienizado: sem script, eventos ou recursos remotos.
- Variante escura, arquivos espelhados e cache por tema.

### COMP. Vários pets
- Pets extras com nome, tema, tamanho, monitor e visibilidade próprios, gerenciados na aba Pet e na bandeja.

### CPET / OTHEME. Temas de fora
- CPET: importa pacote Codex Pet (`.zip` ou link `clawd://`), converte o atlas em tema, atualiza e remove.
- OTHEME: catálogo remoto de temas oficiais e da comunidade, com prévia, progresso, cancelamento, verificação por tamanho e SHA-256, versão mínima, modo offline e desinstalação.

## Sessões e agentes

### STATE. Estados e sessões
- Prioridade: erro 8, notificação 7, varrendo 6, atenção 5, carregando/malabarismo 4, executando 3,5, trabalhando 3, pensando 2, repouso 1, dormindo 0.
- Duração mínima: erro 5 s; atenção e notificação 4 s; carregando 3 s; varrendo 2 s; trabalhando e pensando 1 s.
- Trabalhando muda com 1, 2 e 3+ sessões. Malabarismo muda com 1 e 2+ subagentes.
- Sono: 20 s parado olha em volta; 60 s boceja; cochila; após 10 min desaba e dorme. Mover o mouse acorda.
- Não perturbe: dorme e suprime balões, **sem decidir** permissões pelo usuário.
- Limpeza de sessões inativas com 4 tempos configuráveis, detecção de processo encerrado e recuperação ao reiniciar.
- Apelidos de sessão, subagentes, sessões em segundo plano e deduplicação.
- O retrato das sessões é um contrato único usado por HUD, painel, notificações, Discord e celular.

### SRV. Servidor local
- Escuta só em `127.0.0.1`. Tenta a porta anterior, 23333–23337, a última dinâmica e por fim uma do sistema. Publica em `~/.clawd/runtime.json`.
- Rotas: `GET/POST /state`, `POST /permission`, `POST /permission/clawd-on-desk`, `POST /question`, `GET /dsh/focus-stream` e a rota do cursor KWin.
- Recusa requisições vindas de navegador (cabeçalho `Origin`, host não local, cabeçalhos duplicados).

### AG-BASE / AG-CLAUDE / AG-CODEX / AG-OUTROS. Agentes
- 29 agentes. Lista, capacidades e mapa de eventos em [agentes.md](catalogo/agentes.md).
- Só Claude Code e Codex vêm ativos. Instalar, pausar e desinstalar são ações distintas; pausar não remove hooks.
- Detecta ferramentas instaladas, pastas personalizadas e sincroniza as integrações ao abrir.
- Altera apenas as próprias entradas nos arquivos de configuração do usuário.
- Claude: vários diretórios de configuração, vigia e autorreparo dos hooks, linha de status opcional, início automático.
- Codex: hooks oficiais e leitura de logs como reserva, perfis, subagentes, chats temporários e início automático opcional.
- Agente HTTP personalizado: só informa estado, nunca decide permissão.

### FOCUS. Voltar ao lugar certo
- Leva ao terminal, aba, editor ou app da sessão em Windows, macOS e Linux, incluindo multiplexadores e extensão para VS Code/Cursor.
- Se não houver certeza, não adivinha a janela.

### HIST. Histórico
- Guarda sessões locais do Claude por 30 dias (até 200) e permite retomá-las. Não guarda o conteúdo da conversa.
- Nova sessão do Claude por pasta, no diretório pessoal ou soltando uma pasta no pet (Windows/Linux), nos modos normal ou perigoso.

## Permissões

### PERM. Balões
- Cartão resumido e detalhado. Permitir, negar, sempre permitir, sugestões do agente e confiar na sessão.
- Perguntas: escolha única ou múltipla, texto livre, várias etapas. Planos: ver, aprovar e responder.
- Empilha balões; sem espaço, agrupa em uma fila. Rascunhos e rolagem são preservados.
- Segue o pet ou fica fixo em um canto. Fechamento automático configurável por tipo.
- Se a resposta vier pelo terminal, o balão some.
- Ocultar o pet **não** bloqueia novas permissões; quem faz isso é o Não perturbe.
- Lembrete opcional para pergunta do Claude Desktop sem resposta.

### REVIEW. Automação
- Perguntar sempre, aprovar só ferramentas ou aprovar tudo. O último modo cai para o intermediário ao reiniciar.
- Permissão por sessão, aviso de risco, pausa opcional em comandos destrutivos e comando externo de revisão.
- A lista de agentes elegíveis é explícita. Falha ou dúvida **nunca** vira aprovação automática.

## Informações

### HUD
- Aparece ao clicar no pet e pode ser fixado. Mostra estado, título, tempo, contexto, plano e ações.
- Marcador opcional de atenção: `!` para resposta pendente e `✓` para conclusão não vista.

### DASH. Painel
- Sessões ativas locais e remotas, cotas, apelido, abrir pasta, ir ao terminal, automação por sessão e histórico.
- Seleção rápida pelas teclas 1 a 9 (macOS e Windows).

### QUOTA. Cotas
- Anéis ao lado do pet e barras no painel, usado ou restante, até 3 provedores, união entre máquinas.
- Lembretes de cota baixa e recuperada. Coletas do Claude, Kimi e saldo DeepSeek são opcionais, com chaves criptografadas.

### RECAP. Rastros
- Atividade de hoje, semana, mês e ano por agente. Dados mínimos, só locais: detalhes por 14 dias e resumos por 400.
- Diferencia "zero", "não medido" e "não registrado". Sem telemetria, custo, tokens ou pontuação.

## Remoto

- **TG. Telegram:** aprovar, negar, responder perguntas, confiar na sessão, avisos de conclusão e resposta direta à sessão.
- **FEISHU. Feishu/Lark:** cartões de aprovação por conexão longa e busca do aprovador por e-mail.
- **SLACK:** somente avisos, por webhook ou bot.
- **NTFY:** ponte por script; segredos são ocultados nas mensagens.
- **MOB. Celular:** página instalável, somente leitura, na rede local. QR, aparelhos pareados, revogação e resumo opcional de permissões.
- **DISC. Discord:** mostra agente e estado; nome do projeto é opcional.
- **RSSH. SSH remoto:** perfis, túnel, instalação e reparo de hooks, reconexão, modo de sessão única, Codespaces e identidade por perfil.
- **WSL:** busca distribuições, pareia e remove.
- Queda de um canal remoto nunca aprova nem nega.

## Sistema

- **SYS:** menus do pet e da bandeja, Não perturbe, modo reunião (30, 60 ou 120 min), iniciar com o sistema, impedir suspensão, ícones no Dock e na barra, piscar a bandeja, instância única.
- **SET:** 124 configurações, 13 abas, migração de versões, cópia de arquivo corrompido, escala de texto por monitor.
- **OVER:** troca de animação, tempos, transições e sons por estado; importar, exportar e restaurar.
- **SHORT:** mostrar/ocultar, seleção rápida, permitir e negar; detecta conflitos.
- **TUT:** guia de 5 passos: boas-vindas, agentes, atalhos, recursos e conclusão.
- **DOC:** diagnóstico de preferências, servidor, agentes, balões, tema, Feishu e SSH; teste de conexão, reparo e relatório.
- **UPD:** verificar, baixar e instalar atualizações, com progresso. Pacote `.deb` usa APT.
- **PKG:** Windows x64/ARM64, macOS x64/ARM64 e Linux (AppImage e `.deb`).
- **I18N:** o original tem 7 idiomas. Aqui, **só inglês e pt-BR**; a estrutura deve aceitar outros depois.
