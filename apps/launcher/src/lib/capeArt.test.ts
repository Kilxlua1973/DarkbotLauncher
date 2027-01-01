import { describe, expect, it } from 'vitest';
import { place, scaleFor, sheetOf } from './capeArt';

describe('sheetOf', () => {
  it('kennt die üblichen Maße und ihre Vielfachen', () => {
    expect(sheetOf(64, 32)).toEqual({ size: [64, 32], scale: 1 });
    expect(sheetOf(2048, 1024)).toEqual({ size: [64, 32], scale: 32 });
    expect(sheetOf(46, 22)).toEqual({ size: [46, 22], scale: 1 });
    expect(sheetOf(184, 88)).toEqual({ size: [46, 22], scale: 4 });
    expect(sheetOf(22, 17)).toEqual({ size: [22, 17], scale: 1 });
  });
  it.each([
    [0, 0],
    [64, 64],
    [1920, 1080],
    [100, 50],
  ])('%i × %i ist kein fertiges Cape', (w, h) => expect(sheetOf(w, h)).toBeNull());
});

it('zeichnet so fein, wie das Bild es hergibt, aber nie feiner als 1024 × 512', () => {
  expect([1, 10, 11, 40, 41, 90, 5000].map(scaleFor)).toEqual([1, 1, 2, 4, 8, 16, 16]);
});

describe('place', () => {
  const area = [1, 1, 10, 16] as const;
  it('füllt die Fläche und schneidet links und rechts gleich viel ab', () => {
    expect(place(320, 160, area, 'fill')).toEqual({ from: [110, 0, 100, 160], to: [1, 1, 10, 16] });
  });
  it('schneidet ein hohes Bild oben und unten ab', () => {
    expect(place(100, 320, area, 'fill')).toEqual({ from: [0, 80, 100, 160], to: [1, 1, 10, 16] });
  });
  it('zeigt das ganze Bild, in der Mitte', () => {
    expect(place(200, 100, area, 'whole')).toEqual({ from: [0, 0, 200, 100], to: [1, 6.5, 10, 5] });
  });
});
