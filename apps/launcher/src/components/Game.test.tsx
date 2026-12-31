import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { de } from '../i18n/de';
import { en } from '../i18n/en';
import { CRASH_CODES, LAUNCH_ERROR_CODES, type GameExit, type InstanceView } from '../lib/game';
import { JAVA_ERROR_CODES } from '../lib/java';
import { useAuth } from '../stores/auth';
import { useDownloads } from '../stores/downloads';
import { MAX_LINES, useGame } from '../stores/game';
import { useImporter } from '../stores/importer';
import { usePlayer } from '../stores/player';
import { readRepoFile } from '../test/repo';
import { GameLog, levelOf } from './GameLog';
import { InstanceList } from './InstanceList';

const tauri = vi.hoisted(() => ({ desktop: true }));
vi.mock('../lib/tauri', async (orig) => ({ ...(await orig<typeof import('../lib/tauri')>()), isTauri: () => tauri.desktop }));

const game = vi.hoisted(() => ({
  listInstances: vi.fn(),
  createInstance: vi.fn(),
  deleteInstance: vi.fn(),
  needsFiles: vi.fn(),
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
  useGame.setState({ slots: {}, selected: null, reveal: null, problem: null });
  useDownloads.setState({ running: false, version: null, instance: null, progress: null, result: null, error: null, cancelled: false });
  usePlayer.setState({ pending: null, error: null });
  game.needsFiles.mockResolvedValue(false);
  acc.listAccounts.mockResolvedValue(signedIn);
  versions.listVersions.mockResolvedValue({ latestRelease: '26.4.1', versions: [{ id: '26.4.1', kind: 'release', releaseTime: '' }, { id: '1.12.2', kind: 'release', releaseTime: '' }] });
  versions.installVersion.mockReturnValue(new Promise(() => {}));
  versions.installInstance.mockReturnValue(new Promise(() => {}));
  game.listInstances.mockResolvedValue({ instances: [inst('Survival', { playtimeSecs: 5400 })], broken: 0 });
  game.launchGame.mockResolvedValue(undefined);
  game.stopGame.mockResolvedValue(undefined);
});

describe('InstanceList', () => {
  it('tells about an error that has no row, until it is closed', async () => {
    renderIt(<InstanceList />);
    await screen.findByText('Survival');
    act(() => useGame.getState().showError(null, { code: 'INSTANCE_NOT_FOUND', message: 'x' }));
    expect(screen.getByRole('alert')).toHaveTextContent('Diese Instanz gibt es nicht mehr.');
    await userEvent.click(screen.getByRole('button', { name: 'Schließen' }));
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('a zip that fails after a change of the page is told about later', async () => {
    let fail: (e: unknown) => void = () => {};
    zip.importInstance.mockReturnValueOnce(new Promise((_, r) => (fail = r)));
    const page = renderIt(<InstanceList />);
    await userEvent.click(await screen.findByRole('button', { name: 'Instanz importieren' }));
    page.unmount();
    await act(async () => fail({ code: 'INSTANCE_BAD_ZIP', message: 'x' }));
    renderIt(<InstanceList />);
    expect(await screen.findByRole('alert')).toHaveTextContent('Diese Zip-Datei geht nicht.');
  });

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

  it('shows the way of the files at the instance they are for, and scrolls there', async () => {
    const scrolledTo: Element[] = [];
    vi.spyOn(Element.prototype, 'scrollIntoView').mockImplementation(function (this: Element) {
      scrolledTo.push(this);
    });
    let done: (r: unknown) => void = () => {};
    versions.installInstance.mockReturnValue(new Promise((r) => (done = r)));
    const created = inst('Neu');
    game.createInstance.mockImplementation(async () => {
      game.listInstances.mockResolvedValue({ instances: [inst('Survival'), created], broken: 0 });
      return created;
    });
    renderIt(<InstanceList />);
    await userEvent.click(await screen.findByRole('button', { name: 'Instanz anlegen' }));
    const row = (await screen.findByText('Neu')).closest('li')!;
    await waitFor(() => expect(scrolledTo).toEqual([row]));
    expect(within(row).getByRole('status')).toHaveTextContent('Neu wird vorbereitet …');
    // The first news has no numbers yet.
    const progress = { totalFiles: 0, doneFiles: 0, failedFiles: 0, totalBytes: 0, doneBytes: 0 };
    act(() => useDownloads.getState().setProgress(progress));
    expect(within(row).queryByRole('progressbar')).toBeNull();
    act(() => useDownloads.getState().setProgress({ ...progress, totalFiles: 10, doneFiles: 4, totalBytes: 200, doneBytes: 84 }));
    expect(within(row).getByRole('progressbar')).toHaveAttribute('aria-valuenow', '42');
    expect(within(row).getByRole('button', { name: 'Wird geladen …' })).toBeDisabled();
    // The other one says what it waits for.
    const other = screen.getByText('Survival').closest('li')!;
    expect(within(other).getByRole('button', { name: 'Spielen' })).toBeDisabled();
    expect(other).toHaveTextContent('Erst warten, bis der Download fertig ist.');
    await act(async () => done({ version: '26.4.1', javaMajor: 25, downloaded: 9, skipped: 1, bytes: 200 }));
    expect(row).toHaveTextContent('Neu ist bereit: 9 Dateien geladen, 1 waren schon da.');
    expect(within(row).getByRole('button', { name: 'Spielen' })).toBeEnabled();
    vi.restoreAllMocks();
  });

  it('creates a further instance while another one still loads', async () => {
    useDownloads.setState({ running: true, version: 'Survival', instance: 'Survival-id' });
    game.createInstance.mockResolvedValue(inst('Neu'));
    renderIt(<InstanceList />);
    const button = await screen.findByRole('button', { name: 'Instanz anlegen' });
    await waitFor(() => expect(button).toBeEnabled());
    await userEvent.click(button);
    await waitFor(() => expect(button).toHaveTextContent('Instanz anlegen'));
    expect(game.createInstance).toHaveBeenCalled();
    expect(versions.installInstance).not.toHaveBeenCalled();
  });

  it('never leaves "create" off without a word', async () => {
    let fail: (e: unknown) => void = () => {};
    versions.listVersions.mockReturnValueOnce(new Promise((_, r) => (fail = r)));
    renderIt(<InstanceList />);
    const button = await screen.findByRole('button', { name: 'Instanz anlegen' });
    expect(button).toBeDisabled();
    expect(screen.getByRole('status')).toHaveTextContent('Die Minecraft-Versionen werden geladen …');
    await act(async () => fail({ code: 'network', message: 'x' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Keine Verbindung');
    expect(button).toBeDisabled();
    await userEvent.click(screen.getByRole('button', { name: 'Erneut versuchen' }));
    await waitFor(() => expect(button).toBeEnabled());
    expect(screen.queryByRole('alert')).toBeNull();
    // Rust needs a moment, or says no.
    game.createInstance.mockReturnValueOnce(new Promise((_, r) => (fail = r)));
    await userEvent.click(button);
    expect(button).toBeDisabled();
    expect(button).toHaveTextContent('Wird angelegt …');
    await act(async () => fail({ code: 'INSTANCE_IO', message: 'x' }));
    expect(await screen.findByRole('alert')).toBeInTheDocument();
    expect(button).toBeEnabled();
  });

  it('"Play" loads what is missing at the instance and then starts it', async () => {
    let done: (r: unknown) => void = () => {};
    game.needsFiles.mockResolvedValue(true);
    versions.installInstance.mockReturnValue(new Promise((r) => (done = r)));
    renderIt(<InstanceList />);
    await userEvent.click(await screen.findByRole('button', { name: 'Spielen' }));
    expect(await screen.findByRole('button', { name: 'Wird geladen …' })).toBeDisabled();
    expect(game.launchGame).not.toHaveBeenCalled();
    await act(async () => done({ version: '26.4.1', javaMajor: 25, downloaded: 9, skipped: 1, bytes: 200 }));
    await waitFor(() => expect(game.launchGame).toHaveBeenCalledWith('Survival-id'));
    expect(screen.queryByText(/ist bereit/)).toBeNull();
  });

  it('deleting an instance stops loading its files', async () => {
    game.deleteInstance.mockResolvedValue(undefined);
    versions.cancelInstall.mockResolvedValue(undefined);
    useDownloads.setState({ running: true, version: 'x', instance: 'other' });
    renderIt(<InstanceList />);
    const remove = async () => {
      await userEvent.click(await screen.findByRole('button', { name: 'Löschen' }));
      await userEvent.click(screen.getByRole('button', { name: 'Ja, löschen' }));
    };
    await remove();
    await waitFor(() => expect(game.deleteInstance).toHaveBeenCalledTimes(1));
    expect(versions.cancelInstall).not.toHaveBeenCalled();
    act(() => useDownloads.setState({ instance: 'Survival-id' }));
    await userEvent.click(screen.getByRole('button', { name: 'Ja, löschen' }));
    await waitFor(() => expect(versions.cancelInstall).toHaveBeenCalled());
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
    expect((await screen.findAllByRole('alert')).map((a) => a.textContent)).toEqual([
      expect.stringMatching(/^Keine Verbindung/),
      expect.stringMatching(/noch nicht vollständig installiert.*Installieren/),
    ]);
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
    expect(useGame.getState().slots.z).toEqual({ status: 'preparing', offline: false, lines: [], exit: null, error: null });
    onStatus('z', 'java', false);
    onStatus('z', 'running', true);
    expect(useGame.getState().slots.z).toMatchObject({ status: 'running', offline: true, exit: null });
  });

  it('a crash and a late start error are shown with their instance, a normal end is not', () => {
    const { select, onExited } = useGame.getState();
    select('other');
    onExited(ended('t', { code: 0 }));
    onExited(ended('t', { code: 143, stoppedByUser: true }));
    expect(useGame.getState()).toMatchObject({ selected: 'other', reveal: null });
    onExited(ended('t', { code: 1 }));
    expect(useGame.getState()).toMatchObject({ selected: 't', reveal: 't', slots: { t: { error: null, exit: { code: 1 } } } });
    const error = { code: 'LAUNCH_SPAWN', message: 'x' };
    onExited(ended('u', { error }));
    expect(useGame.getState()).toMatchObject({ selected: 'u', reveal: 'u', slots: { u: { status: 'idle', error } } });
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
    expect(useGame.getState()).toMatchObject({ selected: 't', slots: { t: { status: 'idle', error, exit: { error } } } });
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
      readRepoFile('crates/dbl-launch/src/error.rs') + readRepoFile('crates/dbl-instances/src/lib.rs') + readRepoFile('crates/dbl-loaders/src/lib.rs');
    for (const m of launchRust.matchAll(/=> "([A-Z_]+)"/g)) {
      expect(LAUNCH_ERROR_CODES as readonly string[], m[1]).toContain(m[1]);
    }
    for (const code of LAUNCH_ERROR_CODES) {
      expect(de, code).toHaveProperty([`launchError.${code}`]);
      expect(en, code).toHaveProperty([`launchError.${code}`]);
    }
  });

  it('no command of the app answers with a code that has no text', () => {
    const files = ['accounts', 'downloads', 'game', 'import', 'java', 'settings', 'shell', 'storage', 'updater'];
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
