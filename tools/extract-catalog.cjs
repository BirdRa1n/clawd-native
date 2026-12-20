#!/usr/bin/env node
"use strict";
// Gera docs/catalogo/* e reference/* a partir de um checkout do clawd-on-desk.
// Uso: node tools/extract-catalog.cjs /caminho/para/clawd-on-desk
// Só usa módulos do Node. Não executa o app nem grava nada no checkout de origem.
const fs = require("fs"), path = require("path"), crypto = require("crypto"), vm = require("vm");
const { execFileSync } = require("child_process");
const UP = path.resolve(process.argv[2] || "../clawd-on-desk");
const OUT = path.join(__dirname, "..", "docs", "catalogo"), REF = path.join(__dirname, "..", "reference");
for (const d of [OUT, REF, REF + "/locales", REF + "/themes", REF + "/agents"]) fs.mkdirSync(d, { recursive: true });
const git = (...a) => execFileSync("git", ["-C", UP, ...a], { encoding: "utf8", maxBuffer: 1 << 28 });
const files = git("ls-files").split("\n").filter(Boolean);
const read = (f) => fs.readFileSync(path.join(UP, f), "utf8");
const req = (f) => require(path.join(UP, f));
const commit = git("rev-parse", "HEAD").trim(), version = JSON.parse(read("package.json")).version;
const HEAD = `> Gerado por \`tools/extract-catalog.cjs\` a partir do clawd-on-desk ${version} (commit \`${commit}\`). Não edite à mão.\n\n`;
const cell = (s) => String(s ?? "").replace(/\|/g, "\\|").replace(/\s*\n\s*/g, " ").trim();
const table = (h, rows) => `| ${h.join(" | ")} |\n|${h.map(() => "---").join("|")}|\n` + rows.map((r) => `| ${r.map(cell).join(" | ")} |`).join("\n") + "\n";
const md = (n, title, body) => fs.writeFileSync(path.join(OUT, n), `# ${title}\n\n${HEAD}${body}`);
const json = (p, v) => fs.writeFileSync(path.join(REF, p), JSON.stringify(v, null, 2) + "\n");
const js = files.filter((f) => /^(src|hooks|agents)\/.*\.(js|mjs|cjs)$/.test(f));
const lineOf = (s, i) => s.slice(0, i).split("\n").length;
const summary = {};

