import { useEffect, useRef } from 'react';

/**
 * Für einen Bereich mit `tabIndex={-1}`: Verschwindet mit einer Änderung von `watch` der eben benutzte
 * Knopf, geht der Fokus hierher. Sonst fingen Tastatur und Vorleser wieder oben auf der Seite an.
 */
export function useRefocus(watch: string | number | boolean) {
  const area = useRef<HTMLElement>(null);
  const before = useRef(watch);
  useEffect(() => {
    if (before.current === watch) return;
    before.current = watch;
    if (document.activeElement === document.body) area.current?.focus({ preventScroll: true });
  }, [watch]);
  return area;
}
