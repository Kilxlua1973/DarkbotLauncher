// Instances and the game start over the Rust backend (dbl-instances, dbl-launch).
// No token ever comes here: log lines are masked in Rust.
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { CommandError } from './accounts';
import { isTauri } from './tauri';

export interface InstanceView {
  id: string;
  name: string;
  minecraft: string;
  loader: string;
  /** Version of the mod loader (null for vanilla). */
  loaderVersion?: string | null;
  favorite: boolean;
  group: string | null;
  lastPlayedAt: number | null;
  playtimeSecs: number;
  /** Uses the game folder of another launcher. */
  linked?: boolean;
  running: boolean;
}

export interface InstancesView {
  instances: InstanceView[];
  broken: number;
}

export type LogStream = 'out' | 'err' | 'launcher';
export interface LogLine {
  stream: LogStream;
  text: string;
}

export type GameStatus = 'preparing' | 'java' | 'running';

export interface Finding {
  code: string;
  detail: string | null;
}

export interface GameExit {
  instanceId: string;
  code: number | null;
  secs: number;
  stoppedByUser: boolean;
  findings: Finding[];
  error: CommandError | null;
  /** File name of this run's log; null if the start failed before the game ran. */
  log: string | null;
}

/** A start that failed, or a crash. */
export const endedBadly = (e: GameExit) => !e.stoppedByUser && (e.error != null || e.code !== 0);

export const INSTANCES_KEY = ['instances'] as const;

export async function listInstances(): Promise<InstancesView> {
  if (!isTauri()) return { instances: [], broken: 0 };
  return invoke<InstancesView>('instances_list');
}

/** Mod loaders that can be chosen for a new instance (more come later). */
export type LoaderKind = 'fabric' | 'quilt';
export interface NewLoader {
  kind: LoaderKind;
  version: string;
}

/** Display names of the loaders as Rust names them (`dbl_core::instance::Loader`, kebab-case). */
export const LOADER_NAMES: Record<string, string> = {
  fabric: 'Fabric',
  'legacy-fabric': 'Legacy Fabric',
  quilt: 'Quilt',
  forge: 'Forge',
  'neo-forge': 'NeoForge',
  // instance_get / import use serde's kebab-case, the instance list its own short names.
  optifine: 'OptiFine',
  'opti-fine': 'OptiFine',
  liteloader: 'LiteLoader',
  'lite-loader': 'LiteLoader',
};

/** Loaders that start already. Instances with another one only come from an import. */
export const STARTABLE_LOADERS = ['vanilla', 'fabric', 'quilt'];
export const canStart = (i: { loader: string }) => STARTABLE_LOADERS.includes(i.loader);

export const createInstance = (name: string, version: string, loader?: NewLoader) =>
  invoke<InstanceView>('instance_create', { name, version, loader: loader ?? null });
export const deleteInstance = (id: string) => invoke<void>('instance_delete', { id });
/** Files are missing: it is new, or its download was cancelled. */
export const needsFiles = (id: string) => invoke<boolean>('instance_needs_files', { id });
export const launchGame = (id: string) => invoke<void>('game_launch', { id });
export const stopGame = (id: string) => invoke<void>('game_stop', { id });
export const runningGames = () => invoke<string[]>('game_running');
/** A start from the tray or a shortcut that failed (given out once); no id: the instance is gone. */
export const failedStart = () => invoke<{ instanceId: string | null; error: CommandError } | null>('game_failed_start');
export const uploadLog = (id: string, log: string) => invoke<string>('game_log_upload', { id, log });
export const openLogPage = (url: string) => invoke<void>('game_log_open', { url });

export interface GameEventHandlers {
  log: (e: { instanceId: string; lines: LogLine[] }) => void;
  status: (e: { instanceId: string; status: GameStatus; offline: boolean }) => void;
  exited: (e: GameExit) => void;
  /** Ask {@link failedStart} what happened. */
  startFailed: () => void;
  instancesChanged: () => void;
}

export async function listenGameEvents(h: GameEventHandlers): Promise<UnlistenFn> {
  const stops = await Promise.all([
    listen<{ instanceId: string; lines: LogLine[] }>('game-log', (e) => h.log(e.payload)),
    listen<{ instanceId: string; status: GameStatus; offline: boolean }>('game-status', (e) => h.status(e.payload)),
    listen<GameExit>('game-exited', (e) => h.exited(e.payload)),
    listen('game-start-failed', () => h.startFailed()),
    listen('instances-changed', () => h.instancesChanged()),
  ]);
  return () => stops.forEach((s) => s());
}

/** Crash codes from Rust (dbl-launch crash::ALL_CODES); each has a cause and a fix text. */
export const CRASH_CODES = [
  'OUT_OF_MEMORY',
  'HEAP_TOO_LARGE',
  'WRONG_JAVA',
  'BAD_JVM_ARGUMENT',
  'MISSING_MOD',
  'GRAPHICS_DRIVER',
  'XRANDR_MISSING',
  'NATIVES',
  'JVM_CRASH',
  'UNKNOWN_CRASH',
] as const;

/** Missing files, or a version file that is broken or does not belong there: installing the
 * instance again (version, loader profile, Java) repairs all of them. */
export const REPAIRABLE = ['LAUNCH_NOT_INSTALLED', 'LAUNCH_BAD_VERSION', 'LAUNCH_UNSAFE'];

/** Error codes of the launch commands that have their own text. */
export const LAUNCH_ERROR_CODES = [
  'busy',
  'unknown_version',
  'LAUNCH_NOT_INSTALLED',
  'LAUNCH_BAD_VERSION',
  'LAUNCH_UNSAFE',
  'LAUNCH_IO',
  'LAUNCH_SPAWN',
  'LAUNCH_WRONG_JAVA',
  'LOG_UPLOAD_FAILED',
  'LOG_NOT_FOUND',
  'GAME_RUNNING',
  'LOADER_UNSUPPORTED',
  'LOADER_FAILED',
  'LOADER_UNSAFE',
  'LOADER_NOT_AVAILABLE',
  'DOWNLOAD_RUNNING',
  'ROSETTA_MISSING',
  'SHORTCUT_FAILED',
  'SETTINGS_INVALID',
  'SETTINGS_IO',
  'UPDATE_FAILED',
  'UPDATE_DISABLED',
  'UPDATE_GAME_RUNNING',
  'INSTANCE_NOT_FOUND',
  'INSTANCE_INVALID',
  'INSTANCE_IO',
  'INSTANCE_SOURCE_MISSING',
  'INSTANCE_LINK_MISSING',
  'INSTANCE_BUSY',
  'INSTANCE_BAD_FOLDER',
  'INSTANCE_BAD_ZIP',
  'INSTANCE_EXPORT_INSIDE',
  'INSTANCE_NO_SPACE',
  'INSTANCE_IN_USE',
  'INSTANCE_COPY',
  'DELETE_FAILED',
  'IMPORT_RUNNING',
  'IMPORT_COPY_ONLY',
] as const;
