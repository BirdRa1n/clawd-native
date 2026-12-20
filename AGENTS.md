# Instruções para agentes

Reimplementação do clawd-on-desk em Rust, com as mesmas funcionalidades e menor consumo. Idiomas do app: inglês e pt-BR. Documentação em pt-BR; código, comentários e commits em inglês.

## Comece aqui

1. `CONTINUAR-AQUI.md`: situação e próxima tarefa.
2. `docs/04-plano.md` e o plano da etapa em `docs/etapas/`.
3. `docs/03-arquitetura.md`: decisões e regras que não podem mudar.
4. Só a área em que vai trabalhar: `docs/01-funcionalidades.md` e `docs/05-paridade.md`.

Os arquivos em `docs/catalogo/` são grandes. Pesquise neles em vez de ler inteiros.

## Regras

- O original é a referência de comportamento, no commit de `reference/UPSTREAM`. Ele é só leitura.
- **Nunca copie arte** do original para este repositório. Veja `docs/06-licencas-e-arte.md`.
- Não edite à mão `docs/catalogo/`, `docs/05-paridade.md` nem os JSON de `reference/`; são gerados.
- Testes nunca usam as pastas reais `~/.claude`, `~/.codex` ou `~/.clawd`. Use pasta temporária.
- Não instale hooks na conta do usuário sem pedido claro.
- Falha de canal, demora ou dúvida nunca vira permissão concedida ou negada.
- Mantenha `core` sem rede, arquivos ou interface.
- Escreva o teste antes do código. Só marque como pronto após rodar.
- Meça o consumo quando mexer no pet ou em janelas.
- O repositório é privado. Não torne público nem publique pacotes sem autorização do dono.
