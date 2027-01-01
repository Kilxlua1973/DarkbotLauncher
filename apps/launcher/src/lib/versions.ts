// Minecraft-Versionen und Downloads über das Rust-Backend.
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { LoaderKind } from './game';
import type { JavaView } from './java';
import { isTauri } from './tauri';

export type VersionKind = 'release' | 'snapshot' | 'old_beta' | 'old_alpha' | 'other';

export interface VersionInfo {
  id: string;
  kind: VersionKind;
  releaseTime: string;
}

export interface VersionsView {
  latestRelease: string;
  versions: VersionInfo[];
}

export interface DownloadProgress {
  /** `game` = Minecraft files, `java` = the Java runtime afterwards, `loader` = Forge or NeoForge
   * builds its files on this computer, `mods` = mods and packs */
  phase?: 'game' | 'java' | 'loader' | 'mods';
  totalFiles: number;
  doneFiles: number;
  failedFiles: number;
  totalBytes: number;
  doneBytes: number;
}

export interface InstallResult {
  version: string;
  javaMajor: number | null;
  /** The Java that is ready for this version. */
  java?: JavaView | null;
  downloaded: number;
  skipped: number;
  bytes: number;
}

export const PROGRESS_EVENT = 'download-progress';
export const FINISHED_EVENT = 'download-finished';

export async function listVersions(snapshots: boolean, old: boolean): Promise<VersionsView | null> {
  if (!isTauri()) return null;
  return invoke<VersionsView>('versions_list', { snapshots, old });
}

export const installVersion = (version: string) => invoke<InstallResult>('version_install', { version });
/** Everything an instance needs: its version, its mod loader, Java. */
export const installInstance = (id: string) => invoke<InstallResult>('instance_install', { id });

export interface LoaderVersion {
  version: string;
  stable: boolean;
  /** Forge names one for many Minecraft versions. */
  recommended?: boolean;
}

/** No pre-release part (`0.30.0-beta.2`); a build part (`0.10.6+build.214`) does not count. */
export function isStableVersion(version: string): boolean {
  return !(version.split('+')[0] ?? '').includes('-');
}

/** Default loader version: the one its makers recommend, else the newest stable one, else the newest. */
export function defaultLoaderVersion(list: LoaderVersion[]): string {
  return (list.find((v) => v.recommended) ?? list.find((v) => v.stable) ?? list[0])?.version ?? '';
}

/** Loader versions for a Minecraft version, newest first. */
export const listLoaderVersions = (kind: LoaderKind, minecraft: string) =>
  invoke<LoaderVersion[]>('loader_versions', { kind, minecraft });
export const cancelInstall = () => invoke<void>('version_install_cancel');

export function onProgress(cb: (p: DownloadProgress) => void): Promise<UnlistenFn> {
  return listen<DownloadProgress>(PROGRESS_EVENT, (e) => cb(e.payload));
}

/** The install run in Rust has ended (also after an error or cancel). */
export function onFinished(cb: () => void): Promise<UnlistenFn> {
  return listen(FINISHED_EVENT, () => cb());
}

/** 0–100, auf ganze Prozent; ohne bekannte Gesamtgröße nach Dateien. */
export function percent(p: DownloadProgress): number {
  if (p.totalBytes > 0) return Math.min(100, Math.floor((p.doneBytes / p.totalBytes) * 100));
  if (p.totalFiles > 0) return Math.min(100, Math.floor((p.doneFiles / p.totalFiles) * 100));
  return 0;
}

export function formatMB(bytes: number): string {
  return (bytes / 1_000_000).toLocaleString('de-DE', { minimumFractionDigits: 1, maximumFractionDigits: 1 });
}
