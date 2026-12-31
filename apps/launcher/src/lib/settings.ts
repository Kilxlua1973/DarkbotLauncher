// Launcher settings (settings.json in the data folder) over the Rust backend.
import { invoke } from '@tauri-apps/api/core';
import type { Appearance } from '../stores/settings';
import { isTauri } from './tauri';

export type LaunchBehavior = 'keepOpen' | 'minimize' | 'tray';
export type UpdateMode = 'autoInstall' | 'notifyOnly' | 'off';
export type UpdateChannel = 'stable' | 'beta';

export interface LauncherSettings {
  language: 'de' | 'en';
  theme: string;
  /** #RRGGBB, null = the colors of the theme. */
  accentColor: string | null;
  appearance: Appearance;
  updates: { channel: UpdateChannel; mode: UpdateMode; checkIntervalMin: number };
  downloads: { parallel: number; speedLimitKbps: number | null; useMirrors: boolean };
  launchBehavior: LaunchBehavior;
  telemetryOptIn: boolean;
  discordRichPresence: boolean;
  accessibility: { highContrast: boolean; fontScale: number; reducedMotion: boolean };
  showOldVersions: boolean;
  showSnapshots: boolean;
}

export const SETTINGS_KEY = ['launcher-settings'] as const;

export async function getSettings(): Promise<LauncherSettings | null> {
  if (!isTauri()) return null;
  return invoke<LauncherSettings>('settings_get');
}

export async function settingsFileExisted(): Promise<boolean> {
  if (!isTauri()) return true;
  return invoke<boolean>('settings_file_existed');
}

type DeepPartial<T> = { [K in keyof T]?: T[K] extends object ? DeepPartial<T[K]> : T[K] };

/** Copies a picture for the start page into the launcher's folder. Answers its name for `appearance.background`. */
export const setBackground = (path: string) => invoke<string>('background_set', { path });

/** Changes only the given fields; Rust checks everything and saves. */
export const updateSettings = (patch: DeepPartial<LauncherSettings>) =>
  invoke<LauncherSettings>('settings_update', { patch });
