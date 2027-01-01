import { expect, it } from 'vitest';
import { readSkin } from './face';
import { build, draw, HELD, LASTS, pose, scene, type Gesture, type Pose } from './figure';

/** Jede Stelle hat ihre eigene Farbe: rot sagt die Spalte, grün die Zeile. Die zweite Schicht ist bis auf einen Punkt des Hutes leer. */
function picture(height = 64) {
  const pixels = new Uint8ClampedArray(64 * height * 4);
  const over = (x: number, y: number) => (y < 16 && x >= 32) || (y >= 32 && y < 48) || (y >= 48 && (x < 16 || x >= 48));
  for (let y = 0; y < height; y++) for (let x = 0; x < 64; x++) if (!over(x, y)) pixels.set([x * 4, y * 4, 9, 255], (y * 64 + x) * 4);
  pixels.set([250, 250, 250, 255], (11 * 64 + 43) * 4);
  return { image: { naturalWidth: 64, naturalHeight: height } as HTMLImageElement, sheet: readSkin(pixels, 64, height)! };
}
const dressed = (height = 64, slim = false) => {
  const { image, sheet } = picture(height);
  return build({ skin: image, sheet, slim });
};
const rest: Pose = { turn: {}, moods: new Set(), hearts: [] };
/** Was an dieser Stelle zuvorderst liegt: seine Stelle im Skin. */
function at(seen: ReturnType<typeof scene>, x: number, y: number): [number, number] | undefined {
  const inside = (on: [number, number][]) => {
    const turns = on.map(([ax, ay], i) => {
      const [bx, by] = on[(i + 1) % 4]!;
      return (bx - ax) * (y - ay) - (by - ay) * (x - ax);
    });
    return turns.every((v) => v >= 0) || turns.every((v) => v <= 0);
  };
  const hit = seen.filter((s) => inside(s.on)).at(-1);
  return hit?.quad.color && [hit.quad.color[0] / 4, hit.quad.color[1] / 4];
}

it('von vorn und von hinten sieht man die richtigen Seiten des Skins', () => {
  const model = dressed();
  const front = scene(model, rest, { yaw: 0, pitch: 0 }, false);
  // Gesicht: 8 bis 15; links im Bild ist der rechte Arm.
  expect(at(front, -3.7, -16.4)).toEqual([8, 8]);
  expect(at(front, 0.5, -2)).toEqual([24, 26]);
  expect(at(front, -7.5, -7.5)).toEqual([44, 20]);
  expect(at(front, 7.5, -7.5)).toEqual([39, 52]);
  const back = scene(model, rest, { yaw: 180, pitch: 0 }, false);
  expect(at(back, -3.7, -16.4)).toEqual([24, 8]);
});

it('von der Seite und von oben hat sie echte Tiefe', () => {
  const model = dressed();
  // Nach rechts gedreht sieht man die linke Seite im Bild: die rechte des Kopfes.
  expect(at(scene(model, rest, { yaw: 90, pitch: 0 }, false), 0.5, -12.5)?.[0]).toBeLessThan(8);
  expect(at(scene(model, rest, { yaw: -90, pitch: 0 }, false), 0.5, -12.5)?.[0]).toBeGreaterThanOrEqual(16);
  // Vorn, eine Seite, und weil das Auge tiefer ist, von unten.
  const both = scene(model, rest, { yaw: 28, pitch: 0 }, false).filter((s) => s.quad.bone === 'head');
  expect(new Set(both.map((s) => s.quad.normal.join()))).toEqual(new Set(['0,0,1', '-1,0,0', '0,1,0']));
  // Von oben gesehen: die obere Seite.
  const above = scene(model, rest, { yaw: 0, pitch: 35 }, false).some((s) => s.quad.normal[1] === -1 && s.quad.bone === 'head');
  const below = scene(model, rest, { yaw: 0, pitch: -35 }, false).some((s) => s.quad.normal[1] === -1 && s.quad.bone === 'head');
  expect([above, below].filter(Boolean)).toHaveLength(1);
});

it('ein Punkt der zweiten Schicht ist ein kleiner Klotz mit Kanten', () => {
  const white = dressed().filter((q) => q.color?.[0] === 250 && q.color[1] === 250);
  expect(white).toHaveLength(5);
  const z = white.flatMap((q) => q.at.map((v) => v[2]));
  expect([Math.min(...z), Math.max(...z)]).toEqual([4, 4.5]);
});

