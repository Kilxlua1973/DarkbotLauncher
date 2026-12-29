import assert from 'node:assert/strict';
import { randomBytes } from 'node:crypto';
import { test } from 'node:test';
import { file, pair } from './test-keys.mjs';
import { matches, publicKey, releaseConfig, signedVersion } from './update-key.mjs';

test('matching keys pass, any other key or changed data fails', () => {
  const [a, b] = [pair(), pair()];
  assert.equal(matches(a.pubkey, 'x', a.sign('x')), true);
  assert.equal(matches(`${a.pubkey}\n`, 'x', a.sign('x')), true, 'line break from copying');
  assert.equal(matches(b.pubkey, 'x', a.sign('x')), false);
  assert.equal(matches(a.pubkey, 'y', a.sign('x')), false);
  assert.equal(matches(a.pubkey, 'x', ''), false);
});

test('signed version: only from a comment signed with this key', () => {
  const [a, b] = [pair(), pair()];
  assert.equal(signedVersion(a.pubkey, a.sign('x')), '0.2.0');
  assert.equal(signedVersion(b.pubkey, a.sign('x')), null, 'other key');
  assert.equal(signedVersion(a.pubkey, a.sign('x', 'timestamp:1\tfile:x')), null, 'no version');
  const forged = Buffer.from(Buffer.from(a.sign('x'), 'base64').toString().replace('version:0.2.0', 'version:9.0.0')).toString('base64');
  assert.equal(signedVersion(a.pubkey, forged), null, 'comment changed afterwards');
  assert.equal(signedVersion(a.pubkey, ''), null);
});

test('anything but a public key is rejected with a hint', () => {
  const secret = file('rsign encrypted secret key', randomBytes(158));
  const { pubkey } = pair();
  const broken = ['\n', ' '].map((c) => `${pubkey.slice(0, 60)}${c}${pubkey.slice(60)}`);
  for (const wrong of ['', 'abc', secret, pair().sign('x'), ...broken]) assert.throws(() => publicKey(wrong), /darkbot-update\.key\.pub/);
});

test('release config carries the public key, otherwise tauri build cannot sign', () => {
  const { pubkey } = pair();
  assert.deepEqual(releaseConfig(` ${pubkey}\n`), { bundle: { createUpdaterArtifacts: true }, plugins: { updater: { pubkey } } });
  assert.throws(() => releaseConfig(''));
});
