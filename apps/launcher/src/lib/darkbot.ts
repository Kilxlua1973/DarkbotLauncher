// Das DarkBot-Konto über das Rust-Backend (docs/KONTO.md). Tokens kommen hier nie an, und nichts aus
// dieser Datei landet im Speicher des Browsers.
import { queryOptions } from '@tanstack/react-query';
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { isCommandError, type CommandError } from './accounts';
import { isTauri } from './tauri';

export const PLATFORM_NAMES = { whatsapp: 'WhatsApp', discord: 'Discord', telegram: 'Telegram' } as const;
export type Platform = keyof typeof PLATFORM_NAMES;

export const END_REASONS = ['ended', 'security', 'expired', 'tokenMissing'] as const;
export const SECOND_WAYS = ['password', 'app', 'device'] as const;
export const BOT_STATES = ['connected', 'connecting', 'needsQr', 'disconnected', 'signedOut', 'stopped', 'unknown'] as const;
export const BOT_REASONS = ['signedOut', 'refused', 'connection', 'throttled', 'other'] as const;

export type EndReason = (typeof END_REASONS)[number];
export type SecondWay = (typeof SECOND_WAYS)[number];
export type BotState = (typeof BOT_STATES)[number];

/** Fehler aus `dbl-darkbot`. */
export interface Problem extends CommandError {
  /** Bremse: so viele Sekunden warten. */
  retryAfter?: number | null;
  /** Dasselbe als Zeitpunkt (Unix-Sekunden). */
  retryAt?: number;
  /** Hinweis von DarkBot selbst, z. B. der Wartungstext des Teams. */
  notice?: string | null;
  /** Nur bei `SESSION_ENDED`. */
  reason?: EndReason | null;
}

export const toProblem = (e: unknown): Problem =>
  isCommandError(e) ? e : { code: 'UNKNOWN_ERROR', message: String(e), retryable: true };

const dated = (p: Problem, at = Date.now() / 1000): Problem =>
  p.retryAfter ? { ...p, retryAt: Math.ceil(at + p.retryAfter) } : p;

/** Jeder Fehler eines Befehls ist ein `Problem`. */
const call = <T>(command: string, args?: Record<string, unknown>) =>
  invoke<T>(command, args).catch((e: unknown) => {
    throw dated(toProblem(e));
  });

/** Legt allein der Server fest. Der Launcher zeigt sie nur an und rät nie selbst. */
export type Role = 'user' | 'moderator' | 'admin' | 'owner';

/** Das Konto, wie der Server es beschreibt. */
export interface Profile {
  name: string;
  username: string;
  darkbotId: string | null;
  role: Role;
  /** Was DarkBot noch verlangt, bevor es Daten herausgibt. */
  gate: 'email' | 'secondFactor' | null;
  /** Verknüpfte Plattformen; `null`, wenn DarkBot es gerade nicht weiß. */
  platforms: { platform: Platform; name: string | null }[] | null;
}

export type LoginStep =
  | { kind: 'browser'; url: string; number: string; expiresAt: number; browserOpened: boolean; seen: boolean }
  | { kind: 'second'; way: SecondWay; expiresAt: number; number: string | null; mail: boolean; approval: boolean }
  | { kind: 'confirm'; profile: Profile; newAccount: boolean };

export interface LoginUpdate {
  attemptId: string;
  step: LoginStep;
}

/** Was der Launcher weiß, ohne DarkBot zu fragen. */
export interface AccountState {
  /** Desktop-App (`false` in der Browser-Vorschau). */
  desktop: boolean;
  /** Bleibt die Anmeldung nach dem Schließen erhalten (Schlüsselbund vorhanden)? */
  persistent: boolean;
  /** `kept`: Die Anmeldung liegt im Schlüsselbund. Sonst gilt sie nur bis zum Schließen. */
  account: { name: string; username: string; darkbotId: string | null; signedInAt: number; kept: boolean } | null;
  /** In diesem Lauf vom Server bestätigt, vor allem die Rolle. */
  profile: Profile | null;
  signedOut: { reason: EndReason; at: number } | null;
  /** Laufende Anmeldung, zum Weitermachen nach einem Neuladen. */
  login: LoginUpdate | null;
}

/** Hat DarkBot das Ende bestätigt? Sonst steht das Gerät dort vielleicht noch in der Liste. */
export interface LoggedOut {
  confirmed: boolean;
}

/** Ein Teil der Übersicht: der Wert oder warum er fehlt. */
export interface Part<T> {
  value: T | null;
  error: Problem | null;
}

export interface BotStatus {
  bridge: 'ok' | 'notSetUp' | 'unreachable';
  platforms: { platform: Platform; online: boolean }[];
  checkedAt: number | null;
}

export interface Bot {
  name: string;
  number: string | null;
  state: BotState;
  since: number | null;
  reason: { kind: (typeof BOT_REASONS)[number]; code: number | null; at: number | null } | null;
}