// 1. Preferências
{
  const { SCHEMA, getDefaults, CURRENT_VERSION } = req("src/prefs.js"), def = getDefaults();
  const src = read("src/prefs.js").split("\n"), start = src.findIndex((l) => l.startsWith("const SCHEMA = {"));
  const note = {};
  let buf = [];
  for (let i = start + 1; i < src.length && src[i] !== "};"; i++) {
    const c = src[i].match(/^  \/\/ ?(.*)/), k = src[i].match(/^  "?(\w+)"?: \{/);
    if (c) buf.push(c[1]); else if (k) { note[k[1]] = buf.join(" "); buf = []; } else if (!src[i].trim()) buf = [];
  }
  const rows = Object.entries(SCHEMA).map(([k, v]) => [`\`${k}\``, v.type, "`" + (k === "agents" ? "ver agentes.md" : JSON.stringify(def[k])) + "`", (v.enum || []).join(", "), v.ephemeral ? "não persiste" : "", v.validate ? "`" + v.validate.toString().replace(/\s+/g, " ") + "`" : v.normalize ? "normalize: `" + v.normalize.name + "`" : "", note[k]]);
  md("configuracoes.md", "Configurações persistidas", `Versão do schema: **${CURRENT_VERSION}**. Total: **${rows.length}** chaves. Fonte: \`src/prefs.js\`.\n\n` + table(["Chave", "Tipo", "Padrão", "Valores", "Obs.", "Validação", "Regra (comentário original)"], rows));
  json("prefs-defaults.json", def); summary["Chaves de configuração"] = rows.length;
}
// 2. Textos en / pt-BR
{
  const box = {}; box.globalThis = box; vm.runInNewContext(read("src/settings-i18n.js"), box);
  const mob = { module: { exports: {} }, exports: {}, require: (m) => require(m) }; let mobile;
  try { const m = req("src/network/mobile-pwa-i18n.js"); mobile = m.STRINGS || m; } catch { mobile = null; }
  if (!mobile || !mobile.en) { vm.runInNewContext(read("src/network/mobile-pwa-i18n.js") + "\n;globalThis.__S=STRINGS;", mob); mobile = mob.__S; }
  const sets = { app: req("src/i18n.js").i18n, settings: box.ClawdSettingsI18n.STRINGS, mobile };
  const enc = (o) => JSON.parse(JSON.stringify(o, (k, v) => typeof v === "function" ? "fn:" + v.toString() : v));
  const rows = []; let total = 0;
  for (const [n, s] of Object.entries(sets)) for (const l of ["en", "pt-BR"]) {
    json(`locales/${n}.${l}.json`, enc(s[l]));
    if (l === "en") { const e = Object.keys(s.en), p = Object.keys(s["pt-BR"]); total += e.length; rows.push([n, e.length, p.length, e.filter((k) => !(k in s["pt-BR"])).join(", ") || "nenhuma", e.filter((k) => typeof s.en[k] === "function").length]); }
  }
  // textos embutidos fora das tabelas principais
  const loose = files.filter((f) => /^(src|pwa)\//.test(f) && !/i18n\.js$/.test(f) && /"pt-BR"/.test(read(f)));
  md("textos.md", "Textos da interface (inglês e pt-BR)", `Os textos completos estão em \`reference/locales/\`. Valores que começam com \`fn:\` eram funções JS (plural/interpolação) e precisam virar mensagens com parâmetros.\n\n` + table(["Conjunto", "Chaves en", "Chaves pt-BR", "Faltando em pt-BR", "Funções"], rows) + `\n## Textos fora dessas tabelas\n\nEstes arquivos têm traduções ou regras de idioma próprias e devem ser extraídos ao portar a tela correspondente:\n\n` + loose.map((f) => "- `" + f + "`").join("\n") + "\n");
  summary["Textos por idioma (3 tabelas)"] = total;
}
// 3. Agentes
{
  const list = req("agents/registry.js").getAllAgents(), def = req("src/prefs.js").getDefaults().agents;
  json("agents/registry.json", list);
  const ALIAS = { "deepseek-harness": "dsh", "claude-code": "claude|clawd-hook|install\\.js|uninstall|auto-start", "kiro-desktop": "kiro-(desktop|ide)", mimocode: "mimocode|opencode-family" };
  const hookOf = (id, f) => new RegExp("^(?:hooks/)(?:" + (ALIAS[id] || id.replace(/-(cli|agent|code|build)$/, "")) + ")(?![a-z])").test(f);
  const rows = list.map((a) => [a.name, `\`${a.id}\``, a.eventSource, Object.entries(a.capabilities || {}).filter(([, v]) => v).map(([k, v]) => v === true ? k : `${k}=${JSON.stringify(v)}`).join(", "), Object.keys(a.eventMap || {}).length, def[a.id] ? `instalado=${def[a.id].integrationInstalled}, balões=${def[a.id].permissionsEnabled}` : "", files.filter((f) => f.startsWith("hooks/") && hookOf(a.id, f)).map((f) => "`" + f + "`").join(" ")]);
  md("agentes.md", "Agentes suportados", `Total: **${list.length}**. Definições completas: \`reference/agents/registry.json\`.\n\n` + table(["Agente", "ID", "Origem", "Capacidades", "Eventos", "Padrões", "Arquivos em hooks/"], rows) + "\n## Evento → estado\n\n" + list.map((a) => `### ${a.name}\n\n` + (Object.keys(a.eventMap || {}).length ? table(["Evento", "Estado"], Object.entries(a.eventMap).map(([k, v]) => [`\`${k}\``, v === null ? "(nenhum)" : typeof v === "string" ? v : JSON.stringify(v)])) : "Sem mapa estático; ver `agents/` e `reference`.\n") + (a.logEventMap ? "\nLog:\n\n" + table(["Evento", "Estado"], Object.entries(a.logEventMap).map(([k, v]) => [`\`${k}\``, JSON.stringify(v)])) : "")).join("\n"));
  summary["Agentes"] = list.length;
}
// 4. Temas
const themes = files.filter((f) => /^themes\/[^/]+\/theme\.json$/.test(f)).map((f) => ({ id: f.split("/")[1], t: JSON.parse(read(f)), raw: read(f) }));
{
  let b = "Os `theme.json` originais estão em `reference/themes/`.\n\n";
  for (const { id, t, raw } of themes) {
    fs.writeFileSync(path.join(REF, "themes", id + ".theme.json"), raw);
    b += `## ${t.name?.en || t.name || id} (\`${id}\`)\n\nCampos: ${Object.keys(t).map((k) => "`" + k + "`").join(", ")}\n\n`;
    const r = Object.entries(t.states || {}).map(([k, v]) => ["estado", k, JSON.stringify(v)]);
    for (const [k, v] of Object.entries(t.miniMode?.states || {})) r.push(["mini", k, JSON.stringify(v)]);
    for (const g of ["workingTiers", "jugglingTiers", "idleAnimations", "idleEasterEggs"]) for (const v of t[g] || []) r.push([g, v.minSessions ?? "", JSON.stringify(v)]);
    for (const g of ["reactions", "displayHintMap", "timings", "sounds", "updateVisuals"]) for (const [k, v] of Object.entries(t[g] || {})) r.push([g, k, JSON.stringify(v)]);
    b += table(["Grupo", "Nome", "Valor"], r) + "\n";
  }
  md("temas.md", "Temas embutidos", b); summary["Temas (com template)"] = themes.length;
}
// 5. Assets
{
  const ext = /\.(svg|png|apng|gif|ico|icns|jpe?g|webp|mp3|wav|ogg|mp4|webm|woff2?|ttf)$/i;
  const a = files.filter((f) => ext.test(f)), text = {};
  for (const f of files) if (/\.(js|json|html|css|md|yml|py|nsh)$/.test(f) && !f.startsWith("test/") && !f.startsWith("docs/releases")) text[f] = read(f);
  const dim = (f, b) => {
    if (/\.a?png$/i.test(f) && b.length > 24 && b.toString("latin1", 1, 4) === "PNG") { const n = b.indexOf("acTL"); return `${b.readUInt32BE(16)}x${b.readUInt32BE(20)}` + (n > 0 ? `, ${b.readUInt32BE(n + 4)} quadros` : ""); }
    if (/\.gif$/i.test(f)) return `${b.readUInt16LE(6)}x${b.readUInt16LE(8)}`;
    if (/\.svg$/i.test(f)) return "viewBox " + (b.toString().match(/viewBox="([^"]+)"/)?.[1] || "?");
    return "";
  };
  const csv = ["path,bytes,sha256,dimensoes,css_keyframes,smil,script,filtro_mascara,duracoes,usado_por"], rows = [], g = {};
  for (const f of a) {
    const b = fs.readFileSync(path.join(UP, f)), s = /\.svg$/i.test(f) ? b.toString() : "", base = path.basename(f);
    const used = Object.keys(text).filter((t) => text[t].includes(base));
    const fl = { k: (s.match(/@keyframes/g) || []).length, m: (s.match(/<(animate\w*|set)\b/g) || []).length, j: /<script/.test(s), x: /<(filter|mask|clipPath)\b/.test(s) };
    const d = [...new Set((s.match(/animation(?:-duration)?:[^;}]+/g) || []).flatMap((x) => x.match(/\b[\d.]+m?s\b/g) || []))].join(" ");
    csv.push([f, b.length, crypto.createHash("sha256").update(b).digest("hex"), dim(f, b), fl.k, fl.m, fl.j, fl.x, d, used.join(" ")].map((x) => `"${String(x).replace(/"/g, '""')}"`).join(","));
    const dir = path.dirname(f), q = (g[dir] ||= { n: 0, b: 0, e: {}, k: 0, j: 0, o: [] }); q.n++; q.b += b.length; const e = path.extname(f).slice(1); q.e[e] = (q.e[e] || 0) + 1; if (fl.k) q.k++; if (fl.j) q.j++; if (!used.length) q.o.push(base);
    if (s && /^(assets\/svg|themes)/.test(f)) rows.push([`\`${f}\``, dim(f, b).slice(8), fl.k, fl.m, fl.j ? "sim" : "", fl.x ? "sim" : "", [...new Set([...s.matchAll(/\bid="([^"]+)"/g)].map((m) => m[1]))].slice(0, 14).join(", "), d.slice(0, 80)]);
  }
  fs.writeFileSync(path.join(OUT, "assets.csv"), csv.join("\n") + "\n");
  md("assets.md", "Assets", `**${a.length}** arquivos. Lista completa com hash, dimensões e onde cada um é usado: [assets.csv](assets.csv).\n\n**Os arquivos não são copiados para este repositório:** \`assets/LICENSE\` do projeto original reserva todos os direitos sobre a arte.\n\n` + table(["Pasta", "Arquivos", "KB", "Formatos", "SVG com keyframes", "SVG com script", "Sem referência textual"], Object.entries(g).map(([d, q]) => [`\`${d}\``, q.n, Math.round(q.b / 1024), Object.entries(q.e).map((x) => x.join(":")).join(" "), q.k, q.j, q.o.length])) + "\n## SVGs do pet\n\n" + table(["Arquivo", "viewBox", "@keyframes", "SMIL", "Script", "Filtro/máscara", "IDs principais", "Durações"], rows));
  // Classificação dos SVGs usados pelos temas, pelo que cada um anima
  const ref = new Set(themes.filter((x) => x.id !== "template").flatMap((x) => x.raw.match(/[\w-]+\.svg/g) || [])), cls = {};
  for (const f of a.filter((x) => /\.svg$/.test(x) && /^(assets\/svg|themes)\//.test(x))) {
    const base = path.basename(f), s = read(f), props = new Set(); let k;
    for (const m of s.matchAll(/@keyframes\s+[\w-]+\s*\{((?:[^{}]*\{[^{}]*\})*)/g)) for (const b of m[1].matchAll(/\{([^{}]*)\}/g)) for (const p of b[1].split(";")) if (p.includes(":")) props.add(p.trim().split(":")[0].trim());
    props.delete("animation-timing-function"); const other = [...props].filter((p) => !["transform", "opacity", "visibility"].includes(p));
    if (!ref.has(base)) k = "Não citado em theme.json"; else if (/<script/.test(s)) k = "Com script"; else if (/<animate|<set /.test(s)) k = "SMIL"; else if (!props.size) k = "Estático"; else if (!other.length) k = "Só transform, opacity e visibility"; else k = "Também anima " + other.join(", ");
    (cls[k] ||= []).push("`" + base + "`");
  }
  fs.appendFileSync(path.join(OUT, "assets.md"), "\n## SVGs por tipo de animação\n\nDefine o escopo do motor de animação: o primeiro grupo cabe nos motores nativos sem redesenhar.\n\n" + table(["Tipo", "Total", "Arquivos"], Object.entries(cls).sort((x, y) => y[1].length - x[1].length).map(([k, v]) => [k, v.length, v.join(" ")])));
  summary["Assets"] = a.length; summary["SVGs do pet e temas"] = rows.length;
}
// 6. Janelas, IPC, rotas, env, constantes de tempo
{
  const win = [], ipc = {}, env = {}, tm = [], urls = {};
  for (const f of js) {
    const s = read(f); let m;
    const r = /new (?:electron\.)?(BrowserWindow|BaseWindow)\(/g; while ((m = r.exec(s)) && !/smoke/.test(f)) { const ln = lineOf(s, m.index), seg = s.slice(m.index, m.index + 1800); const u = s.slice(m.index).match(/loadFile\(([^)]+\)?)/); win.push([`\`${f}:${ln}\``, m[1], seg.match(/\b(frame|transparent|alwaysOnTop|resizable|focusable|show|skipTaskbar|hasShadow|parent|minWidth|minHeight|width|height): [^,\n]+/g)?.slice(0, 14).join("; "), u ? u[1] : "opções montadas antes"]); }
    for (const [re, d] of [[/ipcRenderer\.(invoke|send|sendSync|on)\(\s*["'`]([^"'`]+)/g, 0], [/ipcMain\.(handle|on|once)\(\s*["'`]([^"'`]+)/g, 1], [/\b(handle|on)\(\s*["'`]([a-z][\w]*[-:][\w:-]+)["'`]/g, 1], [/(?:webContents|contents)\.(send)\(\s*["'`]([^"'`]+)/g, 1], [/(sendToRenderer|sendToHitWin)\(\s*["'`]([^"'`]+)/g, 1]]) while ((m = re.exec(s))) { const e = (ipc[m[2]] ||= { r: new Set(), p: new Set(), k: new Set() }); e[d ? "p" : "r"].add(path.basename(f)); e.k.add(m[1]); }
    for (m of s.matchAll(/process\.env\.([A-Z][A-Z0-9_]+)|\benv\.(CLAWD_[A-Z0-9_]+)/g)) (env[m[1] || m[2]] ||= new Set()).add(f);
    for (m of s.matchAll(/^\s*const ([A-Z][A-Z0-9_]*(?:_MS|_SECONDS|_LIMIT|_BYTES|_PX|_COUNT|_SIZE|_PORTS?|_TTL|_THRESHOLD|_WIDTH|_HEIGHT|_GAP|_MARGIN|_RATIO)(?:_[A-Z]+)?) = ([^;\n]+)/gm)) tm.push([`\`${m[1]}\``, "`" + m[2].slice(0, 120) + "`", `\`${f}:${lineOf(s, m.index)}\``]);
    for (m of s.matchAll(/https?:\/\/[a-zA-Z0-9.-]+\.[a-z]{2,}[^\s"'`)<>\\]*/g)) (urls[m[0]] ||= new Set()).add(f);
  }
  const ipcRows = Object.entries(ipc).filter(([, e]) => e.r.size || [...e.p].some(Boolean)).sort().map(([k, e]) => [`\`${k}\``, [...e.k].join(", "), [...e.r].join(", "), [...e.p].join(", ")]);
  md("janelas-e-ipc.md", "Janelas e canais internos", "## Janelas\n\n" + table(["Origem", "Classe", "Opções", "Página"], win) + `\n## Canais IPC (${ipcRows.length})\n\nNo projeto novo estes canais viram mensagens tipadas entre núcleo e interface.\n\n` + table(["Canal", "Tipo", "Lado da tela", "Lado principal"], ipcRows));
  const set = (o) => Object.entries(o).sort().map(([k, v]) => [`\`${k}\``, [...v].map((x) => "`" + x + "`").join(" ")]);
  md("constantes.md", "Tempos, limites, variáveis de ambiente e URLs", `## Constantes nomeadas (${tm.length})\n\n` + table(["Nome", "Valor", "Origem"], tm) + `\n## Variáveis de ambiente (${Object.keys(env).length})\n\n` + table(["Variável", "Usada em"], set(env)) + `\n## URLs (${Object.keys(urls).length})\n\n` + table(["URL", "Usada em"], set(urls)));
  Object.assign(summary, { "Pontos de criação de janela": win.length, "Canais IPC": ipcRows.length, "Constantes nomeadas": tm.length, "Variáveis de ambiente": Object.keys(env).length });
}
// 7. Estilos
{
  const css = files.filter((f) => /^(src|pwa)\/.*\.(css|html)$/.test(f)); let b = "", all = new Set(), n = 0;
  for (const f of css) {
    let s = read(f); if (f.endsWith(".html")) s = [...s.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map((m) => m[1]).join("\n"); if (!s.trim()) continue;
    const vars = []; for (const m of s.matchAll(/([^{}]+)\{([^{}]*)\}/g)) for (const v of m[2].matchAll(/(--[\w-]+)\s*:\s*([^;]+)/g)) vars.push([`\`${v[1]}\``, "`" + v[2].trim() + "`", "`" + m[1].trim().split("\n").pop().trim().slice(0, 70) + "`"]);
    const uniq = (re) => [...new Set((s.match(re) || []))];
    const kf = uniq(/@keyframes [\w-]+/g).map((x) => x.slice(11)), media = uniq(/@media [^{]+/g).map((x) => x.trim());
    const colors = uniq(/#[0-9a-fA-F]{3,8}\b|rgba?\([^)]+\)/g); colors.forEach((c) => all.add(c)); n += vars.length;
    b += `## \`${f}\`\n\n- Fontes: ${uniq(/font-family:[^;]+/g).map((x) => "`" + x.slice(12).trim() + "`").join("; ") || "-"}\n- Tamanhos: ${uniq(/font-size:[^;]+/g).map((x) => x.slice(10).trim()).join(", ") || "-"}\n- Raios: ${uniq(/border-radius:[^;]+/g).map((x) => x.slice(14).trim()).join(", ") || "-"}\n- Transições: ${uniq(/transition:[^;]+/g).map((x) => "`" + x.slice(11).trim().replace(/\s+/g, " ") + "`").slice(0, 25).join("; ") || "-"}\n- Animações: ${kf.join(", ") || "-"}\n- Media queries: ${media.map((x) => "`" + x + "`").join(", ") || "-"}\n- Classes: ${uniq(/\.[a-zA-Z][\w-]+(?=[\s,{:.>[)])/g).length}\n- Cores literais: ${colors.slice(0, 80).map((x) => "`" + x + "`").join(" ") || "-"}\n\n` + (vars.length ? table(["Variável", "Valor", "Seletor"], vars) + "\n" : "");
  }
  md("estilos.md", "Estilos e tokens visuais", b); summary["Tokens CSS"] = n; summary["Cores distintas"] = all.size;
}
// 8. Arquivos e 9. testes
{
  const code = files.filter((f) => /^(src|hooks|agents|scripts|extensions|pwa|build|ci|tools|distribution)\//.test(f) && !/\.(png|svg|gif|ico|jpg)$/.test(f)).concat(["launch.js"]);
  const rows = code.map((f) => { const s = read(f), c = s.split("\n").slice(0, 40).filter((l) => /^\s*(\/\/|\*|\/\*|#(?!!))/.test(l)).map((l) => l.replace(/^\s*(\/\/+|\/?\*+\/?|#+)\s?/, "")).filter((l) => l.trim() && !/^(use strict|eslint)/.test(l)).slice(0, 4).join(" ").slice(0, 320); let ex = s.match(/module\.exports\s*=\s*\{([\s\S]*?)\n\s*\}/)?.[1].match(/\b[a-zA-Z_]\w+\b(?=\s*[,:\n])/g) || s.match(/module\.exports\s*=\s*(?:function )?(\w+)/)?.slice(1) || []; return [`\`${f}\``, s.split("\n").length, c, ex.slice(0, 12).join(", ")]; });
  md("arquivos.md", "Todos os arquivos de código", `**${rows.length}** arquivos. Use para achar onde uma regra vive no original.\n\n` + table(["Arquivo", "Linhas", "Descrição (cabeçalho original)", "Exporta"], rows));
  summary["Arquivos de código"] = rows.length; json("source-files.json", code);
  const tests = files.filter((f) => /^test\/.*\.test\.js$/.test(f)); let n = 0;
  let b = ""; for (const f of tests) { const t = [...read(f).matchAll(/\b(?:it|test|describe)(?:\.\w+)?\(\s*(["'`])((?:\\.|(?!\1)[\s\S])*?)\1/g)].map((m) => m[2].replace(/\s+/g, " ")); n += t.length; b += `\n## ${f.slice(5)}\n` + t.map((x) => "- " + x).join("\n") + "\n"; }
  md("testes.md", "Comportamentos cobertos por testes no original", `**${tests.length}** arquivos, **${n}** casos e grupos. São os critérios de aceite mais precisos para paridade: ao portar um módulo, porte os casos dele.\n` + b);
  summary["Arquivos de teste"] = tests.length; summary["Casos/grupos de teste"] = n;
}

// 10. Telas: textos por arquivo de interface, na ordem do código
{
  const L = (n, l) => JSON.parse(fs.readFileSync(path.join(REF, "locales", `${n}.${l}.json`), "utf8"));
  const en = { ...L("app", "en"), ...L("settings", "en") }, pt = { ...L("app", "pt-BR"), ...L("settings", "pt-BR") }, seen = new Set();
  const ui = js.filter((f) => f.startsWith("src/") && !/i18n/.test(f)); let b = "Ordem de aparição no código, que em geral segue a ordem na tela. Serve como checklist de cada tela.\n\n";
  for (const f of ui) {
    const s = read(f), ks = [...new Set([...s.matchAll(/["'`]([a-zA-Z][\w]*)["'`]/g)].map((m) => m[1]).filter((k) => k in en && /[A-Z]/.test(k)))];
    const ctl = {}; for (const m of s.matchAll(/\b(build\w*(?:Row|Switch|Slider|Select|Segmented|Button|Section|Card|Tabs|Field|Input|Dialog|Modal|Menu|List|Group)\w*)\(/g)) ctl[m[1]] = (ctl[m[1]] || 0) + 1;
    if (ks.length < 2) { ks.forEach((k) => seen.add(k)); continue; } ks.forEach((k) => seen.add(k));
    b += `## \`${f}\` (${ks.length} textos)\n\n` + (Object.keys(ctl).length ? "Componentes: " + Object.entries(ctl).map(([k, v]) => `\`${k}\`×${v}`).join(", ") + "\n\n" : "") + table(["Chave", "Inglês", "pt-BR"], ks.map((k) => [`\`${k}\``, String(en[k]).slice(0, 400), String(pt[k]).slice(0, 400)])) + "\n";
  }
  const rest = Object.keys(en).filter((k) => !seen.has(k));
  b += `## Chaves sem uso literal encontrado (${rest.length})\n\nMontadas dinamicamente ou usadas em HTML.\n\n` + table(["Chave", "Inglês", "pt-BR"], rest.map((k) => [`\`${k}\``, String(en[k]).slice(0, 300), String(pt[k]).slice(0, 300)]));
  md("telas-textos.md", "Textos de cada tela", b); summary["Textos ligados a telas"] = seen.size;
}
fs.writeFileSync(path.join(REF, "UPSTREAM"), `repo=https://github.com/rullerzhou-afk/clawd-on-desk\ncommit=${commit}\nversion=${version}\n`);
md("README.md", "Catálogo extraído do código", table(["Item", "Total"], Object.entries(summary)) + "\n" + fs.readdirSync(OUT).filter((f) => f !== "README.md").map((f) => `- [${f}](${f})`).join("\n") + "\n");
console.log(summary);
