import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Instance } from '../lib/instance';
import { useGame } from '../stores/game';
import { useSettings } from '../stores/settings';
import { InstanceSettings } from './InstanceSettings';
import { groupInstances } from './InstanceList';

vi.mock('../lib/tauri', async (orig) => ({ ...(await orig<typeof import('../lib/tauri')>()), isTauri: () => true }));
const api = vi.hoisted(() => ({
  getInstance: vi.fn(),
  updateInstance: vi.fn(),
  systemMemory: vi.fn(),
  duplicateInstance: vi.fn(),
  exportInstance: vi.fn(),
  openInstanceFolder: vi.fn(),
  createShortcut: vi.fn(),
}));
vi.mock('../lib/instance', async (orig) => ({ ...(await orig<typeof import('../lib/instance')>()), ...api }));
const dialog = vi.hoisted(() => ({ open: vi.fn(), save: vi.fn() }));
vi.mock('@tauri-apps/plugin-dialog', () => dialog);
const loaders = vi.hoisted(() => ({ listLoaderVersions: vi.fn() }));
vi.mock('../lib/versions', async (orig) => ({
  ...(await orig<typeof import('../lib/versions')>()),
  listVersions: vi.fn().mockResolvedValue({ latestRelease: '26.4.1', versions: [{ id: '26.4.1', kind: 'release', releaseTime: '' }] }),
  listLoaderVersions: loaders.listLoaderVersions,
}));
vi.mock('../lib/accounts', async (orig) => ({
  ...(await orig<typeof import('../lib/accounts')>()),
  listAccounts: vi.fn().mockResolvedValue({ persistent: true, desktop: true, accounts: [{ id: 'acc-1', name: 'DB_Tester' }] }),
}));

const base: Instance = {
  id: 'i1',
  name: 'Survival',
  group: null,
  tags: [],
  favorite: false,
  game: { minecraft: '1.20.4', loader: { kind: 'fabric', version: '0.17.2' } },
  java: { mode: 'auto' },
  memory: { minMb: 1024, maxMb: 4096 },
  jvmArgs: ['-XX:+UseG1GC'],
  env: {},
  resolution: null,
  account: null,
  linkedGameDir: null,
  launchBehavior: null,
  quickPlay: null,
  playtimeSecs: 0,
  lastPlayedAt: null,
};

function renderIt() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <InstanceSettings id="i1" onClose={() => {}} />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  useSettings.setState({ language: 'de' });
  api.getInstance.mockResolvedValue(base);
  api.updateInstance.mockImplementation(async (_id: string, p: Partial<Instance>) => ({ ...base, ...p }));
  api.systemMemory.mockResolvedValue({ totalMb: 16384, recommended: { minMb: 512, maxMb: 2048 } });
  loaders.listLoaderVersions.mockImplementation(async (kind: string, mc: string) =>
    kind === 'quilt'
      ? // Quilt shares version numbers with Fabric (0.17.2 is an old Quilt release).
        [{ version: '0.28.1', stable: true }, { version: '0.17.2', stable: true }]
      : mc === '1.20.4'
        ? [{ version: '0.17.2', stable: true }, { version: '0.17.1', stable: true }]
        : [{ version: '0.18.0-beta.1', stable: false }, { version: '0.18.0', stable: true }],
  );
});

