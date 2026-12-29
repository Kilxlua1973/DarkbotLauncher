// Update-Schlüssel im Release-Workflow (getestet in update-key.test.mjs). Der öffentliche steht in DBL_UPDATER_PUBKEY.
//   node scripts/update-key.mjs config <datei>  schreibt die Zusatz-Konfiguration für signierte Update-Pakete
//   node scripts/update-key.mjs check <datei>   <datei>.sig (mit dem geheimen Schlüssel erstellt) muss dazu passen
import { createHash, createPublicKey, verify } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

// Tauri wraps the minisign text files in Base64; the second line holds the binary data.
const payload = (text) => Buffer.from(Buffer.from(text.trim(), 'base64').toString('utf8').split('\n')[1] ?? '', 'base64');
// Fixed DER header in front of a raw Ed25519 public key.
const SPKI = Buffer.from('302a300506032b6570032100', 'hex');

/** minisign public key: "Ed", 8 bytes key number, 32 bytes key. */
export function publicKey(text) {
  const raw = payload(text);
  // Node skips line breaks and spaces inside Base64, Tauri does not: the builds would fail at their very end.
  if (!/^[A-Za-z0-9+/]+={0,2}$/.test(text.trim()) || raw.length !== 42 || raw.toString('latin1', 0, 2) !== 'Ed') {
    throw new Error('DBL_UPDATER_PUBKEY ist kein öffentlicher Update-Schlüssel. Dort gehört der komplette Inhalt von darkbot-update.key.pub hinein, in einer Zeile ohne Umbruch.');
  }
  return createPublicKey({ key: Buffer.concat([SPKI, raw.subarray(10)]), format: 'der', type: 'spki' });
}

/** minisign signature: "ED" (over the BLAKE2b-512 hash), 8 bytes key number, 64 bytes signature. */
export function matches(pubkey, data, signature) {
  const key = publicKey(pubkey);
  const raw = payload(signature);
  if (raw.length !== 74 || raw.toString('latin1', 0, 2) !== 'ED') return false;
  return verify(null, createHash('blake2b512').update(data).digest(), key, raw.subarray(10));
}

/** Version that Tauri signed into the comment line; null if it is missing or not signed with this key. */
export function signedVersion(pubkey, signature) {
  const key = publicKey(pubkey);
  const [, line = '', comment = '', global = ''] = Buffer.from(signature.trim(), 'base64').toString('utf8').split('\n');
  const text = comment.replace(/^trusted comment: /, '');
  const signed = Buffer.concat([Buffer.from(line, 'base64').subarray(10), Buffer.from(text)]);
  if (text === comment || !verify(null, signed, key, Buffer.from(global, 'base64'))) return null;
  return text.split('\t').find((f) => f.startsWith('version:'))?.slice('version:'.length) ?? null;
}

/** `tauri build` refuses to sign without the public key, and the one in tauri.conf.json is empty. */
export function releaseConfig(pubkey) {
  publicKey(pubkey);
  return { bundle: { createUpdaterArtifacts: true }, plugins: { updater: { pubkey: pubkey.trim() } } };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [, , command, file] = process.argv;
  const pubkey = process.env.DBL_UPDATER_PUBKEY ?? '';
  try {
    if (command === 'config' && file) {
      writeFileSync(file, JSON.stringify(releaseConfig(pubkey)));
    } else if (command === 'check' && file) {
      if (!matches(pubkey, readFileSync(file), readFileSync(`${file}.sig`, 'utf8'))) {
        throw new Error('Geheimer und öffentlicher Update-Schlüssel gehören nicht zusammen. Beide müssen aus demselben Durchlauf von „signer generate“ stammen.');
      }
      console.log('Update-Schlüssel passen zusammen.');
    } else {
      throw new Error('Aufruf: node scripts/update-key.mjs config|check <datei>');
    }
  } catch (e) {
    console.error(`::error::${e.message}`);
    process.exit(1);
  }
}
