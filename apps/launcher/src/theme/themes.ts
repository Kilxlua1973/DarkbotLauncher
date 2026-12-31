// Eingebaute Themes: dieselben JSON-Dateien wie in Rust (resources/themes/).
import type { Theme } from './tokens';

const files = import.meta.glob<Theme>('../../../../resources/themes/*.json', { eager: true, import: 'default' });

/** Reihenfolge wie im Auftrag; `system` folgt dem Betriebssystem. */
export const THEME_ORDER = ['darkbot', 'violett', 'hell', 'system', 'amoled', 'nether', 'end', 'ozean', 'wald'] as const;
export type BuiltinThemeId = (typeof THEME_ORDER)[number];

export const BUILTIN_THEMES: Record<string, Theme> = Object.fromEntries(
  Object.values(files).map((t) => [t.id, t]),
);

/** Welches echte Theme gilt? `system` → darkbot (dunkel) oder hell. Unbekannt → darkbot. */
export function resolveTheme(id: string, systemPrefersDark: boolean): Theme {
  const realId = id === 'system' ? (systemPrefersDark ? 'darkbot' : 'hell') : id;
  const theme = BUILTIN_THEMES[realId] ?? BUILTIN_THEMES.darkbot;
  if (!theme) throw new Error('Eingebautes Theme „darkbot“ fehlt (resources/themes).');
  return theme;
}
