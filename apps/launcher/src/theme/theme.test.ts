import { describe, expect, it } from 'vitest';
import { readRepoFile } from '../test/repo';
import { contrast, PIXEL_ROLES, pixelColors } from './accent';
import { applyTheme } from './applyTheme';
import { BUILTIN_THEMES, THEME_ORDER, resolveTheme } from './themes';
import { COLOR_ROLES, cssVarName } from './tokens';

const prefs = { highContrast: false, fontScale: 1, reducedMotion: false };

describe('eingebaute Themes', () => {
  it('sind alle da (außer „system“, das kein eigenes JSON hat)', () => {
    expect(Object.keys(BUILTIN_THEMES).sort()).toEqual(THEME_ORDER.filter((t) => t !== 'system').sort());
  });

  it('haben jede Farbrolle als Hexfarbe – und keine unbekannte', () => {
    for (const theme of Object.values(BUILTIN_THEMES)) {
      expect(Object.keys(theme.colors).sort()).toEqual([...COLOR_ROLES].sort());
      for (const value of Object.values(theme.colors)) expect(value).toMatch(/^#[0-9A-Fa-f]{6}([0-9A-Fa-f]{2})?$/);
    }
  });

  it('Darkbot nutzt die Markenfarben', () => {
    const t = BUILTIN_THEMES.darkbot!;
    expect([t.colors.background, t.colors.primary, t.colors.accent]).toEqual(['#000000', '#A5122A', '#FF2D46']);
  });
});

it('styles.css startet mit den Farben des Darkbot-Themes, damit nichts aufblitzt', () => {
  const root = document.createElement('div');
  applyTheme(BUILTIN_THEMES.darkbot!, prefs, root);
  const styles = readRepoFile('apps/launcher/src/styles.css');
  const start = styles.slice(styles.indexOf(':root {'), styles.indexOf('}'));
  const colors = [...start.matchAll(/(--dbl-[a-z0-9-]+): (#[0-9a-f]{6});/g)];
  expect(colors).toHaveLength(COLOR_ROLES.length + 3 + PIXEL_ROLES.length);
  for (const [, name, value] of colors) expect(root.style.getPropertyValue(name!).toLowerCase(), name).toBe(value);
});

it('auf den Pixel-Flächen ist die Schrift in jedem Theme lesbar', () => {
  for (const theme of Object.values(BUILTIN_THEMES)) {
    const p = pixelColors(theme.colors);
    for (const area of ['btn2', 'nav', 'nav-end'] as const) expect(contrast(theme.colors.text, p[area]), `${theme.id} ${area}`).toBeGreaterThanOrEqual(4.5);
    // Die Kanten machen den Knopf: oben heller, unten dunkler als seine Fläche.
    expect(contrast(p['btn-light'], '#000000'), theme.id).toBeGreaterThan(contrast(theme.colors.primary, '#000000'));
    expect(contrast(p['btn-dark'], '#000000'), theme.id).toBeLessThan(contrast(theme.colors.primary, '#000000'));
    // Mit hohem Kontrast sind alle Kanten die Rahmenfarbe.
    expect(new Set([pixelColors(theme.colors, true).line, pixelColors(theme.colors, true)['btn2-light']])).toEqual(new Set([theme.colors.border]));
  }
});

describe('resolveTheme', () => {
  it('„system“ folgt dem Betriebssystem', () => {
    expect(resolveTheme('system', true).id).toBe('darkbot');
    expect(resolveTheme('system', false).id).toBe('hell');
  });
  it('unbekannte ID fällt auf Darkbot zurück', () => {
    expect(resolveTheme('gibt-es-nicht', true).id).toBe('darkbot');
  });
});

describe('applyTheme', () => {
  it('setzt alle CSS-Variablen sofort', () => {
    const root = document.createElement('div');
    applyTheme(BUILTIN_THEMES.nether!, prefs, root);
    expect(root.style.getPropertyValue('--dbl-primary')).toBe(BUILTIN_THEMES.nether!.colors.primary);
    expect(root.style.getPropertyValue(cssVarName('surfaceHover'))).toBe(BUILTIN_THEMES.nether!.colors.surfaceHover);
    expect(root.dataset.themeId).toBe('nether');
  });

  it('hoher Kontrast, Schriftgröße und weniger Bewegung', () => {
    const root = document.createElement('div');
    applyTheme(BUILTIN_THEMES.darkbot!, { highContrast: true, fontScale: 1.5, reducedMotion: true }, root);
    expect(root.style.getPropertyValue('--dbl-text')).toBe('#FFFFFF');
    expect(root.style.getPropertyValue('--dbl-font-size')).toBe('21px');
    expect(root.dataset.reducedMotion).toBe('true');
  });

  it('eine eigene Akzentfarbe gilt in jedem Theme, auch mit hohem Kontrast', () => {
    const root = document.createElement('div');
    applyTheme(BUILTIN_THEMES.wald!, { ...prefs, accentColor: '#EC4899' }, root);
    expect(root.style.getPropertyValue('--dbl-primary')).toBe('#EC4899');
    expect(root.style.getPropertyValue('--dbl-background')).toBe(BUILTIN_THEMES.wald!.colors.background);
    applyTheme(BUILTIN_THEMES.wald!, { ...prefs, accentColor: '#EC4899', highContrast: true }, root);
    expect(root.style.getPropertyValue('--dbl-primary')).toBe('#EC4899');
    expect(root.style.getPropertyValue('--dbl-text')).toBe('#FFFFFF');
    applyTheme(BUILTIN_THEMES.wald!, { ...prefs, accentColor: null }, root);
    expect(root.style.getPropertyValue('--dbl-primary')).toBe(BUILTIN_THEMES.wald!.colors.primary);
  });

  it('nutzt die mitgelieferte Schrift „Inter Variable“', () => {
    const root = document.createElement('div');
    applyTheme(BUILTIN_THEMES.darkbot!, prefs, root);
    expect(root.style.getPropertyValue('--dbl-font-family')).toBe('"Inter Variable", "Inter"');
  });

  it('Schrift: Überschriften in der Pixelschrift, sonst was gewählt ist', () => {
    const root = document.createElement('div');
    const fonts = (font: 'pixel' | 'system' | 'mono' | 'own', ownFont = '') => {
      applyTheme(BUILTIN_THEMES.darkbot!, { ...prefs, appearance: { font, ownFont, sidebarLabels: false } }, root);
      return ['--dbl-font-head', '--dbl-font-family'].map((name) => root.style.getPropertyValue(name));
    };
    expect(fonts('pixel')).toEqual(["'Darkblock'", '"Inter Variable", "Inter"']);
    expect(fonts('system')).toEqual(['system-ui', 'system-ui']);
    expect(fonts('own', 'Verdana')).toEqual(['"Verdana Variable", "Verdana"', '"Verdana Variable", "Verdana"']);
    // Noch kein Name: Es bleibt die normale.
    expect(fonts('own')[0]).toBe("'Darkblock'");
    expect(root.dataset.sidebarLabels).toBe('false');
  });

  it('CSS-Variablennamen passen zu Rust (kebab-case)', () => {
    expect(cssVarName('primaryText')).toBe('--dbl-primary-text');
    expect(cssVarName('textMuted')).toBe('--dbl-text-muted');
  });
});
