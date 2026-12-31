// Accounts via the Rust backend. Tokens never arrive here: the UI only sees safe data.
// Nothing from this file is persisted in localStorage, Zustand persistence or the query cache.
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { isTauri } from './tauri';

export type AccountStatus = 'ready' | 'needs_login';
export type LoginStep = 'waiting_for_browser' | 'waiting_for_code' | 'xbox_live' | 'minecraft' | 'profile';

export interface AccountSummary {
  id: string;
  mcUuid: string;
  name: string;
  skinUrl: string | null;
  skinModel: 'classic' | 'slim';
  capeUrl: string | null;
  status: AccountStatus;
  active: boolean;
  lastVerifiedAt: number | null;
  canPlayOffline: boolean;
}

export interface AccountsView {
  /** Are logins kept across restarts (system keychain available)? */
  persistent: boolean;
  /** Desktop app (false in the browser preview). */
  desktop: boolean;
  accounts: AccountSummary[];
}

/** Error from Rust: stable code (translated in the UI), retry flag, safe detail. */
export interface CommandError {
  code: string;
  message: string;
  retryable?: boolean;
  detail?: string | null;
}

export function isCommandError(e: unknown): e is CommandError {
  return typeof e === 'object' && e !== null && 'code' in e && 'message' in e;
}

export function errorMessage(e: unknown): string {
  if (isCommandError(e)) return e.message;
  if (e instanceof Error) return e.message;
  return String(e);
}

export interface DeviceLogin {
  attemptId: string;
  userCode: string;
  verificationUri: string;
  /** Unix seconds */
  expiresAt: number;
}

export async function listAccounts(): Promise<AccountsView> {
  if (!isTauri()) return { persistent: true, desktop: false, accounts: [] };
  const view = await invoke<Omit<AccountsView, 'desktop'>>('accounts_list');
  return { ...view, desktop: true };
}

export const startBrowserLogin = () => invoke<{ attemptId: string }>('account_login_browser');
export const startDeviceLogin = () => invoke<DeviceLogin>('account_login_device');
export const cancelLogin = (attemptId: string) => invoke<void>('account_login_cancel', { attemptId });
export const openLoginAgain = (attemptId: string) => invoke<void>('account_login_open_browser', { attemptId });
export const refreshAccount = (accountId: string) => invoke<AccountSummary>('account_refresh', { accountId });
export const setActiveAccount = (accountId: string) => invoke<void>('account_set_active', { accountId });
export const removeAccount = (accountId: string) => invoke<void>('account_remove', { accountId });

export function activeAccount(accounts: AccountSummary[]): AccountSummary | null {
  return accounts.find((a) => a.active) ?? null;
}

export interface AuthEventHandlers {
  progress: (e: { attemptId: string; step: LoginStep }) => void;
  url: (e: { attemptId: string; url: string }) => void;
  browserFailed: (e: { attemptId: string }) => void;
  finished: (e: { attemptId: string; account: AccountSummary }) => void;
  failed: (e: { attemptId: string } & CommandError) => void;
  accountsChanged: () => void;
  /** Somebody in a running game wants to add an account. */
  loginWanted: () => void;
}

/** Subscribes to all login events; returns one function that unsubscribes everything. */
export async function listenAuthEvents(h: AuthEventHandlers): Promise<UnlistenFn> {
  const offs = await Promise.all([
    listen<{ attemptId: string; step: LoginStep }>('auth-progress', (e) => h.progress(e.payload)),
    listen<{ attemptId: string; url: string }>('auth-url', (e) => h.url(e.payload)),
    listen<{ attemptId: string }>('auth-browser-failed', (e) => h.browserFailed(e.payload)),
    listen<{ attemptId: string; account: AccountSummary }>('auth-finished', (e) => h.finished(e.payload)),
    listen<{ attemptId: string } & CommandError>('auth-failed', (e) => h.failed(e.payload)),
    listen('accounts-changed', () => h.accountsChanged()),
    listen('account-login-wanted', () => h.loginWanted()),
  ]);
  return () => offs.forEach((off) => off());
}
