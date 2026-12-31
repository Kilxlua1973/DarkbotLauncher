import { invoke } from '@tauri-apps/api/core';
import { isTauri } from './tauri';

export type StorageKey = 'versions' | 'libraries' | 'assets' | 'java' | 'instances' | 'cache' | 'logs' | 'trash';
export interface StorageItem {
  key: StorageKey;
  bytes: number;
}

export interface StorageView {
  items: StorageItem[];
  /** The whole data folder, also what is not listed. */
  total: number;
}

export async function storageUsage(): Promise<StorageView> {
  if (!isTauri()) return { items: [], total: 0 };
  return invoke<StorageView>('storage_usage');
}
/** Opens the launcher's data folder in the file manager. */
export const openDataFolder = () => invoke<void>('storage_open_folder');
export const clearCache = () => invoke<void>('storage_clear_cache');
export const emptyTrash = () => invoke<void>('storage_empty_trash');

export function formatBytes(b: number): string {
  if (b < 1024 * 1024) return `${Math.max(0, Math.round(b / 1024))} KB`;
  if (b < 1024 * 1024 * 1024) return `${(b / 1024 / 1024).toLocaleString('de-DE', { maximumFractionDigits: 0 })} MB`;
  return `${(b / 1024 / 1024 / 1024).toLocaleString('de-DE', { maximumFractionDigits: 1 })} GB`;
}
