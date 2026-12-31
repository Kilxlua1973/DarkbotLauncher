import { describe, expect, it } from 'vitest';
import { ACCENT_PRESETS, contrast, hsvToRgb, isAccentColor, mix, panelColors, parseHex, rgbToHsv, toHex, withAccent } from './accent';
import { BUILTIN_THEMES } from './themes';

const EXTREMES = ['#000000', '#FFFFFF', '#FF0000', '#00FF00', '#0000FF', '#FFFF00', '#00FFFF', '#FF00FF', '#808080', '#130F20', '#777777'];
const COLORS = [...ACCENT_PRESETS.map((p) => p.hex), ...EXTREMES];

describe('Farben umrechnen', () => {
  it('liest, was jemand tippt, und verwirft den Rest', () => {
    expect(parseHex('#ec4899')).toEqual({ r: 236, g: 72, b: 153 });
    expect(parseHex(' EC4899 ')).toEqual({ r: 236, g: 72, b: 153 });
    expect(parseHex('#e49')).toEqual({ r: 238, g: 68, b: 153 });
    for (const bad of ['', '#', '#ec48', '#ec48999', 'rot', '#ec489g', 'url(#fff)']) expect(parseHex(bad), bad).toBeNull();
  });

  it('gespeichert wird nur die lange Form', () => {
    expect(isAccentColor('#EC4899')).toBe(true);
    for (const bad of ['#e49', 'EC4899', '#EC4899FF', null, 5]) expect(isAccentColor(bad), String(bad)).toBe(false);
  });

  it('kommt über Farbton, Sättigung und Helligkeit genau wieder heraus', () => {
    for (let n = 0; n < 0xffffff; n += 4099) {
      const color = { r: n >> 16, g: (n >> 8) & 255, b: n & 255 };
      expect(hsvToRgb(rgbToHsv(color))).toEqual(color);
    }
    expect(rgbToHsv({ r: 236, g: 72, b: 153 }).h).toBeCloseTo(330.4, 1);
    expect(toHex(hsvToRgb({ h: 360, s: 1, v: 1 }))).toBe('#FF0000');
  });

  it('mischt und misst wie im Browser', () => {
    expect(mix('#000000', '#FFFFFF', 0.5)).toBe('#808080');
    expect(contrast('#000000', '#FFFFFF')).toBeCloseTo(21, 5);
    expect(contrast('#777777', '#FFFFFF')).toBeCloseTo(4.48, 2);
  });
});

describe('eigene Akzentfarbe', () => {
  it('jede Vorlage gibt es nur einmal', () => {
    expect(new Set(ACCENT_PRESETS.map((p) => p.hex)).size).toBe(16);
    expect(new Set(ACCENT_PRESETS.map((p) => p.name)).size).toBe(16);
    expect(ACCENT_PRESETS.every((p) => isAccentColor(p.hex))).toBe(true);
  });

  it('nimmt genau die gewählte Farbe und lässt den Rest des Themes in Ruhe', () => {
    const old = BUILTIN_THEMES.wald!;
    const { colors } = withAccent(old, '#ec4899');
    expect(colors.primary).toBe('#EC4899');
    for (const role of ['background', 'text', 'textMuted', 'danger', 'success', 'warning'] as const) expect(colors[role]).toBe(old.colors[role]);
    expect(BUILTIN_THEMES.wald!.colors.primary).toBe('#15803D');
  });

  it('bleibt in jedem Theme mit jeder Farbe lesbar', () => {
    for (const theme of Object.values(BUILTIN_THEMES)) {
      for (const color of COLORS) {
        for (const high of [false, true]) {
          const { colors: c } = withAccent(theme, color, high);
          const p = panelColors(c, high);
          const where = `${theme.id} ${color} ${high ? 'high contrast' : ''}`;
          const at = (writing: string, area: string) => contrast(writing, area);
          expect(at(c.primaryText, c.primary), `button ${where}`).toBeGreaterThanOrEqual(4.5);
          expect(at(c.primaryText, c.primaryHover), `button hover ${where}`).toBeGreaterThanOrEqual(4.5);
          expect(c.primaryHover, `hover ${where}`).not.toBe(c.primary);
          for (const area of [c.background, c.surface, c.surfaceHover, p.panel, p.panelHead, p.panelActive]) {
            expect(at(c.text, area), `text on ${area} ${where}`).toBeGreaterThanOrEqual(high ? 7 : 4.5);
            if (area !== p.panelActive) expect(at(c.accent, area), `accent on ${area} ${where}`).toBeGreaterThanOrEqual(high ? 7 : 4.5);
          }
          expect(at(c.accent, p.panelActive), `icon ${where}`).toBeGreaterThanOrEqual(3);
          for (const area of [c.surface, c.surfaceHover, p.panel]) {
            const before = Math.min(4.5, ...[theme.colors.background, theme.colors.surface, theme.colors.surfaceHover].map((a) => at(c.textMuted, a)));
            expect(at(c.textMuted, area), `muted on ${area} ${where}`).toBeGreaterThanOrEqual(before);
          }
        }
      }
    }
  });

  it('das Fenster ist auch ohne eigene Farbe lesbar', () => {
    for (const theme of Object.values(BUILTIN_THEMES)) {
      const p = panelColors(theme.colors);
      expect(contrast(theme.colors.textMuted, p.panel), theme.id).toBeGreaterThanOrEqual(4.5);
      for (const area of [p.panel, p.panelHead, p.panelActive]) expect(contrast(theme.colors.text, area), theme.id).toBeGreaterThanOrEqual(7);
      for (const area of [p.panel, p.panelHead]) expect(contrast(theme.colors.accent, area), theme.id).toBeGreaterThanOrEqual(4.5);
      expect(contrast(theme.colors.accent, p.panelActive), theme.id).toBeGreaterThanOrEqual(3);
      // Man sieht, welcher Bereich links gewählt ist.
      expect(contrast(p.panel, p.panelActive), theme.id).toBeGreaterThanOrEqual(1.1);
    }
  });
});
