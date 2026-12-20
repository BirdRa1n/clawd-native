// Records which theme zips the original imports and which it refuses, for
// crates/theme/tests/import.rs. Each case is a list of zip entries; the zips are built here.
// Usage: node tools/record-import.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const os = require("os");
const path = require("path");
const zlib = require("zlib");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const { importUserThemeZip } = require(path.join(upstream, "src/settings-theme-importer.js"));
console.warn = () => {};

const THEME = JSON.stringify({
  schemaVersion: 1, name: "Blob", version: "1",
  viewBox: { x: 0, y: 0, width: 64, height: 64 },
  states: { idle: ["idle.svg"], working: ["idle.svg"], thinking: ["idle.svg"], sleeping: ["idle.svg"] },
  sleepSequence: { mode: "direct" },
});
const SVG = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="9" height="9"/></svg>';

const crcTable = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});
const crc32 = (buf) => {
  let c = 0xffffffff;
  for (const b of buf) c = crcTable[(c ^ b) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
};

// entry: { name, data (string), method: 0|8|12, flags, size (override uncompressed size) }
function makeZip(entries) {
  const locals = [];
  const centrals = [];
  let offset = 0;
  for (const entry of entries) {
    const name = Buffer.from(entry.name, "utf8");
    const data = Buffer.from(entry.data ?? "", "utf8");
    const method = entry.method ?? 8;
    const body = method === 8 ? zlib.deflateRawSync(data) : data;
    const size = entry.size ?? data.length;
    const flags = entry.flags ?? 0x0800;
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(flags, 6);
    local.writeUInt16LE(method, 8);
    local.writeUInt32LE(crc32(data), 14);
    local.writeUInt32LE(body.length, 18);
    local.writeUInt32LE(size, 22);
    local.writeUInt16LE(name.length, 26);
    const central = Buffer.alloc(46);
    central.writeUInt32LE(0x02014b50, 0);
    central.writeUInt16LE(20, 4);
    central.writeUInt16LE(20, 6);
    central.writeUInt16LE(flags, 8);
    central.writeUInt16LE(method, 10);
    central.writeUInt32LE(crc32(data), 16);
    central.writeUInt32LE(entry.compressed ?? body.length, 20);
    central.writeUInt32LE(size, 24);
    central.writeUInt16LE(name.length, 28);
    central.writeUInt32LE(offset, 42);
    locals.push(local, name, body);
    centrals.push(central, name);
    offset += 30 + name.length + body.length;
  }
  const central = Buffer.concat(centrals);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(entries.length, 8);
  end.writeUInt16LE(entries.length, 10);
  end.writeUInt32LE(central.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...locals, central, end]);
}

const theme = (prefix = "") => [
  { name: `${prefix}theme.json`, data: THEME },
  { name: `${prefix}assets/idle.svg`, data: SVG },
];
const CASES = {
  "at the root": theme(),
  "in one folder": theme("blob/"),
  "folder entries too": [{ name: "blob/", data: "" }, { name: "blob/assets/", data: "" }, ...theme("blob/")],
  "stored, not deflated": theme().map((e) => ({ ...e, method: 0 })),
  "other files outside the folder": [...theme("blob/"), { name: "readme.txt", data: "hi" }],
  "an extra file": [...theme(), { name: "assets/extra.png", data: "x" }],
  "leading slash": [...theme(), { name: "/assets/x.svg", data: SVG }],
  "parent folder": [...theme(), { name: "../evil.svg", data: "x" }],
  "parent folder inside": [...theme(), { name: "assets/../../evil.svg", data: "x" }],
  "backslash parent": [...theme(), { name: "..\\evil.svg", data: "x" }],
  "dot segment": [...theme(), { name: "assets/./x.svg", data: "x" }],
  "two theme.json": [...theme(), { name: "other/theme.json", data: THEME }],
  "theme.json too deep": theme("a/b/"),
  "no theme.json": [{ name: "assets/idle.svg", data: SVG }],
  "same name in two cases": [...theme(), { name: "assets/IDLE.svg", data: SVG }],
  "same name with a trailing dot": [...theme(), { name: "assets/idle.svg.", data: SVG }],
  "device name": [...theme(), { name: "assets/con.svg", data: "x" }],
  "colon": [...theme(), { name: "assets/a:b.svg", data: "x" }],
  "control character": [...theme(), { name: "assets/a\u0001.svg", data: "x" }],
  "official marker": [...theme(), { name: ".clawd-official-theme.json", data: "{}" }],
  "official marker in a folder": [...theme("blob/"), { name: "blob/assets/.clawd-official-theme.json", data: "{}" }],
  "missing drawing": [{ name: "theme.json", data: THEME }],
  "broken theme.json": [{ name: "theme.json", data: "{" }, { name: "assets/idle.svg", data: SVG }],
  "invalid theme": [{ name: "theme.json", data: "{}" }, { name: "assets/idle.svg", data: SVG }],
  "encrypted": theme().map((e) => ({ ...e, flags: 0x0801 })),
  "unknown compression": theme().map((e, i) => (i === 1 ? { ...e, method: 12 } : e)),
  "wrong size": theme().map((e, i) => (i === 1 ? { ...e, size: 5 } : e)),
  "zip64 marker": theme().map((e, i) => (i === 1 ? { ...e, size: 0xffffffff } : e)),
  "theme.json too large": [
    { name: "theme.json", data: THEME.replace('"Blob"', JSON.stringify("x".repeat(600 * 1024))) },
    { name: "assets/idle.svg", data: SVG },
  ],
  "reserved id": theme("clawd/"),
  "reserved id other case": theme("Calico/"),
  "id cleaned": theme("my theme!?/"),
  "id only dots": theme("..../"),
};

const cases = [];
for (const [name, entries] of Object.entries(CASES)) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-import-"));
  const zipPath = path.join(dir, "package.zip");
  const zip = makeZip(entries);
  fs.writeFileSync(zipPath, zip);
  const themes = path.join(dir, "themes");
  let result;
  try {
    const out = importUserThemeZip(zipPath, { userThemesDir: themes });
    result = { imported: out.themeId };
  } catch (err) {
    result = { refused: String(err.message || err) };
  }
  const left = fs.existsSync(themes) ? fs.readdirSync(themes).sort() : [];
  const shown = entries.map((e) => ({ ...e, data: (e.data ?? "").length > 200 ? `${(e.data ?? "").length} bytes` : e.data ?? "" }));
  cases.push({ name, entries: shown, zip: zip.toString("base64"), ...result, left });
  fs.rmSync(dir, { recursive: true, force: true });
}

const target = path.resolve(__dirname, "../crates/theme/tests/import_cases.json");
fs.writeFileSync(target, JSON.stringify(cases, null, 1) + "\n");
for (const c of cases) console.log(c.imported ? `ok      ${c.name} -> ${c.imported}` : `refused ${c.name}: ${c.refused.slice(0, 70)}`);
