// Was die Figur über ihren Skin wissen muss, um zu blinzeln und zu lächeln: wo die Augen sind und welche Farbe die Haut hat.

export type Rgb = [number, number, number];

export interface SkinFace {
  /** Oberste Zeile der Augen im Gesicht (8 × 8) und wie viele Zeilen sie hoch sind. */
  eye: number;
  tall: number;
  /** Das linke Auge im Bild: erste Spalte und Breite. Das rechte liegt gespiegelt. */
  from: number;
  wide: number;
  skin: Rgb;
}

export interface SkinSheet {
  face: SkinFace;
  /** Farbe und Deckung eines Punktes. */
  dot: (x: number, y: number) => [number, number, number, number];
}

const far = (a: Rgb, b: Rgb) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

/** Die Farbe, die in der unteren Hälfte des Gesichts am häufigsten ist. */
function skinOf(face: Rgb[][]): Rgb {
  const groups = new Map<string, { n: number; sum: Rgb }>();
  for (let y = 4; y < 8; y++) {
    for (let x = 1; x < 7; x++) {
      const c = face[y]![x]!;
      const key = c.map((v) => v >> 5).join();
      const g = groups.get(key) ?? { n: 0, sum: [0, 0, 0] };
      groups.set(key, { n: g.n + 1, sum: [g.sum[0] + c[0], g.sum[1] + c[1], g.sum[2] + c[2]] });
    }
  }
  const most = [...groups.values()].reduce((a, b) => (b.n > a.n ? b : a));
  return most.sum.map((v) => Math.round(v / most.n)) as Rgb;
}

/** `null`, wenn es kein Bild eines Skins ist. */
export function readSkin(pixels: Uint8ClampedArray, width: number, height: number): SkinSheet | null {
  if (width !== 64 || (height !== 64 && height !== 32) || pixels.length < width * height * 4) return null;
  const dot = (x: number, y: number) => {
    const i = (y * width + x) * 4;
    return [pixels[i] ?? 0, pixels[i + 1] ?? 0, pixels[i + 2] ?? 0, pixels[i + 3] ?? 0] as [number, number, number, number];
  };
  // Wie man es sieht: der Hut über dem Gesicht.
  const face = Array.from({ length: 8 }, (_, y) =>
    Array.from({ length: 8 }, (_, x): Rgb => {
      const hat = dot(40 + x, 8 + y);
      const c = hat[3] > 127 ? hat : dot(8 + x, 8 + y);
      return [c[0], c[1], c[2]];
    }),
  );
  const skin = skinOf(face);
  // Augen heben sich von der Haut ab und von dem, was über und unter ihnen ist, auf beiden Seiten, und dazwischen ist nichts.
  const stands = (x: number, y: number, tall: number) => {
    let least = Infinity;
    for (const xx of [x, 7 - x]) {
      for (let n = 0; n < tall; n++) {
        const c = face[y + n]![xx]!;
        least = Math.min(least, far(c, skin), far(c, face[y - 1]![xx]!), far(c, face[y + tall]![xx]!));
      }
    }
    return least;
  };
  let best = { score: 50, eye: 4, tall: 1, from: 1, wide: 2 };
  for (const tall of [1, 2]) {
    for (let y = 2; y + tall < 8; y++) {
      const row = [0, 1, 2].map((x) => stands(x, y, tall));
      const between = Math.max(far(face[y]![3]!, face[y]![4]!), Math.min(far(face[y]![3]!, skin), far(face[y]![4]!, skin)));
      const seen = row.map((v) => v > 25);
      // Zusammenhängend: 0–1, 1–2 oder nur eine Spalte.
      const from = seen.indexOf(true);
      if (from < 0) continue;
      const end = seen.indexOf(false, from);
      const wide = (end < 0 ? seen.length : end) - from;
      const score = (row.reduce((a, b) => a + b, 0) - between) * (tall === 2 ? 1.1 : 1) + (y === 4 ? 15 : 0);
      if (score > best.score) best = { score, eye: y, tall, from, wide };
    }
  }
  return { face: { eye: best.eye, tall: best.tall, from: best.from, wide: best.wide, skin }, dot };
}
