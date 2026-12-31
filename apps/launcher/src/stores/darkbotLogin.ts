// Die laufende An- oder Abmeldung beim DarkBot-Konto. Global, damit sie einen Seitenwechsel übersteht,
// aber nie gespeichert. Codes und Passwörter gehen nur hindurch und bleiben nicht hier.
import { create } from 'zustand';
import {
  loginBrowser,
  loginCancel,
  loginCode,
  loginConfirm,
  loginOpenBrowser,
  loginSecond,
  logout,
  toProblem,
  type LoginUpdate,
  type Problem,
} from '../lib/darkbot';

type Busy = 'start' | 'second' | 'confirm';

interface DarkbotLoginState {
  attempt: LoginUpdate | null;
  /** Was gerade unterwegs ist. */
  busy: Busy | null;
  /** Gibt es noch einen `attempt`, darf man es im selben Schritt noch einmal probieren. */
  failure: Problem | null;
  /** Abgebrochen oder „Nein“: Es wurde nichts gespeichert. */
  cancelled: boolean;
  /** Abgemeldet oder abgebrochen, aber DarkBot hat es nicht bestätigt. */
  leftBehind: boolean;
  signingOut: boolean;
  signOutFailure: Problem | null;
  startBrowser: () => Promise<void>;
  startCode: (code: string, consent: boolean) => Promise<void>;
  second: (input: string) => Promise<void>;
  /** „Ja, das bin ich“. Bei `true` ist gespeichert; der Schritt bleibt stehen, bis `finish` kommt. */
  confirm: () => Promise<boolean>;
  finish: () => void;
  cancel: () => void;
  openBrowser: () => Promise<void>;
  /** Fertig erst, wenn `reread` den neuen Stand gelesen hat. `anyway`: auch ohne Schlüsselbund. */
  signOut: (reread: () => Promise<unknown>, anyway: boolean) => Promise<void>;
  /** Doch nicht abmelden. */
  stay: () => void;
  /** Direkt nach dem Laden des Fensters: weiter, wo Rust gerade steht. */
  restore: (update: LoginUpdate | null) => void;
  onStep: (update: LoginUpdate) => void;
  onFailed: (attemptId: string, problem: Problem) => void;
}

/** Damit ist der Versuch vorbei (`is_final` in crates/dbl-darkbot/src/login.rs). */
const FINAL = ['LOGIN_EXPIRED', 'LOGIN_REJECTED', 'SECOND_STEP_UNKNOWN', 'ACCOUNT_LOCKED', 'LOGIN_CANCELLED'];

/** Ein Abbruch ist kein Fehler. */
const failed = (problem: Problem) => (problem.code === 'LOGIN_CANCELLED' ? null : problem);

export const useDarkbotLogin = create<DarkbotLoginState>()((set, get) => {
  /** Der Versuch, dessen Ereignisse zählen. */
  let current: string | null = null;
  /** Jede Aktion und jedes Ereignis zählt hoch: Die Antwort auf eine ältere Aktion ändert nichts mehr. */
  let newest = 0;
  /** Ereignisse können vor der Antwort auf den Start da sein. */
  let early: { id: string; update?: LoginUpdate; problem?: Problem } | null = null;

  const discard = (id: string | null) =>
    void loginCancel(id).then(({ confirmed }) => !confirmed && set({ leftBehind: true }), () => undefined);

  const run = async <T>(
    busy: Busy,
    call: () => Promise<T>,
    done: (value: T) => Partial<DarkbotLoginState>,
    tooLate?: (value: T) => void,
  ): Promise<T | null> => {
    const mine = ++newest;
    set({ busy, failure: null });
    try {
      const value = await call();
      if (mine === newest) {
        set({ busy: null, ...done(value) });
        return value;
      }
      tooLate?.(value);
    } catch (e) {
      if (mine === newest) {
        const problem = toProblem(e);
        set({ busy: null, failure: failed(problem), ...(FINAL.includes(problem.code) && { attempt: null }) });
      }
    }
    return null;
  };

  const start = async (call: () => Promise<LoginUpdate>) => {
    if (get().busy) return;
    current = null;
    early = null;
    set({ attempt: null, cancelled: false });
    const adopt = (update: LoginUpdate): Partial<DarkbotLoginState> => {
      current = update.attemptId;
      const known = early?.id === current ? early : null;
      return known?.problem ? { failure: failed(known.problem) } : { attempt: known?.update ?? update };
    };
    // Währenddessen abgebrochen: Diesen Versuch will niemand mehr.
    await run('start', call, adopt, (update) => discard(update.attemptId));
  };

  /** Eine Aktion im laufenden Versuch, immer nur eine gleichzeitig. */
  const next = async <T>(busy: Busy, call: (id: string) => Promise<T>, done: (value: T) => Partial<DarkbotLoginState>) => {
    const id = get().attempt?.attemptId;
    return id && !get().busy ? run(busy, () => call(id), done) : null;
  };

  return {
    attempt: null,
    busy: null,
    failure: null,
    cancelled: false,
    leftBehind: false,
    signingOut: false,
    signOutFailure: null,
    startBrowser: () => start(loginBrowser),
    startCode: async (code, consent) => {
      // Ohne Zustimmung geht nichts hinaus, nicht einmal bis zu Rust.
      if (consent) return start(() => loginCode(code, consent));
      set({ failure: failed({ code: 'CONSENT_MISSING', message: '' }), cancelled: false });
    },
    second: async (input) => {
      await next('second', (id) => loginSecond(id, input), (attempt) => ({ attempt }));
    },
    confirm: async () => {
      // Was mit der vorigen Anmeldung war, ist damit erledigt.
      const done = () => ({ busy: 'confirm', leftBehind: false, signOutFailure: null }) as const;
      return (await next('confirm', (id) => loginConfirm(id).then(() => true), done)) ?? false;
    },
    finish: () => {
      newest++;
      current = null;
      set({ attempt: null, busy: null, failure: null });
    },
    cancel: () => {
      const id = get().attempt?.attemptId ?? null;
      get().finish();
      set({ cancelled: true });
      // Das kann dauern: Rust beendet eine schon ausgestellte Sitzung auch bei DarkBot.
      discard(id);
    },
    openBrowser: async () => {
      const id = get().attempt?.attemptId;
      if (!id) return;
      const failure = await loginOpenBrowser(id).then(() => null, (e: unknown) => failed(toProblem(e)));
      if (id === current) set({ failure });
    },
    signOut: async (reread, anyway) => {
      if (get().signingOut) return;
      set({ signingOut: true, signOutFailure: null });
      try {
        const { confirmed } = await logout(anyway);
        set({ leftBehind: !confirmed });
        await reread();
      } catch (e) {
        set({ signOutFailure: toProblem(e) });
      }
      set({ signingOut: false });
    },
    stay: () => set({ signOutFailure: null }),
    restore: (update) => {
      // Danach nicht mehr: Sonst käme ein Versuch zurück, der gerade abgebrochen wird.
      if (!update || newest > 0) return;
      current = update.attemptId;
      set({ attempt: update });
    },
    onStep: (update) => {
      if (update.attemptId === current || newest === 0) {
        newest++;
        current = update.attemptId;
        set({ attempt: update, busy: null, failure: null });
      } else if (get().busy === 'start') early = { id: update.attemptId, update };
    },
    onFailed: (id, problem) => {
      if (id === current) {
        newest++;
        set({ attempt: null, busy: null, failure: failed(problem) });
      } else if (get().busy === 'start') early = { id, problem };
    },
  };
});
