#!/usr/bin/env node
"use strict";
// Confere que todo arquivo de código e de teste do original pertence a uma área e etapa.
// Uso: node tools/coverage.cjs /caminho/para/clawd-on-desk   (sai com 1 se sobrar arquivo)
const fs = require("fs"), path = require("path"), { execFileSync } = require("child_process");
const UP = path.resolve(process.argv[2] || "../clawd-on-desk"), root = path.join(__dirname, "..");
const { areas, overrides } = JSON.parse(fs.readFileSync(path.join(__dirname, "areas.json"), "utf8"));
const all = execFileSync("git", ["-C", UP, "ls-files"], { encoding: "utf8", maxBuffer: 1 << 28 }).split("\n").filter(Boolean);
const code = all.filter((f) => /^(src|hooks|agents|scripts|extensions|pwa|build|ci|tools|distribution|themes)\//.test(f) && !/\.(png|apng|svg|gif|ico|jpe?g|webp|mp3)$/.test(f)).concat("launch.js");
const tests = all.filter((f) => /^test\/.*\.test\.js$/.test(f));
const hit = (x, f) => x.rules.some((r) => new RegExp(r).test(f));
const area = (f) => { const o = overrides.find((x) => hit(x, f)); return areas.find((a) => o ? a.id === o.id : hit(a, f)); };
const by = Object.fromEntries(areas.map((a) => [a.id, { c: [], t: [] }])), miss = [];
for (const f of code) { const a = area(f); a ? by[a.id].c.push(f) : miss.push(f); }
for (const f of tests) { const a = area(f.slice(5).replace(/\.test\.js$/, "")); a ? by[a.id].t.push(f) : miss.push(f); }
const lines = (f) => fs.readFileSync(path.join(UP, f), "utf8").split("\n").length;
const order = [...areas].sort((a, b) => a.stage - b.stage);
let b = `# Matriz de paridade\n\n> Gerado por \`tools/coverage.cjs\`. Para mudar a área de um arquivo, edite \`tools/areas.json\`.\n\n**${code.length}** arquivos de código e **${tests.length}** de teste do original; **${miss.length}** sem área. A classificação é por nome de arquivo: indica onde procurar, não prova que a regra já foi portada.\n\n| Área | Etapa | Código | Linhas | Testes |\n|---|---|---|---|---|\n`;
for (const a of order) b += `| [${a.id}](#${a.id.toLowerCase()}) ${a.name} | ${a.stage} | ${by[a.id].c.length} | ${by[a.id].c.reduce((n, f) => n + lines(f), 0)} | ${by[a.id].t.length} |\n`;
for (const a of order) b += `\n## ${a.id}\n\n${a.name}. Etapa ${a.stage}.\n\n<details><summary>Código (${by[a.id].c.length})</summary>\n\n${by[a.id].c.map((f) => "- `" + f + "`").join("\n")}\n\n</details>\n\n<details><summary>Testes a portar (${by[a.id].t.length})</summary>\n\n${by[a.id].t.map((f) => "- `" + f + "`").join("\n")}\n\n</details>\n`;
if (miss.length) b += "\n## Sem área\n\n" + miss.map((f) => "- `" + f + "`").join("\n") + "\n";
fs.writeFileSync(path.join(root, "docs", "05-paridade.md"), b);
console.log(order.map((a) => `${a.stage} ${a.id}: ${by[a.id].c.length} código, ${by[a.id].t.length} testes`).join("\n"));
if (miss.length) { console.error("SEM ÁREA:\n" + miss.join("\n")); process.exit(1); }
