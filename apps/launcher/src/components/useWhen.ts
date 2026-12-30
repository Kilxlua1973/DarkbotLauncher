import { useSettings } from '../stores/settings';

/** Unix-Sekunden als Uhrzeit; an einem anderen Tag mit Datum. */
export function useWhen(): (seconds: number) => string {
  const lang = useSettings((s) => s.language);
  return (seconds) => {
    const date = new Date(seconds * 1000);
    const today = date.toDateString() === new Date().toDateString();
    return date.toLocaleString(lang, today ? { timeStyle: 'short' } : { dateStyle: 'medium', timeStyle: 'short' });
  };
}
