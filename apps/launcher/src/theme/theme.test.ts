import { describe, expect, it } from 'vitest';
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
    expect([t.colors.background, t.colors.primary, t.colors.accent]).toEqual(['#130F20', '#7C3AED', '#22D3EE']);
  });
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

  it('nutzt die mitgelieferte Schrift „Inter Variable“', () => {
    const root = document.createElement('div');
    applyTheme(BUILTIN_THEMES.darkbot!, prefs, root);
    expect(root.style.getPropertyValue('--dbl-font-family')).toBe('"Inter Variable", "Inter"');
  });

  it('CSS-Variablennamen passen zu Rust (kebab-case)', () => {
    expect(cssVarName('primaryText')).toBe('--dbl-primary-text');
    expect(cssVarName('textMuted')).toBe('--dbl-text-muted');
  });
});
