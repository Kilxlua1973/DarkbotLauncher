// Anzeige-Einstellungen. Vorläufig im Browser-Speicher; sobald das Rust-Modul für
// settings.json steht, lädt und speichert dieser Store über Tauri-Befehle.
import { create } from 'zustand';
import { createJSONStorage, persist } from 'zustand/middleware';
import { isAccentColor } from '../theme/accent';

export type Language = 'de' | 'en';

export interface SettingsState {
  language: Language;
  themeId: string;
  /** Eigene Akzentfarbe (#RRGGBB), null = die Farben des Themes. */
  accentColor: string | null;
  highContrast: boolean;
  reducedMotion: boolean;
  /** 1 = normal, 0.8 bis 1.6 (wie in Rust geprüft). */
  fontScale: number;
  setLanguage: (l: Language) => void;
  setTheme: (id: string) => void;
  setAccentColor: (color: string | null) => void;
  setHighContrast: (v: boolean) => void;
  setReducedMotion: (v: boolean) => void;
  setFontScale: (v: number) => void;
}

export const clampFontScale = (v: number) =>
  Number.isFinite(v) ? Math.min(1.6, Math.max(0.8, Math.round(v * 10) / 10)) : 1;

const LANGUAGES: readonly Language[] = ['de', 'en'];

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
      setLanguage: (language) => set({ language }),
      setTheme: (themeId) => set({ themeId }),
      setAccentColor: (accentColor) => set({ accentColor }),
      setHighContrast: (highContrast) => set({ highContrast }),
      setReducedMotion: (reducedMotion) => set({ reducedMotion }),
      setFontScale: (v) => set({ fontScale: clampFontScale(v) }),
    }),
    {
      name: 'dbl-settings',
      storage: createJSONStorage(() => localStorage),
      version: 1,
      merge: (persisted, current) => ({ ...current, ...sanitizeSettings(persisted) }),
    },
  ),
);
