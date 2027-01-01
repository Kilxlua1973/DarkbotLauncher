import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { de } from '../i18n/de';
import { en } from '../i18n/en';
import { CRASH_CODES, LAUNCH_ERROR_CODES, type GameExit } from '../lib/game';
import { JAVA_ERROR_CODES } from '../lib/java';
import { MAX_LINES, useGame } from '../stores/game';
import { useNotices } from '../stores/notices';
import { readRepoFile } from '../test/repo';
import { GameLog, levelOf } from './GameLog';

const game = vi.hoisted(() => ({ launchGame: vi.fn(), uploadLog: vi.fn(), openLogPage: vi.fn() }));
const instance = vi.hoisted(() => ({ getInstance: vi.fn(), updateInstance: vi.fn() }));
const versions = vi.hoisted(() => ({ listLoaderVersions: vi.fn() }));
vi.mock('../lib/instance', async (orig) => ({ ...(await orig<typeof import('../lib/instance')>()), ...instance }));
vi.mock('../lib/versions', async (orig) => ({ ...(await orig<typeof import('../lib/versions')>()), ...versions }));
vi.mock('../lib/game', async (orig) => ({ ...(await orig<typeof import('../lib/game')>()), ...game }));

function renderIt(ui: React.ReactNode) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
  return render(<QueryClientProvider client={client}>{ui}</QueryClientProvider>);
}

beforeEach(() => {
  vi.clearAllMocks();
  useGame.setState({ slots: {}, reveal: null, problem: null });
});

