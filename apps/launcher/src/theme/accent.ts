// Eigene Akzentfarbe: rechnet aus einer einzigen Farbe alle Rollen aus, die zu ihr gehören.
// Nur reine Funktionen, damit ein Test jede Farbe in jedem Theme auf Lesbarkeit prüfen kann.
import type { MessageKey } from '../i18n/de';
import type { ColorRole, Theme } from './tokens';

export interface Rgb {
  r: number;
  g: number;
  b: number;
}

/** Farbton 0 bis 360, Sättigung und Helligkeit 0 bis 1. */
export interface Hsv {
  h: number;
  s: number;
  v: number;
}

export const ACCENT_PRESETS: readonly { hex: string; name: MessageKey }[] = [
  { hex: '#06B6D4', name: 'color.cyan' },
  { hex: '#3B82F6', name: 'color.blue' },
  { hex: '#A855F7', name: 'color.purple' },
  { hex: '#8B5CF6', name: 'color.violet' },
  { hex: '#EC4899', name: 'color.pink' },
  { hex: '#10B981', name: 'color.emerald' },
  { hex: '#22C55E', name: 'color.green' },
  { hex: '#14B8A6', name: 'color.teal' },
  { hex: '#F97316', name: 'color.orange' },
  { hex: '#F59E0B', name: 'color.amber' },
  { hex: '#EF4444', name: 'color.red' },
  { hex: '#F43F5E', name: 'color.rose' },
  { hex: '#6366F1', name: 'color.indigo' },
  { hex: '#64748B', name: 'color.slate' },
  { hex: '#8B9DC3', name: 'color.steel' },
  { hex: '#6B7280', name: 'color.gray' },
];

/** So steht die Farbe in den Einstellungen (Rust prüft dasselbe). */
export const isAccentColor = (v: unknown): v is string => typeof v === 'string' && /^#[0-9a-f]{6}$/i.test(v);

/** Versteht auch, was jemand von Hand tippt: „ec4899“ ohne Raute und die Kurzform „#e49“. */
export function parseHex(text: string): Rgb | null {
  const digits = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(text.trim())?.[1];
  if (!digits) return null;
  const full = digits.length === 3 ? [...digits].map((c) => c + c).join('') : digits;
  const n = Number.parseInt(full, 16);
  return { r: n >> 16, g: (n >> 8) & 255, b: n & 255 };
}

export const toHex = ({ r, g, b }: Rgb): string =>
  `#${[r, g, b].map((v) => Math.min(255, Math.max(0, Math.round(v))).toString(16).padStart(2, '0')).join('')}`.toUpperCase();

export function rgbToHsv({ r, g, b }: Rgb): Hsv {
  const max = Math.max(r, g, b);
  const span = max - Math.min(r, g, b);
  let h = 0;
  if (span > 0) {
    if (max === r) h = ((g - b) / span) % 6;
    else if (max === g) h = (b - r) / span + 2;
    else h = (r - g) / span + 4;
    h = (h * 60 + 360) % 360;
  }
  return { h, s: max === 0 ? 0 : span / max, v: max / 255 };
}

export function hsvToRgb({ h, s, v }: Hsv): Rgb {
  const part = (n: number) => {
    const k = (n + h / 60) % 6;
    return Math.round((v - v * s * Math.max(0, Math.min(k, 4 - k, 1))) * 255);
  };
  return { r: part(5), g: part(3), b: part(1) };
}

/** Farbe aus einem Theme. Eine Deckkraft am Ende (#RRGGBBAA) zählt hier nicht. */
const rgb = (hex: string): Rgb => parseHex(hex.slice(0, 7)) ?? { r: 0, g: 0, b: 0 };

/** Wie `color-mix(in srgb, …)`: `share` 0 = `a`, 1 = `b`. */
export function mix(a: string, b: string, share: number): string {
  const [x, y] = [rgb(a), rgb(b)];
  return toHex({ r: x.r + (y.r - x.r) * share, g: x.g + (y.g - x.g) * share, b: x.b + (y.b - x.b) * share });
}

function luminance(hex: string): number {
  const { r, g, b } = rgb(hex);
  const [lr, lg, lb] = [r, g, b].map((v) => {
    const c = v / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  }) as [number, number, number];
  return 0.2126 * lr + 0.7152 * lg + 0.0722 * lb;
}

