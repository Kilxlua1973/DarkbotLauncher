import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { LoginUpdate } from '../lib/darkbot';
import { PROFILE, problem, step } from '../test/darkbot';
import type { useDarkbotLogin } from './darkbotLogin';

const rust = vi.hoisted(() => ({
  loginBrowser: vi.fn(),
  loginCode: vi.fn(),
  loginSecond: vi.fn(),
  loginConfirm: vi.fn(),
  loginCancel: vi.fn(),
  loginOpenBrowser: vi.fn(),
  logout: vi.fn(),
}));
vi.mock('../lib/darkbot', async (orig) => ({ ...(await orig<typeof import('../lib/darkbot')>()), ...rust }));

/** Antwort, die erst kommt, wenn der Test es will. */
function later<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((res, rej) => ([resolve, reject] = [res, rej]));
  return { promise, resolve, reject };
}

let login: typeof useDarkbotLogin;
const s = () => login.getState();
const other = (update: LoginUpdate, attemptId: string) => ({ ...update, attemptId });

beforeEach(async () => {
  vi.resetAllMocks();
  rust.loginCancel.mockResolvedValue({ confirmed: true });
  // Jeder Test beginnt wie ein frisch geladenes Fenster.
  vi.resetModules();
  login = (await import('./darkbotLogin')).useDarkbotLogin;
});

describe('starting', () => {
  it('without consent nothing leaves the window', async () => {
    await s().startCode('DARK-ABCD-EFGH', false);
    expect(rust.loginCode).not.toHaveBeenCalled();
    expect(s().failure?.code).toBe('CONSENT_MISSING');
    expect(s().busy).toBeNull();
  });

  it('an event can be faster than the answer to the start', async () => {
    const start = later<LoginUpdate>();
    rust.loginBrowser.mockReturnValue(start.promise);
    const done = s().startBrowser();
    s().onStep(step.browser({ seen: true }));
    expect(s().attempt).toBeNull();
    start.resolve(step.browser());
    await done;
    expect(s().attempt?.step).toMatchObject({ kind: 'browser', seen: true });
  });

  it('it can even have failed before the answer is there', async () => {
    const start = later<LoginUpdate>();
    rust.loginBrowser.mockReturnValue(start.promise);
    const done = s().startBrowser();
    s().onFailed('a1', problem('LOGIN_REJECTED'));
    start.resolve(step.browser());
    await done;
    expect([s().attempt, s().failure?.code, s().busy]).toEqual([null, 'LOGIN_REJECTED', null]);
  });

  it('events of an older attempt change nothing', async () => {
    rust.loginBrowser.mockResolvedValueOnce(step.browser()).mockResolvedValueOnce(other(step.browser(), 'a2'));
    await s().startBrowser();
    s().cancel();
    await s().startBrowser();
    s().onStep(step.confirm());
    s().onFailed('a1', problem('LOGIN_EXPIRED'));
    expect(s().attempt?.attemptId).toBe('a2');
    expect(s().attempt?.step.kind).toBe('browser');
    expect(s().failure).toBeNull();
  });

  it('only one start at a time', async () => {
    rust.loginBrowser.mockReturnValue(later().promise);
    void s().startBrowser();
    void s().startBrowser();
    void s().startCode('DARK-ABCD-EFGH', true);
    expect(rust.loginBrowser).toHaveBeenCalledTimes(1);
    expect(rust.loginCode).not.toHaveBeenCalled();
  });
});

describe('cancelling', () => {
  it('is immediate, and an answer that comes later is thrown away', async () => {
    const start = later<LoginUpdate>();
    rust.loginBrowser.mockReturnValue(start.promise);
    const done = s().startBrowser();
    s().cancel();
    expect([s().busy, s().cancelled]).toEqual([null, true]);
    // Die ID war noch nicht da: Rust soll beenden, was gerade läuft.
    expect(rust.loginCancel).toHaveBeenLastCalledWith(null);
    start.resolve(step.browser());
    await done;
    expect(s().attempt).toBeNull();
    expect(rust.loginCancel).toHaveBeenLastCalledWith('a1');
  });

  it('says so if DarkBot did not confirm the end', async () => {
    rust.loginCode.mockResolvedValue(step.confirm());
    await s().startCode('DARK-ABCD-EFGH', true);
    const end = later<{ confirmed: boolean }>();
    rust.loginCancel.mockReturnValue(end.promise);
    s().cancel();
    expect([s().cancelled, s().leftBehind]).toEqual([true, false]);
    end.resolve({ confirmed: false });
    await vi.waitFor(() => expect(s().leftBehind).toBe(true));
    // Der nächste Abbruch geht gut: Das erste Gerät steht trotzdem noch dort.
    rust.loginCancel.mockResolvedValue({ confirmed: true });
    await s().startCode('DARK-ABCD-EFGH', true);
    s().cancel();
    await rust.loginCancel.mock.results.at(-1)!.value;
    expect(s().leftBehind).toBe(true);
  });

  it('is no error, whoever reports it', async () => {
    rust.loginBrowser.mockRejectedValue(problem('LOGIN_CANCELLED'));
    await s().startBrowser();
    expect(s().failure).toBeNull();
  });

  it('while a code is being checked, the result no longer counts', async () => {
    rust.loginCode.mockResolvedValue(step.second('app'));
    await s().startCode('DARK-ABCD-EFGH', true);
    const check = later<LoginUpdate>();
    rust.loginSecond.mockReturnValue(check.promise);
    const done = s().second('123456');
    s().cancel();
    check.resolve(step.confirm());
    await done;
    expect(s().attempt).toBeNull();
  });
});

