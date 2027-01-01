// Die Spielfigur in echtem 3D, selbst gerechnet und auf eine einfache Leinwand gezeichnet: kein WebGL, keine Grafikkarte nötig,
// und überall gleich. Jeder Punkt des Skins ist eine eigene Fläche, die zweite Schicht steht dick davor.
// Maße in Punkten des Skins, die Figur ist 32 hoch. x nach rechts, y nach unten, z zum Betrachter.
import type { SkinSheet } from './face';

export type Gesture = 'wave' | 'blink' | 'smile' | 'kiss';
/** So lange dauert sie, in Sekunden. */
export const LASTS: Record<Gesture, number> = { wave: 2.6, blink: 2, smile: 2.6, kiss: 3.2 };

export type Vec = [number, number, number];
type Rgba = [number, number, number, number];
type Bone = 'head' | 'body' | 'armR' | 'armL' | 'legR' | 'legL' | 'cape' | 'wingL' | 'wingR';
type Mood = 'lidL' | 'lidR' | 'happy' | 'smile' | 'kiss' | 'cheeks';

/** Eine Fläche: vier Ecken, von außen gesehen links oben, rechts oben, rechts unten, links unten. */
interface Quad {
  bone: Bone;
  at: [Vec, Vec, Vec, Vec];
  normal: Vec;
  color?: Rgba;
  /** Statt einer Farbe ein Ausschnitt aus einem Bild. */
  cut?: { image: HTMLImageElement; x: number; y: number; w: number; h: number };
  /** Nur mit diesem Gesicht zu sehen. */
  mood?: Mood;
  /** Liegt so weit vorn: für das Gemalte im Gesicht. */
  lift?: number;
}
export type Model = Quad[];

export interface Part {
  key: Extract<Bone, 'head' | 'body' | 'armR' | 'armL' | 'legR' | 'legL'>;
  /** Breite, Höhe, Tiefe. */
  size: Vec;
  /** Mitte, von der Mitte der Figur aus. */
  at: [number, number];
  /** Wo es im Skin anfängt; darüber liegt die zweite Schicht. */
  uv: [number, number];
  over: [number, number];
  /** Alte Skins (64 × 32) haben links keinen eigenen Arm und kein eigenes Bein: gespiegelt von rechts. */
  old?: [number, number];
}

export const parts = (slim: boolean): Part[] => [
  { key: 'head', size: [8, 8, 8], at: [0, -12], uv: [0, 0], over: [32, 0] },
  { key: 'body', size: [8, 12, 4], at: [0, -2], uv: [16, 16], over: [16, 32] },
  { key: 'armR', size: [slim ? 3 : 4, 12, 4], at: [slim ? -5.5 : -6, -2], uv: [40, 16], over: [40, 32] },
  { key: 'armL', size: [slim ? 3 : 4, 12, 4], at: [slim ? 5.5 : 6, -2], uv: [32, 48], over: [48, 48], old: [40, 16] },
  { key: 'legR', size: [4, 12, 4], at: [-2, 10], uv: [0, 16], over: [0, 32] },
  { key: 'legL', size: [4, 12, 4], at: [2, 10], uv: [16, 48], over: [0, 48], old: [0, 16] },
];

/** Die sechs Seiten eines Kastens: wo sie im Bild liegen und wie ein Punkt darauf im Raum steht. `deep` ist der Abstand nach außen. */
function sides([w, h, d]: Vec, [u, v]: [number, number]) {
  type Side = { uv: [number, number]; size: [number, number]; normal: Vec; to: (a: number, b: number, grow: number) => Vec };
  // a und b laufen von 0 bis 1 über die Seite.
  const s = (n: number, grow: number, t: number) => (t - 0.5) * (n + 2 * grow);
  const list: Side[] = [
    { uv: [u + d, v + d], size: [w, h], normal: [0, 0, 1], to: (a, b, g) => [s(w, g, a), s(h, g, b), d / 2 + g] },
    { uv: [u + 2 * d + w, v + d], size: [w, h], normal: [0, 0, -1], to: (a, b, g) => [-s(w, g, a), s(h, g, b), -d / 2 - g] },
    { uv: [u, v + d], size: [d, h], normal: [-1, 0, 0], to: (a, b, g) => [-w / 2 - g, s(h, g, b), s(d, g, a)] },
    { uv: [u + d + w, v + d], size: [d, h], normal: [1, 0, 0], to: (a, b, g) => [w / 2 + g, s(h, g, b), -s(d, g, a)] },
    { uv: [u + d, v], size: [w, d], normal: [0, -1, 0], to: (a, b, g) => [s(w, g, a), -h / 2 - g, s(d, g, b)] },
    { uv: [u + d + w, v], size: [w, d], normal: [0, 1, 0], to: (a, b, g) => [s(w, g, a), h / 2 + g, -s(d, g, b)] },
  ];
  return list;
}

