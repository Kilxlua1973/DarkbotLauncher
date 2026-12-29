// Zugang zum Rust-Backend. Läuft die Oberfläche ohne Tauri (z. B. `pnpm dev` im Browser),
// gibt es Ersatzwerte, damit man das Design auch ohne Desktop-Build ansehen kann.
import { invoke } from '@tauri-apps/api/core';
import { APP_NAME, APP_ID, LEGAL_NOTICE_DE } from '../brand';

export interface AppInfo {
  name: string;
  id: string;
  version: string;
  legalNotice: string;
  userAgent: string;
}

export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function getAppInfo(): Promise<AppInfo> {
  if (isTauri()) return invoke<AppInfo>('app_info');
  return {
    name: APP_NAME,
    id: APP_ID,
    version: __APP_VERSION__,
    legalNotice: LEGAL_NOTICE_DE,
    userAgent: `DarkbotLauncher/${__APP_VERSION__} (browser-vorschau)`,
  };
}
