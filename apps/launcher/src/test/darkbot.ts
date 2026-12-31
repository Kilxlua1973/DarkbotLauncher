// Nachgestelltes Rust für das DarkBot-Konto: eine Antwort je Befehl und ein Protokoll aller Aufrufe.
import { clearMocks, mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { cleanup } from '@testing-library/react';
import type { AccountState, LoginStep, LoginUpdate, Overview, Part, Problem, Profile } from '../lib/darkbot';

/** Fester Wert oder Funktion mit den Argumenten des Befehls. */
export type Answers = Record<string, unknown>;

/** Beantwortet Befehle aus `answers` (auch später noch änderbar); alles andere ist ein Fehler. */
export function mockRust(answers: Answers) {
  const calls: { cmd: string; args: unknown }[] = [];
  // Auch das Ziehen von Dateien ins Fenster fragt, welches Fenster das ist.
  mockWindows('main');
  mockIPC(
    (cmd, args) => {
      calls.push({ cmd, args });
      if (!(cmd in answers)) throw new Error(`not part of this test: ${cmd}`);
      const answer = answers[cmd];
      return typeof answer === 'function' ? (answer as (a: unknown) => unknown)(args) : answer;
    },
    { shouldMockEvents: true },
  );
  return {
    /** Argumente aller Aufrufe eines Befehls. */
    sent: (cmd: string) => calls.filter((c) => c.cmd === cmd).map((c) => c.args),
    /** Alle Befehle des DarkBot-Kontos außer dem Lesen des Stands. */
    asked: () => calls.map((c) => c.cmd).filter((c) => c.startsWith('darkbot_') && c !== 'darkbot_state'),
  };
}

export function endRust() {
  // Erst die Seite wegnehmen: Sie meldet sich noch von den Ereignissen ab.
  cleanup();
  clearMocks();
  // clearMocks lässt das leere Objekt stehen, und `isTauri` fragt nur, ob es da ist.
  Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
}

/** Ein Fehler, wie Rust ihn schickt. */
export const problem = (code: string, more: Partial<Problem> = {}): Problem => ({
  code,
  message: code,
  retryable: true,
  detail: null,
  retryAfter: null,
  notice: null,
  reason: null,
  ...more,
});

export const fail = (code: string, more?: Partial<Problem>) => () => {
  throw problem(code, more);
};

export const PROFILE: Profile = {
  name: 'Nyx',
  username: 'nyx.dark',
  darkbotId: 'DB-4F7K',
  role: 'user',
  gate: null,
  platforms: [{ platform: 'whatsapp', name: '•••95' }],
};

type State = Omit<AccountState, 'desktop'>;
export const SIGNED_OUT: State = { persistent: true, account: null, profile: null, signedOut: null, login: null };
export const SIGNED_IN: State = {
  ...SIGNED_OUT,
  account: { name: 'Nyx', username: 'nyx.dark', darkbotId: 'DB-4F7K', signedInAt: 1_798_000_000, kept: true },
  profile: PROFILE,
};

const inSeconds = (s: number) => Math.floor(Date.now() / 1000) + s;

export const step = {
  browser: (more = {}): LoginUpdate => ({
    attemptId: 'a1',
    step: { kind: 'browser', url: 'https://dark-bot.eu/app/#/x', number: '42', expiresAt: inSeconds(120), browserOpened: true, seen: false, ...more },
  }),
  second: (way: Extract<LoginStep, { kind: 'second' }>['way'], more = {}): LoginUpdate => ({
    attemptId: 'a1',
    step: { kind: 'second', way, expiresAt: inSeconds(600), number: null, mail: false, approval: false, ...more },
  }),
  confirm: (more = {}): LoginUpdate => ({ attemptId: 'a1', step: { kind: 'confirm', profile: PROFILE, newAccount: false, ...more } }),
};

export const ok = <T>(value: T): Part<T> => ({ value, error: null });
export const no = (error: Problem): Part<never> => ({ value: null, error });

export const overview = (more: Partial<Overview> = {}): Overview => ({
  service: ok({ version: '0.9', maintenance: false, notice: null }),
  profile: ok(PROFILE),
  platforms: ok({
    bridge: 'ok',
    platforms: [
      { platform: 'whatsapp', online: true },
      { platform: 'discord', online: false },
    ],
    checkedAt: inSeconds(0),
  }),
  bots: ok({ scope: 'assigned', bots: [{ name: 'DarkBot', number: '•••95', state: 'connected', since: inSeconds(-60), reason: null }] }),
  fetchedAt: inSeconds(0),
  ...more,
});

/** Übersicht, wenn schon das Konto nicht zu lesen ist. */
export const blocked = (error: Problem) => overview({ profile: no(error), platforms: no(error), bots: no(error) });
