// Test helper: a fresh key pair in the format of `tauri signer generate`, so no key is ever stored in the repo.
import { createHash, generateKeyPairSync, randomBytes, sign as ed25519 } from 'node:crypto';

const b64 = (x) => Buffer.from(x).toString('base64');
export const file = (comment, raw, rest = '') => b64(`untrusted comment: ${comment}\n${b64(raw)}\n${rest}`);

export function pair() {
  const { publicKey, privateKey } = generateKeyPairSync('ed25519');
  const id = randomBytes(8);
  const raw = publicKey.export({ format: 'der', type: 'spki' }).subarray(-32);
  return {
    pubkey: file('minisign public key', Buffer.concat([Buffer.from('Ed'), id, raw])),
    sign: (data, comment = 'timestamp:1\tfile:x\tversion:0.2.0') => {
      const signature = ed25519(null, createHash('blake2b512').update(data).digest(), privateKey);
      const global = ed25519(null, Buffer.concat([signature, Buffer.from(comment)]), privateKey);
      return file('signature', Buffer.concat([Buffer.from('ED'), id, signature]), `trusted comment: ${comment}\n${b64(global)}\n`);
    },
  };
}
