// Launcher updates (Rust: updater.rs). Installing never happens without the user's click,
// or when the launcher is closed anyway.
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { isTauri } from './tauri';

export type UpdateStatus =
  | { state: 'disabled' | 'idle' | 'checking' | 'upToDate' }
  | { state: 'available'; version: string; notes: string | null }
  | { state: 'downloading'; version: string; received: number; total: number | null }
  | { state: 'ready'; version: string; notes: string | null }
  | { state: 'error'; message: string };

export async function updateStatus(): Promise<UpdateStatus> {
  if (!isTauri()) return { state: 'disabled' };
  return invoke<UpdateStatus>('update_status');
}
/** Without `download` a new version is only shown, not loaded. */
export const checkForUpdate = (download: boolean) => invoke<void>('update_check', { download });
export const installUpdate = () => invoke<void>('update_install');
export async function whatsNew(): Promise<string | null> {
  if (!isTauri()) return null;
  return invoke<string | null>('update_whats_new');
}
export const onUpdateStatus = (cb: (s: UpdateStatus) => void): Promise<UnlistenFn> =>
  listen<UpdateStatus>('update-status', (e) => cb(e.payload));
