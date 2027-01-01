// Aus einem Bild wird ein Cape. Minecraft will alles auf einem Blatt mit 64 × 32 Punkten (oder einem
// Vielfachen davon): außen, innen, die Kanten und daneben die Flügel der Elytren.

/** Ein Bereich auf dem Blatt: x, y, Breite, Höhe. */
export type Area = readonly [number, number, number, number];
const OUTSIDE: Area = [1, 1, 10, 16];
const INSIDE: Area = [12, 1, 10, 16];
/** Alles, was zum Cape gehört, samt Kanten. Minecraft malt es undurchsichtig. */
const CAPE: Area = [0, 0, 22, 17];
/** Alles, was zu den Flügeln gehört. */
const WINGS: Area = [22, 0, 24, 22];
/** Ein Flügel von innen und von außen; den anderen spiegelt das Spiel. */
const WING_IN: Area = [24, 2, 10, 20];
const WING_OUT: Area = [36, 2, 10, 20];
/** Oben auf dem Flügel und seine beiden Seiten, soweit sie nicht abgeschrägt sind. */
const EDGES: readonly Area[] = [
  [24, 0, 10, 2],
  [22, 2, 2, 14],
  [34, 2, 2, 17],
];

/** So werden fertige Capes herumgereicht. Die kleineren Blätter lassen nur weg, was leer ist. */
const SHEETS = [
  [64, 32],
  [46, 22],
  [22, 17],
] as const;
/** Feiner als 1024 × 512 sieht im Spiel niemand mehr. */
const FINEST = 16;

export interface Sheet {
  size: readonly [number, number];
  /** So viele Bildpunkte hat ein Punkt des Blattes. */
  scale: number;
}

/** Hat das Bild die Maße eines fertigen Capes? */
export function sheetOf(width: number, height: number): Sheet | null {
  const size = SHEETS.find(([w, h]) => width > 0 && width % w === 0 && height * w === width * h);
  return size ? { size, scale: width / size[0] } : null;
}

/** So fein muss ein Blatt sein, auf dessen Außenseite ein Bild dieser Breite passt. */
export const scaleFor = (across: number) => [1, 2, 4, 8].find((s) => s * 10 >= across) ?? FINEST;

export type Fit = 'fill' | 'whole';

/** Welcher Ausschnitt eines Bildes wohin kommt. `from` in Bildpunkten, `to` in Punkten des Blattes. */
export function place(width: number, height: number, [x, y, w, h]: Area, fit: Fit): { from: Area; to: Area } {
  if (fit === 'fill') {
    const cut = Math.min(width / w, height / h);
    return { from: [(width - cut * w) / 2, (height - cut * h) / 2, cut * w, cut * h], to: [x, y, w, h] };
  }
  const k = Math.min(w / width, h / height);
  const [tw, th] = [width * k, height * k];
  return { from: [0, 0, width, height], to: [x + (w - tw) / 2, y + (h - th) / 2, tw, th] };
}

export interface Design {
  /** Das Bild ist schon ein fertiges Blatt; sonst kommt es auf die Außenseite. */
  ready: boolean;
  fit: Fit;
  /** Für innen, die Kanten und alles Durchsichtige. */
  color: string;
  /** Das Bild auch auf die Flügel. Ein fertiges Blatt bringt sie selbst mit oder hat keine. */
  wings: boolean;
}

export interface Drawn {
  /** Das Blatt als Adresse, zum Ansehen. */
  url: string;
  /** Dasselbe als base64, zum Speichern. */
  data: string;
  wings: boolean;
}

function paper(width: number, height: number): CanvasRenderingContext2D {
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext('2d', { willReadFrequently: true });
  if (!ctx) throw new Error('canvas');
  ctx.imageSmoothingQuality = 'high';
  return ctx;
}

const png = (ctx: CanvasRenderingContext2D) => {
  const url = ctx.canvas.toDataURL('image/png');
  return { url, data: url.replace(/^data:image\/png;base64,/, '') };
};

/** `source` als `data:`-Adresse. */
export async function openPicture(source: string): Promise<HTMLImageElement> {
  const image = new Image();
  image.src = source;
  await image.decode();
  if (image.naturalWidth === 0) throw new Error('empty');
  return image;
}

/** Ein fertiges Blatt ist da leer, wo Minecraft nichts hernimmt. Ein Foto mit denselben Maßen nicht. */
export function looksReady(image: HTMLImageElement): boolean {
  const sheet = sheetOf(image.naturalWidth, image.naturalHeight);
  if (!sheet) return false;
  const [w, h] = sheet.size;
  if (w !== 64) return true;
  const ctx = paper(w, h);
  ctx.drawImage(image, 0, 0, w, h);
  const spare = [ctx.getImageData(47, 0, 17, 32).data, ctx.getImageData(0, 23, 47, 9).data];
  const [r = 0, g = 0, b = 0] = spare[0] ?? [];
  // Durchsichtig, oder überall dieselbe Farbe (ein JPG kennt nichts Durchsichtiges).
  return spare.every((data) => {
    for (let i = 0; i < data.length; i += 4) {
      if ((data[i + 3] ?? 0) < 16) continue;
      if (Math.abs((data[i] ?? 0) - r) + Math.abs((data[i + 1] ?? 0) - g) + Math.abs((data[i + 2] ?? 0) - b) > 24) return false;
    }
    return true;
  });
}

