import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { inflateSync } from 'node:zlib';
import { test } from 'node:test';
import { drawSkin, SKINS } from './skin.mjs';

for (const [name, colors] of Object.entries(SKINS)) test(`der mitgelieferte Skin „${name}“ ist der gezeichnete und hat keine Löcher in der Figur`, () => {
  const png = drawSkin(colors);
  assert.deepEqual(readFileSync(new URL(`../../apps/launcher/src/assets/skins/${name}.png`, import.meta.url)), png);
  assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20)], [64, 64]);
  const at = png.indexOf('IDAT');
  const rows = inflateSync(png.subarray(at + 4, at + 4 + png.readUInt32BE(at - 4)));
  const alpha = (x, y) => rows[y * (64 * 4 + 1) + 1 + x * 4 + 3];
  // Vorder- und Rückseiten aller sechs Teile: Kopf, Körper, Arme, Beine.
  for (const [x, y, w, h] of [[0, 8, 32, 8], [16, 20, 24, 12], [40, 20, 16, 12], [32, 52, 16, 12], [0, 20, 16, 12], [16, 52, 16, 12]]) {
    for (let dy = 0; dy < h; dy++) for (let dx = 0; dx < w; dx++) assert.equal(alpha(x + dx, y + dy), 255, `${x + dx},${y + dy}`);
  }
});
