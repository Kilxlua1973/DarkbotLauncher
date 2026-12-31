import { describe, expect, it } from 'vitest';

const pages = import.meta.glob<string>('./*.tsx', { query: '?raw', import: 'default', eager: true });

describe('pages', () => {
  // Labels only for screen readers have an absolute position. In a scroll area that is not
  // positioned itself they lie far below the window: then the whole launcher scrolls away and
  // leaves an empty window.
  it('every scroll area holds its hidden labels', () => {
    const areas = Object.entries(pages).flatMap(([file, text]) =>
      [...text.matchAll(/className="([^"]*\boverflow-auto\b[^"]*)"/g)].map((m) => ({ file, classes: m[1]!.split(' ') })),
    );
    expect(areas.map((a) => a.file).sort()).toEqual(['./DarkBot.tsx', './Home.tsx', './Instances.tsx', './Settings.tsx', './Settings.tsx', './Settings.tsx']);
    for (const { file, classes } of areas) expect(classes, file).toContain('relative');
  });
});
