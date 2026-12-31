// Tests für die Branding-Werkzeuge. Aufruf: node --test branding/scripts/
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { inflateSync } from 'node:zlib';
import { canvas, drawGrid, encodeBmp, encodeIcns, encodeIco, encodePng, pathToPolygons, rasterize } from './pixel.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const svg = readFileSync(join(root, 'logo.svg'), 'utf8');
const grid = rasterize(svg);
const at = (x, y) => grid.px[y * 16 + x].map((v, i) => (i < 3 ? Math.round(v) : v));

test('logo.svg ist exakt das vorgegebene Logo', () => {
  // Inhalt laut Auftrag; jede Abweichung (auch Leerzeichen in Pfaden) fällt hier auf.
  assert.match(svg, /^<svg viewBox="0 0 16 16" shape-rendering="crispEdges" xmlns="http:\/\/www\.w3\.org\/2000\/svg">/);
  for (const d of [
    'M2 4h12v8H2z M3 12h10v1H3z',
    'M3 3h10v1H3z',
    'M1 6h1v3H1z M14 6h1v3h-1z M5 13h6v1H5z M7 2h2v1H7z',
    'M4 5h8v6H4z',
    'M7 1h2v1H7z M5 6h1v2H5z M6 7h1v1H6z M10 6h1v2h-1z M9 7h1v1H9z',
    'M6 9h4v1H6z',
  ]) assert.ok(svg.includes(`d="${d}"`), d);
});

test('Pfade werden zu Rechtecken (auch mit negativen relativen Schritten)', () => {
  assert.deepEqual(pathToPolygons('M14 6h1v3h-1z'), [[[14, 6], [15, 6], [15, 9], [14, 9]]]);
});

test('Raster stimmt Feld für Feld', () => {
  assert.deepEqual(at(0, 0), [0, 0, 0, 0]); // Ecke leer
  assert.deepEqual(at(7, 1), [0xff, 0x2d, 0x46, 1]); // Antenne
  assert.deepEqual(at(7, 2), [0x56, 0x08, 0x16, 1]); // Antennenfuß
  assert.deepEqual(at(3, 3), [0xe0, 0x3a, 0x53, 1]); // Stirn hell
  assert.deepEqual(at(2, 4), [0xa5, 0x12, 0x2a, 1]); // Kopf
  assert.deepEqual(at(4, 5), [0x0b, 0x03, 0x05, 1]); // Gesicht
  assert.deepEqual(at(5, 6), [0xff, 0x2d, 0x46, 1]); // linkes Auge
  assert.deepEqual(at(10, 7), [0xff, 0x2d, 0x46, 1]); // rechtes Auge
  assert.deepEqual(at(1, 7), [0x56, 0x08, 0x16, 1]); // Ohr
  // Mund: Akzent mit 50 % Deckkraft über der Gesichtsfläche
  assert.deepEqual(at(6, 9), [Math.round((0xff + 0x0b) / 2), Math.round((0x2d + 0x03) / 2), Math.round((0x46 + 0x05) / 2), 1]);
  assert.deepEqual(at(0, 15), [0, 0, 0, 0]);
});

test('PNG ist dekodierbar und pixelgenau vergrößert', () => {
  const cv = canvas(64, 64);
  drawGrid(cv, grid, 0, 0, 4);
  const png = encodePng(cv);
  assert.deepEqual([...png.subarray(0, 8)], [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  const idatLen = png.readUInt32BE(33);
  const raw = inflateSync(png.subarray(41, 41 + idatLen));
  const pixel = (x, y) => [...raw.subarray(y * (64 * 4 + 1) + 1 + x * 4, y * (64 * 4 + 1) + 1 + x * 4 + 4)];
  // Feld (7,1) → Pixel 28..31 / 4..7, alle gleich (keine Weichzeichnung)
  for (const [x, y] of [[28, 4], [31, 7], [29, 6]]) assert.deepEqual(pixel(x, y), [0xff, 0x2d, 0x46, 255]);
  assert.deepEqual(pixel(27, 4)[3], 0); // daneben transparent
});

test('BMP hat korrekten Kopf und Zeilenauffüllung', () => {
  const bmp = encodeBmp(canvas(3, 2, '#7C3AED'));
  assert.equal(bmp.toString('ascii', 0, 2), 'BM');
  assert.equal(bmp.readInt32LE(18), 3);
  assert.equal(bmp.readUInt16LE(28), 24);
  assert.equal(bmp.length, 54 + 12 * 2); // 3 px × 3 Byte = 9 → auf 12 aufgefüllt
  assert.deepEqual([...bmp.subarray(54, 57)], [0xed, 0x3a, 0x7c]); // BGR
});

test('ICO und ICNS haben gültige Köpfe und Verweise', () => {
  const a = encodePng(canvas(16, 16, '#130F20'));
  const b = encodePng(canvas(256, 256, '#130F20'));
  const ico = encodeIco([{ size: 16, png: a }, { size: 256, png: b }]);
  assert.equal(ico.readUInt16LE(2), 1);
  assert.equal(ico.readUInt16LE(4), 2);
  assert.equal(ico[6], 16);
  assert.equal(ico[6 + 16], 0); // 256 wird als 0 geschrieben
  const off2 = ico.readUInt32LE(6 + 16 + 12);
  assert.deepEqual([...ico.subarray(off2, off2 + 4)], [0x89, 0x50, 0x4e, 0x47]);
  assert.equal(ico.length, off2 + b.length);

  const icns = encodeIcns([{ type: 'ic07', png: a }]);
  assert.equal(icns.toString('ascii', 0, 4), 'icns');
  assert.equal(icns.readUInt32BE(4), icns.length);
  assert.equal(icns.toString('ascii', 8, 12), 'ic07');
  assert.equal(icns.readUInt32BE(12), a.length + 8);
});

test('App-Icon 32 px ist pixelgenau (keine Mischfarben)', () => {
  const p = join(root, '..', 'apps', 'launcher', 'src-tauri', 'icons', '32x32.png');
  const png = readFileSync(p);
  const raw = inflateSync(png.subarray(41, 41 + png.readUInt32BE(33)));
  const allowed = new Set(['000000', 'a5122a', 'e03a53', '560816', '0b0305', 'ff2d46', '851826']);
  for (let y = 0; y < 32; y++) {
    for (let x = 0; x < 32; x++) {
      const o = y * (32 * 4 + 1) + 1 + x * 4;
      const c = [...raw.subarray(o, o + 3)].map((v) => v.toString(16).padStart(2, '0')).join('');
      assert.ok(allowed.has(c), `Pixel ${x},${y} hat Mischfarbe #${c}`);
    }
  }
});