describe('GameLog', () => {
  const lines = [
    { stream: 'launcher' as const, text: 'Start: /j/bin/java --accessToken ***' },
    { stream: 'out' as const, text: '[12:00:00] [Render thread/INFO]: Setting user: DB_Tester' },
    { stream: 'out' as const, text: '[12:00:01] [Render thread/WARN]: Missing sound' },
    { stream: 'err' as const, text: 'Exception in thread "main" java.lang.OutOfMemoryError: Java heap space' },
  ];

  it('shows, filters and searches the live log; explains the crash', async () => {
    useGame.setState({ slots: { i: { status: 'running', offline: true, lines: [], exit: null, error: null } } });
    renderIt(<GameLog id="i" />);
    act(() => useGame.getState().onLog('i', lines));
    const log = screen.getByRole('log');
    expect(log).toHaveTextContent('Setting user');
    expect(screen.getByText(/Offline gestartet/)).toBeInTheDocument();

    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Filter' }), 'error');
    expect(log).not.toHaveTextContent('Setting user');
    expect(log).toHaveTextContent('OutOfMemoryError');
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Filter' }), 'all');
    await userEvent.type(screen.getByRole('textbox', { name: 'Im Protokoll suchen' }), 'sound');
    expect(log).toHaveTextContent('Missing sound');
    expect(log).not.toHaveTextContent('OutOfMemoryError');

    act(() => useGame.getState().onExited({ instanceId: 'i', code: 1, secs: 3, stoppedByUser: false, findings: [{ code: 'OUT_OF_MEMORY', detail: null }], error: null, log: 'a.log' }));
    expect(screen.getByRole('alert')).toHaveTextContent('Zu wenig Arbeitsspeicher');
    expect(screen.getByRole('alert')).toHaveTextContent('mehr RAM');
  });

  const crashed = (findings: GameExit['findings']) =>
    useGame.setState({ slots: { i: { status: 'idle', offline: false, lines, exit: { instanceId: 'i', code: 1, secs: 25, stoppedByUser: false, findings, error: null, log: null }, error: null } } });
  const LOADER = { code: 'LOADER_TOO_OLD', detail: null, mismatch: { by: 'Fabric Language Kotlin', what: 'Fabric Loader', wants: '0.19.5', orLater: true, has: '0.19.2' } };

  it('says which mod needs a newer loader, and updates it', async () => {
    instance.getInstance.mockResolvedValue({ game: { minecraft: '1.21.10', loader: { kind: 'fabric', version: '0.19.2' } } });
    instance.updateInstance.mockResolvedValue({});
    versions.listLoaderVersions.mockResolvedValue([
      { version: '0.21.0-beta.1', stable: false },
      { version: '0.20.1', stable: true },
      { version: '0.19.2', stable: true },
    ]);
    crashed([LOADER]);
    renderIt(<GameLog id="i" />);
    expect(screen.getByRole('alert')).toHaveTextContent('Fabric Language Kotlin braucht Fabric Loader 0.19.5 oder neuer. Dieses Profil hat 0.19.2.');
    await userEvent.click(screen.getByRole('button', { name: 'Fabric Loader aktualisieren' }));
    expect(versions.listLoaderVersions).toHaveBeenCalledWith('fabric', '1.21.10');
    expect(instance.updateInstance).toHaveBeenCalledWith('i', { game: { minecraft: '1.21.10', loader: { kind: 'fabric', version: '0.20.1' } } });
    expect(useNotices.getState().list[0]?.text).toContain('0.20.1');

    // Noch einmal: Er ist schon der neueste. Auch eine neuere Testversion wird nicht zurückgestellt.
    for (const version of ['0.20.1', '0.21.0-beta.1']) {
      instance.updateInstance.mockClear();
      instance.getInstance.mockResolvedValue({ game: { minecraft: '1.21.10', loader: { kind: 'fabric', version } } });
      await userEvent.click(screen.getByRole('button', { name: 'Fabric Loader aktualisieren' }));
      expect(instance.updateInstance).not.toHaveBeenCalled();
    }
  });

  it('leaves the loader alone when the newest finished one is still too old', async () => {
    instance.getInstance.mockResolvedValue({ game: { minecraft: '1.21.10', loader: { kind: 'fabric', version: '0.19.2' } } });
    versions.listLoaderVersions.mockResolvedValue([{ version: '0.19.10-beta.1', stable: false }, { version: '0.19.9', stable: true }, { version: '0.19.2', stable: true }]);
    crashed([{ ...LOADER, mismatch: { ...LOADER.mismatch, wants: '0.19.10' } }]);
    renderIt(<GameLog id="i" />);
    await userEvent.click(screen.getByRole('button', { name: 'Fabric Loader aktualisieren' }));
    expect(instance.updateInstance).not.toHaveBeenCalled();
    expect(useNotices.getState().list[0]?.text).toContain('gibt es für diese Minecraft-Version noch nicht');
  });

  it('names every mod with a wrong version', () => {
    const wrong = (by: string) => ({ code: 'WRONG_MOD_VERSION', detail: null, mismatch: { by, what: 'Sodium', wants: 'any 0.5.x version', orLater: false, has: '0.6.13' } });
    crashed([wrong('Lampe'), wrong('Berg')]);
    renderIt(<GameLog id="i" />);
    expect(screen.getByRole('alert')).toHaveTextContent('Lampe passt nicht zu Sodium 0.6.13. Gebraucht wird: any 0.5.x version.');
    expect(screen.getByRole('alert')).toHaveTextContent('Berg passt nicht zu Sodium 0.6.13.');
    expect(screen.queryByRole('button', { name: 'Fabric Loader aktualisieren' })).not.toBeInTheDocument();
  });

  it('uploads only after confirming, then offers to open the page', async () => {
    game.uploadLog.mockResolvedValue('https://mclo.gs/abc');
    useGame.setState({ slots: { i: { status: 'idle', offline: false, lines, exit: { instanceId: 'i', code: 0, secs: 9, stoppedByUser: false, findings: [], error: null, log: '000001700000-00.log' }, error: null } } });
    renderIt(<GameLog id="i" />);
    await userEvent.click(screen.getByRole('button', { name: 'Protokoll zu mclo.gs hochladen' }));
    expect(game.uploadLog).not.toHaveBeenCalled();
    expect(screen.getByText(/öffentlich auf mclo.gs/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Ja, hochladen' }));
    expect(game.uploadLog).toHaveBeenCalledWith('i', '000001700000-00.log');
    expect(await screen.findByText('https://mclo.gs/abc')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Öffnen' }));
    expect(game.openLogPage).toHaveBeenCalledWith('https://mclo.gs/abc');
  });

  it('a start that failed before the game ran offers no upload (no log of its own)', () => {
    useGame.setState({ slots: { i: { status: 'idle', offline: false, lines: [], exit: { instanceId: 'i', code: null, secs: 0, stoppedByUser: false, findings: [], error: { code: 'LAUNCH_NOT_INSTALLED', message: 'x' }, log: null }, error: null } } });
    renderIt(<GameLog id="i" />);
    expect(screen.getByRole('alert')).toHaveTextContent('Start hat nicht geklappt');
    expect(screen.queryByRole('button', { name: 'Protokoll zu mclo.gs hochladen' })).toBeNull();
  });

  it('a stopped game is no crash', () => {
    useGame.setState({ slots: { i: { status: 'idle', offline: false, lines, exit: { instanceId: 'i', code: null, secs: 9, stoppedByUser: true, findings: [], error: null, log: 'a.log' }, error: null } } });
    renderIt(<GameLog id="i" />);
    expect(screen.queryByText('Das Spiel ist abgestürzt')).toBeNull();
  });

  it('levels', () => {
    expect(levelOf(lines[1]!)).toBe('info');
    expect(levelOf(lines[2]!)).toBe('warn');
    expect(levelOf(lines[3]!)).toBe('error');
    expect(levelOf({ stream: 'out', text: '\tat net.minecraft.client.Main.main(Main.java:1)' })).toBe('error');
  });
});

describe('game store', () => {
  it('keeps at most MAX_LINES lines and records a failed start', async () => {
    const many = Array.from({ length: MAX_LINES + 10 }, (_, i) => ({ stream: 'out' as const, text: `l${i}` }));
    useGame.getState().onLog('x', many);
    const kept = useGame.getState().slots.x!.lines;
    expect(kept.length).toBe(MAX_LINES);
    expect(kept.at(-1)!.text).toBe(`l${MAX_LINES + 9}`);

    game.launchGame.mockRejectedValue({ code: 'GAME_RUNNING', message: 'x' });
    await useGame.getState().launch('y');
    expect(useGame.getState().slots.y).toMatchObject({ status: 'idle', error: { code: 'GAME_RUNNING' } });
  });
});

describe('event order', () => {
  const ended = (instanceId: string, extra: Partial<GameExit> = {}): GameExit => ({
    instanceId,
    code: null,
    secs: 0,
    stoppedByUser: false,
    findings: [],
    error: null,
    log: null,
    ...extra,
  });

  it('a late "preparing" after a failed start does not lock the button', async () => {
    const error = { code: 'LOADER_UNSUPPORTED', message: 'x' };
    game.launchGame.mockRejectedValue(error);
    await useGame.getState().launch('z');
    expect(useGame.getState().slots.z).toMatchObject({ status: 'idle', error });
    // Rust sends the end after every status of the same start.
    useGame.getState().onStatus('z', 'preparing', false);
    useGame.getState().onExited(ended('z', { error }));
    expect(useGame.getState().slots.z).toMatchObject({ status: 'idle', error });
  });

  it('a new start from the tray begins empty and can be stopped right away', () => {
    const { onLog, onStatus, onExited } = useGame.getState();
    onLog('z', [{ stream: 'out', text: 'alt' }]);
    onExited(ended('z', { error: { code: 'LAUNCH_SPAWN', message: 'x' } }));
    onStatus('z', 'preparing', false);
    expect(useGame.getState().slots.z).toEqual({ status: 'preparing', offline: false, since: null, lines: [], exit: null, error: null });
    onStatus('z', 'java', false);
    onStatus('z', 'running', true);
    expect(useGame.getState().slots.z).toMatchObject({ status: 'running', offline: true, exit: null, since: expect.any(Number) as number });
    onExited(ended('z', { code: 0 }));
    expect(useGame.getState().slots.z?.since).toBeNull();
  });

  it('a crash and a late start error are shown with their instance, a normal end is not', () => {
    const { onExited } = useGame.getState();
    onExited(ended('t', { code: 0 }));
    onExited(ended('t', { code: 143, stoppedByUser: true }));
    expect(useGame.getState()).toMatchObject({ reveal: null });
    onExited(ended('t', { code: 1 }));
    expect(useGame.getState()).toMatchObject({ reveal: 't', slots: { t: { error: null, exit: { code: 1 } } } });
    const error = { code: 'LAUNCH_SPAWN', message: 'x' };
    onExited(ended('u', { error }));
    expect(useGame.getState()).toMatchObject({ reveal: 'u', slots: { u: { status: 'idle', error } } });
  });

  it('which games run is asked once; what was told meanwhile is newer than the answer', () => {
    const { onStatus, onExited, onLog, markRunning } = useGame.getState();
    onExited(ended('over', { code: 0 }));
    onStatus('starting', 'java', false);
    onLog('talking', [{ stream: 'out', text: 'x' }]);
    markRunning(['over', 'starting', 'talking', 'quiet']);
    const { slots } = useGame.getState();
    expect(Object.fromEntries(Object.entries(slots).map(([id, s]) => [id, s.status]))).toEqual({
      over: 'idle',
      starting: 'java',
      talking: 'running',
      quiet: 'running',
    });
  });

  it('a failed start from the tray is shown like one from the window, until the files are there', () => {
    const { onExited, showError, onInstalled } = useGame.getState();
    const error = { code: 'LAUNCH_NOT_INSTALLED', message: 'x' };
    onExited(ended('t', { error }));
    showError('t', error);
    expect(useGame.getState()).toMatchObject({ slots: { t: { status: 'idle', error, exit: { error } } } });
    onInstalled('t');
    expect(useGame.getState().slots.t).toMatchObject({ error: null, exit: null });
    // Loading files does not help against other errors, and a crash stays readable.
    const account = { code: 'INSTANCE_ACCOUNT_MISSING', message: 'x' };
    onExited(ended('t', { code: 1, secs: 9, log: 'a.log' }));
    showError('t', account);
    onInstalled('t');
    onInstalled('never-seen');
    expect(useGame.getState().slots.t).toMatchObject({ error: account, exit: { code: 1 } });
    expect(useGame.getState().slots).not.toHaveProperty('never-seen');
  });
});

describe('texts for every crash and launch code', () => {
  it('match the Rust list and exist in DE and EN', () => {
    const rust = readRepoFile('crates/dbl-launch/src/crash.rs');
    const block = rust.slice(rust.indexOf('pub const ALL_CODES'), rust.indexOf('];', rust.indexOf('pub const ALL_CODES')));
    const codes = [...block.matchAll(/"([A-Z_]+)"/g)].map((m) => m[1]!);
    expect([...codes].sort()).toEqual([...CRASH_CODES].sort());
    for (const code of CRASH_CODES) {
      for (const part of ['cause', 'fix']) {
        expect(de, code).toHaveProperty(`crash.${code}.${part}`);
        expect(en, code).toHaveProperty(`crash.${code}.${part}`);
      }
    }
    const launchRust =
      readRepoFile('crates/dbl-launch/src/error.rs') + readRepoFile('crates/dbl-instances/src/lib.rs') + readRepoFile('crates/dbl-loaders/src/lib.rs') + readRepoFile('crates/dbl-content/src/lib.rs');
    for (const m of launchRust.matchAll(/=> "([A-Z_]+)"/g)) {
      expect(LAUNCH_ERROR_CODES as readonly string[], m[1]).toContain(m[1]);
    }
    for (const code of LAUNCH_ERROR_CODES) {
      expect(de, code).toHaveProperty([`launchError.${code}`]);
      expect(en, code).toHaveProperty([`launchError.${code}`]);
    }
  });

  it('no command of the app answers with a code that has no text', () => {
    const files = ['accounts', 'capes', 'content', 'downloads', 'game', 'import', 'java', 'pictures', 'profile', 'settings', 'shell', 'skins', 'storage', 'updater'];
    const codes = new Set<string>();
    for (const file of files) {
      const rust = readRepoFile(`apps/launcher/src-tauri/src/${file}.rs`).split('#[cfg(test)]')[0]!;
      for (const m of rust.matchAll(/(?:\berr\(\s*|\bcode: )"(\w+)"/g)) codes.add(m[1]!);
      // Other errors that get a code of the app: `let code = match … { … => "network", … }`.
      for (const [block] of rust.matchAll(/let code = match[\s\S]*?\n\s*};/g)) {
        for (const m of block.matchAll(/=> "(\w+)"/g)) codes.add(m[1]!);
      }
    }
    expect(codes.size).toBeGreaterThan(20);
    codes.delete('cancelled'); // Never shown: the player did that.
    const known = new Set([...Object.keys(de), ...Object.keys(en).map((k) => `en:${k}`)]);
    const missing = [...codes].filter((code) => {
      const key = (JAVA_ERROR_CODES as readonly string[]).includes(code) ? [`javaError.${code}`] : [`launchError.${code}`, `authError.${code}`];
      return !key.some((k) => known.has(k) && known.has(`en:${k}`));
    });
    expect(missing).toEqual([]);
  });
});
