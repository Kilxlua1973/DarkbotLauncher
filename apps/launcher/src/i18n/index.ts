// Kleines, eigenes i18n: Wörterbuch je Sprache + Platzhalter {name}. Reicht für Deutsch/Englisch
// und lässt sich jederzeit gegen eine Bibliothek tauschen, ohne die Aufrufer zu ändern.
import { useSettings, type Language } from '../stores/settings';
import { de, type MessageKey } from './de';
import { en } from './en';

export const MESSAGES: Record<Language, Record<MessageKey, string>> = { de, en };

export function translate(lang: Language, key: MessageKey, vars: Record<string, string | number> = {}): string {
  // Unbekannte Sprache (z. B. alter oder manipulierter Speicher) → Deutsch statt Absturz.
  const text = MESSAGES[lang]?.[key] ?? de[key];
  return text.replace(/\{(\w+)\}/g, (m, name: string) => (name in vars ? String(vars[name]) : m));
}

/** Hook: `const t = useT(); t('nav.home')` */
export function useT() {
  const lang = useSettings((s) => s.language);
  return (key: MessageKey, vars?: Record<string, string | number>) => translate(lang, key, vars);
}

export type { MessageKey };
