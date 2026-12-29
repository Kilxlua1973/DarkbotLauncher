// Erzeugt alle Branding-Grafiken aus branding/logo.svg (dem vorgegebenen Logo).
// Aufruf: node branding/scripts/render.mjs   (danach: pnpm --filter launcher icons)
//
// Ausgabe in branding/out/:
//   icon-1024.png            Quelle für `tauri icon` (Hintergrund #130F20)
//   logo-<n>.png             Logo ohne Hintergrund, 16…512 px (nur Vielfache von 16 → scharf)
//   favicon-32.png           Favicon (die Oberfläche nutzt zusätzlich logo.svg)
//   tray/tray-color[@2x].png Tray für dunkle Taskleisten (farbig)
//   tray/tray-mono[@2x].png  Tray für helle Taskleisten / macOS-Vorlage (einfarbig)
//   installer/*.bmp          NSIS-/WiX-Installerbilder
// und die App-Icons direkt nach apps/launcher/src-tauri/icons/ (PNG, .ico, .icns).
// Bewusst NICHT über `tauri icon`: das verkleinert mit Weichzeichnen, kleine Icons würden matschig.

import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { canvas, drawGrid, drawText, encodeBmp, encodeIcns, encodeIco, encodePng, fillRect, rasterize, textWidth } from './pixel.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..');
const out = join(root, 'out');
const BG = '#130F20';
const VIOLETT = '#7C3AED';
const LICHT = '#A78BFA';
const AKZENT = '#22D3EE';
const FACE = [11, 10, 18]; // #0B0A12, Gesichtsfläche

const grid = rasterize(readFileSync(join(root, 'logo.svg'), 'utf8'));

function write(rel, buf) {
  const p = join(out, rel);
  mkdirSync(dirname(p), { recursive: true });
  writeFileSync(p, buf);
  return rel;
}

/** Logo zentriert mit Kantenlänge `cell` je Rasterfeld. */
function logoCanvas(size, cell, bg = null, map) {
  const cv = canvas(size, size, bg);
  const off = Math.floor((size - 16 * cell) / 2);
  drawGrid(cv, grid, off, off, cell, map);
  return cv;
}

const files = [];

// App-Icon: Logo auf 14/16 der Fläche, damit es auf allen Systemen etwas Rand hat.
files.push(write('icon-1024.png', encodePng(logoCanvas(1024, 56, BG))));

for (const n of [16, 32, 64, 128, 256, 512]) files.push(write(`logo-${n}.png`, encodePng(logoCanvas(n, n / 16))));
files.push(write('favicon-32.png', encodePng(logoCanvas(32, 2))));

// Einfarbige Vorlage: alles außer der Gesichtsfläche wird zur Silhouette, Gesicht bleibt frei,
// Augen/Antenne/Mund bleiben sichtbar. macOS färbt solche Vorlagen selbst passend ein.
const isFace = (c) => c[3] === 1 && Math.round(c[0]) === FACE[0] && Math.round(c[1]) === FACE[1] && Math.round(c[2]) === FACE[2];
const mono = (c) => (c[3] === 0 || isFace(c) ? null : [19, 15, 32, 1]);
for (const [suffix, cell] of [['', 2], ['@2x', 4]]) {
  files.push(write(`tray/tray-color${suffix}.png`, encodePng(logoCanvas(16 * cell, cell))));
  files.push(write(`tray/tray-mono${suffix}.png`, encodePng(logoCanvas(16 * cell, cell, null, mono))));
}

// Installer-Bilder. NSIS: Kopfbild 150×57, Seitenbild 164×314. WiX: Banner 493×58, Dialog 493×312.
// Bei WiX schreibt der Installer schwarzen Text auf den rechten Teil, darum dort hell.
{
  const cv = canvas(150, 57, BG);
  drawGrid(cv, grid, 8, 4, 3, undefined);
  drawText(cv, 'DARKBOT', 62, 14, 2, LICHT);
  drawText(cv, 'LAUNCHER', 62, 32, 1, AKZENT);
  files.push(write('installer/nsis-header.bmp', encodeBmp(cv)));
}
{
  const cv = canvas(164, 314, BG);
  // dezentes Pixelraster als Hintergrund
  for (let y = 0; y < 314; y += 8) for (let x = (y / 8) % 2 ? 4 : 0; x < 164; x += 8) fillRect(cv, x, y, 1, 1, VIOLETT, 0.25);
  drawGrid(cv, grid, 18, 40, 8);
  drawText(cv, 'DARKBOT', Math.floor((164 - textWidth('DARKBOT', 3)) / 2), 196, 3, LICHT);
  drawText(cv, 'LAUNCHER', Math.floor((164 - textWidth('LAUNCHER', 2)) / 2), 228, 2, AKZENT);
  files.push(write('installer/nsis-sidebar.bmp', encodeBmp(cv)));
}
{
  const cv = canvas(493, 58, '#F6F4FB');
  fillRect(cv, 493 - 70, 0, 70, 58, BG);
  drawGrid(cv, grid, 493 - 59, 5, 3);
  files.push(write('installer/wix-banner.bmp', encodeBmp(cv, '#F6F4FB')));
}
{
  const cv = canvas(493, 312, '#F6F4FB');
  fillRect(cv, 0, 0, 164, 312, BG);
  drawGrid(cv, grid, 18, 40, 8);
  drawText(cv, 'DARKBOT', Math.floor((164 - textWidth('DARKBOT', 3)) / 2), 196, 3, LICHT);
  drawText(cv, 'LAUNCHER', Math.floor((164 - textWidth('LAUNCHER', 2)) / 2), 228, 2, AKZENT);
  files.push(write('installer/wix-dialog.bmp', encodeBmp(cv)));
}

// App-Icons: bis 64 px randlos (jedes Rasterfeld ganze Pixel), darüber mit etwas Rand.
const iconDir = join(root, '..', 'apps', 'launcher', 'src-tauri', 'icons');
function appIcon(size) {
  const cell = size <= 64 ? size / 16 : Math.floor((size * 14) / 16 / 16);
  return encodePng(logoCanvas(size, cell, BG));
}
function writeIcon(name, buf) {
  mkdirSync(iconDir, { recursive: true });
  writeFileSync(join(iconDir, name), buf);
  files.push(`src-tauri/icons/${name}`);
}
const png = Object.fromEntries([16, 32, 48, 64, 128, 256, 512, 1024].map((n) => [n, appIcon(n)]));
writeIcon('32x32.png', png[32]);
writeIcon('64x64.png', png[64]);
writeIcon('128x128.png', png[128]);
writeIcon('128x128@2x.png', png[256]);
writeIcon('icon.png', png[512]);
writeIcon('icon.ico', encodeIco([16, 32, 48, 64, 128, 256].map((size) => ({ size, png: png[size] }))));
writeIcon(
  'icon.icns',
  encodeIcns([
    { type: 'icp4', png: png[16] },
    { type: 'icp5', png: png[32] },
    { type: 'icp6', png: png[64] },
    { type: 'ic07', png: png[128] },
    { type: 'ic08', png: png[256] },
    { type: 'ic09', png: png[512] },
    { type: 'ic10', png: png[1024] },
  ]),
);

console.log(`Branding erzeugt (${files.length} Dateien) in branding/out/`);
