// Writes `update.json`, which tells the installed apps about a release, and the text of the
// release's page.
//
//   node tools/sign-release.cjs <version> <folder with the packages> [folder with the notes]
//
// The private key comes in UPDATE_SIGNING_KEY. It must be the pair of the public key in the app
// (UPDATE_PUBLIC_KEY_FILE is for tests).
'use strict';
const { createHash, createPrivateKey, createPublicKey, sign } = require('node:crypto');
const fs = require('node:fs');
const path = require('node:path');

// `macos-universal` is only what versions up to 0.1.1 ask for; the next update is of their own kind.
const PLATFORMS = {
  'windows-x64': 'zip',
  'macos-apple-silicon': 'zip',
  'macos-intel': 'zip',
  'macos-universal': 'zip',
};
// The notice that shows the notes does not scroll.
const MAX_LETTERS = 900;
const MAX_LINES = 14;

function fail(why) {
  console.error(why);
  process.exit(1);
}

const root = path.join(__dirname, '..');
const [version, folder, notesFolder = path.join(root, 'releases')] = process.argv.slice(2);
if (!/^\d+\.\d+\.\d+$/.test(version || '') || !folder) {
  fail('usage: node tools/sign-release.cjs <1.2.3> <folder with the packages> [notes folder]');
}
if (!process.env.UPDATE_SIGNING_KEY) fail('UPDATE_SIGNING_KEY is empty');

function notes(lang) {
  const file = path.join(notesFolder, `${version}.${lang}.md`);
  if (!fs.existsSync(file)) fail(`no notes: ${file}`);
  const text = fs.readFileSync(file, 'utf8').replace(/\r\n/g, '\n').trim();
  if (!text) fail(`${file} is empty`);
  if (text.length > MAX_LETTERS || text.split('\n').length > MAX_LINES) {
    fail(`${file} is longer than ${MAX_LETTERS} letters or ${MAX_LINES} lines`);
  }
  // It is shown as it is, not as Markdown.
  if (/^#|\*\*|`|\]\(/m.test(text)) fail(`${file}: only plain text and "- " lists`);
  return text;
}

const packages = {};
for (const [platform, end] of Object.entries(PLATFORMS)) {
  const name = `Clawd-Native-${version}-${platform}.${end}`;
  const file = path.join(folder, name);
  if (!fs.existsSync(file)) fail(`no package: ${file}`);
  const bytes = fs.readFileSync(file);
  packages[platform] = {
    name,
    bytes: bytes.length,
    sha256: createHash('sha256').update(bytes).digest('hex'),
  };
}
const said = { en: notes('en'), 'pt-BR': notes('pt-BR') };
const manifest = JSON.stringify({ app: 'clawd-native', schema: 1, version, notes: said, packages });

const key = createPrivateKey(process.env.UPDATE_SIGNING_KEY);
const raw = createPublicKey(key).export({ format: 'jwk' }).x;
const publicFile =
  process.env.UPDATE_PUBLIC_KEY_FILE || path.join(root, 'crates/updates/src/public_key.txt');
const expected = fs.readFileSync(publicFile, 'utf8').trim();
if (Buffer.from(raw || '', 'base64url').toString('hex') !== expected) {
  fail('this is not the key the app trusts: installed apps would refuse the release');
}
const signature = sign(null, Buffer.from(manifest), key).toString('hex');
fs.writeFileSync(path.join(folder, 'update.json'), JSON.stringify({ manifest, signature }));

// Only for the page: the app shows the notes without it.
const file = (end) => `\`Clawd-Native-${version}-${end}\``;
const files = (title, silicon, intel, rest) => `### ${title}

- ${silicon}: ${file('macos-apple-silicon.dmg')}
- ${intel}: ${file('macos-intel.dmg')}
- Windows 11 (x64): ${file('windows-x64-setup.exe')}

${rest}`;
const english = files('Which file?', 'Mac with an M1 chip or later', 'Mac with an Intel processor',
  'The .zip files are for the updates of the app.');
const portuguese = files('Qual arquivo?', 'Mac com chip M1 ou mais novo', 'Mac com processador Intel',
  'Os arquivos .zip são para as atualizações do app.');
fs.writeFileSync(
  path.join(folder, 'notes.md'),
  `${said.en}\n\n${english}\n\n---\n\n${said['pt-BR']}\n\n${portuguese}\n`,
);
console.log(`signed ${version}`);