it('schmale Arme sind drei Punkte breit, alte Skins haben links gespiegelte Teile', () => {
  const width = (model: ReturnType<typeof build>, bone: string) => {
    const x = model.filter((q) => q.bone === bone).flatMap((q) => q.at.map((v) => v[0]));
    return Math.max(...x) - Math.min(...x);
  };
  expect(width(dressed(), 'armR')).toBe(4);
  expect(width(dressed(64, true), 'armR')).toBe(3);
  const old = scene(dressed(32), rest, { yaw: 0, pitch: 0 }, false);
  expect(at(old, 7.5, -7.5)).toEqual(at(old, -7.5, -7.5));
});

it('ohne lesbare Punkte kommt jede Stelle aus dem Bild; Cape und Flügel auch, in jeder Größe', () => {
  const { image } = picture();
  const cape = { naturalWidth: 128, naturalHeight: 64 } as HTMLImageElement;
  const plain = build({ skin: image, sheet: null, slim: false, cape });
  expect(plain.every((q) => q.cut)).toBe(true);
  const back = plain.filter((q) => q.bone === 'cape');
  expect(back[0]!.cut).toMatchObject({ image: cape, x: 2, y: 2, w: 2, h: 2 });
  // Die Außenseite des Capes sieht man von hinten.
  const outside = (yaw: number) => scene(back, rest, { yaw, pitch: 0 }, false).filter((s) => s.quad.normal[2] === 1).length;
  expect([outside(0), outside(180)]).toEqual([0, 160]);
  const wings = build({ skin: image, sheet: null, slim: false, cape, wings: true }).map((q) => q.bone);
  expect([wings.includes('cape'), wings.includes('wingL'), wings.includes('wingR')]).toEqual([false, true, true]);
});

it('jede Geste bewegt etwas, zeigt ihr Gesicht und endet, wo sie anfing', () => {
  for (const g of Object.keys(LASTS) as Gesture[]) {
    const held = pose(0, g, HELD[g]);
    expect(held.moods.size, g).toBeGreaterThan(0);
    for (const t of [0, LASTS[g]]) {
      const p = pose(0, g, t);
      for (const turn of Object.values(p.turn).filter((v) => v !== p.turn.cape)) for (const v of turn) expect(Math.abs(v), `${g} bei ${t}`).toBeLessThan(0.01);
    }
  }
  const high = scene(dressed(), pose(0, 'wave', HELD.wave), { yaw: 0, pitch: 0 }, false).filter((s) => s.quad.bone === 'armL');
  expect(Math.min(...high.flatMap((s) => s.on.map((p) => p[1])))).toBeLessThan(-14);
  expect(pose(0, 'kiss', HELD.kiss).hearts.some((h) => h > 0 && h < 1)).toBe(true);
  // Auch ohne Geste blinzelt sie hin und wieder.
  expect(pose(1, null, 0).moods.size).toBe(0);
  expect(pose(5.2, null, 0).moods).toEqual(new Set(['lidL', 'lidR']));
});

it('das Gemalte im Gesicht bleibt in seiner Reihenfolge, auch von der Seite', () => {
  const lifts = scene(dressed(), pose(0, 'smile', HELD.smile), { yaw: 50, pitch: -20 }, false).flatMap((s) => (s.quad.mood ? [s.quad.lift!] : []));
  expect(lifts.length).toBeGreaterThan(8);
  expect(lifts).toEqual([...lifts].sort());
});

it('gezeichnet wird von hinten nach vorn, mit Herzen obenauf', () => {
  const calls: string[] = [];
  const ctx = new Proxy({} as Record<string, unknown>, { get: (o, k) => o[k as string] ?? (() => calls.push(k as string)), set: (o, k, v) => ((o[k as string] = v), true) });
  const seen = scene(dressed(), rest, { yaw: 28, pitch: -8 }, false);
  expect(seen.every((s, i) => i === 0 || s.depth >= seen[i - 1]!.depth)).toBe(true);
  draw(ctx as never, seen, [0.5, 0, 1], 100, 100, 8);
  expect(calls.filter((c) => c === 'fill')).toHaveLength(seen.length);
  expect(calls.at(-1)).toBe('fillRect');
});
