// Dateien, die man ins Fenster zieht. Den Pfad kennt nur Tauri, die Seite selbst bekommt ihn nicht.
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { useEffect, useRef, useState } from 'react';
import { isTauri } from '../lib/tauri';

/** Antwort: Werden gerade Dateien über das Fenster gezogen? */
export function useFileDrop(onFiles: (paths: string[]) => void, active = true): boolean {
  const [over, setOver] = useState(false);
  const handler = useRef(onFiles);
  handler.current = onFiles;
  useEffect(() => {
    if (!active || !isTauri()) return;
    let stop: (() => void) | undefined;
    let alive = true;
    getCurrentWebview()
      .onDragDropEvent(({ payload }) => {
        if (!alive) return;
        // Beim Ziehen von Text oder Bildern in der Seite selbst sind es keine Dateien.
        if (payload.type === 'enter') setOver(payload.paths.length > 0);
        if (payload.type === 'leave' || payload.type === 'drop') setOver(false);
        if (payload.type === 'drop' && payload.paths.length > 0) handler.current(payload.paths);
      })
      .then((fn) => {
        if (alive) stop = fn;
        else fn();
      })
      .catch(() => undefined);
    return () => {
      alive = false;
      setOver(false);
      stop?.();
    };
  }, [active]);
  return over;
}
