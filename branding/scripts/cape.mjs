// Unsere eigenen Capes, passend zu den vier Skins: Mit ihnen fängt die Sammlung auf der Seite „Capes“ an.
// Sie haben die Anordnung von Minecraft (64 × 32), nur doppelt so fein, und dazu Flügel für die Elytren.
//   node branding/scripts/cape.mjs   → apps/launcher/src/assets/capes/*.png
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { canvas, encodePng, hex, rasterize } from './pixel.mjs';

const logo = rasterize(readFileSync(new URL('../logo.svg', import.meta.url), 'utf8'));
const byte = (v) => Math.round(v).toString(16).padStart(2, '0');
const LOGO = Array.from({ length: 16 }, (_, y) =>
  Array.from({ length: 16 }, (_, x) => {
    const [r, g, b, a] = logo.px[y * 16 + x];
    return a === 0 ? null : `#${byte(r)}${byte(g)}${byte(b)}`;
  }),
);

/** 16 × 16 Punkte, jeder Buchstabe eine Farbe aus `colors`. */
const art = (rows, colors) => rows.map((row) => [...row].map((key) => colors[key] ?? null));
const SWORD = ['.............ww.', '............wow.', '...........wow..', '..........wow...', '.........wow....', '........wow.....', '.......wow......', '..m...wow.......', '..mm.wow........', '...mmmw.........', '...mdmm.........', '..dkm.mm........', '.dkd...m........', '.dd.............', '................', '................'];
const FLAME = ['.......o........', '......oo........', '......ooo.......', '.....ooro...o...', '.....orro..oo...', '....oorro.ooro..', '....orrroooorro.', '...oorrrrrrrrro.', '...orrwrrrwrrro.', '..oorwwrrwwwrroo', '..orrwwwwwwwwrro', '..orrwwwwwwwwrro', '..oorwwwwwwwrroo', '...oorwwwwwrroo.', '....oorrrrrroo..', '......ooooo.....'];
const SKULL = ['................', '....wwwwwwww....', '...wwwwwwwwww...', '..wwwwwwwwwwww..', '..wwwwwwwwwwww..', '..wkkkwwwwkkkw..', '..wkrkwwwwkrkw..', '..wkkkwwwwkkkw..', '..wwwwwkkwwwww..', '..gwwwwkkwwwwg..', '...gwwwwwwwwg...', '....wwwwwwww....', '....wkwkkwkw....', '....wkwkkwkw....', '................', '................'];

/** Oben, Mitte, unten, Rand, Zackenband und das Zeichen. */
export const CAPES = {
  darkbot: { tones: ['#1C080E', '#14060A', '#0C0305'], edge: '#8E0E1F', band: '#FF2D46', sign: LOGO },
  asche: { tones: ['#4A4245', '#3A3336', '#2A2527'], edge: '#8D8589', band: '#E8E2E4', sign: art(SWORD, { w: '#F5F1F2', o: '#B9B0B3', m: '#8D8589', d: '#5C5558', k: '#1C1719' }) },
  glut: { tones: ['#7A1022', '#5C0C18', '#3A0710'], edge: '#FF7186', band: '#FFB05C', sign: art(FLAME, { o: '#E0442F', r: '#FFB05C', w: '#FFF0C9' }) },
  knochen: { tones: ['#E4DBD6', '#D2C8C2', '#BDB1AB'], edge: '#8E0E1F', band: '#8E0E1F', sign: art(SKULL, { w: '#3A2F31', g: '#5A4B4E', k: '#E4DBD6', r: '#C6183A' }) },
};

/** Drei Töne übereinander, dazwischen zwei Reihen im Schachmuster. */
function tone([top, middle, bottom], x, y, height) {
  const at = (y / height) * 32;
  const near = (edge) => at >= edge && at < edge + 2 && (x + y) % 2 === 0;
  return at < 11 || near(11) ? top : at < 22 || near(22) ? middle : bottom;
}
/** Ein W, genau in der Mitte. */
const zigzag = (x) => Math.abs((Math.abs(x - 9.5) - 0.5) % 8 - 4);

/** Die Seite, die alle sehen: 20 × 32 Punkte. */
function outside({ tones, edge, band, sign }, x, y) {
  const drawn = sign[y - 5]?.[x - 2];
  if (drawn) return drawn;
  if (x === 0 || x === 19 || y === 0 || y === 31) return edge;
  return y - 23 === zigzag(x) || y - 24 === zigzag(x) ? band : tone(tones, x, y, 32);
}

/** Ein Flügel, 20 × 40, `x` von außen nach innen. Unten läuft er schmal zu. */
function wing({ tones, edge, band }, x, y) {
  const from = Math.max(0, y - 34);
  const to = 20 - Math.max(0, y - 28);
  if (x < from || x >= to) return null;
  if (x === from || x === to - 1 || y === 0 || y === 39) return edge;
  const feather = y > 9 && (y + Math.floor(x / 2)) % 9 === 0;
  return feather ? (y > 26 ? band : edge) : tone(tones, x, y, 40);
}

export function drawCape(design) {
  const cv = canvas(128, 64);
  const area = (x0, y0, w, h, color) => {
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const c = color(x, y);
        if (c) cv.data.set([...hex(c), 255], ((y0 + y) * 128 + x0 + x) * 4);
      }
    }
  };
  const { tones, edge } = design;
  // Das Cape: oben und unten, rechte Kante, außen, linke Kante, innen.
  area(2, 0, 40, 2, () => edge);
  area(0, 2, 2, 32, () => edge);
  area(2, 2, 20, 32, (x, y) => outside(design, x, y));
  area(22, 2, 2, 32, () => edge);
  area(24, 2, 20, 32, (x, y) => tone(tones, x, y, 32));
  // Die Flügel: oben, Kante innen, vorn (gespiegelt), Kante außen, hinten.
  area(48, 0, 20, 4, () => edge);
  area(44, 4, 4, 29, () => edge);
  area(48, 4, 20, 40, (x, y) => wing(design, 19 - x, y));
  area(68, 4, 4, 35, () => edge);
  area(72, 4, 20, 40, (x, y) => wing(design, x, y));
  return encodePng(cv);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const to = new URL('../../apps/launcher/src/assets/capes/', import.meta.url);
  mkdirSync(to, { recursive: true });
  for (const [name, design] of Object.entries(CAPES)) writeFileSync(new URL(`${name}.png`, to), drawCape(design));
}
