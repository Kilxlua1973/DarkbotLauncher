// One instance's settings over the Rust backend. Rust checks every value again.
import { invoke } from '@tauri-apps/api/core';
import type { InstanceView } from './game';

export type QuickPlayTarget = { kind: 'world'; name: string } | { kind: 'server'; address: string } | { kind: 'realm'; id: string };
export type JavaChoice = { mode: 'auto' } | { mode: 'custom'; path: string };
export type LaunchBehaviorOverride = 'keepOpen' | 'minimize' | 'tray' | null;

export interface Instance {
  id: string;
  name: string;
  group: string | null;
  tags: string[];
  favorite: boolean;
  game: { minecraft: string; loader: { kind: string; version?: string } };
  java: JavaChoice;
  memory: { minMb: number; maxMb: number };
  jvmArgs: string[];
  env: Record<string, string>;
  resolution: { width: number; height: number; fullscreen: boolean } | null;
  account: string | null;
  linkedGameDir: string | null;
  /** Like `InstanceView.icon`. */
  icon?: string | null;
  launchBehavior: LaunchBehaviorOverride;
  quickPlay: QuickPlayTarget | null;
  /** The DarkBot menu in the game, where there is one (see `companionVersions`). */
  gameMenu: boolean;
  playtimeSecs: number;
  lastPlayedAt: number | null;
}

export interface SystemMemory {
  totalMb: number;
  recommended: { minMb: number; maxMb: number } | null;
}

export const getInstance = (id: string) => invoke<Instance>('instance_get', { id });
export const updateInstance = (id: string, patch: Partial<Instance>) => invoke<Instance>('instance_update', { id, patch });
/** `links`: linked folders in the instance that were not copied. */
export const duplicateInstance = (id: string) => invoke<{ name: string; links: string[] }>('instance_duplicate', { id });
/** `path`: where it really is (with `.zip`). `links`: linked folders that are not in the zip. */
export const exportInstance = (id: string, path: string) => invoke<{ path: string; links: string[] }>('instance_export', { id, path });
export const importInstance = (path: string) => invoke<InstanceView>('instance_import', { path });
export const openInstanceFolder = (id: string) => invoke<void>('instance_open_folder', { id });
export const createShortcut = (id: string) => invoke<string>('instance_shortcut', { id });
/** The Minecraft versions the DarkBot menu exists for (with Fabric or Quilt). */
export const companionVersions = () => invoke<string[]>('companion_versions');
/** Loaders that take our mod for the menu in the game. */
export const MENU_LOADERS = ['fabric', 'quilt'];
export const systemMemory = () => invoke<SystemMemory>('system_memory');

/** `-Xss1M "-Dname=a b"` → `['-Xss1M', '-Dname=a b']` (quotes group, like a shell, but nothing runs). */
export function splitArgs(text: string): string[] {
  const out: string[] = [];
  let cur = '';
  let quote: '"' | "'" | null = null;
  let has = false;
  for (const c of text) {
    if (quote) {
      if (c === quote) quote = null;
      else cur += c;
    } else if (c === '"' || c === "'") {
      quote = c;
      has = true;
    } else if (/\s/.test(c)) {
      if (has || cur) out.push(cur);
      cur = '';
      has = false;
    } else {
      cur += c;
      has = true;
    }
  }
  if (has || cur) out.push(cur);
  return out.filter((a) => a.length > 0);
}

/** Inverse of splitArgs: an argument with spaces or quotes is wrapped in the other quote kind. */
export function joinArgs(args: string[]): string {
  return args
    .map((a) => {
      if (!/[\s"']/.test(a)) return a;
      return a.includes('"') ? `'${a}'` : `"${a}"`;
    })
    .join(' ');
}

/** `KEY=VALUE` per line; empty lines and lines without `=` are ignored. */
export function parseEnv(text: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const line of text.split('\n')) {
    const i = line.indexOf('=');
    if (i <= 0) continue;
    const k = line.slice(0, i).trim();
    if (k) out[k] = line.slice(i + 1);
  }
  return out;
}

export function formatEnv(env: Record<string, string>): string {
  return Object.entries(env)
    .map(([k, v]) => `${k}=${v}`)
    .join('\n');
}

/** Same list as in Rust (dbl-instances): runs programs or code outside the game. */
export const DANGEROUS_JVM = [
  '@',
  '-javaagent',
  '-agentlib',
  '-agentpath',
  '-Xrun',
  '-XX:OnError',
  '-XX:OnOutOfMemoryError',
  '-XX:VMOptionsFile',
  '-XX:Flags',
  '-Xbootclasspath',
  '--patch-module',
  '--upgrade-module-path',
  '-Djava.ext.dirs',
  '-Djava.endorsed.dirs',
];
export const isDangerousArg = (a: string) => DANGEROUS_JVM.some((d) => a.startsWith(d));

/** Slider steps: 256 MB, at least 512, at most the computer's memory (or 64 GB). */
export function memoryRange(totalMb: number): { min: number; max: number } {
  const max = totalMb > 0 ? Math.min(64 * 1024, Math.floor(totalMb / 256) * 256) : 16 * 1024;
  return { min: 512, max: Math.max(512, max) };
}

export const minFor = (maxMb: number) => Math.max(512, Math.floor(maxMb / 4 / 256) * 256);
