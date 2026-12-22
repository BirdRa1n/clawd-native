// Makes the key that signs updates. Only for the first release, or a new key:
//
//   node tools/update-key.cjs <private key file> [public key file]
//
// The private key is only written to its file, never shown, and no file is replaced.
'use strict';
const { generateKeyPairSync } = require('node:crypto');
const fs = require('node:fs');

const [secretFile, publicFile = 'crates/updates/src/public_key.txt'] = process.argv.slice(2);
if (!secretFile) {
  console.error('usage: node tools/update-key.cjs <private key file> [public key file]');
  process.exit(2);
}
for (const file of [secretFile, publicFile]) {
  if (fs.existsSync(file)) {
    console.error(`${file} is already there: nothing was made`);
    process.exit(1);
  }
}
const { privateKey, publicKey } = generateKeyPairSync('ed25519');
fs.writeFileSync(secretFile, privateKey.export({ type: 'pkcs8', format: 'pem' }), {
  flag: 'wx',
  mode: 0o600,
});
// The 32 bytes of the key itself, without the wrapping.
const raw = Buffer.from(publicKey.export({ format: 'jwk' }).x, 'base64url');
fs.writeFileSync(publicFile, `${raw.toString('hex')}\n`, { flag: 'wx' });
console.log(`private key: ${secretFile}\npublic key:  ${publicFile}`);
