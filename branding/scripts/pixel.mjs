// Kleine, abhängigkeitsfreie Pixel-Grafik-Werkzeuge für das Branding.
//
// Das Logo besteht nur aus Rechtecken auf einem 16×16-Raster. Statt eine SVG-Bibliothek
// zu nutzen (die beim Skalieren weichzeichnen würde), lesen wir die Pfade selbst, setzen
// jedes Rasterfeld und vergrößern mit „nächster Nachbar“. So bleibt jedes Pixel scharf.

import { deflateSync } from 'node:zlib';

/** Farbe `#RRGGBB` → [r, g, b] */
export function hex(c) {
  const m = /^#([0-9a-f]{6})$/i.exec(c);
  if (!m) throw new Error(`Keine Farbe: ${c}`);
  const n = parseInt(m[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/**
 * Liest die <path>-Elemente aus dem Logo-SVG: [{ fill, opacity, d }].
 * Bewusst streng: nur die Attribute, die das Logo wirklich nutzt.
 */
export function parseSvgPaths(svg) {
  const out = [];
  for (const m of svg.matchAll(/<path\b([^>]*)\/>/g)) {
    const attrs = Object.fromEntries([...m[1].matchAll(/([a-z-]+)="([^"]*)"/g)].map((a) => [a[1], a[2]]));
    if (!attrs.fill || !attrs.d) throw new Error('Pfad ohne fill oder d');
    out.push({ fill: attrs.fill, opacity: attrs['fill-opacity'] ? Number(attrs['fill-opacity']) : 1, d: attrs.d });
  }
  return out;
}

/** Zerlegt einen Pfad (M, H, V, h, v, z) in Polygone (Listen von [x, y]). */
export function pathToPolygons(d) {
  const polys = [];
  let cur = null;
  let x = 0;
  let y = 0;
  const tokens = d.match(/[MHVhvZz]|-?\d+(?:\.\d+)?/g) ?? [];
  let cmd = null;
  for (let i = 0; i < tokens.length; i++) {
    const t = tokens[i];
    if (/[A-Za-z]/.test(t)) {
      cmd = t;
      if (cmd === 'z' || cmd === 'Z') {
        if (cur) polys.push(cur);
        cur = null;
      }
      continue;
    }
    const n = Number(t);
    switch (cmd) {
      case 'M':
        x = n;
        y = Number(tokens[++i]);
        cur = [[x, y]];
        cmd = 'M';
        break;
      case 'H': x = n; cur.push([x, y]); break;
      case 'V': y = n; cur.push([x, y]); break;
      case 'h': x += n; cur.push([x, y]); break;
      case 'v': y += n; cur.push([x, y]); break;
      default: throw new Error(`Nicht unterstützter Pfadbefehl: ${cmd}`);
    }
  }
  if (cur) polys.push(cur);
  return polys;
}

function inside(poly, px, py) {
  let hit = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, yi] = poly[i];
    const [xj, yj] = poly[j];
    if (yi > py !== yj > py && px < ((xj - xi) * (py - yi)) / (yj - yi) + xi) hit = !hit;
  }
  return hit;
}

/**
 * Rastert das SVG in ein RGBA-Raster (size×size, Float-Alpha 0..1).
 * Gibt { size, px: Array<[r,g,b,a]> } zurück. Farben werden wie im Browser übereinander gelegt.
 */
export function rasterize(svg, size = 16) {
  const px = Array.from({ length: size * size }, () => [0, 0, 0, 0]);
  for (const p of parseSvgPaths(svg)) {
    const [r, g, b] = hex(p.fill);
    const polys = pathToPolygons(p.d);
    for (let y = 0; y < size; y++) {
      for (let x = 0; x < size; x++) {
        if (!polys.some((poly) => inside(poly, x + 0.5, y + 0.5))) continue;
        const dst = px[y * size + x];
        const a = p.opacity;
        const outA = a + dst[3] * (1 - a);
        const mix = (s, dd) => (outA === 0 ? 0 : (s * a + dd * dst[3] * (1 - a)) / outA);
        px[y * size + x] = [mix(r, dst[0]), mix(g, dst[1]), mix(b, dst[2]), outA];
      }
    }
  }
  return { size, px };
}

/** Leere Leinwand w×h (RGBA, Bytes), optional mit Hintergrundfarbe. */
export function canvas(w, h, bg = null) {
  const data = new Uint8Array(w * h * 4);
  if (bg) {
    const [r, g, b] = hex(bg);
    for (let i = 0; i < w * h; i++) data.set([r, g, b, 255], i * 4);
  }
  return { w, h, data };
}

/** Malt ein gerastertes Logo mit Kantenlänge `cell` je Rasterfeld an (ox, oy). Nur ganze Pixel. */
export function drawGrid(cv, grid, ox, oy, cell, map = (c) => c) {
  for (let gy = 0; gy < grid.size; gy++) {
    for (let gx = 0; gx < grid.size; gx++) {
      const c = map(grid.px[gy * grid.size + gx], gx, gy);
      if (!c || c[3] === 0) continue;
      for (let y = 0; y < cell; y++) {
        for (let x = 0; x < cell; x++) blend(cv, ox + gx * cell + x, oy + gy * cell + y, c);
      }
    }
  }
}

function blend(cv, x, y, [r, g, b, a]) {
  if (x < 0 || y < 0 || x >= cv.w || y >= cv.h) return;
  const i = (y * cv.w + x) * 4;
  const da = cv.data[i + 3] / 255;
  const oa = a + da * (1 - a);
  const mix = (s, d) => (oa === 0 ? 0 : Math.round((s * a + d * da * (1 - a)) / oa));
  cv.data[i] = mix(r, cv.data[i]);
  cv.data[i + 1] = mix(g, cv.data[i + 1]);
  cv.data[i + 2] = mix(b, cv.data[i + 2]);
  cv.data[i + 3] = Math.round(oa * 255);
}

/** Füllt ein Rechteck. */
export function fillRect(cv, x0, y0, w, h, color, alpha = 1) {
  const [r, g, b] = hex(color);
  for (let y = y0; y < y0 + h; y++) for (let x = x0; x < x0 + w; x++) blend(cv, x, y, [r, g, b, alpha]);
}

// ── Eigene 5×7-Pixelschrift (nur die Buchstaben, die wir brauchen) ─────────────────────
const FONT = {
  A: ['01110', '10001', '10001', '11111', '10001', '10001', '10001'],
  B: ['11110', '10001', '10001', '11110', '10001', '10001', '11110'],
  C: ['01111', '10000', '10000', '10000', '10000', '10000', '01111'],
  D: ['11110', '10001', '10001', '10001', '10001', '10001', '11110'],
  E: ['11111', '10000', '10000', '11110', '10000', '10000', '11111'],
  H: ['10001', '10001', '10001', '11111', '10001', '10001', '10001'],
  K: ['10001', '10010', '10100', '11000', '10100', '10010', '10001'],
  L: ['10000', '10000', '10000', '10000', '10000', '10000', '11111'],
  N: ['10001', '11001', '10101', '10011', '10001', '10001', '10001'],
  O: ['01110', '10001', '10001', '10001', '10001', '10001', '01110'],
  R: ['11110', '10001', '10001', '11110', '10100', '10010', '10001'],
  T: ['11111', '00100', '00100', '00100', '00100', '00100', '00100'],
  U: ['10001', '10001', '10001', '10001', '10001', '10001', '01110'],
  ' ': ['00000', '00000', '00000', '00000', '00000', '00000', '00000'],
};

/** Breite eines Textes in Pixeln bei Pixelgröße `scale` (1 Spalte Abstand je Zeichen). */
export function textWidth(text, scale) {
  return text.length * 6 * scale - scale;
}

/** Schreibt Text in der eigenen Pixelschrift. */
export function drawText(cv, text, x0, y0, scale, color) {
  let x = x0;
  for (const ch of text) {
    const g = FONT[ch];
    if (!g) throw new Error(`Zeichen fehlt in der Pixelschrift: ${ch}`);
    g.forEach((row, gy) => {
      [...row].forEach((bit, gx) => {
        if (bit === '1') fillRect(cv, x + gx * scale, y0 + gy * scale, scale, scale, color);
      });
    });
    x += 6 * scale;
  }
}

// ── Dateiformate ─────────────────────────────────────────────────────────────────────
const CRC = new Uint32Array(256).map((_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});
function crc32(buf) {
  let c = 0xffffffff;
  for (const b of buf) c = CRC[(c ^ b) & 255] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}
function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const td = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(td));
  return Buffer.concat([len, td, crc]);
}

