// Instances from other launchers over the Rust backend (dbl-import finds them, dbl-instances
// copies or links them).
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

/** Names as the launchers write them themselves (the same in every language). */
export const LAUNCHER_NAMES = {
  minecraft: 'Minecraft Launcher',
  prism: 'Prism Launcher',
  polymc: 'PolyMC',
  multimc: 'MultiMC',
  curseforge: 'CurseForge',
  modrinth: 'Modrinth App',
  atlauncher: 'ATLauncher',
  gdlauncher: 'GDLauncher',
  ftb: 'FTB App',
} as const;
export type LauncherId = keyof typeof LAUNCHER_NAMES;

/** Something to know before importing (see `Hint` in dbl-import). */
export const HINTS = ['loaderUnknown', 'gameModified', 'secondLoader', 'sharedFolder'] as const;
/** Why something cannot be imported (see `Why` in dbl-import). */
export const REASONS = ['unreadable', 'versionUnknown', 'folderMissing', 'openOnce'] as const;

export interface FoundInstance {
  id: string;
  launcher: LauncherId;
  name: string;
  group: string | null;
  minecraft: string;
  loader: string;
  lastPlayedAt: number | null;
  hints: (typeof HINTS)[number][];
  folder: string;
}

export interface ScanResult {
  found: FoundInstance[];
  problems: { launcher: LauncherId; name: string; why: (typeof REASONS)[number] }[];
}

export interface ImportProgress {
  phase: 'counting' | 'copying';
  index: number;
  count: number;
  name: string;
  doneBytes: number;
  totalBytes: number;
}

export interface ImportResult {
  /** `links`: linked folders in there that were not copied. */
  imported: { id: string; name: string; loader: string; links: string[] }[];
  failed: { name: string; code: string; path: string | null }[];
  cancelled: boolean;
  /** Bytes; then nothing was copied. */
  noSpace: { needed: number; free: number } | null;
}

/** Without a folder: the usual places of all launchers. */
export const scanImports = (folder: string | null) => invoke<ScanResult>('import_scan', { folder });
/** `link`: use the folders of the other launcher instead of copying them. */
export const runImport = (ids: string[], link: boolean) => invoke<void>('import_run', { ids, link });
export const cancelImport = () => invoke<void>('import_cancel');

/** Links that were left out, for a message; the first ones are enough to understand it. */
export const nameLinks = (links: string[]) => links.slice(0, 10).join(', ') + (links.length > 10 ? ' …' : '');

export async function listenImportEvents(h: {
  progress: (p: ImportProgress) => void;
  finished: (r: ImportResult) => void;
}): Promise<UnlistenFn> {
  const stops = await Promise.all([
    listen<ImportProgress>('import-progress', (e) => h.progress(e.payload)),
    listen<ImportResult>('import-finished', (e) => h.finished(e.payload)),
  ]);
  return () => stops.forEach((s) => s());
}
