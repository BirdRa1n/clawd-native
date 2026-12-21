// Records the original's Codex Pet rules (import links, blocked hosts, slugs and package
// verdicts on made-up sprite sheets), for crates/extras/tests/codex_pet.rs.
// Usage: node tools/record-codex-pet.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const os = require("os");
const path = require("path");
const zlib = require("zlib");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const need = (file) => require(path.join(upstream, file));
const importer = need("src/codex-pet-importer.js");
const adapter = need("src/codex-pet-adapter.js");

const attempt = (fn) => { try { return { ok: fn() }; } catch (error) { return { error: error.message }; } };

const links = [
  "clawd://import-pet?url=https://example.com/pet.zip",
  "clawd://import-pet?url=https%3A%2F%2Fpets.example.org%2Fa%2Fb.zip%23frag",
  "clawd:import-pet?url=https://example.com/x.zip",
  "clawd://other?url=https://example.com/x.zip",
  "clawd://import-pet",
  "https://example.com/pet.zip",
  "clawd://import-pet?url=http://example.com/pet.zip",
  "clawd://import-pet?url=https://user:pw@example.com/pet.zip",
  "clawd://import-pet?url=https://localhost/pet.zip",
  "clawd://import-pet?url=https://printer.local/pet.zip",
  "clawd://import-pet?url=https://box.corp/pet.zip",
  "clawd://import-pet?url=https://10.1.2.3/pet.zip",
  "clawd://import-pet?url=https://8.8.8.8/pet.zip",
  "clawd://import-pet?url=https://[::1]/pet.zip",
  "clawd://import-pet?url=https://[2001:db8::1]/pet.zip",
  "clawd://import-pet?url=https://[fe80::1]/pet.zip",
  "clawd://import-pet?url=https://EXAMPLE.com:8443/Pet.zip?x=1",
  "not a url",
].map((link) => ({ link, output: attempt(() => importer.parseClawdImportUrl(link)) }));

const hosts = ["localhost", "a.localhost", "x.internal", "example.com", "0.1.2.3", "100.64.0.1", "100.128.0.1", "127.0.0.1",
  "169.254.1.1", "172.16.0.1", "172.32.0.1", "192.168.1.1", "224.0.0.1", "255.255.255.255", "1.1.1.1", "::", "::1",
  "::ffff:10.0.0.1", "::ffff:8.8.8.8", "fc00::1", "fd12::1", "fe80::1", "ff02::1", "2001:4860::8888", ""]
  .map((host) => ({ host, output: importer.isBlockedHostname(host) }));

const slugs = [["/pets/my-pet", "x", "X"], ["/pets/My Pet", "Cool_Pet", "n"], ["/pets/Ünï", "", "Café Bot"], ["/pets/日本", "", "日本"], ["/pets/a--b", "", ""]]
  .map(([packageDir, id, displayName]) => ({ packageDir, id, displayName, output: adapter.derivePetSlug({ packageDir, id, displayName }) }));