export interface Bots {
  scope: 'all' | 'assigned' | 'none';
  bots: Bot[];
}

export interface Overview {
  service: Part<{ version: string | null; maintenance: boolean; notice: string | null }>;
  profile: Part<Profile>;
  platforms: Part<BotStatus>;
  bots: Part<Bots>;
  fetchedAt: number;
}

export interface Message {
  id: number;
  category: string;
  title: string;
  text: string;
  read: boolean;
  at: number | null;
}

export interface MessagePage {
  messages: Message[];
  more: boolean;
  unread: number;
}

export interface Device {
  id: string;
  name: string | null;
  platform: string;
  appVersion: string | null;
  createdAt: number | null;
  lastSeenAt: number | null;
  current: boolean;
}

async function readState(): Promise<AccountState> {
  if (!isTauri()) return { desktop: false, persistent: true, account: null, profile: null, signedOut: null, login: null };
  return { ...(await call<Omit<AccountState, 'desktop'>>('darkbot_state')), desktop: true };
}

/** Wer ist angemeldet? Ändert sich nur mit dem Ereignis `darkbot-changed`. */
export const darkbotState = queryOptions({ queryKey: ['darkbot', 'state'], queryFn: readState, staleTime: Infinity });

/** Schlüssel für Daten eines Kontos: Nach einem Wechsel stehen nie die des vorigen da. */
export const darkbotData = (account: { username: string; signedInAt: number }) =>
  ['darkbot', 'data', account.username, account.signedInAt] as const;

/** Nächste Abfrage in `ms`, aber nicht, solange DarkBot nach einem dieser Fehler noch bremst. */
export const pollIn = (ms: number, ...errors: unknown[]) =>
  Math.max(ms, ...errors.map((e) => (e ? (toProblem(e).retryAfter ?? 0) * 1000 : 0)));

/** Für `refetchOnWindowFocus`: beim Zurückkommen neu lesen, außer DarkBot bremst noch. */
export const unlessSlowedDown = ({ state }: { state: { error: unknown } }) => (toProblem(state.error).retryAt ?? 0) <= Date.now() / 1000;

export const loginBrowser = () => call<LoginUpdate>('darkbot_login_browser');
export const loginCode = (code: string, consent: boolean) => call<LoginUpdate>('darkbot_login_code', { code, consent });
export const loginSecond = (attemptId: string, input: string) => call<LoginUpdate>('darkbot_login_second', { attemptId, input });
export const loginConfirm = (attemptId: string) => call<void>('darkbot_login_confirm', { attemptId });
/** Ohne ID: was gerade läuft. */
export const loginCancel = (attemptId: string | null) => call<LoggedOut>('darkbot_login_cancel', { attemptId });
export const loginOpenBrowser = (attemptId: string) => call<void>('darkbot_login_open_browser', { attemptId });

/** Feste Seiten von DarkBot, geöffnet von Rust. Auf `account` verwaltet man sein Konto. */
export const openPage = (page: 'privacy' | 'terms' | 'account') => call<void>('darkbot_open_page', { page });

/** `anyway`: auch, wenn der Schlüsselbund fehlt. */
export const logout = (anyway: boolean) => call<LoggedOut>('darkbot_logout', { anyway });
/** Noch einmal nach dem Schlüsselbund sehen. Gelingt es, kommt `darkbot-changed`. */
export const retryKeychain = () => call<void>('darkbot_keychain_retry');
export async function loadOverview(): Promise<Overview> {
  const o = await call<Overview>('darkbot_overview');
  const part = <T>({ value, error }: Part<T>): Part<T> => ({ value, error: error && dated(error, o.fetchedAt) });
  return { ...o, service: part(o.service), profile: part(o.profile), platforms: part(o.platforms), bots: part(o.bots) };
}
export const loadMessages = (before: number | null) => call<MessagePage>('darkbot_messages', { before });
/** Ohne IDs: alle. Antwort: wie viele ungelesen bleiben. */
export const markRead = (ids: number[] | null) => call<number>('darkbot_messages_read', { ids });
export const loadDevices = () => call<Device[]>('darkbot_devices');
export const endDevice = (deviceId: string) => call<{ current: boolean }>('darkbot_device_end', { deviceId });

export interface DarkbotEventHandlers {
  login: (update: LoginUpdate) => void;
  loginFailed: (attemptId: string, problem: Problem) => void;
  changed: () => void;
}

/** Alle Ereignisse des DarkBot-Kontos; liefert eine Funktion, die alles wieder abmeldet. */
export async function listenDarkbotEvents(h: DarkbotEventHandlers): Promise<UnlistenFn> {
  const offs = await Promise.all([
    listen<LoginUpdate>('darkbot-login', (e) => h.login(e.payload)),
    listen<{ attemptId: string } & Problem>('darkbot-login-failed', (e) => h.loginFailed(e.payload.attemptId, dated(e.payload))),
    listen('darkbot-changed', () => h.changed()),
  ]);
  return () => offs.forEach((off) => off());
}