/** Die mittlere Farbe des Bildes, etwas dunkler: So fallen die Kanten nicht auf. */
export function edgeColor(image: HTMLImageElement): string {
  const ctx = paper(16, 16);
  ctx.drawImage(image, 0, 0, 16, 16);
  const { data } = ctx.getImageData(0, 0, 16, 16);
  const sum = [0, 0, 0];
  let all = 0;
  for (let i = 0; i < data.length; i += 4) {
    const a = data[i + 3] ?? 0;
    all += a;
    sum.forEach((_, n) => (sum[n] = (sum[n] ?? 0) + (data[i + n] ?? 0) * a));
  }
  const byte = (v: number) => Math.round(all ? (v / all) * 0.7 : 20).toString(16).padStart(2, '0');
  return `#${sum.map(byte).join('')}`;
}

/** Unten läuft ein Flügel schmal zu. `outer`: auf dieser Seite liegt seine äußere Kante. */
function wingShape(ctx: CanvasRenderingContext2D, [x, y, w, h]: Area, outer: 'left' | 'right') {
  const at = (dx: number, dy: number) => ctx.lineTo(outer === 'left' ? x + dx : x + w - dx, y + dy);
  ctx.beginPath();
  at(0, 0);
  at(w, 0);
  at(w, 14);
  at(4, h);
  at(3, h);
  at(0, 17);
  ctx.closePath();
}

export function drawCape(image: HTMLImageElement, design: Design): Drawn {
  const [width, height] = [image.naturalWidth, image.naturalHeight];
  const sheet = design.ready ? sheetOf(width, height) : null;
  const across = design.fit === 'fill' ? Math.min(width, (height * 10) / 16) : width;
  const scale = sheet ? Math.min(sheet.scale, FINEST) : scaleFor(across);
  const ctx = paper(64 * scale, 32 * scale);
  // Ab hier in Punkten des Blattes.
  ctx.scale(scale, scale);
  ctx.fillStyle = design.color;
  ctx.fillRect(...CAPE);
  if (sheet) {
    ctx.imageSmoothingEnabled = sheet.scale > scale;
    ctx.drawImage(image, 0, 0, ...sheet.size);
    const [x, y, w, h] = WINGS;
    const { data } = ctx.getImageData(x * scale, y * scale, w * scale, h * scale);
    return { ...png(ctx), wings: data.some((v, n) => n % 4 === 3 && v > 127) };
  }
  // Kleine Pixelbilder bleiben scharf.
  ctx.imageSmoothingEnabled = across > 10 * scale;
  const put = (area: Area) => {
    const { from, to } = place(width, height, area, design.fit);
    ctx.drawImage(image, ...from, ...to);
  };
  put(OUTSIDE);
  if (design.wings) {
    for (const edge of EDGES) ctx.fillRect(...edge);
    for (const [area, outer] of [[WING_IN, 'right'], [WING_OUT, 'left']] as [Area, 'left' | 'right'][]) {
      ctx.save();
      wingShape(ctx, area, outer);
      ctx.clip();
      ctx.fillRect(...area);
      put(area);
      ctx.restore();
    }
  }
  return { ...png(ctx), wings: design.wings };
}

/** Ein leeres Blatt, auf dem steht, was wohin gehört. Auf dem kleinen ist nur Platz für die Farben. */
export function drawTemplate(scale: number, words: { outside: string; inside: string; wingOut: string; wingIn: string }): string {
  const ctx = paper(64 * scale, 32 * scale);
  const parts: [Area, string, string?][] = [
    [CAPE, '#FF7186'],
    [OUTSIDE, '#C6183A', words.outside],
    [INSIDE, '#5C0C18', words.inside],
    [[24, 0, 20, 2], '#C9C0C3'],
    [[22, 2, 24, 20], '#C9C0C3'],
    [WING_IN, '#3A3336', words.wingIn],
    [WING_OUT, '#6F666A', words.wingOut],
  ];
  for (const [area, color, word] of parts) {
    const [x, y, w, h] = [area[0] * scale, area[1] * scale, area[2] * scale, area[3] * scale] as const;
    ctx.fillStyle = color;
    ctx.fillRect(x, y, w, h);
    if (!word || scale < 8) continue;
    ctx.fillStyle = '#FFFFFF';
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.font = `${1.4 * scale}px Inter, sans-serif`;
    ctx.fillText(word, x + w / 2, y + h / 2, w - scale);
  }
  return png(ctx).data;
}
