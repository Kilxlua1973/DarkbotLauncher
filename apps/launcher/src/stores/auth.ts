// The running login attempt (browser or device code). Global, so it survives page changes.
// Deliberately NOT persisted: no login data in localStorage or similar.
import { create } from 'zustand';
import {
  cancelLogin,
  isCommandError,
  openLoginAgain,
  startBrowserLogin,
  startDeviceLogin,
  type AccountSummary,
  type CommandError,
  type LoginStep,
} from '../lib/accounts';

export interface LoginAttempt {
  id: string;
  kind: 'browser' | 'device';
  step: LoginStep;
  url: string | null;
  browserFailed: boolean;
  userCode?: string;
  verificationUri?: string;
  expiresAt?: number;
}

interface AuthState {
  dialogOpen: boolean;
  attempt: LoginAttempt | null;
  /** Starting a login (before the backend answered). */
  starting: boolean;
  error: CommandError | null;
  lastAccount: AccountSummary | null;
  /** Which way the player chose last ("Try again" repeats it). */
  lastKind: 'browser' | 'device';
  open: () => void;
  close: () => void;
  startBrowser: () => Promise<void>;
  startDevice: () => Promise<void>;
  cancel: () => void;
  openAgain: () => void;
  // event handlers (ignore events of older attempts)
  onProgress: (attemptId: string, step: LoginStep) => void;
  onUrl: (attemptId: string, url: string) => void;
  onBrowserFailed: (attemptId: string) => void;
  onFinished: (attemptId: string, account: AccountSummary) => void;
  onFailed: (attemptId: string, error: CommandError) => void;
}

const toError = (e: unknown): CommandError =>
  isCommandError(e) ? e : { code: 'UNKNOWN_ERROR', message: String(e), retryable: true };

type Early = { step?: LoginStep; url?: string; browserFailed?: boolean; finished?: AccountSummary; failed?: CommandError };

export const useAuth = create<AuthState>()((set, get) => {
  const mine = (attemptId: string) => get().attempt?.id === attemptId;
  // Events can arrive before the start command has answered with its attempt ID.
  // They are kept briefly and applied once the attempt is known.
  const early = new Map<string, Early>();
  const keep = (id: string, patch: Early) => {
    if (get().starting) early.set(id, { ...early.get(id), ...patch });
  };
  // Every start gets a number; only the newest start may change the state, so a replaced
  // (cancelled) start can never overwrite the running one.
  let seq = 0;
  const failStart = (mySeq: number, e: unknown) => {
    if (mySeq !== seq) return;
    const err = toError(e);
    set({ error: err.code === 'LOGIN_CANCELLED' ? null : err, attempt: null });
  };
  const adopt = (attempt: LoginAttempt) => {
    const e = early.get(attempt.id);
    early.clear();
    if (e?.finished) return set({ attempt: null, lastAccount: e.finished, error: null });
    if (e?.failed) return set({ attempt: null, error: e.failed.code === 'LOGIN_CANCELLED' ? null : e.failed });
    set({
      attempt: {
        ...attempt,
        step: e?.step ?? attempt.step,
        url: e?.url ?? attempt.url,
        browserFailed: e?.browserFailed ?? attempt.browserFailed,
      },
    });
  };
  return {
    dialogOpen: false,
    attempt: null,
    starting: false,
    error: null,
    lastAccount: null,
    lastKind: 'browser',
    open: () => set({ dialogOpen: true, error: null, lastAccount: null }),
    close: () => {
      // Closing the dialog stops a running login (no hidden background login). A start
      // still on its way is invalidated and cancelled as soon as its ID arrives.
      if (get().attempt) get().cancel();
      seq++;
      set({ dialogOpen: false, attempt: null, error: null, starting: false });
    },
    startBrowser: async () => {
      const mySeq = ++seq;
      set({ dialogOpen: true, starting: true, error: null, lastAccount: null, lastKind: 'browser' });
      try {
        const { attemptId } = await startBrowserLogin();
        if (mySeq === seq) adopt({ id: attemptId, kind: 'browser', step: 'waiting_for_browser', url: null, browserFailed: false });
        else cancelLogin(attemptId).catch(() => undefined);
      } catch (e) {
        failStart(mySeq, e);
      } finally {
        if (mySeq === seq) set({ starting: false });
      }
    },
    startDevice: async () => {
      const mySeq = ++seq;
      set({ dialogOpen: true, starting: true, error: null, lastAccount: null, lastKind: 'device' });
      try {
        const d = await startDeviceLogin();
        if (mySeq !== seq) {
          cancelLogin(d.attemptId).catch(() => undefined);
          return;
        }
        adopt({
          id: d.attemptId,
          kind: 'device',
          step: 'waiting_for_code',
          url: d.verificationUri,
          browserFailed: false,
          userCode: d.userCode,
          verificationUri: d.verificationUri,
          expiresAt: d.expiresAt,
        });
      } catch (e) {
        failStart(mySeq, e);
      } finally {
        if (mySeq === seq) set({ starting: false });
      }
    },
    cancel: () => {
      const a = get().attempt;
      if (a) cancelLogin(a.id).catch(() => undefined);
    },
    openAgain: () => {
      const a = get().attempt;
      if (a) openLoginAgain(a.id).catch((e) => set({ error: toError(e) }));
    },
    onProgress: (id, step) => {
      if (mine(id)) set((s) => ({ attempt: s.attempt && { ...s.attempt, step } }));
      else keep(id, { step });
    },
    onUrl: (id, url) => {
      if (mine(id)) set((s) => ({ attempt: s.attempt && { ...s.attempt, url } }));
      else keep(id, { url });
    },
    onBrowserFailed: (id) => {
      if (mine(id)) set((s) => ({ attempt: s.attempt && { ...s.attempt, browserFailed: true } }));
      else keep(id, { browserFailed: true });
    },
    onFinished: (id, account) => {
      if (mine(id)) set({ attempt: null, lastAccount: account, error: null });
      else keep(id, { finished: account });
    },
    onFailed: (id, error) => {
      // Cancelled by the player: just close the progress view, no error box.
      if (mine(id)) set({ attempt: null, error: error.code === 'LOGIN_CANCELLED' ? null : error });
      else keep(id, { failed: error });
    },
  };
});
