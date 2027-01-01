import { expect, it } from 'vitest';
import { readSkin } from './face';

const COLORS: Record<string, [number, number, number]> = { h: [36, 16, 21], r: [142, 14, 31], s: [236, 217, 210], w: [255, 255, 255], i: [255, 45, 70], m: [138, 90, 82], b: [20, 20, 20] };

/** Ein Skin, von dem nur das Gesicht gemalt ist; `hat` liegt in der zweiten Schicht. */
function skin(face: string[], hat: string[] = [], height = 64): Uint8ClampedArray {
  const pixels = new Uint8ClampedArray(64 * height * 4);
  const paint = (rows: string[], left: number) =>
    rows.forEach((row, y) =>
      [...row].forEach((c, x) => {
        if (COLORS[c]) pixels.set([...COLORS[c], 255], ((8 + y) * 64 + left + x) * 4);
      }),
    );
  paint(face, 8);
  paint(hat, 40);
  return pixels;
}
const OURS = ['hhhhhhhh', 'hhhhhhhh', 'hhrhhhrh', 'hhrsshhh', 'hwissiwh', 'hssssssh', 'hssmmssh', 'hhsssshh'];

it('findet die Augen unseres Skins und die Farbe der Haut', () => {
  const found = readSkin(skin(OURS), 64, 64)!;
  expect(found.face).toEqual({ eye: 4, tall: 1, from: 1, wide: 2, skin: [236, 217, 210] });
  expect(found.dot(10, 12)).toEqual([255, 45, 70, 255]);
  expect(found.dot(42, 12)).toEqual([0, 0, 0, 0]);
});

it('große Augen, die höher sitzen und nur eine Spalte breit sind', () => {
  const face = ['hhhhhhhh', 'hhhhhhhh', 'ssssssss', 'ssbssbss', 'ssbssbss', 'ssssssss', 'ssssssss', 'ssssssss'];
  expect(readSkin(skin(face), 64, 64)!.face).toMatchObject({ eye: 3, tall: 2, from: 2, wide: 1 });
});

it('was der Hut verdeckt, zählt nicht', () => {
  const hat = ['........', '........', '........', '........', 'sssssss.', 'sbissibs', '........', '........'];
  const found = readSkin(skin(OURS, hat), 64, 64)!;
  expect(found.face).toMatchObject({ eye: 5, tall: 1, from: 1, wide: 2 });
});

it('ohne erkennbare Augen gilt die übliche Stelle', () => {
  expect(readSkin(skin(Array(8).fill('hhhhhhhh')), 64, 64)!.face).toMatchObject({ eye: 4, tall: 1, from: 1, wide: 2 });
});

it('alte Skins gehen auch, andere Bilder nicht', () => {
  expect(readSkin(skin(OURS, [], 32), 64, 32)!.face.eye).toBe(4);
  expect(readSkin(new Uint8ClampedArray(128 * 128 * 4), 128, 128)).toBeNull();
  expect(readSkin(new Uint8ClampedArray(12), 64, 64)).toBeNull();
});
