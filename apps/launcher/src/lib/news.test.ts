import { expect, it } from 'vitest';
import { NEWS, newest } from './news';

it('takes the points of the newest finished version as plain text', () => {
  const text = `# Changelog

## Unveröffentlicht

- noch nicht

## 0.2.0 – 2027-01-05

Kurz gesagt.

- Import mit \`Prism\`, auch von
  einer zweiten Platte.
- Zweiter Punkt - mit Strich.

Noch nicht dabei: Forge.

## 0.1.0 – erste Version

- alt
`;
  expect(newest(text)).toEqual({ version: '0.2.0', points: ['Import mit Prism, auch von einer zweiten Platte.', 'Zweiter Punkt - mit Strich.'] });
});

it('the real changelog has something to show', () => {
  expect(NEWS.version).toMatch(/^\d+\.\d+\.\d+/);
  expect(NEWS.points.length).toBeGreaterThan(0);
});
