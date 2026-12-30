import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { de } from '../i18n/de';
import { en } from '../i18n/en';
import { CRASH_CODES, LAUNCH_ERROR_CODES, type InstanceView } from '../lib/game';
import { useAuth } from '../stores/auth';
import { useDownloads } from '../stores/downloads';
import { MAX_LINES, useGame } from '../stores/game';
import { useImporter } from '../stores/importer';
import { readRepoFile } from '../test/repo';
import { GameLog, levelOf } from './GameLog';
import { InstanceList } from './InstanceList';

const tauri = vi.hoisted(() => ({ desktop: true }));
vi.mock('../lib/tauri', async (orig) => ({ ...(await orig<typeof import('../lib/tauri')>()), isTauri: () => tauri.desktop }));

const game = vi.hoisted(() => ({
  listInstances: vi.fn(),
  createInstance: vi.fn(),
  deleteInstance: vi.fn(),
  launchGame: vi.fn(),
  stopGame: vi.fn(),
  uploadLog: vi.fn(),
  openLogPage: vi.fn(),
}));
vi.mock('../lib/game', async (orig) => ({ ...(await orig<typeof import('../lib/game')>()), ...game }));

const acc = vi.hoisted(() => ({ listAccounts: vi.fn() }));
vi.mock('../lib/accounts', async (orig) => ({ ...(await orig<typeof import('../lib/accounts')>()), ...acc }));

const versions = vi.hoisted(() => ({
  listVersions: vi.fn(),
  installVersion: vi.fn(),
  installInstance: vi.fn(),
  listLoaderVersions: vi.fn(),
  cancelInstall: vi.fn(),
}));
vi.mock('../lib/versions', async (orig) => ({ ...(await orig<typeof import('../lib/versions')>()), ...versions }));

vi.mock('../lib/importer', async (orig) => ({
  ...(await orig<typeof import('../lib/importer')>()),
  scanImports: async () => ({ found: [], problems: [] }),
}));
const zip = vi.hoisted(() => ({ importInstance: vi.fn() }));
vi.mock('../lib/instance', async (orig) => ({ ...(await orig<typeof import('../lib/instance')>()), ...zip }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: async () => '/x/a.zip' }));

const inst = (name: string, extra: Partial<InstanceView> = {}): InstanceView => ({
  id: `${name}-id`,
  name,
  minecraft: '26.4.1',
  loader: 'vanilla',
  favorite: false,
  group: null,
  lastPlayedAt: null,
  playtimeSecs: 0,
  running: false,
  ...extra,
});

const signedIn = { persistent: true, desktop: true, accounts: [{ id: 'a', mcUuid: 'u', name: 'DB_Tester', skinUrl: null, skinModel: 'classic', capeUrl: null, status: 'ready', active: true, lastVerifiedAt: 1, canPlayOffline: true }] };

function renderIt(ui: React.ReactNode) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
  return render(<QueryClientProvider client={client}>{ui}</QueryClientProvider>);
}

beforeEach(() => {
  vi.clearAllMocks();
  tauri.desktop = true;
  useGame.setState({ slots: {}, selected: null });
  useDownloads.setState({ running: false, version: null, progress: null, result: null, error: null, cancelled: false });
  acc.listAccounts.mockResolvedValue(signedIn);
  versions.listVersions.mockResolvedValue({ latestRelease: '26.4.1', versions: [{ id: '26.4.1', kind: 'release', releaseTime: '' }, { id: '1.12.2', kind: 'release', releaseTime: '' }] });
  versions.installVersion.mockReturnValue(new Promise(() => {}));
  versions.installInstance.mockReturnValue(new Promise(() => {}));
  game.listInstances.mockResolvedValue({ instances: [inst('Survival', { playtimeSecs: 5400 })], broken: 0 });
  game.launchGame.mockResolvedValue(undefined);
  game.stopGame.mockResolvedValue(undefined);
});

