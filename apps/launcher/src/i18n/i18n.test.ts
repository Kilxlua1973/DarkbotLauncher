import { describe, expect, it } from 'vitest';
import { de } from './de';
import { en } from './en';
import { translate } from './index';

describe('i18n', () => {
  it('Englisch hat genau dieselben Schlüssel wie Deutsch', () => {
    expect(Object.keys(en).sort()).toEqual(Object.keys(de).sort());
  });
  it('fällt bei unbekannter Sprache auf Deutsch zurück', () => {
    expect(translate('fr' as never, 'nav.home')).toBe('Start');
  });
  it('setzt Platzhalter ein und lässt unbekannte stehen', () => {
    expect(translate('de', 'placeholder.phase', { phase: 3 })).toBe('Geplant in Phase 3.');
    expect(translate('en', 'placeholder.phase')).toBe('Planned for phase {phase}.');
  });
});
