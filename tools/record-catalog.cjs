// Records the original's official theme catalog rules: the snapshot and broken copies of it,
// versions, theme states, redirect hosts, archive entry paths and markers, for
// crates/extras/tests/catalog.rs. It also copies the snapshot (data only: names, links and
// hashes, no art) to crates/extras/src/catalog_snapshot.json.
// Usage: node tools/record-catalog.cjs ../clawd-on-desk
"use strict";
const fs = require("fs");
const path = require("path");

const upstream = path.resolve(process.argv[2] || "../clawd-on-desk");
const catalog = require(path.join(upstream, "src/official-theme-catalog.js"));
const installer = require(path.join(upstream, "src/official-theme-installer.js"));

const snapshotText = fs.readFileSync(path.join(upstream, "src/official-theme-catalog-snapshot.json"), "utf8");
const snapshot = JSON.parse(snapshotText);
const clone = () => JSON.parse(snapshotText);

const mutations = {
  snapshot: (d) => d,
  "not an object": () => [1],
  "schema 2": (d) => { d.schemaVersion = 2; return d; },
  "catalog version 0": (d) => { d.catalogVersion = 0; return d; },
  "themes not array": (d) => { d.themes = {}; return d; },
  "bad id": (d) => { d.themes[0].id = "Hash Sage"; return d; },
  "bad version": (d) => { d.themes[0].version = "1.0"; return d; },
  "archive host": (d) => { d.themes[0].archive.url = d.themes[0].archive.url.replace("github.com", "evil.example"); return d; },
  "archive query": (d) => { d.themes[0].archive.url += "?x=1"; return d; },
  "archive path": (d) => { d.themes[0].archive.url = d.themes[0].archive.url.replace("1.0.0.clawd", "9.9.9.clawd"); return d; },
  "archive http": (d) => { d.themes[0].archive.url = d.themes[0].archive.url.replace("https:", "http:"); return d; },
  "archive port": (d) => { d.themes[0].archive.url = d.themes[0].archive.url.replace("github.com", "github.com:8443"); return d; },
  "archive fragment": (d) => { d.themes[0].archive.url += "#x"; return d; },
  "archive credentials": (d) => { d.themes[0].archive.url = d.themes[0].archive.url.replace("https://", "https://a:b@"); return d; },
  "archive too big": (d) => { d.themes[0].archive.bytes = 256 * 1024 * 1024 + 1; return d; },
  "archive zero": (d) => { d.themes[0].archive.bytes = 0; return d; },
  "unpacked float": (d) => { d.themes[0].archive.unpackedBytes = 1.5; return d; },
  "sha upper": (d) => { d.themes[0].archive.sha256 = d.themes[0].archive.sha256.toUpperCase(); return d; },
  "no archive": (d) => { delete d.themes[0].archive; return d; },
  "preview host": (d) => { d.themes[0].preview.url = d.themes[0].preview.url.replace("github.com", "example.com"); return d; },
  "preview too big": (d) => { d.themes[0].preview.bytes = 1024 * 1024 + 1; return d; },
  "showcase host": (d) => { d.themes[0].showcase.url = "https://other-art.pages.dev/progress/"; return d; },
  "showcase path": (d) => { d.themes[0].showcase.url = d.themes[0].showcase.url.replace("/progress/", "/"); return d; },
  "license notice url": (d) => { d.themes[0].license.noticeUrl = d.themes[0].license.noticeUrl.replace(/blob\/[0-9a-f]+/, "blob/main"); return d; },
  "license empty notice": (d) => { d.themes[0].license.notice = {}; return d; },
  "license no spdx": (d) => { d.themes[0].license.spdx = ""; return d; },
  "no license": (d) => { delete d.themes[0].license; return d; },
  "min app": (d) => { d.themes[0].minAppVersion = "v1"; return d; },
  "name string": (d) => { d.themes[0].name = "Hash"; return d; },
  "category": (d) => { d.themes[0].category = "other"; return d; },
  "community without author": (d) => { d.themes[0].category = "community"; return d; },
  "community": (d) => { d.themes[0].category = "community"; d.themes[0].author = "Someone"; return d; },
  "author spaces": (d) => { d.themes[0].author = " A"; return d; },
  "duplicate": (d) => { d.themes.push(JSON.parse(JSON.stringify(d.themes[0]))); return d; },
  "no preview no showcase": (d) => { delete d.themes[0].preview; delete d.themes[0].showcase; d.themes[0].name = { en: "", zh: "X" }; delete d.themes[0].description; return d; },
  "entry not object": (d) => { d.themes.push("x"); return d; },
};
const documents = Object.entries(mutations).map(([name, mutate]) => ({
  name,
  input: mutate(clone()),
  output: catalog.validateCatalogDocument(mutate(clone())),
}));
documents.push({ name: "broken json", text: "{", output: catalog.parseCatalogText("{") });