describe('InstanceList', () => {
  it('creates an instance and loads its version right away', async () => {
    game.createInstance.mockResolvedValue(inst('Neu', { minecraft: '1.12.2' }));
    renderIt(<InstanceList />);
    await screen.findByRole('option', { name: '1.12.2' });
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Version' }), '1.12.2');
    await userEvent.type(screen.getByRole('textbox', { name: 'Name' }), 'Neu');
    await userEvent.click(screen.getByRole('button', { name: 'Instanz anlegen' }));
    expect(game.createInstance).toHaveBeenCalledWith('Neu', '1.12.2', undefined);
    await waitFor(() => expect(versions.installInstance).toHaveBeenCalledWith('Neu-id'));
    expect(versions.listLoaderVersions).not.toHaveBeenCalled();
  });

  it('loads the game for an imported zip as well, if it can start', async () => {
    let done: (i: ReturnType<typeof inst>) => void = () => {};
    zip.importInstance.mockReturnValueOnce(new Promise((r) => (done = r))).mockResolvedValueOnce(inst('Welt'));
    renderIt(<InstanceList />);
    const button = await screen.findByRole('button', { name: 'Instanz importieren' });
    await userEvent.click(button);
    // A large file takes a while.
    expect(button).toBeDisabled();
    expect(screen.getByRole('status')).toHaveTextContent('Dateien werden kopiert …');
    await act(async () => done(inst('Technik', { loader: 'forge' })));
    expect(await screen.findByText('„Technik“ importiert.')).toBeInTheDocument();
    expect(screen.queryByText(/Dateien werden kopiert/)).toBeNull();
    expect(versions.installInstance).not.toHaveBeenCalled();
    await userEvent.click(button);
    await waitFor(() => expect(versions.installInstance.mock.calls).toEqual([['Welt-id']]));
  });

  it('shows an import again after a change of the page', async () => {
    useImporter.setState({ running: true, progress: { phase: 'copying', index: 1, count: 1, name: 'Alt', doneBytes: 1, totalBytes: 4 } });
    renderIt(<InstanceList />);
    const button = screen.getByRole('button', { name: 'Aus anderem Launcher' });
    expect(button).toBeDisabled();
    expect(button).toHaveAttribute('aria-expanded', 'true');
    expect(screen.getByRole('progressbar', { name: 'Import-Fortschritt' })).toHaveAttribute('aria-valuenow', '25');
    act(() => useImporter.getState().onFinished({ imported: [{ id: 'x', name: 'Alt', loader: 'vanilla', links: [] }], failed: [], cancelled: false, noSpace: null }));
    expect(screen.getByText('1 importiert: Alt')).toBeInTheDocument();
    await userEvent.click(button);
    expect(button).toHaveAttribute('aria-expanded', 'false');
    // Opened again: a new search, not the old result.
    await userEvent.click(button);
    expect(await screen.findByText(/Nichts gefunden/)).toBeInTheDocument();
    expect(screen.queryByText('1 importiert: Alt')).toBeNull();
  });

  it('creates a Fabric instance with the newest stable loader by default', async () => {
    versions.listLoaderVersions.mockResolvedValue([
      { version: '0.18.0-beta.1', stable: false },
      { version: '0.17.2', stable: true },
      { version: '0.17.1', stable: true },
    ]);
    game.createInstance.mockResolvedValue(inst('Fabric 26.4.1', { loader: 'fabric', loaderVersion: '0.17.2' }));
    renderIt(<InstanceList />);
    await screen.findByRole('option', { name: '26.4.1' });
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Modloader' }), 'fabric');
    const loaderVersion = await screen.findByRole('combobox', { name: 'Loader-Version' });
    expect(loaderVersion).toHaveValue('0.17.2');
    expect(screen.getByRole('option', { name: '0.18.0-beta.1 (Beta)' })).toBeInTheDocument();
    expect(versions.listLoaderVersions).toHaveBeenCalledWith('fabric', '26.4.1');
    expect(screen.getByRole('textbox', { name: 'Name' })).toHaveAttribute('placeholder', 'Fabric 26.4.1');
    await userEvent.click(screen.getByRole('button', { name: 'Instanz anlegen' }));
    expect(game.createInstance).toHaveBeenCalledWith('Fabric 26.4.1', '26.4.1', { kind: 'fabric', version: '0.17.2' });
    await waitFor(() => expect(versions.installInstance).toHaveBeenCalledWith('Fabric 26.4.1-id'));
  });

  it('says so when the loader does not exist for the version', async () => {
    versions.listLoaderVersions.mockResolvedValue([]);
    renderIt(<InstanceList />);
    await screen.findByRole('option', { name: '26.4.1' });
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Modloader' }), 'quilt');
    expect(await screen.findByText(/Quilt gibt es für Minecraft 26\.4\.1 nicht/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Instanz anlegen' })).toBeDisabled();
    expect(screen.queryByRole('combobox', { name: 'Loader-Version' })).toBeNull();
  });

  it('shows the loader and its version in the list', async () => {
    game.listInstances.mockResolvedValue({ instances: [inst('Mods', { loader: 'quilt', loaderVersion: '0.28.1' })], broken: 0 });
    renderIt(<InstanceList />);
    expect(await screen.findByText(/26\.4\.1 · Quilt 0\.28\.1/)).toBeInTheDocument();
  });

  it('shows which instances use the folder of another launcher', async () => {
    game.listInstances.mockResolvedValue({ instances: [inst('Prism', { linked: true, playtimeSecs: 3600 }), inst('Eigene')], broken: 0 });
    renderIt(<InstanceList />);
    expect(await screen.findByText('26.4.1 · 1.0 h gespielt · verknüpft')).toBeInTheDocument();
    expect(screen.getAllByText(/verknüpft/)).toHaveLength(1);
    // Deleting one of them: its worlds belong to the other launcher and stay.
    for (const button of screen.getAllByRole('button', { name: 'Löschen' })) await userEvent.click(button);
    expect(screen.getAllByRole('alertdialog').map((d) => /Ordner mit den Welten bleibt/.test(d.textContent ?? ''))).toEqual([true, false]);
  });

  it('plays when signed in, opens the login otherwise', async () => {
    renderIt(<InstanceList />);
    expect(await screen.findByText(/1\.5 h gespielt/)).toBeInTheDocument();
    await screen.findByRole('button', { name: 'Spielen' });
    await waitFor(() => expect(acc.listAccounts).toHaveBeenCalled());
    await userEvent.click(screen.getByRole('button', { name: 'Spielen' }));
    expect(game.launchGame).toHaveBeenCalledWith('Survival-id');
    expect(screen.getByRole('button', { name: 'Wird vorbereitet …' })).toBeDisabled();
    act(() => useGame.getState().onStatus('Survival-id', 'running', false));
    await userEvent.click(screen.getByRole('button', { name: 'Beenden' }));
    expect(game.stopGame).toHaveBeenCalledWith('Survival-id');
  });

  it('without an account the login opens', async () => {
    acc.listAccounts.mockResolvedValue({ persistent: true, desktop: true, accounts: [] });
    const open = vi.fn();
    useAuth.setState({ open });
    renderIt(<InstanceList />);
    await userEvent.click(await screen.findByRole('button', { name: 'Spielen' }));
    expect(open).toHaveBeenCalled();
    expect(game.launchGame).not.toHaveBeenCalled();
  });

  it('a missing installation offers the repair', async () => {
    game.launchGame.mockRejectedValue({ code: 'LAUNCH_NOT_INSTALLED', message: 'x' });
    renderIt(<InstanceList />);
    await userEvent.click(await screen.findByRole('button', { name: 'Spielen' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('noch nicht vollständig installiert');
    // Without success the message stays.
    versions.installInstance.mockRejectedValueOnce({ code: 'network', message: 'x' });
    await userEvent.click(screen.getByRole('button', { name: 'Installieren / Reparieren' }));
    // The whole instance (with its loader), not only the Minecraft version.
    expect(versions.installInstance).toHaveBeenCalledWith('Survival-id');
    expect(await screen.findByRole('alert')).toBeInTheDocument();
    versions.installInstance.mockResolvedValueOnce({});
    await userEvent.click(screen.getByRole('button', { name: 'Installieren / Reparieren' }));
    await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
    expect(screen.getByRole('button', { name: 'Spielen' })).toBeEnabled();
  });

  it('a broken version file also offers the repair of the whole instance', async () => {
    game.launchGame.mockRejectedValue({ code: 'LAUNCH_BAD_VERSION', message: 'x' });
    renderIt(<InstanceList />);
    await userEvent.click(await screen.findByRole('button', { name: 'Spielen' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Installieren / Reparieren' }));
    expect(versions.installInstance).toHaveBeenCalledWith('Survival-id');
  });

  it('switching the loader starts from its newest stable version', async () => {
    versions.listLoaderVersions.mockImplementation(async (kind: string) =>
      kind === 'fabric'
        ? [{ version: '0.20.1', stable: true }, { version: '0.20.0', stable: true }]
        : [{ version: '0.30.2', stable: true }, { version: '0.20.0', stable: true }],
    );
    renderIt(<InstanceList />);
    await screen.findByRole('option', { name: '26.4.1' });
    const kind = screen.getByRole('combobox', { name: 'Modloader' });
    await userEvent.selectOptions(kind, 'fabric');
    await screen.findByRole('option', { name: '0.20.0' });
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Loader-Version' }), '0.20.0');
    await userEvent.selectOptions(kind, 'quilt');
    await screen.findByRole('option', { name: '0.30.2' });
    expect(screen.getByRole('combobox', { name: 'Loader-Version' })).toHaveValue('0.30.2');
  });

  it('cancel while preparing stops it without an error; no start during a download', async () => {
    let fail: (e: unknown) => void = () => {};
    game.launchGame.mockReturnValue(new Promise((_, r) => (fail = r)));
    game.stopGame.mockImplementation(async () => fail({ code: 'cancelled', message: 'Abgebrochen.' }));
    renderIt(<InstanceList />);
    await userEvent.click(await screen.findByRole('button', { name: 'Spielen' }));
    await userEvent.click(screen.getByRole('button', { name: 'Abbrechen' }));
    expect(game.stopGame).toHaveBeenCalledWith('Survival-id');
    expect(await screen.findByRole('button', { name: 'Spielen' })).toBeEnabled();
    expect(screen.queryByRole('alert')).toBeNull();

    act(() => useDownloads.setState({ running: true, version: '26.4.1' }));
    expect(screen.getByRole('button', { name: 'Spielen' })).toBeDisabled();
  });

  it('deleting asks first', async () => {
    game.deleteInstance.mockResolvedValue(undefined);
    renderIt(<InstanceList />);
    await userEvent.click(await screen.findByRole('button', { name: 'Löschen' }));
    expect(game.deleteInstance).not.toHaveBeenCalled();
    expect(screen.getByText(/Papierkorb/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Ja, löschen' }));
    expect(game.deleteInstance).toHaveBeenCalledWith('Survival-id');
  });
});

describe('GameLog', () => {
  const lines = [
    { stream: 'launcher' as const, text: 'Start: /j/bin/java --accessToken ***' },
    { stream: 'out' as const, text: '[12:00:00] [Render thread/INFO]: Setting user: DB_Tester' },
    { stream: 'out' as const, text: '[12:00:01] [Render thread/WARN]: Missing sound' },
    { stream: 'err' as const, text: 'Exception in thread "main" java.lang.OutOfMemoryError: Java heap space' },
  ];

  it('shows, filters and searches the live log; explains the crash', async () => {
    useGame.setState({ selected: 'i', slots: { i: { status: 'running', offline: true, lines: [], exit: null, error: null } } });
    renderIt(<GameLog />);
    act(() => useGame.getState().onLog('i', lines));
    const log = screen.getByRole('log');
    expect(log).toHaveTextContent('Setting user');
    expect(screen.getByText(/Offline gestartet/)).toBeInTheDocument();

    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Filter' }), 'error');
    expect(log).not.toHaveTextContent('Setting user');
    expect(log).toHaveTextContent('OutOfMemoryError');
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Filter' }), 'all');
    await userEvent.type(screen.getByRole('searchbox'), 'sound');
    expect(log).toHaveTextContent('Missing sound');
    expect(log).not.toHaveTextContent('OutOfMemoryError');

    act(() => useGame.getState().onExited({ instanceId: 'i', code: 1, secs: 3, stoppedByUser: false, findings: [{ code: 'OUT_OF_MEMORY', detail: null }], error: null, log: 'a.log' }));
    expect(screen.getByRole('alert')).toHaveTextContent('Zu wenig Arbeitsspeicher');
    expect(screen.getByRole('alert')).toHaveTextContent('mehr RAM');
  });

  it('uploads only after confirming, then offers to open the page', async () => {
    game.uploadLog.mockResolvedValue('https://mclo.gs/abc');
    useGame.setState({ selected: 'i', slots: { i: { status: 'idle', offline: false, lines, exit: { instanceId: 'i', code: 0, secs: 9, stoppedByUser: false, findings: [], error: null, log: '000001700000-00.log' }, error: null } } });
    renderIt(<GameLog />);
    await userEvent.click(screen.getByRole('button', { name: 'Log zu mclo.gs hochladen' }));
    expect(game.uploadLog).not.toHaveBeenCalled();
    expect(screen.getByText(/öffentlich auf mclo.gs/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Ja, hochladen' }));
    expect(game.uploadLog).toHaveBeenCalledWith('i', '000001700000-00.log');
    expect(await screen.findByText('https://mclo.gs/abc')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Öffnen' }));
    expect(game.openLogPage).toHaveBeenCalledWith('https://mclo.gs/abc');
  });

  it('a start that failed before the game ran offers no upload (no log of its own)', () => {
    useGame.setState({ selected: 'i', slots: { i: { status: 'idle', offline: false, lines: [], exit: { instanceId: 'i', code: null, secs: 0, stoppedByUser: false, findings: [], error: { code: 'LAUNCH_NOT_INSTALLED', message: 'x' }, log: null }, error: null } } });
    renderIt(<GameLog />);
    expect(screen.getByRole('alert')).toHaveTextContent('Start hat nicht geklappt');
    expect(screen.queryByRole('button', { name: 'Log zu mclo.gs hochladen' })).toBeNull();
  });

  it('a stopped game is no crash', () => {
    useGame.setState({ selected: 'i', slots: { i: { status: 'idle', offline: false, lines, exit: { instanceId: 'i', code: null, secs: 9, stoppedByUser: true, findings: [], error: null, log: 'a.log' }, error: null } } });
    renderIt(<GameLog />);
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
  it('a late "preparing" after a failed start does not lock the button', async () => {
    game.launchGame.mockRejectedValue({ code: 'LOADER_UNSUPPORTED', message: 'x' });
    await useGame.getState().launch('z');
    useGame.getState().onStatus('z', 'preparing', false);
    expect(useGame.getState().slots.z).toMatchObject({ status: 'idle', error: { code: 'LOADER_UNSUPPORTED' } });
    // Later it was started from the tray: the old error must not hide the running game.
    useGame.getState().onStatus('z', 'running', false);
    expect(useGame.getState().slots.z).toMatchObject({ status: 'running', error: null });
  });

  it('a failed start from the tray is shown like one from the window, until the files are there', () => {
    const { onExited, onStartFailed, onInstalled } = useGame.getState();
    const error = { code: 'LAUNCH_NOT_INSTALLED', message: 'x' };
    onExited({ instanceId: 't', code: null, secs: 0, stoppedByUser: false, findings: [], error, log: null });
    onStartFailed('t', error);
    expect(useGame.getState()).toMatchObject({ selected: 't', slots: { t: { status: 'idle', error, exit: { error } } } });
    onInstalled('t');
    expect(useGame.getState().slots.t).toMatchObject({ error: null, exit: null });
    // Loading files does not help against other errors, and a crash stays readable.
    const account = { code: 'INSTANCE_ACCOUNT_MISSING', message: 'x' };
    onExited({ instanceId: 't', code: 1, secs: 9, stoppedByUser: false, findings: [], error: null, log: 'a.log' });
    onStartFailed('t', account);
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
      readRepoFile('crates/dbl-launch/src/error.rs') + readRepoFile('crates/dbl-instances/src/lib.rs') + readRepoFile('crates/dbl-loaders/src/lib.rs');
    for (const m of launchRust.matchAll(/=> "([A-Z_]+)"/g)) {
      expect(LAUNCH_ERROR_CODES as readonly string[], m[1]).toContain(m[1]);
    }
    for (const code of LAUNCH_ERROR_CODES) {
      expect(de, code).toHaveProperty(`launchError.${code}`);
      expect(en, code).toHaveProperty(`launchError.${code}`);
    }
  });
});
