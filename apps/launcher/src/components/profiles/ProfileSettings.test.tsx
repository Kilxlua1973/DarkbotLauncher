import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Instance } from '../../lib/instance';
import { useGame } from '../../stores/game';
import { useNav } from '../../stores/navigation';
import { useNotices } from '../../stores/notices';
import { profile, resetStores } from '../../test/profiles';
import { Toasts } from '../Toasts';
import { ProfileSettingsDialog } from './ProfileSettings';

vi.mock('../../lib/tauri', async (orig) => ({ ...(await orig<typeof import('../../lib/tauri')>()), isTauri: () => true }));
const api = vi.hoisted(() => ({
  getInstance: vi.fn(),
  updateInstance: vi.fn(),
  systemMemory: vi.fn(),
  duplicateInstance: vi.fn(),
  exportInstance: vi.fn(),
  openInstanceFolder: vi.fn(),
  createShortcut: vi.fn(),
  companionVersions: vi.fn(),
}));
const game = vi.hoisted(() => ({ listInstances: vi.fn(), deleteInstance: vi.fn(), restoreInstance: vi.fn() }));
vi.mock('../../lib/game', async (orig) => ({ ...(await orig<typeof import('../../lib/game')>()), ...game }));
const content = vi.hoisted(() => ({ setProfilePicture: vi.fn(), readPicture: vi.fn() }));
vi.mock('../../lib/content', async (orig) => ({ ...(await orig<typeof import('../../lib/content')>()), ...content }));
vi.mock('../../lib/crop', () => ({ squarePng: async (data: string) => `klein:${data}` }));
vi.mock('../../lib/java', async (orig) => ({
  ...(await orig<typeof import('../../lib/java')>()),
  listJava: vi.fn().mockResolvedValue({ installed: [{ major: 21, version: '21.0.9', source: 'mojang', path: '/launcher/java-21/bin/java' }], detected: [] }),
}));
vi.mock('../../lib/instance', async (orig) => ({ ...(await orig<typeof import('../../lib/instance')>()), ...api }));
const dialog = vi.hoisted(() => ({ open: vi.fn(), save: vi.fn() }));
vi.mock('@tauri-apps/plugin-dialog', () => dialog);
const loaders = vi.hoisted(() => ({ listLoaderVersions: vi.fn() }));
vi.mock('../../lib/versions', async (orig) => ({
  ...(await orig<typeof import('../../lib/versions')>()),
  listVersions: vi.fn().mockResolvedValue({ latestRelease: '26.4.1', versions: [{ id: '26.4.1', kind: 'release', releaseTime: '' }] }),
  listLoaderVersions: loaders.listLoaderVersions,
}));
vi.mock('../../lib/accounts', async (orig) => ({
  ...(await orig<typeof import('../../lib/accounts')>()),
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
  gameMenu: true,
  playtimeSecs: 0,
  lastPlayedAt: null,
};

const onClose = vi.fn();
function renderIt() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <ProfileSettingsDialog id="i1" onClose={onClose} />
      <Toasts />
    </QueryClientProvider>,
  );
}
const survival = () => profile('Survival', { id: 'i1', minecraft: '1.20.4', loader: 'fabric', loaderVersion: '0.17.2' });
/** Meldungen unten im Fenster. */
const notices = () => useNotices.getState().list.map((n) => n.text);

