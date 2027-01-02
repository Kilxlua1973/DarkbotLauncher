// Unsere eigenen Skins: „DarkBot“ steht auf der Startseite, solange niemand angemeldet ist, und mit den
// anderen von Anfang an in der Sammlung. Eigene Pixelbilder, gezeichnet aus den Zeilen unten.
//   node branding/scripts/skin.mjs   → apps/launcher/src/assets/skins/*.png
import { mkdirSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { canvas, encodePng, hex } from './pixel.mjs';

/** Haar h H, Haut f d, Auge W e, Mund k, Jacke b c, Muster r, Hose p q, Schuhe s S. */
const DARKBOT = {
  h: '#241015', H: '#8E0E1F', f: '#ECD9D2', W: '#FFFFFF', e: '#FF2D46', k: '#8A5A52', b: '#1F0C11', c: '#170A0E',
  r: '#C6183A', p: '#14080B', q: '#060203', s: '#A5122A', S: '#5C0C18', d: '#D9C3BB',
};
export const SKINS = {
  darkbot: DARKBOT,
  asche: { ...DARKBOT, h: '#8D8589', H: '#FFFFFF', b: '#3A3336', c: '#2F292C', r: '#C9C0C3', s: '#1C1719', S: '#0E0B0C', e: '#8E0E1F', p: '#201B1D', q: '#151113' },
  glut: { ...DARKBOT, h: '#5C0C18', H: '#FF7186', b: '#7A1022', c: '#650C1B', r: '#FFB05C', s: '#2B0A11', S: '#190509', e: '#FFB05C', p: '#2B0A11', q: '#1D060B' },
  knochen: { ...DARKBOT, h: '#EFE8E4', H: '#C9BFBA', f: '#F7F2EF', d: '#E4DBD6', b: '#D8CFCA', c: '#C8BDB7', r: '#8E0E1F', p: '#3A2F31', q: '#2C2325', s: '#8E0E1F', S: '#5C0C18', e: '#111111', k: '#3A2F31' },
  ritter: {
    knight: true, a: '#0B0709', b: '#171013', c: '#241A1E', g: '#3A2D32', G: '#5A4A50', w: '#8C7C82', r: '#A5122A', R: '#FF2D46', d: '#5C0C18', k: '#030102',
  },
};

/** Vorderseiten, wie man vor der Figur steht. `side` und `back` sind schlichter. */
const FACE = ['hhhhhhhh', 'hhhhhhhh', 'hhHhhhHh', 'hhHffhhh', 'hWeffeWh', 'hffffffh', 'hffkkffh', 'hhffffhh'];
const FACE_SIDE = ['hhhhhhhh', 'hhhhhhhh', 'hhhhhhhh', 'hhhhhhhh', 'hhhhhhff', 'hhhhhfff', 'hhhhffff', 'hhhhhfff'];
const FACE_BACK = ['hhhhhhhh', 'hhhhhhhh', 'hhhhHhhh', 'hhhhhhhh', 'hhHhhhhh', 'hhhhhhHh', 'hhhhhhhh', 'dhhhhhhd'];
const HAIR = Array(8).fill('hhhhhhhh').map((row, n) => (n % 3 === 1 ? 'hhHhhhhh' : row));
const CHIN = Array(8).fill('dddddddd');
const CHEST = ['bbbffbbb', 'brbbbbrb', 'brbbbbrb', 'bbrrrrbb', 'bbbrrbbb', 'bbbrrbbb', 'bbbbbbbb', 'bcbbbbcb', 'brbbbbrb', 'brrrrrrb', 'bbbbbbbb', 'rrrrrrrr'];
const BACK = ['bbbbbbbb', 'bbbbbbbb', 'bbrbbrbb', 'bbbrrbbb', 'bbbrrbbb', 'bbrbbrbb', 'bbbbbbbb', 'bcbbbbcb', 'bbbbbbbb', 'bbbbbbbb', 'bbbbbbbb', 'rrrrrrrr'];
const FLANK = ['bbbb', 'bccb', 'bccb', 'bccb', 'bccb', 'bccb', 'bccb', 'bccb', 'bccb', 'bccb', 'bbbb', 'rrrr'];
const SLEEVE = ['bbbb', 'bbbb', 'bccb', 'bccb', 'rrrr', 'bbbb', 'bccb', 'bccb', 'rrrr', 'bbbb', 'ffff', 'ffdf'];
const LEG = ['pppp', 'ppqp', 'pppp', 'pqpp', 'pppp', 'ppqp', 'pppp', 'pqpp', 'rppp', 'ssss', 'ssss', 'SSSS'];
const flat = (key, w, h) => Array(h).fill(key.repeat(w));

/** Der Ritter: Stahl a b c g G w (dunkel bis hell), Rot d r R, Schlitz k. Ein Punkt lässt die zweite Schicht frei. */
const HELM = ['bccrrccb', 'bcgrrgcb', 'cgGggGgc', 'GwGGGGwG', 'kRRkkRRk', 'gGkggkGg', 'cgkggkgc', 'bcgkkgcb'];
const HELM_SIDE = ['bccccccb', 'bcggggcb', 'cggggggc', 'GGGGGGGw', 'bbcgkkkk', 'bcggkgkg', 'bccgggkg', 'abbccccb'];
const HELM_BACK = ['bccrrccb', 'bcgrrgcb', 'cggrrggc', 'GGGrrGGG', 'ccgrrgcc', 'bcggggcb', 'bccccccb', 'abbbbbba'];
const PLATE = ['gGbrrbGg', 'GwgrrgwG', 'cgrrrrgc', 'cgGrrGgc', 'bcgrrgcb', 'bcgrrgcb', 'abcddcba', 'bcggggcb', 'abccccba', 'rrrwwrrr', 'cgcrrcgc', 'bccddccb'];
const PLATE_BACK = ['gGbccbGg', 'GwgccgwG', 'cggggggc', 'bcgrrgcb', 'bcgrrgcb', 'bcggggcb', 'abccccba', 'bcggggcb', 'abccccba', 'rrrrrrrr', 'cgccccgc', 'bccccccb'];
const PLATE_SIDE = ['bccb', 'cggc', 'cggc', 'bccb', 'abba', 'abba', 'bccb', 'cggc', 'abba', 'rrrr', 'bccb', 'abba'];
const GAUNTLET = ['GwwG', 'gGGg', 'rrrr', 'cggc', 'abba', 'abba', 'bccb', 'GwwG', 'cggc', 'bccb', 'kbbk', 'abba'];
const SHOULDER = ['wwww', 'GGGG', 'rrrr', ...flat('.', 4, 9)];
const GREAVE = ['bccb', 'abba', 'bccb', 'GwwG', 'gGGg', 'drrd', 'bccb', 'cggc', 'cggc', 'bccb', 'GwwG', 'gGGg'];
function drawKnight(put) {
  const around = (rows) => ({ right: rows, front: rows, left: rows, back: rows });
  box(put, 0, 0, [8, 8, 8], { top: Array(8).fill('bccrrccb'), bottom: flat('a', 8, 8), right: HELM_SIDE, front: HELM, left: mirror(HELM_SIDE), back: HELM_BACK });
  box(put, 16, 16, [8, 12, 4], { bottom: flat('a', 8, 4), right: PLATE_SIDE, front: PLATE, left: PLATE_SIDE, back: PLATE_BACK });
  for (const [u, v] of [[40, 16], [32, 48]]) box(put, u, v, [4, 12, 4], { top: flat('G', 4, 4), bottom: flat('a', 4, 4), ...around(GAUNTLET) });
  for (const [u, v] of [[0, 16], [16, 48]]) box(put, u, v, [4, 12, 4], { bottom: flat('a', 4, 4), ...around(GREAVE) });
  // Zweite Schicht: Kamm auf dem Helm, Ecken am Stirnreif und die Schulterplatten.
  put(40, 0, Array(8).fill('...rr...'));
  put(40, 8, ['...rr...', '...RR...', '........', 'G......G']);
  put(56, 8, ['...rr...', '...rr...', '...rr...', '...dd...']);
  for (const [u, v] of [[40, 32], [48, 48]]) box(put, u, v, [4, 12, 4], { top: flat('G', 4, 4), bottom: flat('.', 4, 4), ...around(SHOULDER) });
}

/** Ein Quader: oben links bei (u, v), wie Minecraft seine Flächen anordnet. */
function box(put, u, v, [w, h, d], { top, bottom, right, front, left, back }) {
  put(u + d, v, top ?? flat('b', w, d));
  put(u + d + w, v, bottom ?? flat('b', w, d));
  put(u, v + d, right);
  put(u + d, v + d, front);
  put(u + d + w, v + d, left);
  put(u + 2 * d + w, v + d, back);
}
const mirror = (rows) => rows.map((r) => [...r].reverse().join(''));

export function drawSkin(colors) {
  const cv = canvas(64, 64);
  const put = (x, y, rows) =>
    rows.forEach((row, dy) =>
      [...row].forEach((key, dx) => {
        if (key === '.') return;
        const at = ((y + dy) * 64 + x + dx) * 4;
        cv.data.set([...hex(colors[key]), 255], at);
      }),
    );
  if (colors.knight) {
    drawKnight(put);
    return encodePng(cv);
  }
  const [head, body, limb] = [[8, 8, 8], [8, 12, 4], [4, 12, 4]];
  box(put, 0, 0, head, { top: HAIR, bottom: CHIN, right: FACE_SIDE, front: FACE, left: mirror(FACE_SIDE), back: FACE_BACK });
  box(put, 16, 16, body, { right: FLANK, front: CHEST, left: FLANK, back: BACK });
  const arm = { bottom: flat('f', 4, 4), right: SLEEVE, front: SLEEVE, left: SLEEVE, back: SLEEVE };
  const leg = { top: flat('p', 4, 4), bottom: flat('S', 4, 4), right: LEG, front: LEG, left: LEG, back: LEG };
  box(put, 40, 16, limb, arm);
  box(put, 32, 48, limb, arm);
  box(put, 0, 16, limb, leg);
  box(put, 16, 48, limb, { ...leg, right: mirror(LEG), front: mirror(LEG), left: mirror(LEG), back: mirror(LEG) });
  return encodePng(cv);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const to = new URL('../../apps/launcher/src/assets/skins/', import.meta.url);
  mkdirSync(to, { recursive: true });
  for (const [name, colors] of Object.entries(SKINS)) writeFileSync(new URL(`${name}.png`, to), drawSkin(colors));
}