const flip = ([x, y, z]: Vec): Vec => [-x, y, z];

/** Ein Kasten aus einem Bild, Stück für Stück, ohne die Punkte zu lesen. */
function picture(image: HTMLImageElement, bone: Bone, size: Vec, uv: [number, number], grow = 0, mirror = false): Quad[] {
  const scale = image.naturalWidth / 64;
  return sides(size, uv).flatMap(({ uv: [u, v], size: [w, h], normal, to }) =>
    Array.from({ length: w * h }, (_, n): Quad => {
      const [x, y] = [n % w, Math.floor(n / w)];
      const at = [to(x / w, y / h, grow), to((x + 1) / w, y / h, grow), to((x + 1) / w, (y + 1) / h, grow), to(x / w, (y + 1) / h, grow)] as Quad['at'];
      return { bone, at: mirror ? (at.map(flip) as Quad['at']) : at, normal: mirror ? flip(normal) : normal, cut: { image, x: (u + x) * scale, y: (v + y) * scale, w: scale, h: scale } };
    }),
  );
}

export interface Dress {
  skin: HTMLImageElement;
  /** `null`: Die Punkte ließen sich nicht lesen, dann gibt es kein Gesicht und keine dicke zweite Schicht. */
  sheet: SkinSheet | null;
  slim: boolean;
  cape?: HTMLImageElement | null;
  wings?: boolean;
}

/** Ein Kasten aus gelesenen Punkten. Mit `thick` steht jeder Punkt als kleiner Klotz vor der ersten Schicht. */
function painted(sheet: SkinSheet, bone: Bone, size: Vec, uv: [number, number], mirror: boolean, thick = 0): Quad[] {
  const out: Quad[] = [];
  const add = (at: Quad['at'], normal: Vec, color: Rgba) => out.push({ bone, at: mirror ? (at.map(flip) as Quad['at']) : at, normal: mirror ? flip(normal) : normal, color });
  for (const { uv: [u, v], size: [w, h], normal, to } of sides(size, uv)) {
    const dot = (x: number, y: number) => (x < 0 || y < 0 || x >= w || y >= h ? null : sheet.dot(u + x, v + y));
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) {
        const color = dot(x, y)!;
        // Die erste Schicht ist immer dicht, wie im Spiel.
        if (!thick) {
          add([to(x / w, y / h, 0), to((x + 1) / w, y / h, 0), to((x + 1) / w, (y + 1) / h, 0), to(x / w, (y + 1) / h, 0)], normal, [color[0], color[1], color[2], 255]);
          continue;
        }
        if (color[3] === 0) continue;
        const corner = (cx: number, cy: number, g: number) => to((x + cx) / w, (y + cy) / h, g);
        add([corner(0, 0, thick), corner(1, 0, thick), corner(1, 1, thick), corner(0, 1, thick)], normal, color);
        const middle = corner(0.5, 0.5, 0);
        for (const [dx, dy, a, b] of [
          [0, -1, [0, 0], [1, 0]],
          [1, 0, [1, 0], [1, 1]],
          [0, 1, [1, 1], [0, 1]],
          [-1, 0, [0, 1], [0, 0]],
        ] as [number, number, [number, number], [number, number]][]) {
          if ((dot(x + dx, y + dy)?.[3] ?? 0) > 0) continue;
          const edge = corner(0.5 + dx / 2, 0.5 + dy / 2, 0);
          const out3: Vec = [edge[0] - middle[0], edge[1] - middle[1], edge[2] - middle[2]];
          const long = Math.hypot(...out3);
          add([corner(a[0], a[1], thick), corner(a[0], a[1], 0), corner(b[0], b[1], 0), corner(b[0], b[1], thick)], [out3[0] / long, out3[1] / long, out3[2] / long], color);
        }
      }
    }
  }
  return out;
}

