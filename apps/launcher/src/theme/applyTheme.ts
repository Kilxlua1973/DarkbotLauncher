// Setzt ein Theme als CSS-Variablen auf <html>. Wechsel ist sofort sichtbar, ohne Neustart.
import { panelColors, PIXEL_ROLES, pixelColors, withAccent } from './accent';
import type { Appearance } from '../stores/settings';
import { COLOR_ROLES, cssVarName, type Theme } from './tokens';

export interface DisplayPrefs {
  highContrast: boolean;
  fontScale: number;
  reducedMotion: boolean;
  /** Eigene Akzentfarbe (#RRGGBB). Ohne sie gelten die Farben des Themes. */
  accentColor?: string | null;
  appearance?: Pick<Appearance, 'font' | 'ownFont' | 'sidebarLabels'>;
}

/** Werte für hohen Kontrast: klare Kanten, reines Weiß/Schwarz für Text. */
function contrastOverrides(theme: Theme): Partial<Record<(typeof COLOR_ROLES)[number], string>> {
  return theme.base === 'dark'
    ? { text: '#FFFFFF', textMuted: '#E5E5E5', border: '#FFFFFF' }
    : { text: '#000000', textMuted: '#1F1F1F', border: '#000000' };
}

/**
 * Mitgelieferte Schriften (@fontsource-variable) melden sich als „<Name> Variable“ an.
 * Darum zuerst die variable Fassung, dann der normale Name (falls lokal installiert).
 * Der Name ist in Rust auf Buchstaben, Ziffern, Leerzeichen und - geprüft.
 */
export function fontStack(family: string): string {
  const clean = family.replace(/[^\p{L}\p{N} -]/gu, '');
  return `"${clean} Variable", "${clean}"`;
}

/** Schrift für Überschriften und Knöpfe, und die für alles andere. */
function fonts(theme: Theme, look: DisplayPrefs['appearance']): [head: string, text: string] {
  const standard = fontStack(theme.font.family);
  if (look?.font === 'system') return ['system-ui', 'system-ui'];
  if (look?.font === 'mono') return ['ui-monospace, monospace', 'ui-monospace, monospace'];
  if (look?.font === 'own' && look.ownFont.trim()) return [fontStack(look.ownFont.trim()), fontStack(look.ownFont.trim())];
  return ["'Darkblock'", standard];
}

export function applyTheme(theme: Theme, prefs: DisplayPrefs, root: HTMLElement = document.documentElement): void {
  const own = prefs.accentColor ? withAccent(theme, prefs.accentColor, prefs.highContrast) : theme;
  const colors = { ...own.colors, ...(prefs.highContrast ? contrastOverrides(theme) : {}) };
  for (const role of COLOR_ROLES) root.style.setProperty(cssVarName(role), colors[role]);
  const { panel, panelHead, panelActive } = panelColors(colors, prefs.highContrast);
  root.style.setProperty('--dbl-panel', panel);
  root.style.setProperty('--dbl-panel-head', panelHead);
  root.style.setProperty('--dbl-panel-active', panelActive);
  const pixel = pixelColors(colors, prefs.highContrast);
  for (const role of PIXEL_ROLES) root.style.setProperty(`--dbl-${role}`, pixel[role]);
  root.style.setProperty('--dbl-radius', `${theme.radius}px`);
  root.style.setProperty('--dbl-font-size', `${Math.round(theme.font.size * prefs.fontScale)}px`);
  const [head, text] = fonts(theme, prefs.appearance);
  root.style.setProperty('--dbl-font-head', head);
  root.style.setProperty('--dbl-font-family', text);
  root.dataset.themeId = theme.id;
  root.dataset.themeBase = theme.base;
  root.dataset.layout = theme.layout.variant;
  root.dataset.sidebar = theme.layout.sidebar;
  root.dataset.sidebarLabels = String(prefs.appearance?.sidebarLabels ?? true);
  root.dataset.glass = String(theme.glass);
  // Bewegung aus, wenn der Nutzer, das Theme oder das Betriebssystem es wünscht (CSS prüft Letzteres).
  root.dataset.reducedMotion = String(prefs.reducedMotion || !theme.animations);
  root.style.colorScheme = theme.base;
}
