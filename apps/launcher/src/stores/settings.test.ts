import { describe, expect, it } from 'vitest';
import { clampFontScale, sanitizeSettings } from './settings';

describe('gespeicherte Einstellungen', () => {
  it('verwirft unbekannte Sprache, kaputte Theme-ID und fremde Felder', () => {
    expect(sanitizeSettings({ language: 'fr', themeId: '../x', evil: true, highContrast: 'ja' })).toEqual({});
  });
  it('übernimmt gültige Werte und begrenzt die Schriftgröße', () => {
    expect(sanitizeSettings({ language: 'en', themeId: 'ozean', fontScale: 9, reducedMotion: true })).toEqual({
      language: 'en',
      themeId: 'ozean',
      fontScale: 1.6,
      reducedMotion: true,
    });
    expect(sanitizeSettings(null)).toEqual({});
    // Die Farbe landet in einer CSS-Variablen: nur genau #RRGGBB, sonst die Farben des Themes.
    expect(sanitizeSettings({ accentColor: '#EC4899' })).toEqual({ accentColor: '#EC4899' });
    expect(sanitizeSettings({ accentColor: null })).toEqual({ accentColor: null });
    for (const accentColor of ['pink', '#fff', '#EC4899FF', 'url(x)', 5]) expect(sanitizeSettings({ accentColor })).toEqual({});
    expect(clampFontScale(Number.NaN)).toBe(1);
  });
});