/** Lider, Lächeln, Kussmund und rote Backen: kleine Flächen knapp vor dem Gesicht. */
function faceQuads({ face }: SkinSheet): Quad[] {
  const { eye, tall, from, wide, skin } = face;
  const mouth = Math.min(7, eye + tall + 1);
  const plain: Rgba = [...skin, 255];
  const line: Rgba = [Math.round(skin[0] * 0.32), Math.round(skin[1] * 0.32), Math.round(skin[2] * 0.32), 255];
  const blush: Rgba = [255, 84, 110, 140];
  const red: Rgba = [226, 53, 77, 255];
  const rect = (mood: Mood, color: Rgba, x: number, y: number, w: number, h: number, lift: number): Quad => {
    const z = 4.52 + lift * 0.02;
    return { bone: 'head', mood, color, lift, normal: [0, 0, 1], at: [[x - 4, y - 4, z], [x + w - 4, y - 4, z], [x + w - 4, y + h - 4, z], [x - 4, y + h - 4, z]] };
  };
  const eyes = [
    { x: from, mood: 'lidL' as Mood },
    { x: 8 - from - wide, mood: 'lidR' as Mood },
  ];
  return [
    ...eyes.flatMap(({ x, mood }) => [
      rect(mood, plain, x, eye, wide, tall, 1),
      rect(mood, line, x, eye + tall - 0.35, wide, 0.35, 2),
      // Lachende Augen sind Bögen.
      rect('happy', plain, x, eye, wide, tall, 1),
      rect('happy', line, x + 0.2, eye + 0.15, wide - 0.4, 0.35, 2),
      rect('happy', line, x - 0.05, eye + 0.4, 0.35, 0.45, 2),
      rect('happy', line, x + wide - 0.3, eye + 0.4, 0.35, 0.45, 2),
    ]),
    rect('cheeks', blush, 0.6, eye + tall + 0.1, 1.3, 0.8, 1),
    rect('cheeks', blush, 6.1, eye + tall + 0.1, 1.3, 0.8, 1),
    rect('smile', plain, 2, mouth, 4, 1, 1),
    rect('smile', line, 2, mouth, 0.5, 0.5, 2),
    rect('smile', line, 5.5, mouth, 0.5, 0.5, 2),
    rect('smile', line, 2.5, mouth + 0.45, 3, 0.45, 2),
    rect('kiss', plain, 2, mouth, 4, 1, 1),
    rect('kiss', red, 3.35, mouth, 1.3, 0.95, 2),
    rect('kiss', line, 3.8, mouth + 0.3, 0.4, 0.35, 3),
  ];
}

export function build({ skin, sheet, slim, cape, wings }: Dress): Model {
  const old = skin.naturalHeight * 2 === skin.naturalWidth;
  const model: Model = [];
  for (const p of parts(slim)) {
    const mirror = old && p.old !== undefined;
    const uv = mirror ? p.old! : p.uv;
    if (!sheet) {
      model.push(...picture(skin, p.key, p.size, uv, 0, mirror));
      if (!old || p.key === 'head') model.push(...picture(skin, p.key, p.size, p.over, p.key === 'head' ? 0.5 : 0.25));
      continue;
    }
    model.push(...painted(sheet, p.key, p.size, uv, mirror));
    if (!old || p.key === 'head') model.push(...painted(sheet, p.key, p.size, p.over, false, p.key === 'head' ? 0.5 : 0.3));
  }
  if (sheet) model.push(...faceQuads(sheet));
  if (cape && !wings) model.push(...picture(cape, 'cape', [10, 16, 1], [0, 0]));
  if (cape && wings) model.push(...picture(cape, 'wingL', [10, 20, 2], [22, 0], 1), ...picture(cape, 'wingR', [10, 20, 2], [22, 0], 1, true));
  return model;
}

