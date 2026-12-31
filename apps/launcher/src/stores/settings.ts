// Anzeige-Einstellungen. Vorläufig im Browser-Speicher; sobald das Rust-Modul für
// settings.json steht, lädt und speichert dieser Store über Tauri-Befehle.
import { create } from 'zustand';
import { createJSONStorage, persist } from 'zustand/middleware';
import { isAccentColor } from '../theme/accent';

export type Language = 'de' | 'en';
/** `pixel`: Überschriften und Knöpfe in unserer Pixelschrift, `own`: eine Schrift dieses Computers. */
export const FONTS = ['pixel', 'system', 'mono', 'own'] as const;
export type FontChoice = (typeof FONTS)[number];
export const EFFECTS = ['none', 'sparks', 'snow'] as const;
export type Effect = (typeof EFFECTS)[number];

/** Aussehen über Theme und Akzentfarbe hinaus. */
export interface Appearance {
  font: FontChoice;
  ownFont: string;
  /** Eigenes Bild der Startseite (Dateiname), leer = das mitgelieferte. */
  background: string;
  effect: Effect;
  figureMoves: boolean;
  sidebarLabels: boolean;
}
export const APPEARANCE: Appearance = { font: 'pixel', ownFont: '', background: '', effect: 'sparks', figureMoves: true, sidebarLabels: true };

export interface SettingsState {
  language: Language;
  themeId: string;
  /** Eigene Akzentfarbe (#RRGGBB), null = die Farben des Themes. */
  accentColor: string | null;
  highContrast: boolean;
  reducedMotion: boolean;
  /** 1 = normal, 0.8 bis 1.6 (wie in Rust geprüft). */
  fontScale: number;
  appearance: Appearance;
  setLanguage: (l: Language) => void;
  setTheme: (id: string) => void;
  setAccentColor: (color: string | null) => void;
  setHighContrast: (v: boolean) => void;
  setReducedMotion: (v: boolean) => void;
  setFontScale: (v: number) => void;
  setAppearance: (change: Partial<Appearance>) => void;
}

export const clampFontScale = (v: number) =>
  Number.isFinite(v) ? Math.min(1.6, Math.max(0.8, Math.round(v * 10) / 10)) : 1;

const LANGUAGES: readonly Language[] = ['de', 'en'];

/** Nur, was in Schriftnamen vorkommt (wie in Rust geprüft): Der Name landet im Stil der Seite. */
export const fontName = (v: string) => v.replace(/[^\p{L}\p{N} -]/gu, '').slice(0, 64);

function sanitizeAppearance(raw: unknown): Appearance {
  const r = (raw && typeof raw === 'object' ? raw : {}) as Record<string, unknown>;
  const flag = (v: unknown, or: boolean) => (typeof v === 'boolean' ? v : or);
  return {
    font: FONTS.find((f) => f === r.font) ?? APPEARANCE.font,
    ownFont: typeof r.ownFont === 'string' ? fontName(r.ownFont) : '',
    background: typeof r.background === 'string' && /^[a-zA-Z0-9.-]{1,64}$/.test(r.background) ? r.background : '',
    effect: EFFECTS.find((e) => e === r.effect) ?? APPEARANCE.effect,
    figureMoves: flag(r.figureMoves, true),
    sidebarLabels: flag(r.sidebarLabels, true),
  };
}

/** Gespeicherte Werte nie blind übernehmen: alles prüfen, Unbekanntes verwerfen. */
export function sanitizeSettings(raw: unknown): Partial<SettingsState> {
  if (!raw || typeof raw !== 'object') return {};
  const r = raw as Record<string, unknown>;
  const out: Partial<SettingsState> = {};
  if (typeof r.language === 'string' && LANGUAGES.includes(r.language as Language)) out.language = r.language as Language;
  if (typeof r.themeId === 'string' && /^[a-z0-9-]{1,48}$/.test(r.themeId)) out.themeId = r.themeId;
  if (r.accentColor === null || isAccentColor(r.accentColor)) out.accentColor = r.accentColor;
  if (typeof r.highContrast === 'boolean') out.highContrast = r.highContrast;
  if (typeof r.reducedMotion === 'boolean') out.reducedMotion = r.reducedMotion;
  if (typeof r.fontScale === 'number') out.fontScale = clampFontScale(r.fontScale);
  if (r.appearance !== undefined) out.appearance = sanitizeAppearance(r.appearance);
  return out;
}

export const useSettings = create<SettingsState>()(
  persist(
    (set) => ({
      language: 'de',
      themeId: 'darkbot',
      accentColor: null,
      highContrast: false,
      reducedMotion: false,
      fontScale: 1,
      appearance: APPEARANCE,
      setLanguage: (language) => set({ language }),
      setTheme: (themeId) => set({ themeId }),
      setAccentColor: (accentColor) => set({ accentColor }),
      setHighContrast: (highContrast) => set({ highContrast }),
      setReducedMotion: (reducedMotion) => set({ reducedMotion }),
      setFontScale: (v) => set({ fontScale: clampFontScale(v) }),
      setAppearance: (change) => set((s) => ({ appearance: sanitizeAppearance({ ...s.appearance, ...change }) })),
    }),
    {
      name: 'dbl-settings',
      storage: createJSONStorage(() => localStorage),
      version: 1,
      merge: (persisted, current) => ({ ...current, ...sanitizeSettings(persisted) }),
    },
  ),
);
