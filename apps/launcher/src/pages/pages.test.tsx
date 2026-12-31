import { describe, expect, it } from 'vitest';

const files = import.meta.glob<string>(['../**/*.tsx', '!../**/*.test.tsx'], { query: '?raw', import: 'default', eager: true });

describe('pages', () => {
  // Labels only for screen readers have an absolute position. In a scroll area that is not
  // positioned itself they lie far below the window: then the whole launcher scrolls away and
  // leaves an empty window.
  it('every scroll area holds its hidden labels', () => {
    const areas = Object.entries(files).flatMap(([file, text]) =>
      [...text.matchAll(/className=(?:"([^"]*)"|\{`([^`]*)`\})/g)].map((m) => ({ file, classes: (m[1] ?? m[2] ?? '').split(/\s+/) })).filter((a) => a.classes.some((c) => /(^|:)'?overflow-(y-)?auto'?$/.test(c))),
    );
    expect(areas.length).toBeGreaterThan(8);
    for (const { file, classes } of areas) expect(classes.some((c) => c === 'relative' || c === 'fixed'), `${file}: ${classes.join(' ')}`).toBe(true);
  });
});