/** Werte zu Zeiten, dazwischen weich. */
function track(t: number, ...points: [number, number][]): number {
  let [before, value] = points[0]!;
  if (t <= before) return value;
  for (const [time, next] of points.slice(1)) {
    if (t < time) {
      const k = (t - before) / (time - before);
      return value + (next - value) * k * k * (3 - 2 * k);
    }
    [before, value] = [time, next];
  }
  return value;
}

export interface Pose {
  /** Drehung je Teil in Grad: erst x, dann y, dann z. */
  turn: Partial<Record<Bone, Vec>>;
  moods: Set<Mood>;
  /** Fliegende Herzen: wie weit sie sind, 0 bis 1. */
  hearts: number[];
}

/** Wie die Figur steht: `time` läuft immer weiter, `since` zählt ab dem Anfang der Geste. In Sekunden. */
export function pose(time: number, gesture: Gesture | null, since: number): Pose {
  const swing = Math.sin((time * 2 * Math.PI) / 3.6) * 9;
  const turn: Pose['turn'] = { armR: [swing, 0, 0], armL: [-swing, 0, 0], legR: [-swing / 2, 0, 0], legL: [swing / 2, 0, 0], cape: [7 + Math.sin(time * 1.3) * 2, 0, 0] };
  const moods = new Set<Mood>();
  const both = () => moods.add('lidL').add('lidR');
  const hearts: number[] = [];
  const end = gesture ? LASTS[gesture] : 0;
  // Ruhig werden und wieder anfangen.
  const into = gesture ? track(since, [0, 0], [0.35, 1], [end - 0.4, 1], [end, 0]) : 0;
  const shows = since > 0.15 && since < end - 0.15;
  if (gesture === 'wave') {
    const arm = track(since, [0, 0], [0.4, -165], [0.68, -132], [0.96, -165], [1.24, -132], [1.52, -165], [1.8, -132], [2.05, -150], [2.6, 0]);
    turn.armL = [-swing * (1 - into), 0, arm];
    turn.head = [0, 0, 4 * into];
    if (shows) moods.add('smile');
  } else if (gesture === 'blink') {
    // Zweimal blinzeln, dann mit einem Auge zwinkern.
    if ((since > 0.1 && since < 0.25) || (since > 0.42 && since < 0.57)) both();
    if (since > 0.95 && since < 1.75) moods.add('lidR').add('smile');
    turn.head = [0, 0, track(since, [0.85, 0], [1.05, 6], [1.7, 6], [2, 0])];
  } else if (gesture === 'smile') {
    turn.head = [0, 0, 7 * into];
    turn.armR = [swing * (1 - into), 0, 7 * into];
    turn.armL = [-swing * (1 - into), 0, -7 * into];
    if (shows) moods.add('happy').add('smile').add('cheeks');
  } else if (gesture === 'kiss') {
    // Die Hand geht an den Mund und schickt den Kuss nach vorn.
    turn.armR = [
      swing * (1 - into) + track(since, [0, 0], [0.55, 128], [1, 128], [1.35, 72], [2.6, 66], [3.2, 0]),
      track(since, [0, 0], [0.55, 44], [1, 44], [1.35, -14], [2.6, -14], [3.2, 0]),
      0,
    ];
    turn.head = [track(since, [0.9, 0], [1.25, -9], [2.5, -5], [3.1, 0]), 0, 3 * into];
    if (shows) moods.add('kiss').add('cheeks');
    if (since > 0.5 && since < 2.7) moods.add('lidR');
    for (let n = 0; n < 4; n++) hearts.push(Math.min(1, Math.max(0, (since - 1.05 - n * 0.2) / 1.5)));
  } else if (time % 5.3 > 5.12 || time % 13 > 12.86) both();
  return { turn, moods, hearts };
}

