import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { inflateSync } from 'node:zlib';
import { test } from 'node:test';
import { CAPES, drawCape } from './cape.mjs';

for (const [name, design] of Object.entries(CAPES)) test(`das mitgelieferte Cape „${name}“ ist das gezeichnete, ohne Löcher und mit Flügeln`, () => {
  const png = drawCape(design);
  assert.deepEqual(readFileSync(new URL(`../../apps/launcher/src/assets/capes/${name}.png`, import.meta.url)), png);
  assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20)], [128, 64]);
  const at = png.indexOf('IDAT');
  const rows = inflateSync(png.subarray(at + 4, at + 4 + png.readUInt32BE(at - 4)));
  const alpha = (x, y) => rows[y * (128 * 4 + 1) + 1 + x * 4 + 3];
  // Minecraft malt das Cape undurchsichtig: Jeder Punkt braucht eine Farbe.
  for (let y = 0; y < 34; y++) for (let x = 0; x < 44; x++) if (y > 1 || (x > 1 && x < 42)) assert.equal(alpha(x, y), 255, `${x},${y}`);
  // Daran erkennt das Spiel, dass es auch Flügel gibt.
  assert.equal(alpha(80, 20), 255);
  // Was Minecraft nicht benutzt, bleibt leer.
  for (const [x, y] of [[100, 10], [10, 50], [90, 42], [120, 60]]) assert.equal(alpha(x, y), 0, `${x},${y}`);
});
