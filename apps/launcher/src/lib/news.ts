// Was in dieser Version neu ist: der oberste fertige Abschnitt im CHANGELOG des Repos.
import changelog from '../../../../CHANGELOG.md?raw';

/** Version und Punkte des ersten Abschnitts mit einer Nummer („Unveröffentlicht“ zählt nicht), als einfacher Text. */
export function newest(text: string): { version: string; points: string[] } {
  const section = text.split(/^## /m).find((s) => /^\d/.test(s)) ?? '';
  return {
    version: section.split(/\s/, 1)[0]!,
    points: section
      .split(/^- /m)
      .slice(1)
      .map((p) => p.split('\n\n', 1)[0]!.replace(/`/g, '').replace(/\s+/g, ' ').trim()),
  };
}

export const NEWS = newest(changelog);