/** Die Haltung, wenn sich nichts bewegen soll: die Mitte der Geste. */
export const HELD: Record<Gesture, number> = { wave: 0.5, blink: 1.3, smile: 1.3, kiss: 1.9 };

/** Worum sich ein Teil dreht, und wo danach seine Mitte liegt. */
function joints(slim: boolean): Record<Bone, { pivot: Vec; to: Vec }> {
  const all = Object.fromEntries(
    parts(slim).map((p) => {
      const up = p.key === 'head' ? 4 : p.key.startsWith('arm') ? -4 : -6;
      return [p.key, { pivot: [p.at[0], p.at[1] + up, 0], to: [0, -up, 0] }];
    }),
  );
  // Flügel hängen an den Schultern und stehen unten ab.
  return { ...all, cape: { pivot: [0, -8, -2.3], to: [0, 8, -0.5] }, wingL: { pivot: [5, -8, -2.5], to: [-5, 10, -1] }, wingR: { pivot: [-5, -8, -2.5], to: [5, 10, -1] } } as Record<Bone, { pivot: Vec; to: Vec }>;
}

const rad = Math.PI / 180;
/** Erst um x, dann um y, dann um z: als neun Zahlen. */
function matrix([x, y, z]: Vec): number[] {
  const [sx, cx, sy, cy, sz, cz] = [Math.sin(x * rad), Math.cos(x * rad), Math.sin(y * rad), Math.cos(y * rad), Math.sin(z * rad), Math.cos(z * rad)];
  return [cz * cy, cz * sy * sx - sz * cx, cz * sy * cx + sz * sx, sz * cy, sz * sy * sx + cz * cx, sz * sy * cx - cz * sx, -sy, cy * sx, cy * cx];
}
const times = (m: number[], [x, y, z]: Vec): Vec => [m[0]! * x + m[1]! * y + m[2]! * z, m[3]! * x + m[4]! * y + m[5]! * z, m[6]! * x + m[7]! * y + m[8]! * z];

export interface View {
  yaw: number;
  pitch: number;
}
export interface Seen {
  quad: Quad;
  /** Die Ecken auf dem Bild, von der Mitte der Figur aus. */
  on: [number, number][];
  depth: number;
  light: number;
}
/** So weit ist das Auge weg. */
const EYE = 90;
const SUN: Vec = [-0.3, -0.5, 0.81];

const mul = (a: number[], b: number[]) => [0, 1, 2].flatMap((r) => [0, 1, 2].map((c) => a[r * 3]! * b[c]! + a[r * 3 + 1]! * b[c + 3]! + a[r * 3 + 2]! * b[c + 6]!));

/** Was zu sehen ist, das Hinterste zuerst. */
export function scene(model: Model, { turn, moods }: Pose, view: View, slim: boolean): Seen[] {
  // Erst um die eigene Achse, dann nach vorn oder hinten gekippt.
  const space = mul(matrix([view.pitch, 0, 0]), matrix([0, view.yaw, 0]));
  // Je Teil eine Drehung und eine Verschiebung: Das rechnet sich einmal je Bild, nicht für jede Ecke.
  const bones = {} as Record<Bone, { m: number[]; by: Vec }>;
  for (const [bone, { pivot, to }] of Object.entries(joints(slim)) as [Bone, { pivot: Vec; to: Vec }][]) {
    const own = matrix(bone === 'wingL' ? [-15, 0, -15] : bone === 'wingR' ? [-15, 0, 15] : (turn[bone] ?? [0, 0, 0]));
    const off = times(own, to);
    const by = times(space, [off[0] + pivot[0], off[1] + pivot[1], off[2] + pivot[2]]);
    const m = mul(space, own);
    // Das Cape hängt mit der Außenseite nach hinten.
    bones[bone] = { m: bone === 'cape' ? mul(m, matrix([0, 180, 0])) : m, by };
  }
  const out: Seen[] = [];
  for (const quad of model) {
    if (quad.mood && !moods.has(quad.mood)) continue;
    const { m, by } = bones[quad.bone];
    const place = (v: Vec): Vec => {
      const p = times(m, v);
      return [p[0] + by[0], p[1] + by[1], p[2] + by[2]];
    };
    const normal = times(m, quad.normal);
    const first = place(quad.at[0]);
    // Von hinten sieht man eine Fläche nicht.
    if (normal[2] * EYE - normal[0] * first[0] - normal[1] * first[1] - normal[2] * first[2] <= 0) continue;
    const points = [first, place(quad.at[1]), place(quad.at[2]), place(quad.at[3])];
    const light = 0.66 + 0.5 * Math.max(0, normal[0] * SUN[0] + normal[1] * SUN[1] + normal[2] * SUN[2]);
    out.push({ quad, on: points.map(([x, y, z]) => [(x * EYE) / (EYE - z), (y * EYE) / (EYE - z)]), depth: (first[2] + points[1]![2] + points[2]![2] + points[3]![2]) / 4, light: Math.min(1, light) });
  }
  // Das Gemalte im Gesicht liegt zusammen: eines über dem anderen, auch wenn der Kopf schräg steht.
  const drawn = out.filter((s) => s.quad.mood);
  const front = Math.max(...drawn.map((s) => s.depth));
  for (const s of drawn) s.depth = front + (s.quad.lift ?? 0) * 0.01;
  return out.sort((a, b) => a.depth - b.depth);
}

