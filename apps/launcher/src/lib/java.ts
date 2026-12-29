// Java runtimes over the Rust backend (`dbl-java`).
import { invoke } from '@tauri-apps/api/core';
import type { MessageKey } from '../i18n';
import { isCommandError } from './accounts';
import { isTauri } from './tauri';

export type JavaSource = 'mojang' | 'adoptium' | 'system' | 'custom';

/** A runtime installed by the launcher. */
export interface JavaView {
  major: number;
  version: string;
  source: JavaSource;
  path: string;
}

/** A Java found on this computer (checked by running it). */
export interface JavaInfo {
  path: string;
  version: string;
  major: number;
  vendor: string;
  arch: string;
}

export interface JavaList {
  installed: JavaView[];
  detected: JavaInfo[];
}

export async function listJava(): Promise<JavaList> {
  if (!isTauri()) return { installed: [], detected: [] };
  return invoke<JavaList>('java_list');
}

export const probeJava = (path: string) => invoke<JavaInfo>('java_probe', { path });

export const JAVA_ERROR_CODES = [
  'java_unavailable',
  'java_download_failed',
  'java_unsafe',
  'java_not_found',
  'java_broken',
  'java_io',
] as const;

/** Text key for a Java error from Rust, or `null` if it is no Java error. */
export function javaErrorKey(e: unknown): MessageKey | null {
  if (!isCommandError(e)) return null;
  return (JAVA_ERROR_CODES as readonly string[]).includes(e.code) ? (`javaError.${e.code}` as MessageKey) : null;
}