describe('InstanceSettings', () => {
  it('saves memory, account, quick play, JVM arguments; keeps the loader', async () => {
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Empfohlen: 2.0 GB' }));
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Konto' }), 'acc-1');
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Direkt starten in' }), 'server');
    await userEvent.type(screen.getByRole('textbox', { name: 'Welt, Server-Adresse oder Realm-ID' }), 'play.example.net');
    await userEvent.click(screen.getByText('Erweitert'));
    const jvm = screen.getByRole('textbox', { name: 'JVM-Argumente' });
    await userEvent.clear(jvm);
    await userEvent.type(jvm, '-Xss2M -javaagent:x.jar');
    expect(screen.getByRole('alert')).toHaveTextContent('fremden Code');
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    // Only the changed fields; the own minimum (1024) stays because it fits under 2048.
    expect(api.updateInstance).toHaveBeenCalledWith('i1', {
      memory: { minMb: 1024, maxMb: 2048 },
      account: 'acc-1',
      quickPlay: { kind: 'server', address: 'play.example.net' },
      jvmArgs: ['-Xss2M', '-javaagent:x.jar'],
    });
    expect(await screen.findByText('Gespeichert.')).toBeInTheDocument();
  });

  it('saving an unchanged form sends nothing that could overwrite other changes', async () => {
    api.getInstance.mockResolvedValue({ ...base, jvmArgs: ['-Dx="a"'], env: { A: '1' } });
    renderIt();
    await userEvent.type(await screen.findByRole('textbox', { name: 'Name' }), '!');
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    expect(api.updateInstance).toHaveBeenCalledWith('i1', { name: 'Survival!' });
  });

  it('a new Minecraft version without the old loader version takes the newest stable one', async () => {
    renderIt();
    expect(await screen.findByRole('combobox', { name: 'Loader-Version' })).toHaveValue('0.17.2');
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Version' }), '26.4.1');
    await screen.findByRole('option', { name: '0.18.0-beta.1 (Beta)' });
    expect(screen.getByRole('combobox', { name: 'Loader-Version' })).toHaveValue('0.18.0');
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    expect(api.updateInstance).toHaveBeenCalledWith('i1', {
      game: { minecraft: '26.4.1', loader: { kind: 'fabric', version: '0.18.0' } },
    });
  });

  it('switches to vanilla; a loader missing for the version blocks saving', async () => {
    renderIt();
    await userEvent.selectOptions(await screen.findByRole('combobox', { name: 'Modloader' }), 'vanilla');
    expect(screen.queryByRole('combobox', { name: 'Loader-Version' })).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    expect(api.updateInstance).toHaveBeenCalledWith('i1', { game: { minecraft: '1.20.4', loader: { kind: 'vanilla' } } });

    loaders.listLoaderVersions.mockResolvedValue([]);
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Modloader' }), 'quilt');
    expect(await screen.findByText(/Quilt gibt es für Minecraft 1\.20\.4 nicht/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Speichern' })).toBeDisabled();
  });

  it('another loader starts from its newest stable version, not the shared number', async () => {
    renderIt();
    const kind = await screen.findByRole('combobox', { name: 'Modloader' });
    await screen.findByRole('option', { name: '0.17.1' });
    await userEvent.selectOptions(kind, 'quilt');
    await screen.findByRole('option', { name: '0.28.1' });
    expect(screen.getByRole('combobox', { name: 'Loader-Version' })).toHaveValue('0.28.1');
    // Back to the saved loader: the saved version again, nothing to save.
    await userEvent.selectOptions(kind, 'fabric');
    await screen.findByRole('option', { name: '0.17.1' });
    expect(screen.getByRole('combobox', { name: 'Loader-Version' })).toHaveValue('0.17.2');
    await userEvent.type(screen.getByRole('textbox', { name: 'Name' }), '!');
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    expect(api.updateInstance).toHaveBeenCalledWith('i1', { name: 'Survival!' });
  });

  it('a changed loader waits for its list; an untouched one never blocks saving', async () => {
    // The saved version is not in the (empty) list: shown, kept, saving other fields works.
    loaders.listLoaderVersions.mockResolvedValue([]);
    renderIt();
    expect(await screen.findByText(/Fabric gibt es für Minecraft 1\.20\.4 nicht/)).toBeInTheDocument();
    expect(screen.getByRole('combobox', { name: 'Loader-Version' })).toHaveValue('0.17.2');
    await userEvent.type(screen.getByRole('textbox', { name: 'Name' }), '!');
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    expect(api.updateInstance).toHaveBeenCalledWith('i1', { name: 'Survival!' });

    // Another Minecraft version while its list is still loading (or offline): no save yet.
    loaders.listLoaderVersions.mockReturnValue(new Promise(() => {}));
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Version' }), '26.4.1');
    expect(screen.getByRole('button', { name: 'Speichern' })).toBeDisabled();
  });

  it('a saved version the list lacks stays selectable and keeps its beta mark', async () => {
    api.getInstance.mockResolvedValue({ ...base, game: { minecraft: '1.20.4', loader: { kind: 'quilt', version: '0.29.0-beta.3' } } });
    renderIt();
    await screen.findByRole('option', { name: '0.28.1' });
    const select = screen.getByRole('combobox', { name: 'Loader-Version' });
    expect(select).toHaveValue('0.29.0-beta.3');
    expect(screen.getByRole('option', { name: '0.29.0-beta.3 (Beta)' })).toBeInTheDocument();
    await userEvent.selectOptions(select, '0.28.1');
    await userEvent.selectOptions(select, '0.29.0-beta.3');
    expect(select).toHaveValue('0.29.0-beta.3');
  });

  it('a loader that does not start yet is shown and kept', async () => {
    api.getInstance.mockResolvedValue({ ...base, game: { minecraft: '1.20.1', loader: { kind: 'forge', version: '47.2.0' } } });
    renderIt();
    expect(await screen.findByText(/Forge 47\.2\.0 · startet erst nach einem späteren Update/)).toBeInTheDocument();
    expect(screen.queryByRole('combobox', { name: 'Modloader' })).toBeNull();
    await userEvent.type(screen.getByRole('textbox', { name: 'Name' }), '!');
    expect(loaders.listLoaderVersions).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    expect(api.updateInstance).toHaveBeenCalledWith('i1', { name: 'Survival!' });
  });

  it('export asks for a file, then reports where it went and what is not in there', async () => {
    dialog.save.mockResolvedValue('/home/u/survival');
    let done: (zip: { path: string; links: string[] }) => void = () => {};
    api.exportInstance.mockReturnValue(new Promise((r) => (done = r)));
    renderIt();
    const button = await screen.findByRole('button', { name: 'Exportieren' });
    await userEvent.click(button);
    expect(api.exportInstance).toHaveBeenCalledWith('i1', '/home/u/survival');
    // It can take minutes: told, and not begun a second time.
    expect(screen.getByRole('status')).toHaveTextContent('Dateien werden kopiert … Lass den Launcher offen.');
    const locked = () => ['Exportieren', 'Duplizieren'].map((name) => (screen.getByRole('button', { name }) as HTMLButtonElement).disabled);
    expect(locked()).toEqual([true, true]);
    // Saving meanwhile is fine and changes nothing about that.
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    expect(await screen.findByText('Gespeichert.')).toBeInTheDocument();
    expect(screen.getByText(/^Dateien werden kopiert/)).toBeInTheDocument();
    expect(locked()).toEqual([true, true]);
    await act(async () => done({ path: '/home/u/survival.zip', links: ['saves'] }));
    expect(screen.getByRole('status')).toHaveTextContent(
      /^Exportiert nach \/home\/u\/survival\.zip „Survival“: Nur verknüpft und darum nicht mitkopiert: saves$/,
    );
    expect(button).toBeEnabled();
  });

  it('a failed copy ends the note and shows the reason', async () => {
    api.duplicateInstance.mockRejectedValue({ code: 'INSTANCE_BUSY', message: 'x' });
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Duplizieren' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Von dieser Instanz wird gerade eine Kopie gemacht');
    expect(screen.queryByRole('status')).toBeNull();
    expect(screen.getByRole('button', { name: 'Duplizieren' })).toBeEnabled();
  });

  it('a copy that fails after the settings were closed is told in the list', async () => {
    let fail: (e: unknown) => void = () => {};
    api.duplicateInstance.mockReturnValueOnce(new Promise((_, r) => (fail = r)));
    const page = renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Duplizieren' }));
    page.unmount();
    const error = { code: 'INSTANCE_NO_SPACE', message: 'x' };
    await act(async () => fail(error));
    expect(useGame.getState()).toMatchObject({ reveal: 'i1', slots: { i1: { error } } });
  });

  it('after saving, errors about the old settings are gone', async () => {
    const error = { code: 'INSTANCE_LINK_MISSING', message: 'x' };
    // As after a failed start: Rust reports it with its end as well.
    useGame.getState().onExited({ instanceId: 'i1', code: null, secs: 0, stoppedByUser: false, findings: [], error, log: null });
    api.openInstanceFolder.mockRejectedValue(error);
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Ordner öffnen' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Der verknüpfte Ordner ist nicht da.');
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    expect(await screen.findByText('Gespeichert.')).toBeInTheDocument();
    expect(screen.queryByRole('alert')).toBeNull();
    expect(useGame.getState().slots.i1).toMatchObject({ error: null, exit: null });
  });

  it('duplicating tells about links that are missing in the copy', async () => {
    api.duplicateInstance.mockResolvedValueOnce({ name: 'Survival (Kopie)', links: [] });
    renderIt();
    const button = await screen.findByRole('button', { name: 'Duplizieren' });
    await userEvent.click(button);
    expect(await screen.findByText('„Survival (Kopie)“ angelegt.')).toBeInTheDocument();
    const links = Array.from({ length: 12 }, (_, i) => `.minecraft/saves/W${i}`);
    api.duplicateInstance.mockResolvedValueOnce({ name: 'Zweite', links });
    await userEvent.click(button);
    expect(await screen.findByText(/^„Zweite“ angelegt\. „Zweite“: Nur verknüpft .*W0, .*W9 …$/)).not.toHaveTextContent('W10');
  });

  it('duplicating a linked instance tells that both use the same worlds', async () => {
    api.getInstance.mockResolvedValue({ ...base, linkedGameDir: '/home/u/.minecraft' });
    api.duplicateInstance.mockResolvedValueOnce({ name: 'Zweite', links: [] });
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Duplizieren' }));
    expect(await screen.findByText(/^„Zweite“ angelegt\. Achtung: Beide benutzen denselben verknüpften Ordner\./)).toBeInTheDocument();
  });

  it('cancelled save dialog does nothing', async () => {
    dialog.save.mockResolvedValue(null);
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Exportieren' }));
    expect(api.exportInstance).not.toHaveBeenCalled();
    expect(screen.queryByRole('status')).toBeNull();
  });
});

describe('groupInstances', () => {
  it('favorites first, ungrouped first, then groups by name', () => {
    const v = (name: string, favorite: boolean, group: string | null) => ({ id: name, name, minecraft: '1', loader: 'vanilla', favorite, group, lastPlayedAt: null, playtimeSecs: 0, running: false });
    const g = groupInstances([v('a', false, 'Z'), v('b', true, null), v('c', false, null), v('d', true, 'A')]);
    expect(g.map((x) => [x.group, x.items.map((i) => i.name)])).toEqual([
      [null, ['b', 'c']],
      ['A', ['d']],
      ['Z', ['a']],
    ]);
  });
});
