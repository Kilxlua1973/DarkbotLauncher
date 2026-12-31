import { render } from '@testing-library/react';
import { expect, it } from 'vitest';
import { readRepoFile } from '../../test/repo';
import { Flag, SettingsIcon, type SettingsIconName } from './SettingsIcon';

it('jedes Symbol ist ein volles Raster aus 12 × 12 Pixeln', () => {
  const source = readRepoFile('apps/launcher/src/components/settings/SettingsIcon.tsx');
  const icons = [...source.slice(0, source.indexOf('} as const')).matchAll(/^ {2}(\w+): \[(.*)\],$/gm)];
  expect(icons.length).toBeGreaterThan(15);
  for (const [, name, rows] of icons) {
    const grid = [...rows!.matchAll(/'([.#]*)'/g)].map((m) => m[1]!);
    expect(grid, name).toHaveLength(12);
    expect(grid.every((row) => row.length === 12), name).toBe(true);
    const { container, unmount } = render(<SettingsIcon name={name as SettingsIconName} />);
    const pixels = [...container.querySelector('path')!.getAttribute('d')!.matchAll(/h(\d+)v/g)].reduce((sum, m) => sum + Number(m[1]), 0);
    expect(pixels, name).toBe(grid.join('').replaceAll('.', '').length);
    unmount();
  }
});

it('die Flaggen haben keine Lücken', () => {
  for (const language of ['de', 'en'] as const) {
    const { container, unmount } = render(<Flag language={language} />);
    const parts = [...container.querySelectorAll('rect')];
    expect(parts.reduce((sum, r) => sum + Number(r.getAttribute('width')), 0)).toBe(12 * 9);
    expect(parts.every((r) => r.getAttribute('fill'))).toBe(true);
    unmount();
  }
});
