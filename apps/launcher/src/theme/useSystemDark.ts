import { useEffect, useMemo, useState } from 'react';

/** Folgt dem hell/dunkel-Modus des Betriebssystems (für das Theme „System“). */
export function useSystemDark(): boolean {
  // Einmal erzeugen, sonst würde der Effekt bei jedem Neuzeichnen neu angemeldet.
  const query = useMemo(
    () => (typeof window !== 'undefined' && window.matchMedia ? window.matchMedia('(prefers-color-scheme: dark)') : null),
    [],
  );
  const [dark, setDark] = useState(query?.matches ?? true);
  useEffect(() => {
    if (!query) return;
    const onChange = (e: MediaQueryListEvent) => setDark(e.matches);
    query.addEventListener('change', onChange);
    return () => query.removeEventListener('change', onChange);
  }, [query]);
  return dark;
}
