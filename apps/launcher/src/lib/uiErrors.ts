// Fehler der Oberfläche ins Protokoll des Launchers. Sonst weiß hinterher niemand, warum ein Klick nichts tat.
import { invoke } from '@tauri-apps/api/core';
import { isTauri } from './tauri';

/** So viele je Start: Ein Fehler, der sich dauernd wiederholt, soll das Protokoll nicht füllen. */
const MOST = 20;

function describe(e: unknown): string {
  if (e instanceof Error) return e.stack?.includes(e.message) ? e.stack : `${e.name}: ${e.message} ${e.stack ?? ''}`;
  if (typeof e === 'object') return JSON.stringify(e);
  return String(e);
}

export function logUiErrors(target: Window = window): void {
  if (!isTauri()) return;
  let left = MOST;
  const send = (e: unknown) => {
    if (left-- > 0) invoke('ui_error', { message: describe(e) }).catch(() => undefined);
  };
  target.addEventListener('error', (e) => send(e.error ?? e.message));
  target.addEventListener('unhandledrejection', (e) => send(e.reason));
}