// ── Packages ──
function crc32(buf) {
  let c, crc = 0xffffffff;
  for (let n = 0; n < buf.length; n++) {
    c = (crc ^ buf[n]) & 0xff;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    crc = (crc >>> 8) ^ c;
  }
  return (crc ^ 0xffffffff) >>> 0;
}
function chunk(type, data) {
  const len = Buffer.alloc(4); len.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type), data]);
  const crc = Buffer.alloc(4); crc.writeUInt32BE(crc32(body));
  return Buffer.concat([len, body, crc]);
}
function png(width, height, pixel, colorType = 6) {
  const channels = colorType === 6 ? 4 : 3;
  const raw = Buffer.alloc(height * (1 + width * channels));
  for (let y = 0; y < height; y++) {
    raw[y * (1 + width * channels)] = 0;
    for (let x = 0; x < width; x++) {
      const p = pixel(x, y);
      const at = y * (1 + width * channels) + 1 + x * channels;
      raw[at] = p[0]; raw[at + 1] = p[1]; raw[at + 2] = p[2];
      if (channels === 4) raw[at + 3] = p[3];
    }
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0); ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8; ihdr[9] = colorType; ihdr[10] = 0; ihdr[11] = 0; ihdr[12] = 0;
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", ihdr), chunk("IDAT", zlib.deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
}
const ROWS = adapter.ATLAS_ROWS.map((row) => row.durations.length);
const good = (rows) => (x, y) => {
  const row = Math.floor(y / 208), col = Math.floor(x / 192);
  if (row >= ROWS.length) return [0, 0, 0, 0];
  if (col >= ROWS[row]) return [0, 0, 0, 0];
  const fx = x % 192, fy = y % 208;
  return fx > 60 && fx < 130 && fy > 60 && fy < 150 ? [200, 40 + row * 20, 20 * col, 255] : [0, 0, 0, 0];
};
const sheets = {
  good: () => png(1536, 1872, good()),
  v2: () => png(1536, 2288, good()),
  small: () => png(192, 208, () => [1, 1, 1, 255]),
  opaque: () => png(1536, 1872, () => [9, 9, 9], 2),
  dirty: () => png(1536, 1872, (x, y) => (x > 1400 && y < 10 ? [1, 1, 1, 255] : good()(x, y))),
  emptyRow: () => png(1536, 1872, (x, y) => (y >= 208 * 3 && y < 208 * 4 ? [0, 0, 0, 0] : good()(x, y))),
};
const packages = [
  ["ok", { id: "sprout", displayName: "Sprout", description: "A green friend", spritesheetPath: "sheet.png" }, "good"],
  ["v2", { id: "v2", spritesheetPath: "s/sheet.png", spriteVersionNumber: 2 }, "v2"],
  ["wrong version", { id: "x", spritesheetPath: "sheet.png", spriteVersionNumber: 3 }, "good"],
  ["no id", { spritesheetPath: "sheet.png" }, "good"],
  ["traversal", { id: "x", spritesheetPath: "../sheet.png" }, "good"],
  ["absolute", { id: "x", spritesheetPath: "/tmp/sheet.png" }, "good"],
  ["scheme", { id: "x", spritesheetPath: "file:sheet.png" }, "good"],
  ["gif", { id: "x", spritesheetPath: "sheet.gif" }, "good"],
  ["missing sheet", { id: "x", spritesheetPath: "nope.png" }, null],
  ["wrong size", { id: "x", spritesheetPath: "sheet.png" }, "small"],
  ["no alpha", { id: "x", spritesheetPath: "sheet.png" }, "opaque"],
  ["dirty cell", { id: "x", spritesheetPath: "sheet.png" }, "dirty"],
  ["empty row", { id: "x", spritesheetPath: "sheet.png" }, "emptyRow"],
  ["not an object", [1, 2], null],
  ["broken json", "{", null],
];
const root = fs.mkdtempSync(path.join(os.tmpdir(), "clawd-codex-pets-"));
const verdicts = [];
const fixtures = path.resolve(__dirname, "../crates/extras/tests/cases/codex-pets");
fs.rmSync(fixtures, { recursive: true, force: true });
for (const [name, manifest, sheet] of packages) {
  const dir = path.join(root, name.replace(/ /g, "-"));
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, "pet.json"), typeof manifest === "string" ? manifest : JSON.stringify(manifest));
  if (sheet && manifest.spritesheetPath && !/^(\/|\.\.|file:)/.test(manifest.spritesheetPath)) {
    const target = path.join(dir, manifest.spritesheetPath);
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.writeFileSync(target, sheets[sheet]());
  }
  // The fixture folders the Rust test reads: the same bytes.
  fs.cpSync(dir, path.join(fixtures, path.basename(dir)), { recursive: true });
  const result = adapter.validateCodexPetPackage(dir);
  verdicts.push({
    name, folder: path.basename(dir), ok: result.ok, errors: result.errors,
    info: result.packageInfo && {
      id: result.packageInfo.id, displayName: result.packageInfo.displayName, description: result.packageInfo.description,
      slug: result.packageInfo.slug, spritesheetPath: result.packageInfo.spritesheetPath, spriteVersionNumber: result.packageInfo.spriteVersionNumber,
    },
    theme: result.packageInfo && adapter.buildThemeJson(result.packageInfo, "codex-pet-x"),
  });
}
fs.rmSync(root, { recursive: true, force: true });

const target = path.resolve(__dirname, "../crates/extras/tests/cases/codex-pet.json");
fs.writeFileSync(target, JSON.stringify({ links, hosts, slugs, verdicts, rows: adapter.ATLAS_ROWS }, null, 1) + "\n");
console.log(`${links.length} links, ${hosts.length} hosts, ${verdicts.length} packages`);