/** RGBA-Leinwand → PNG (Buffer). */
export function encodePng(cv) {
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(cv.w, 0);
  ihdr.writeUInt32BE(cv.h, 4);
  ihdr[8] = 8; // Bit je Kanal
  ihdr[9] = 6; // RGBA
  const raw = Buffer.alloc((cv.w * 4 + 1) * cv.h);
  for (let y = 0; y < cv.h; y++) {
    raw[y * (cv.w * 4 + 1)] = 0; // Filter: keiner
    Buffer.from(cv.data.buffer, cv.data.byteOffset + y * cv.w * 4, cv.w * 4).copy(raw, y * (cv.w * 4 + 1) + 1);
  }
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', ihdr),
    chunk('IDAT', deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

/** RGBA-Leinwand → 24-Bit-BMP (für NSIS/WiX). Transparenz wird auf `bg` gelegt. */
export function encodeBmp(cv, bg = '#130F20') {
  const [br, bgc, bb] = hex(bg);
  const rowSize = Math.ceil((cv.w * 3) / 4) * 4;
  const size = 54 + rowSize * cv.h;
  const b = Buffer.alloc(size);
  b.write('BM', 0, 'ascii');
  b.writeUInt32LE(size, 2);
  b.writeUInt32LE(54, 10);
  b.writeUInt32LE(40, 14);
  b.writeInt32LE(cv.w, 18);
  b.writeInt32LE(cv.h, 22); // positiv = von unten nach oben
  b.writeUInt16LE(1, 26);
  b.writeUInt16LE(24, 28);
  b.writeUInt32LE(rowSize * cv.h, 34);
  for (let y = 0; y < cv.h; y++) {
    const row = 54 + (cv.h - 1 - y) * rowSize;
    for (let x = 0; x < cv.w; x++) {
      const i = (y * cv.w + x) * 4;
      const a = cv.data[i + 3] / 255;
      const m = (c, k) => Math.round(c * a + k * (1 - a));
      b[row + x * 3] = m(cv.data[i + 2], bb);
      b[row + x * 3 + 1] = m(cv.data[i + 1], bgc);
      b[row + x * 3 + 2] = m(cv.data[i], br);
    }
  }
  return b;
}

/** Mehrere PNGs → Windows-.ico (PNG-Einträge, ab Windows Vista unterstützt). [{ size, png }] */
export function encodeIco(entries) {
  const head = Buffer.alloc(6 + 16 * entries.length);
  head.writeUInt16LE(0, 0);
  head.writeUInt16LE(1, 2); // Typ: Icon
  head.writeUInt16LE(entries.length, 4);
  let offset = head.length;
  entries.forEach(({ size, png }, i) => {
    const e = 6 + 16 * i;
    head[e] = size >= 256 ? 0 : size; // 0 bedeutet 256
    head[e + 1] = size >= 256 ? 0 : size;
    head.writeUInt16LE(1, e + 4); // Farbebenen
    head.writeUInt16LE(32, e + 6); // Bit je Pixel
    head.writeUInt32LE(png.length, e + 8);
    head.writeUInt32LE(offset, e + 12);
    offset += png.length;
  });
  return Buffer.concat([head, ...entries.map((x) => x.png)]);
}

/** PNGs → macOS-.icns. [{ type: 'ic07', png }] */
export function encodeIcns(entries) {
  const parts = entries.map(({ type, png }) => {
    const h = Buffer.alloc(8);
    h.write(type, 0, 'ascii');
    h.writeUInt32BE(png.length + 8, 4);
    return Buffer.concat([h, png]);
  });
  const total = 8 + parts.reduce((n, p) => n + p.length, 0);
  const h = Buffer.alloc(8);
  h.write('icns', 0, 'ascii');
  h.writeUInt32BE(total, 4);
  return Buffer.concat([h, ...parts]);
}
