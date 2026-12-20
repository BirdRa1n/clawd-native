# Continuar daqui

**Última atualização:** 2026-12-19

## Situação

- [x] Etapa 0: levantamento, plano e repositório
- [ ] **Etapa 1: pet de teste nativo (próxima)**
- [ ] Etapas 2 a 12

Ainda não existe código do aplicativo, só documentação e ferramentas de levantamento.

**Próxima ação:** tarefa 1 de [docs/etapas/etapa-01.md](docs/etapas/etapa-01.md).

## Preparar o computador

Requisitos: Git, Node.js, Rust e, no Mac, Xcode.

```bash
git clone https://github.com/BirdRa1n/clawd-native.git
git clone https://github.com/rullerzhou-afk/clawd-on-desk.git
git -C clawd-on-desk checkout e911c8b0c147fa92ca093ed2f65662915cd2d77a
cd clawd-native
node tools/extract-catalog.cjs ../clawd-on-desk
node tools/coverage.cjs ../clawd-on-desk
```

Os dois últimos comandos não devem gerar diferenças no Git.

## Mensagem para um novo agente

> Leia `AGENTS.md` e `CONTINUAR-AQUI.md`. Continue da próxima tarefa aberta do plano da etapa atual. Trabalhe uma tarefa por vez, teste antes de marcar como pronta, faça um commit por tarefa e atualize `CONTINUAR-AQUI.md` ao parar.

## Ao parar

1. Marque as tarefas concluídas no plano da etapa.
2. Atualize **Situação**, **Próxima ação** e **Registro**.
3. Anote o que falhou ou ficou sem testar.
4. Faça commit e push.

## Decisões do dono pendentes

- Nome definitivo do projeto.
- Arte: pedir autorização, criar personagem próprio ou ambos.

Nenhuma delas impede a etapa 1.

## Não verificado até agora

- O aplicativo original não foi executado; o levantamento vem do código, dos testes e da documentação.
- Não há capturas de tela.
- O consumo do aplicativo original completo não foi medido.
- GPUI e pet nativo juntos ainda não foram testados.

## Registro

| Data | O que foi feito |
|---|---|
| 2026-12-19 | Levantamento do clawd-on-desk 1.7.0, arquitetura, plano e ferramentas |