const HEART = ['.##.##.', '#######', '#######', '.#####.', '..###..', '...#...'];
const FLIGHT: [number, number][] = [
  [-8, -5],
  [6, -8],
  [-2, -11],
  [11, -1],
];

/** Zeichnet die Figur um (x, y); `unit` ist ein Punkt des Skins in Bildpunkten. */
export function draw(ctx: CanvasRenderingContext2D, seen: Seen[], hearts: number[], x: number, y: number, unit: number) {
  ctx.imageSmoothingEnabled = false;
  for (const { quad, on, light } of seen) {
    const at = on.map(([a, b]) => [x + a * unit, y + b * unit] as const);
    const [cx, cy] = [(at[0]![0] + at[2]![0]) / 2, (at[0]![1] + at[2]![1]) / 2];
    // Ein Hauch größer, damit zwischen den Flächen nichts durchscheint.
    const p = at.map(([a, b]) => {
      const far = Math.hypot(a - cx, b - cy) || 1;
      return [a + ((a - cx) / far) * 0.7, b + ((b - cy) / far) * 0.7] as const;
    });
    if (quad.color) {
      const [r, g, b, a] = quad.color;
      ctx.fillStyle = `rgba(${Math.round(r * light)},${Math.round(g * light)},${Math.round(b * light)},${a / 255})`;
      ctx.beginPath();
      ctx.moveTo(p[0]![0], p[0]![1]);
      for (let n = 1; n < 4; n++) ctx.lineTo(p[n]![0], p[n]![1]);
      ctx.fill();
    } else if (quad.cut) {
      const { image, x: sx, y: sy, w, h } = quad.cut;
      ctx.save();
      ctx.transform(p[1]![0] - p[0]![0], p[1]![1] - p[0]![1], p[3]![0] - p[0]![0], p[3]![1] - p[0]![1], p[0]![0], p[0]![1]);
      ctx.drawImage(image, sx, sy, w, h, 0, 0, 1, 1);
      ctx.restore();
    }
  }
  hearts.forEach((way, n) => {
    if (way <= 0 || way >= 1) return;
    const out = 1 - (1 - way) ** 2;
    const size = unit * (0.25 + 0.4 * out);
    const [fx, fy] = FLIGHT[n % FLIGHT.length]!;
    ctx.globalAlpha = Math.min(1, way * 8, (1 - way) * 2.5);
    ctx.fillStyle = '#ff3b57';
    HEART.forEach((row, yy) => [...row].forEach((c, xx) => c === '#' && ctx.fillRect(x + fx * out * unit + (xx - 3.5) * size, y + (fy * out - 9.5) * unit + (yy - 3) * size, size + 0.4, size + 0.4)));
    ctx.globalAlpha = 1;
  });
}