/** Kontrast nach WCAG, 1 bis 21. Für normalen Text braucht es mindestens 4,5. */
export function contrast(a: string, b: string): number {
  const [x, y] = [luminance(a), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

const READABLE = 4.5;
/** Für Symbole und Linien reicht weniger. */
const VISIBLE = 3;

/** Färbt eine Fläche ein, aber nur so weit, dass jede dieser Schriftfarben darauf lesbar bleibt
 * (und ein Symbol in der Farbe `icon` zu sehen). */
function tint(area: string, color: string, share: number, writing: string[], icon?: string): string {
  const fits = (c: string, tinted: string, enough: number) => contrast(c, tinted) >= Math.min(enough, contrast(c, area));
  for (let part = share; part > 0.005; part -= 0.02) {
    const tinted = mix(area, color, part);
    if (writing.every((w) => fits(w, tinted, READABLE)) && (!icon || fits(icon, tinted, VISIBLE))) return tinted;
  }
  return area;
}

/** Das Theme mit einer eigenen Akzentfarbe. Hintergrund, Schrift und Meldungsfarben bleiben, wie sie sind. */
export function withAccent(theme: Theme, color: string, highContrast = false): Theme {
  const old = theme.colors;
  const primary = toHex(rgb(color));
  const primaryText = contrast(primary, '#FFFFFF') >= READABLE ? '#FFFFFF' : '#000000';
  // Beim Überfahren weg von der Schriftfarbe. Ganz schwarze und weiße Knöpfe können nur zurück.
  const away = primaryText === '#FFFFFF' ? '#000000' : '#FFFFFF';
  const further = mix(primary, away, 0.14);
  const primaryHover = contrast(primary, further) > 1.05 ? further : mix(primary, primaryText, 0.14);

  const writing = [old.text, old.textMuted];
  const surface = highContrast ? old.surface : tint(old.surface, primary, 0.06, writing);
  const surfaceHover = highContrast ? old.surfaceHover : tint(old.surfaceHover, primary, 0.12, writing);

  // Als Schrift, Rahmen und Tastaturfokus muss die Farbe überall zu sehen sein: heller oder dunkler, bis es passt.
  const toward = theme.base === 'dark' ? '#FFFFFF' : '#000000';
  const enough = highContrast ? 7 : READABLE;
  let accent = primary;
  for (let part = 0.05; part <= 1 && [old.background, surface, surfaceHover].some((area) => contrast(accent, area) < enough); part += 0.05)
    accent = mix(primary, toward, part);

  const border = highContrast ? old.border : mix(old.border, accent, 0.28);
  return { ...theme, colors: { ...old, surface, surfaceHover, border, primary, primaryHover, primaryText, accent } };
}

/** Flächen des Einstellungsfensters: der Hintergrund des Themes, getönt mit seiner Hauptfarbe. */
export function panelColors(c: Record<ColorRole, string>, highContrast = false): { panel: string; panelHead: string; panelActive: string } {
  if (highContrast) return { panel: c.background, panelHead: c.surface, panelActive: c.surfaceHover };
  const panel = tint(c.background, c.primary, 0.07, [c.text, c.textMuted, c.accent]);
  return {
    panel,
    panelHead: tint(c.background, c.primary, 0.28, [c.text, c.accent]),
    // Steht hinter dem gewählten Bereich und in Knöpfen: Schrift in Textfarbe, nur das Symbol im Akzent.
    panelActive: tint(panel, c.primary, 0.24, [c.text], c.accent),
  };
}

/** Kanten der Pixel-Knöpfe, feine Linien und getönte Flächen, ausgerechnet aus den Farben des Themes. */
export const PIXEL_ROLES = [
  'btn-light',
  'btn-dark',
  'btn2',
  'btn2-light',
  'btn2-side',
  'btn2-dark',
  'line',
  'field-line',
  'nav',
  'nav-end',
  'picture',
] as const;
export type PixelRole = (typeof PIXEL_ROLES)[number];

export function pixelColors(c: Record<ColorRole, string>, highContrast = false): Record<PixelRole, string> {
  const { h, s, v } = rgbToHsv(rgb(c.primary));
  const share = (part: number) => mix(c.background, c.primary, part);
  const edge = (color: string) => (highContrast ? c.border : color);
  return {
    'btn-light': edge(toHex(hsvToRgb({ h, s: s * 0.83, v: Math.min(1, v + 0.23) }))),
    'btn-dark': edge(toHex(hsvToRgb({ h, s, v: v * 0.52 }))),
    btn2: highContrast ? c.background : tint(c.surface, c.primary, 0.05, [c.text]),
    'btn2-light': edge(share(0.62)),
    'btn2-side': edge(share(0.43)),
    'btn2-dark': edge(share(0.28)),
    line: edge(mix(c.background, c.accent, 0.18)),
    'field-line': edge(mix(c.background, c.text, 0.22)),
    nav: highContrast ? c.surfaceHover : tint(c.background, c.primary, 0.45, [c.text]),
    'nav-end': highContrast ? c.surfaceHover : tint(c.background, c.primary, 0.16, [c.text]),
    picture: highContrast ? c.background : share(0.13),
  };
}
