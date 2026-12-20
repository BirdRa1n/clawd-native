# 03. Arquitetura

**Status:** proposta, a validar na etapa 1. **Data:** 2026-12-19.

## Decisão

Um aplicativo em Rust com três partes:

1. **Núcleo em Rust**, sem interface: servidor local, estados, sessões, permissões, agentes, configurações e canais remotos.
2. **Pet nativo em cada sistema**, porque ele fica sempre na tela e define o consumo em repouso.
3. **Telas em GPUI** (balões, HUD, painel, configurações), criadas ao abrir e destruídas ao fechar.

Os hooks dos agentes continuam em JavaScript: rodam só quando chamados e o formato já é compatível com as ferramentas.

## Por que não outras opções

| Opção | Motivo |
|---|---|
| Manter Electron | Duas janelas já ocuparam 190 MB no teste abaixo |
| Tauri | Continua usando um navegador do sistema; no teste gastou mais CPU que o Electron |
| Tudo em GPUI | Não encontramos na documentação pública suporte a clique que atravessa a janela |
| Swift + C# separados | Melhor resultado nativo, mas duplica todas as telas |
| Slint, egui, iced | Alternativas às telas caso GPUI falhe na etapa 1; o núcleo e o pet não mudam |

### Teste de referência

Medido em um Mac M1 com 8 GB, uma execução por cenário. São janelas de teste, **não o aplicativo completo**, com Electron 45.8.2 (o original usa 41.10.4).

| Cenário | Electron | Navegador do sistema |
|---|---|---|
| RAM, 2 janelas | 190 MB | 74 MB |
| RAM, 4 janelas | 224 MB | 99 MB |
| CPU, animação livre | 24,6% | 28,9% |
| CPU, limitada a 24 quadros/s | 15,8% | 21,0% |
| CPU, animação pausada | 0,1% | 0,0% |

Uma janela nativa simples com GIF usou 10 MB e 5,2% de CPU.

**Conclusão:** limitar quadros e pausar a animação importa tanto quanto trocar a tecnologia.

## Metas de consumo

São metas do projeto, não previsões. Medir no mesmo computador, em versão otimizada.

| Situação | Meta |
|---|---|
| Só o pet, animando (protótipo) | < 40 MB e < 5% de um núcleo |
| Só o pet, dormindo | < 0,5% de um núcleo |
| App completo sem telas abertas | < 80 MB |
| Painel ou Configurações aberto | < 150 MB |
| 10 min após fechar as telas | volta a até 10 MB do valor anterior |

## Módulos

```text
crates/
  core/            estados, sessões, prioridades, tempos (sem E/S)
  settings/        esquema, migração, gravação e validação
  server/          HTTP local e runtime.json
  agents/          registro, instaladores, leitores de log
  permissions/     fila, decisão, automação e revisão
  remote/          Telegram, Feishu, Slack, celular, Discord
  ssh/             perfis, túnel, instalação remota e WSL
  insights/        cotas, rastros e histórico
  anim/            formato de animação e cálculo por tempo
  theme/           theme.json, validação e higienização
  platform/        interfaces + macOS, Windows e Linux
  ui/              telas em GPUI e textos en/pt-BR
apps/desktop/      executável que liga tudo
tools/svg2anim/    converte SVG para o formato de animação
hooks/             scripts JavaScript dos agentes
```

Crie cada módulo só na etapa que precisar dele.

**Regras de dependência:** `core` não depende de nenhum outro módulo. `ui` e `platform` não se conhecem. Só `apps/desktop` liga as partes.

## Fluxo

```text
hook/log → server ou agents → core → retrato das sessões → pet, HUD, painel, celular, Discord
pedido de permissão → server → permissions → balão e canais remotos → primeira decisão válida → agente
```

- O `core` recebe eventos e o horário atual, e devolve efeitos. Assim os tempos são testados sem esperar.
- O retrato das sessões é imutável e versionado.
- Só `settings` grava preferências.

## Animação

- O conversor transforma cada SVG em **camadas** e **linhas do tempo** (`transform`, `opacity`, `visibility`).
- macOS usa Core Animation. Windows usa Windows Composition. Os dois leem o mesmo formato.
- 47 SVGs animam só essas propriedades. Os 27 do Cloudling têm script e precisam ser refeitos ou convertidos em quadros. Calico usa APNG. Detalhes em [assets.md](catalogo/assets.md).
- Olhos, corpo e sombra são camadas com nome, movidas pelo cursor.
- Temas de usuários passam pelo mesmo conversor. O que não for suportado vira imagem estática com aviso; nunca script.

## Decisões em aberto

| Questão | Como decidir | Etapa |
|---|---|---|
| GPUI convive com o pet no mesmo processo? | Protótipo; se não, telas em processo separado | 1 |
| GPUI devolve a memória ao fechar? | Medir; se não, mesmo plano acima | 1 |
| GPUI ainda não chegou à versão 1.0 | Fixar a versão exata e isolar em `ui` | 1 |
| Camadas do pet no Windows | Protótipo com Windows Composition | 6 |
| Wayland: posição e clique através da janela | Testar por ambiente; XWayland como reserva | 11 |
| Scripts dos temas Cloudling | Camadas ou quadros, após medir | 3 |

## Regras que não podem mudar

1. O servidor dos hooks escuta só em `127.0.0.1`. A página do celular é outro servidor, desligado por padrão.
2. Falha, demora ou queda de um canal nunca aprova nem nega um pedido.
3. Não perturbe não decide pelo usuário; devolve a pergunta ao agente.
4. Só alteramos as nossas entradas na configuração do usuário.
5. Pausar um agente não remove a integração.
6. A lista de agentes com aprovação automática é explícita.
7. Rastros não guardam conteúdo, caminhos nem nomes. "Não medido" não é zero.
8. Chaves ficam no cofre do sistema, nunca nas preferências.
9. Hooks dependem só do Node e dos auxiliares registrados.

A lista completa está em [AGENTS-original.md](../reference/upstream-docs/AGENTS-original.md).

## Convivência com o original

Durante o desenvolvimento, use a pasta `~/.clawd-native/`, outro nome de servidor e outro marcador nos hooks. Nunca grave em `~/.clawd/`. A importação das preferências entra na etapa 5.