const versions = [["1.0.0", "1.0.0"], ["1.2.3", "1.10.0"], ["2.0.0", "1.99.99"], ["1.0", "1.0.0"], ["01.0.0", "1.0.0"], ["1.0.0-beta", "1.0.0"]]
  .map(([a, b]) => ({ a, b, output: catalog.compareSemver(a, b) }));

const entry = catalog.validateCatalogDocument(snapshot).catalog.themes[0];
const states = [
  { entry: null, installed: null, appVersion: "1.0.0" },
  { entry: null, installed: { version: "1.0.0" }, appVersion: "1.0.0" },
  { entry, installed: null, appVersion: "0.9.0" },
  { entry, installed: null, appVersion: "garbage" },
  { entry, installed: null, appVersion: "1.0.0" },
  { entry, installed: { version: "1.0.0", repairRequired: true }, appVersion: "2.0.0" },
  { entry, installed: { version: "0.9.0" }, appVersion: "2.0.0" },
  { entry, installed: { version: entry.version }, appVersion: "2.0.0" },
  { entry, installed: { version: "9.0.0" }, appVersion: "2.0.0" },
].map((input) => ({ input: { ...input, entry: input.entry && input.entry.id }, output: catalog.deriveOfficialThemeState(input) }));

const redirects = [
  "https://release-assets.githubusercontent.com/a/b?sig=1",
  "https://objects.githubusercontent.com/x",
  "https://github-releases.githubusercontent.com/x",
  "https://evil.example/x",
  "http://objects.githubusercontent.com/x",
  "https://objects.githubusercontent.com:444/x",
  "https://objects.githubusercontent.com/x#f",
  "not a url",
].map((url) => ({ url, output: catalog.validateRedirectUrl(url) }))
  .map(({ url, output }) => ({ url, ok: output.ok, errors: output.errors }));

const entries = ["hash-sage/", "hash-sage/theme.json", "hash-sage/assets/a.svg", "other/theme.json", "hash-sage/../x",
  "/hash-sage/x", "C:/x", "hash-sage\\x", "hash-sage//x", "hash-sage/./x", "", "hash-sage"]
  .map((name) => ({ name, output: installer.resolveArchiveEntryPath(name, "hash-sage") }));

const good = installer.buildMarker({
  id: "hash-sage", version: "1.0.0", archiveSha256: "a".repeat(64),
  sourceRepository: installer.OFFICIAL_SOURCE_REPOSITORY, installedAt: "2026-01-02T03:04:05.000Z",
});
const markers = [
  good,
  { ...good, managedBy: "x" },
  { ...good, sourceRepository: "someone/else" },
  { ...good, installedAt: "never" },
  { ...good, archiveSha256: "A".repeat(64) },
  { ...good, category: "community" },
  { ...good, category: "community", author: "Ann", extra: 1 },
  { ...good, id: "../x" },
].map((input) => ({ input, output: installer.normalizeMarker(input) }));

const out = path.resolve(__dirname, "../crates/extras/tests/cases/catalog.json");
fs.writeFileSync(out, JSON.stringify({ documents, versions, states, redirects, entries, markers }, null, 1) + "\n");
fs.writeFileSync(path.resolve(__dirname, "../crates/extras/src/catalog_snapshot.json"), snapshotText);
console.log(`${documents.length} documents, ${states.length} states, ${entries.length} entries, ${markers.length} markers`);