describe('second step', () => {
  beforeEach(async () => {
    rust.loginCode.mockResolvedValue(step.second('app'));
    await s().startCode('DARK-ABCD-EFGH', true);
  });

  it.each(['CODE_WRONG', 'PASSWORD_WRONG', 'NETWORK_OFFLINE', 'RATE_LIMITED', 'MAINTENANCE'])('%s: the same step again', async (code) => {
    rust.loginSecond.mockRejectedValue(problem(code));
    await s().second('x');
    expect(s().attempt?.step.kind).toBe('second');
    expect([s().failure?.code, s().busy]).toEqual([code, null]);
  });

  it.each(['LOGIN_EXPIRED', 'LOGIN_REJECTED', 'SECOND_STEP_UNKNOWN', 'ACCOUNT_LOCKED'])('%s ends the attempt', async (code) => {
    rust.loginSecond.mockRejectedValue(problem(code));
    await s().second('x');
    expect([s().attempt, s().failure?.code]).toEqual([null, code]);
  });

  it('approved on the other device while a code is being checked', async () => {
    const check = later<LoginUpdate>();
    rust.loginSecond.mockReturnValue(check.promise);
    const done = s().second('123456');
    s().onStep(step.confirm());
    expect([s().attempt?.step.kind, s().busy]).toEqual(['confirm', null]);
    check.reject(problem('LOGIN_EXPIRED'));
    await done;
    expect([s().attempt?.step.kind, s().failure]).toEqual(['confirm', null]);
  });
});

describe('is this you?', () => {
  beforeEach(async () => {
    rust.loginCode.mockResolvedValue(step.confirm());
    await s().startCode('DARK-ABCD-EFGH', true);
  });

  it('the step stays until the new account has been read', async () => {
    rust.loginConfirm.mockResolvedValue(undefined);
    await expect(s().confirm()).resolves.toBe(true);
    expect([s().attempt?.step.kind, s().busy]).toEqual(['confirm', 'confirm']);
    s().finish();
    expect([s().attempt, s().busy]).toEqual([null, null]);
  });

  it('yes settles what was left of the sign-in before', async () => {
    login.setState({ leftBehind: true, signOutFailure: problem('STORAGE_ERROR') });
    rust.loginConfirm.mockResolvedValue(undefined);
    await s().confirm();
    expect([s().leftBehind, s().signOutFailure]).toEqual([false, null]);
  });

  it('a locked keychain allows a second yes', async () => {
    rust.loginConfirm.mockRejectedValueOnce(problem('KEYCHAIN_UNAVAILABLE')).mockResolvedValue(undefined);
    await expect(s().confirm()).resolves.toBe(false);
    expect([s().attempt?.step.kind, s().failure?.code, s().busy]).toEqual(['confirm', 'KEYCHAIN_UNAVAILABLE', null]);
    await expect(s().confirm()).resolves.toBe(true);
  });
});

describe('signing out', () => {
  it('only once at a time, and done once the new state has been read', async () => {
    const [answer, state] = [later<{ confirmed: boolean }>(), later<void>()];
    rust.logout.mockReturnValue(answer.promise);
    const reread = vi.fn(() => state.promise);
    const done = s().signOut(reread, false);
    void s().signOut(reread, false);
    expect(rust.logout).toHaveBeenCalledTimes(1);
    answer.resolve({ confirmed: true });
    await vi.waitFor(() => expect(reread).toHaveBeenCalledTimes(1));
    expect(s().signingOut).toBe(true);
    state.resolve();
    await done;
    expect([s().signingOut, s().leftBehind, s().signOutFailure]).toEqual([false, false, null]);
  });
});

describe('after the window was loaded again', () => {
  it('goes on where Rust is', () => {
    s().restore(step.confirm());
    expect(s().attempt?.step).toMatchObject({ kind: 'confirm', profile: PROFILE });
  });

  it('an event already told more', () => {
    s().onStep(step.confirm());
    s().restore(step.browser());
    expect(s().attempt?.step.kind).toBe('confirm');
  });

  it('a cancelled attempt does not come back', () => {
    s().restore(step.browser());
    s().cancel();
    s().restore(step.browser());
    expect(s().attempt).toBeNull();
  });
});