beforeEach(() => {
  vi.clearAllMocks();
  resetStores();
  game.listInstances.mockResolvedValue({ instances: [survival()], broken: 0 });
  api.getInstance.mockResolvedValue(base);
  api.updateInstance.mockImplementation(async (_id: string, p: Partial<Instance>) => ({ ...base, ...p }));
  api.companionVersions.mockResolvedValue(['26.4', '26.4.1']);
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

describe('Das DarkBot-Menü im Spiel', () => {
  const menu = () => screen.findByRole('checkbox', { name: 'DarkBot-Menü im Spiel' });

  it('lässt sich ausschalten, wo es eins gibt', async () => {
    api.getInstance.mockResolvedValue({ ...base, game: { minecraft: '26.4.1', loader: { kind: 'fabric', version: '0.18.0' } } });
    renderIt();
    expect(await menu()).toBeChecked();
    expect(await menu()).toHaveAccessibleDescription(/rechten Umschalttaste/);
    await userEvent.click(await menu());
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    await waitFor(() => expect(api.updateInstance).toHaveBeenCalledWith('i1', { gameMenu: false }));
  });

  it('sagt, wofür es das Menü gibt', async () => {
    renderIt();
    expect(await menu()).toBeDisabled();
    expect(await menu()).not.toBeChecked();
    expect(await menu()).toHaveAccessibleDescription('Das Menü gibt es mit Fabric oder Quilt für Minecraft 26.4, 26.4.1.');
  });

  it('fehlt ganz, wenn dieser Launcher ohne die Mod gebaut ist', async () => {
    api.companionVersions.mockResolvedValue([]);
    renderIt();
    await screen.findByRole('combobox', { name: 'Konto' });
    expect(screen.queryByRole('checkbox', { name: 'DarkBot-Menü im Spiel' })).toBeNull();
  });
});

describe('Einstellungen eines Profils', () => {
  it('saves memory, account, quick play, JVM arguments; keeps the loader', async () => {
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Empfohlen: 2 GB' }));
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
    expect(onClose).toHaveBeenCalled();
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
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Minecraft-Version' }), '26.4.1');
    await screen.findByRole('option', { name: '0.18.0-beta.1 (Beta)' });
    expect(screen.getByRole('combobox', { name: 'Loader-Version' })).toHaveValue('0.18.0');
    expect(screen.getByText(/Vorher wird automatisch eine Sicherung angelegt/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    expect(api.updateInstance).toHaveBeenCalledWith('i1', {
      game: { minecraft: '26.4.1', loader: { kind: 'fabric', version: '0.18.0' } },
    });
  });

  it('switches to vanilla; a loader missing for the version blocks saving', async () => {
    renderIt();
    await userEvent.selectOptions(await screen.findByRole('combobox', { name: 'Loader' }), 'vanilla');
    expect(screen.queryByRole('combobox', { name: 'Loader-Version' })).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    expect(api.updateInstance).toHaveBeenCalledWith('i1', { game: { minecraft: '1.20.4', loader: { kind: 'vanilla' } } });

    loaders.listLoaderVersions.mockResolvedValue([]);
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Loader' }), 'quilt');
    expect(await screen.findByText(/Quilt gibt es für Minecraft 1\.20\.4 nicht/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Speichern' })).toBeDisabled();
  });

  it('another loader starts from its newest stable version, not the shared number', async () => {
    renderIt();
    const kind = await screen.findByRole('combobox', { name: 'Loader' });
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
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Minecraft-Version' }), '26.4.1');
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

  it('a loader the launcher does not know is shown and kept', async () => {
    api.getInstance.mockResolvedValue({ ...base, game: { minecraft: '1.20.1', loader: { kind: 'lite-loader', version: '1.7.10' } } });
    renderIt();
    expect(await screen.findByText(/LiteLoader 1\.7\.10 · diesen Mod-Loader kennt der Launcher nicht/)).toBeInTheDocument();
    expect(screen.queryByRole('combobox', { name: 'Loader' })).toBeNull();
    await userEvent.type(screen.getByRole('textbox', { name: 'Name' }), '!');
    expect(loaders.listLoaderVersions).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    expect(api.updateInstance).toHaveBeenCalledWith('i1', { name: 'Survival!' });
  });

  it('while the game runs only name, picture and group can be changed', async () => {
    game.listInstances.mockResolvedValue({ instances: [{ ...survival(), running: true }], broken: 0 });
    renderIt();
    expect(await screen.findByText(/Das Spiel läuft\. Name, Bild und Gruppe/)).toBeInTheDocument();
    expect(screen.getByRole('textbox', { name: 'Name' })).toBeEnabled();
    expect(screen.getByRole('combobox', { name: 'Minecraft-Version' })).toBeDisabled();
    for (const name of ['Kopieren', 'Exportieren', 'Löschen']) expect(screen.getByRole('button', { name })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Ordner öffnen' })).toBeEnabled();
  });

  it('a found Java is chosen from the list', async () => {
    renderIt();
    await userEvent.selectOptions(await screen.findByRole('combobox', { name: 'Java' }), await screen.findByRole('option', { name: /^Java 21/ }));
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    expect(api.updateInstance).toHaveBeenCalledWith('i1', { java: { mode: 'custom', path: '/launcher/java-21/bin/java' } });
  });

  it('shows the picture it has and saves another one', async () => {
    renderIt();
    const pictures = await screen.findByRole('radiogroup', { name: 'Bild' });
    await waitFor(() => expect(within(pictures).getByRole('radio', { name: 'Schwert' })).toBeChecked());
    await userEvent.click(within(pictures).getByRole('radio', { name: 'Turm' }));
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    expect(api.updateInstance).toHaveBeenCalledWith('i1', { icon: 'builtin:tower' });
  });

  it('an own picture is cut to a square and only sent when saving', async () => {
    dialog.open.mockResolvedValue('/bilder/a.png');
    content.readPicture.mockResolvedValue('data:image/png;base64,AAAA');
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Bild wählen' }));
    expect((await screen.findByRole('img', { name: 'Eigenes Bild' })).querySelector('img')).toHaveAttribute('src', 'data:image/png;base64,klein:data:image/png;base64,AAAA');
    expect(content.setProfilePicture).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    await waitFor(() => expect(content.setProfilePicture).toHaveBeenCalledWith('i1', 'klein:data:image/png;base64,AAAA'));
  });

  it('after saving, errors about the old settings are gone', async () => {
    const error = { code: 'INSTANCE_LINK_MISSING', message: 'x' };
    // As after a failed start: Rust reports it with its end as well.
    useGame.getState().onExited({ instanceId: 'i1', code: null, secs: 0, stoppedByUser: false, findings: [], error, log: null });
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Speichern' }));
    await screen.findByText('Gespeichert.');
    expect(useGame.getState().slots.i1).toMatchObject({ error: null, exit: null });
  });

  it('closes when the profile is gone', async () => {
    game.listInstances.mockResolvedValue({ instances: [], broken: 0 });
    renderIt();
    await waitFor(() => expect(onClose).toHaveBeenCalled());
  });
});

describe('Befehle', () => {
  it('export asks for a file, then tells where it went and what is not in there', async () => {
    dialog.save.mockResolvedValue('/home/u/survival');
    let done: (zip: { path: string; links: string[] }) => void = () => {};
    api.exportInstance.mockReturnValue(new Promise((r) => (done = r)));
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Exportieren' }));
    expect(api.exportInstance).toHaveBeenCalledWith('i1', '/home/u/survival');
    // Das kann Minuten dauern: Es steht so lange da, auch auf anderen Seiten.
    expect(notices()).toEqual(['„Survival“ wird exportiert …']);
    await act(async () => done({ path: '/home/u/survival.zip', links: ['saves'] }));
    expect(notices()).toEqual(['„Survival“: Nur verknüpft und darum nicht mitkopiert: saves', 'Exportiert nach /home/u/survival.zip']);
  });

  it('a cancelled save dialog does nothing', async () => {
    dialog.save.mockResolvedValue(null);
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Exportieren' }));
    expect(api.exportInstance).not.toHaveBeenCalled();
    expect(notices()).toEqual([]);
  });

  it('a copy that fails is told, also after the window was closed', async () => {
    let fail: (e: unknown) => void = () => {};
    api.duplicateInstance.mockReturnValueOnce(new Promise((_, r) => (fail = r)));
    const page = renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Kopieren' }));
    expect(notices()).toEqual(['„Survival“ wird kopiert …']);
    page.unmount();
    await act(async () => fail({ code: 'INSTANCE_NO_SPACE', message: 'x' }));
    expect(notices()).toEqual(['Es ist zu wenig Speicherplatz frei.']);
  });

  it('copying tells about links that are missing in the copy', async () => {
    const links = Array.from({ length: 12 }, (_, i) => `.minecraft/saves/W${i}`);
    api.duplicateInstance.mockResolvedValueOnce({ name: 'Zweite', links });
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Kopieren' }));
    await waitFor(() => expect(notices()).toHaveLength(2));
    expect(notices()[1]).toBe('„Zweite“ ist da.');
    expect(notices()[0]).toMatch(/^„Zweite“: Nur verknüpft .*W0, .*W9 …$/);
  });

  it('copying a linked profile tells that both use the same worlds', async () => {
    game.listInstances.mockResolvedValue({ instances: [{ ...survival(), linked: true }], broken: 0 });
    api.duplicateInstance.mockResolvedValueOnce({ name: 'Zweite', links: [] });
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Kopieren' }));
    await waitFor(() => expect(notices()[0]).toMatch(/^Achtung: Beide benutzen denselben verknüpften Ordner\./));
  });

  it('deleting asks first; the notice brings it back', async () => {
    game.deleteInstance.mockResolvedValue('key-1');
    game.restoreInstance.mockResolvedValue(survival());
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Löschen' }));
    expect(screen.getByRole('alertdialog')).toHaveTextContent(/„Survival“ löschen\?.*Papierkorb/);
    expect(game.deleteInstance).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole('button', { name: 'Ja, löschen' }));
    expect(game.deleteInstance).toHaveBeenCalledWith('i1');
    await screen.findByText('„Survival“ ist im Papierkorb.');
    await userEvent.click(screen.getByRole('button', { name: 'Rückgängig' }));
    expect(game.restoreInstance).toHaveBeenCalledWith('key-1');
    expect(await screen.findByText('Rückgängig gemacht.')).toBeInTheDocument();
    // Ein zweites Mal gibt es nichts mehr zurückzuholen.
    expect(screen.queryByRole('button', { name: 'Rückgängig' })).toBeNull();
  });

  it('the worlds of a linked profile stay where they are', async () => {
    game.listInstances.mockResolvedValue({ instances: [{ ...survival(), linked: true }], broken: 0 });
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Löschen' }));
    expect(screen.getByRole('alertdialog')).toHaveTextContent('Der verknüpfte Ordner mit den Welten bleibt');
  });

  it('leads to the log', async () => {
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Protokoll ansehen' }));
    expect(onClose).toHaveBeenCalled();
    expect(useNav.getState()).toMatchObject({ page: 'profile', profile: 'i1', tab: 'logs' });
  });
});
