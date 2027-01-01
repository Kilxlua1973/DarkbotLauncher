import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PACK } from '../lib/content';
import { useAuth } from '../stores/auth';
import { useDownloads } from '../stores/downloads';
import { useGame } from '../stores/game';
import { useImporter } from '../stores/importer';
import { useNav } from '../stores/navigation';
import { useNotices } from '../stores/notices';
import { endRust, mockRust } from '../test/darkbot';
import { ACCOUNT, answers, profile, resetStores, show } from '../test/profiles';
import { Profiles } from './Profiles';

const dialog = vi.hoisted(() => ({ open: vi.fn(), save: vi.fn() }));
vi.mock('@tauri-apps/plugin-dialog', () => dialog);

const { open: openLogin } = useAuth.getState();
beforeEach(() => {
  vi.clearAllMocks();
  resetStores();
  useAuth.setState({ open: openLogin });
});
afterEach(endRust);

const row = (name: string) => screen.getByRole('listitem', { name });
const names = () => within(screen.getByRole('region', { name: 'Profile' })).queryAllByRole('listitem').filter((li) => li.getAttribute('aria-label')).map((li) => li.getAttribute('aria-label'));
const button = (name: string | RegExp) => screen.getByRole('button', { name });

describe('Liste', () => {
  const list = [
    profile('Survival', { lastPlayedAt: 200, playtimeSecs: 5400, group: 'Freunde' }),
    profile('Mods', { minecraft: '1.21.10', loader: 'fabric', loaderVersion: '0.20.1', lastPlayedAt: 300 }),
    profile('Alt', { minecraft: '1.8.9', favorite: true }),
    profile('Paket', { minecraft: '1.20.1', loader: 'forge', loaderVersion: '47.4.32', pack: { project: 'x', version: 'y' } } as never),
  ];

  it('eine Zeile je Profil: Favoriten zuerst, dann zuletzt gespielt', async () => {
    mockRust(answers(list));
    show(<Profiles />);
    await screen.findByText('Survival');
    expect(names()).toEqual(['Alt', 'Mods', 'Survival', 'Paket']);
    expect(row('Mods')).toHaveTextContent(/1\.21\.10.*Fabric 0\.20\.1/);
    expect(row('Paket')).toHaveTextContent(/1\.20\.1.*Forge 47\.4\.32.*noch nie gespielt/);
    expect(within(row('Alt')).getByRole('button', { name: 'Alt: Favorit' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByText('4 Profile')).toBeInTheDocument();
  });

  it('suchen, sortieren, filtern; „Alle zeigen“ holt alles zurück', async () => {
    mockRust(answers(list));
    show(<Profiles />);
    await screen.findByText('Survival');
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Sortieren' }), 'Name');
    expect(names()).toEqual(['Alt', 'Mods', 'Paket', 'Survival']);
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Sortieren' }), 'Version');
    expect(names()).toEqual(['Alt', 'Survival', 'Mods', 'Paket']);
    expect(within(screen.getByRole('combobox', { name: 'Version' })).getAllByRole('option').map((o) => o.textContent)).toEqual(['Alle', '26.4.1', '1.21.10', '1.20.1', '1.8.9']);
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Loader' }), 'Forge');
    expect(names()).toEqual(['Paket']);
    await userEvent.type(screen.getByRole('textbox', { name: 'Profile durchsuchen' }), 'surv');
    expect(screen.getByText(/Dazu passt keins deiner Profile/)).toBeInTheDocument();
    await userEvent.click(button('Alle zeigen'));
    expect(names()).toHaveLength(4);
    await userEvent.type(screen.getByRole('textbox', { name: 'Profile durchsuchen' }), 'surv 26');
    expect(names()).toEqual(['Survival']);
  });

  it('Gruppen mit echter Anzahl', async () => {
    mockRust(answers([...list, profile('DC', { server: 'MC.dark-bot.eu:25565' }), profile('Anderer', { server: 'play.example.net' })]));
    show(<Profiles />);
    await screen.findByText('Survival');
    const groups = screen.getByRole('complementary', { name: 'Gruppen' });
    expect(within(groups).getAllByRole('button').map((b) => b.textContent).slice(0, 5)).toEqual(['Alle6', 'DarkCraft1', 'Server2', 'Modpacks1', 'Freunde1']);
    await userEvent.click(within(groups).getByRole('button', { name: /^Server/ }));
    expect(names().sort()).toEqual(['Anderer', 'DC']);
    await userEvent.click(within(groups).getByRole('button', { name: /^Freunde/ }));
    expect(names()).toEqual(['Survival']);
  });

  it('eine Gruppe anlegen, umbenennen und auflösen', async () => {
    const own = [profile('Eins'), profile('Zwei', { group: 'Alt' })];
    const rust = mockRust(
      answers(own, {
        instance_update: ({ id, patch }: { id: string; patch: object }) => Object.assign(own.find((p) => p.id === id)!, patch),
      }),
    );
    show(<Profiles />);
    await screen.findByText('Eins');
    await userEvent.click(button('Neue Gruppe'));
    let box = screen.getByRole('dialog', { name: 'Neue Gruppe' });
    await userEvent.type(within(box).getByRole('textbox', { name: 'Name' }), 'Bauen');
    await userEvent.click(within(box).getByRole('checkbox', { name: /Eins/ }));
    await userEvent.click(within(box).getByRole('button', { name: 'Speichern' }));
    await waitFor(() => expect(rust.sent('instance_update')).toEqual([{ id: 'Eins-id', patch: { group: 'Bauen' } }]));
    await userEvent.click(await screen.findByRole('button', { name: 'Gruppe „Bauen“ bearbeiten' }));
    box = screen.getByRole('dialog');
    await userEvent.click(within(box).getByRole('button', { name: 'Gruppe auflösen' }));
    await waitFor(() => expect(rust.sent('instance_update').at(-1)).toEqual({ id: 'Eins-id', patch: { group: null } }));
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Gruppe „Bauen“ bearbeiten' })).toBeNull());
    expect(own).toHaveLength(2);
  });

  it('der Stern merkt sich den Favoriten', async () => {
    const own = [profile('Eins'), profile('Zwei')];
    const rust = mockRust(answers(own, { instance_update: ({ patch }: { patch: object }) => Object.assign(own[1]!, patch) }));
    show(<Profiles />);
    await userEvent.click(await screen.findByRole('button', { name: 'Zwei: Favorit' }));
    expect(rust.sent('instance_update')).toEqual([{ id: 'Zwei-id', patch: { favorite: true } }]);
    await waitFor(() => expect(names()).toEqual(['Zwei', 'Eins']));
  });

  it('führt zum Profil und zu seinen Mods', async () => {
    mockRust(answers(list));
    show(<Profiles />);
    await userEvent.click(await screen.findByRole('button', { name: 'Mods von Survival' }));
    expect(useNav.getState()).toMatchObject({ page: 'profile', profile: 'Survival-id', tab: 'mods' });
  });

  it('ohne Profil steht da, wie es losgeht', async () => {
    mockRust(answers([]));
    show(<Profiles />);
    expect(await screen.findByText('Noch kein Profil')).toBeInTheDocument();
    expect(screen.getAllByRole('button', { name: 'Neues Profil' })).toHaveLength(2);
  });

  it('erzählt von einem Fehler, der zu keiner Zeile gehört, bis er geschlossen wird', async () => {
    mockRust(answers(list));
    show(<Profiles />);
    await screen.findByText('Survival');
    act(() => useGame.getState().showError(null, { code: 'INSTANCE_NOT_FOUND', message: 'x' }));
    expect(screen.getByRole('alert')).toHaveTextContent('Dieses Profil gibt es nicht mehr.');
    await userEvent.click(within(screen.getByRole('alert')).getByRole('button', { name: 'Schließen' }));
    expect(screen.queryByRole('alert')).toBeNull();
  });
});

describe('Spielen', () => {
  const list = [profile('Survival'), profile('Zweites')];

  it('startet angemeldet, sonst öffnet sich die Anmeldung', async () => {
    const rust = mockRust(answers([profile('Survival')], { game_stop: null }));
    show(<Profiles />);
    await waitFor(() => expect(rust.sent('accounts_list')).not.toHaveLength(0));
    await userEvent.click(await screen.findByRole('button', { name: 'Spielen' }));
    await waitFor(() => expect(rust.sent('game_launch')).toEqual([{ id: 'Survival-id', target: null }]));
    act(() => useGame.getState().onStatus('Survival-id', 'running', false));
    expect(row('Survival')).toHaveTextContent('läuft seit 1 min');
    await userEvent.click(within(row('Survival')).getByRole('button', { name: 'Beenden' }));
    expect(rust.sent('game_stop')).toEqual([{ id: 'Survival-id' }]);
  });

  it('ohne Konto startet nichts', async () => {
    const rust = mockRust(answers([profile('Survival')], { accounts_list: { persistent: true, desktop: true, accounts: [] } }));
    const open = vi.fn();
    useAuth.setState({ open });
    show(<Profiles />);
    await waitFor(() => expect(rust.sent('accounts_list')).not.toHaveLength(0));
    await userEvent.click(await screen.findByRole('button', { name: 'Spielen' }));
    expect(open).toHaveBeenCalled();
    expect(rust.sent('game_launch')).toEqual([]);
  });

  it('lädt zuerst, was fehlt, und zeigt es in der Zeile', async () => {
    let done: (r: unknown) => void = () => {};
    const rust = mockRust(answers(list, { instance_needs_files: true, instance_install: () => new Promise((r) => (done = r)) }));
    show(<Profiles />);
    await screen.findByText('Survival');
    await waitFor(() => expect(rust.sent('accounts_list')).not.toHaveLength(0));
    await userEvent.click(within(row('Survival')).getByRole('button', { name: 'Spielen' }));
    expect(await within(row('Survival')).findByRole('button', { name: 'Wird geladen …' })).toBeDisabled();
    const progress = { totalFiles: 10, doneFiles: 4, failedFiles: 0, totalBytes: 200, doneBytes: 84 };
    act(() => useDownloads.getState().setProgress(progress));
    expect(within(row('Survival')).getByRole('progressbar')).toHaveAttribute('aria-valuenow', '42');
    // Das andere sagt, worauf es wartet.
    expect(within(row('Zweites')).getByRole('button', { name: 'Spielen' })).toBeDisabled();
    expect(row('Zweites')).toHaveTextContent('Erst warten, bis der Download fertig ist.');
    expect(rust.sent('game_launch')).toEqual([]);
    await act(async () => done({ version: '26.4.1', javaMajor: 25, downloaded: 9, skipped: 1, bytes: 200 }));
    await waitFor(() => expect(rust.sent('game_launch')).toHaveLength(1));
  });

  it('fehlt etwas an der Installation, wird die Reparatur angeboten', async () => {
    let broken = true;
    const rust = mockRust(
      answers([profile('Survival')], {
        game_launch: () => {
          throw { code: 'LAUNCH_NOT_INSTALLED', message: 'x' };
        },
        instance_install: () => {
          if (broken) throw { code: 'network', message: 'x' };
          return {};
        },
      }),
    );
    show(<Profiles />);
    await waitFor(() => expect(rust.sent('accounts_list')).not.toHaveLength(0));
    await userEvent.click(await screen.findByRole('button', { name: 'Spielen' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('noch nicht vollständig installiert');
    await userEvent.click(button('Installieren / Reparieren'));
    await waitFor(() => expect(screen.getAllByRole('alert').map((a) => a.textContent)).toEqual([expect.stringMatching(/^Keine Verbindung/), expect.stringMatching(/noch nicht vollständig installiert/)]));
    broken = false;
    await userEvent.click(button('Installieren / Reparieren'));
    await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
    expect(rust.sent('instance_install')).toEqual([{ id: 'Survival-id' }, { id: 'Survival-id' }]);
  });

  it('„Abbrechen“ beim Vorbereiten ist kein Fehler', async () => {
    let fail: (e: unknown) => void = () => {};
    const rust = mockRust(
      answers([profile('Survival')], {
        game_launch: () => new Promise((_, r) => (fail = r)),
        game_stop: () => fail({ code: 'cancelled', message: 'x' }),
      }),
    );
    show(<Profiles />);
    await waitFor(() => expect(rust.sent('accounts_list')).not.toHaveLength(0));
    await userEvent.click(await screen.findByRole('button', { name: 'Spielen' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Abbrechen' }));
    expect(await screen.findByRole('button', { name: 'Spielen' })).toBeEnabled();
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('nach einem Absturz führt die Zeile zum Protokoll', async () => {
    mockRust(answers(list));
    show(<Profiles />);
    await screen.findByText('Survival');
    act(() => useGame.getState().onExited({ instanceId: 'Survival-id', code: 1, secs: 3, stoppedByUser: false, findings: [], error: null, log: 'a.log' }));
    const alert = within(row('Survival')).getByRole('alert');
    expect(alert).toHaveTextContent('Das Spiel ist abgestürzt');
    await userEvent.click(within(alert).getByRole('button', { name: 'Protokoll ansehen' }));
    expect(useNav.getState()).toMatchObject({ page: 'profile', profile: 'Survival-id', tab: 'logs' });
  });
});

describe('Neues Profil', () => {
  const fabric = [
    { version: '0.21.0-beta.1', stable: false },
    { version: '0.20.1', stable: true },
    { version: '0.20.0', stable: true },
  ];
  const start = async (more = {}, list = [profile('Survival')]) => {
    const rust = mockRust(
      answers(list, {
        loader_versions: fabric,
        instance_create: ({ name, version, loader }: { name: string; version: string; loader: { kind: string; version: string } | null }) => {
          const made = profile(name, { minecraft: version, loader: loader?.kind ?? 'vanilla', loaderVersion: loader?.version });
          list.push(made);
          return made;
        },
        ...more,
      }),
    );
    show(<Profiles />);
    await screen.findByText('Survival');
    await userEvent.click(button('Neues Profil'));
    return { rust, box: screen.getByRole('dialog', { name: 'Neues Profil' }) };
  };
  const create = (box: HTMLElement) => within(box).getByRole('button', { name: 'Profil anlegen' });

  it('legt es an, schließt das Fenster, springt zur Zeile und lädt gleich alles Nötige', async () => {
    const scrolled = vi.spyOn(Element.prototype, 'scrollIntoView');
    const { rust, box } = await start();
    await within(box).findByRole('option', { name: '1.12.2' });
    await userEvent.selectOptions(within(box).getByRole('combobox', { name: 'Minecraft-Version' }), '1.12.2');
    await userEvent.type(within(box).getByRole('textbox', { name: 'Name' }), 'Neu');
    await userEvent.click(within(box).getByRole('radio', { name: 'Schwert' }));
    await userEvent.click(within(box).getByRole('radio', { name: 'Vanilla' }));
    expect(within(box).queryByRole('switch')).toBeNull();
    await userEvent.click(create(box));
    expect(rust.sent('instance_create')).toEqual([{ name: 'Neu', version: '1.12.2', loader: null, extras: { icon: 'builtin:sword' } }]);
    await waitFor(() => expect(rust.sent('instance_install')).toEqual([{ id: 'Neu-id' }]));
    expect(screen.queryByRole('dialog')).toBeNull();
    await waitFor(() => expect(scrolled.mock.contexts).toEqual([row('Neu')]));
    expect(rust.sent('content_install')).toEqual([]);
    scrolled.mockRestore();
  });

  const added = { added: ['Sodium'], missing: [], conflicts: [] };

  it('mit Fabric kommen die DarkBot-Mods gleich mit, danach lädt der Rest', async () => {
    const { rust, box } = await start({ content_install: added });
    await waitFor(() => expect(create(box)).toBeEnabled());
    expect(within(box).getByRole('radio', { name: 'Fabric' })).toBeChecked();
    expect(within(box).getByRole('switch', { name: 'DarkBot-Mods mitnehmen' })).toBeChecked();
    await userEvent.click(create(box));
    await waitFor(() => expect(rust.sent('instance_install')).toEqual([{ id: 'Fabric 26.4.1-id' }]));
    const wanted = Object.values(PACK).map((project) => ({ project }));
    expect(rust.sent('content_install')).toEqual([{ id: 'Fabric 26.4.1-id', kind: 'mod', world: null, wanted, optional: true }]);
  });

  it('ohne die DarkBot-Mods geht es auch', async () => {
    const { rust, box } = await start({ content_install: added });
    await waitFor(() => expect(create(box)).toBeEnabled());
    await userEvent.click(within(box).getByRole('switch', { name: 'DarkBot-Mods mitnehmen' }));
    await userEvent.click(create(box));
    await waitFor(() => expect(rust.sent('instance_install')).toHaveLength(1));
    expect(rust.sent('content_install')).toEqual([]);
  });

  it('lassen sich die DarkBot-Mods nicht laden, bleibt das Profil und es steht da, wo man sie nachholt', async () => {
    const { rust, box } = await start({
      content_install: () => {
        throw { code: 'network', message: 'x' };
      },
    });
    await waitFor(() => expect(create(box)).toBeEnabled());
    await userEvent.click(create(box));
    await waitFor(() => expect(useNotices.getState().list.map((n) => n.text)).toContainEqual(expect.stringMatching(/fehlen die DarkBot-Mods noch.*„Mods“/)));
    expect(rust.sent('instance_create')).toHaveLength(1);
  });

  it('mit Loader gilt seine neueste fertige Version, auch nach einem Wechsel', async () => {
    const { rust, box } = await start({
      loader_versions: ({ kind }: { kind: string }) => (kind === 'fabric' ? fabric : [{ version: '0.30.2', stable: true }, { version: '0.20.0', stable: true }]),
    });
    await within(box).findByRole('option', { name: '26.4.1' });
    await userEvent.click(within(box).getByRole('radio', { name: 'Fabric' }));
    const version = await within(box).findByRole('combobox', { name: 'Fabric-Version' });
    await waitFor(() => expect(version).toHaveValue('0.20.1'));
    expect(within(box).getByRole('option', { name: '0.20.1 (empfohlen)' })).toBeInTheDocument();
    expect(within(box).getByRole('option', { name: '0.21.0-beta.1 (Beta)' })).toBeInTheDocument();
    expect(within(box).getByRole('textbox', { name: 'Name' })).toHaveAttribute('placeholder', 'Fabric 26.4.1');
    await userEvent.selectOptions(version, '0.20.0');
    // Fabric und Quilt haben gleiche Nummern.
    await userEvent.click(within(box).getByRole('radio', { name: 'Quilt' }));
    await waitFor(() => expect(within(box).getByRole('combobox', { name: 'Quilt-Version' })).toHaveValue('0.30.2'));
    await userEvent.click(create(box));
    expect(rust.sent('instance_create')).toEqual([expect.objectContaining({ name: 'Quilt 26.4.1', loader: { kind: 'quilt', version: '0.30.2' } })]);
  });

  it('nennt eine Beta auch dann nicht „empfohlen“, wenn es nur Betas gibt', async () => {
    const { box } = await start({ loader_versions: [{ version: '26.4.1.9-beta', stable: false }] });
    await within(box).findByRole('option', { name: '26.4.1' });
    await userEvent.click(within(box).getByRole('radio', { name: 'NeoForge' }));
    expect(await within(box).findByRole('option', { name: '26.4.1.9-beta (Beta)' })).toBeInTheDocument();
    expect(create(box)).toBeEnabled();
  });

  it('sagt, wenn es den Loader für die Version nicht gibt', async () => {
    const { box } = await start({ loader_versions: [] });
    await within(box).findByRole('option', { name: '26.4.1' });
    await userEvent.click(within(box).getByRole('radio', { name: 'NeoForge' }));
    expect(await within(box).findByText(/NeoForge gibt es für Minecraft 26\.4\.1 nicht/)).toBeInTheDocument();
    expect(create(box)).toBeDisabled();
  });

  it('ist der Knopf aus, steht da, warum', async () => {
    let fail: (e: unknown) => void = () => {};
    let first = true;
    const { box } = await start({
      versions_list: () => {
        if (!first) return { latestRelease: '26.4.1', versions: [{ id: '26.4.1', kind: 'release', releaseTime: '' }] };
        first = false;
        return new Promise((_, r) => (fail = r));
      },
    });
    expect(create(box)).toBeDisabled();
    expect(within(box).getByRole('status')).toHaveTextContent('Die Minecraft-Versionen werden geladen …');
    await act(async () => fail({ code: 'network', message: 'x' }));
    expect(await within(box).findByRole('alert')).toHaveTextContent('Keine Verbindung');
    await userEvent.click(within(box).getByRole('button', { name: 'Erneut versuchen' }));
    await waitFor(() => expect(create(box)).toBeEnabled());
  });

  it('scheitert das Anlegen, bleibt das Fenster mit allem offen', async () => {
    const { box } = await start({
      instance_create: () => {
        throw { code: 'INSTANCE_IO', message: 'x' };
      },
    });
    await waitFor(() => expect(create(box)).toBeEnabled());
    await userEvent.type(within(box).getByRole('textbox', { name: 'Name' }), 'Neu');
    await userEvent.click(create(box));
    expect(await within(box).findByRole('alert')).toHaveTextContent('Das Profil konnte nicht gespeichert werden');
    expect(within(box).getByRole('textbox', { name: 'Name' })).toHaveValue('Neu');
  });

  it('geht auch, während ein anderes noch lädt', async () => {
    const { rust, box } = await start();
    act(() => useDownloads.setState({ running: true, version: 'Survival', instance: 'Survival-id' }));
    await waitFor(() => expect(create(box)).toBeEnabled());
    await userEvent.click(create(box));
    await waitFor(() => expect(rust.sent('instance_create')).toHaveLength(1));
    expect(rust.sent('instance_install')).toEqual([]);
  });
});

describe('Importieren', () => {
  const start = async (more: object, path: string) => {
    dialog.open.mockResolvedValue(path);
    const list = [profile('Survival')];
    const rust = mockRust(answers(list, more as never));
    const page = show(<Profiles />);
    await screen.findByText('Survival');
    await userEvent.click(button('Importieren'));
    await userEvent.click(screen.getByRole('button', { name: 'Datei auswählen' }));
    return { rust, list, page };
  };

  it('ein Modpack lädt mit Fortschritt und wird ein Profil', async () => {
    let done: (i: unknown) => void = () => {};
    const { rust } = await start({ pack_check: true, pack_import: () => new Promise((r) => (done = r)) }, '/x/Paket.mrpack');
    await waitFor(() => expect(rust.sent('pack_import')).toEqual([{ path: '/x/Paket.mrpack' }]));
    expect(screen.queryByRole('dialog')).toBeNull();
    act(() => useDownloads.getState().setProgress({ totalFiles: 10, doneFiles: 5, failedFiles: 0, totalBytes: 0, doneBytes: 0 }));
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '50');
    await act(async () => done(profile('Paket', { loader: 'fabric' })));
    expect(await screen.findByText('„Paket“ ist da.')).toBeInTheDocument();
    await waitFor(() => expect(rust.sent('instance_install')).toEqual([{ id: 'Paket-id' }]));
  });

  it('ein eigenes Profil als Zip', async () => {
    const { rust } = await start({ pack_check: false, instance_import: profile('Welt') }, 'C:\\Users\\x\\welt.zip');
    await waitFor(() => expect(rust.sent('instance_import')).toEqual([{ path: 'C:\\Users\\x\\welt.zip' }]));
    expect(await screen.findByText('„Welt“ ist da.')).toBeInTheDocument();
  });

  it('eine unpassende Datei sagt, was passt, auch auf einer anderen Seite', async () => {
    let fail: (e: unknown) => void = () => {};
    const { page } = await start({ pack_check: false, instance_import: () => new Promise((_, r) => (fail = r)) }, '/x/a.zip');
    await screen.findByText('a.zip wird importiert …');
    page.unmount();
    await act(async () => fail({ code: 'INSTANCE_BAD_ZIP', message: 'x' }));
    show(null);
    expect(await screen.findByText(/^Diese Datei geht nicht\. Hier passen Modrinth-Pakete/)).toBeInTheDocument();
    expect(screen.queryByText('a.zip wird importiert …')).toBeNull();
  });

  it('ein laufender Import aus einem anderen Launcher steht nach einem Seitenwechsel wieder da', async () => {
    mockRust(answers([profile('Survival')]));
    useImporter.setState({ running: true, progress: { phase: 'copying', index: 1, count: 1, name: 'Alt', doneBytes: 1, totalBytes: 4 } });
    show(<Profiles />);
    await screen.findByText('Survival');
    await userEvent.click(button('Ansehen'));
    expect(screen.getByRole('progressbar', { name: 'Import-Fortschritt' })).toHaveAttribute('aria-valuenow', '25');
  });
});

describe('DarkCraft', () => {
  it('ein Klick legt das Profil an und startet direkt auf den Server', async () => {
    const list = [profile('Survival')];
    const rust = mockRust(
      answers(list, {
        loader_versions: [{ version: '0.20.1', stable: true }],
        instance_create: () => {
          const made = profile('DarkCraft', { minecraft: '1.21.10', loader: 'fabric', server: 'mc.dark-bot.eu' });
          list.push(made);
          return made;
        },
        instance_needs_files: true,
      }),
    );
    show(<Profiles />);
    await screen.findByText('Survival');
    await waitFor(() => expect(rust.sent('accounts_list')).not.toHaveLength(0));
    await userEvent.click(button('Auf den Server'));
    await waitFor(() => expect(rust.sent('game_launch')).toEqual([{ id: 'DarkCraft-id', target: null }]));
    expect(rust.sent('loader_versions')).toEqual([{ kind: 'fabric', minecraft: '1.21.10' }]);
    expect(rust.sent('instance_create')).toEqual([
      { name: 'DarkCraft', version: '1.21.10', loader: { kind: 'fabric', version: '0.20.1' }, extras: { icon: 'builtin:darkcraft', server: 'mc.dark-bot.eu' } },
    ]);
    // Beim zweiten Mal ist es schon da.
    act(() => useGame.setState({ slots: {} }));
    await userEvent.click(button('Auf den Server'));
    await waitFor(() => expect(rust.sent('game_launch')).toHaveLength(2));
    expect(rust.sent('instance_create')).toHaveLength(1);
  });

  it('ohne Konto kommt zuerst die Anmeldung, und es wird nichts angelegt', async () => {
    const rust = mockRust(answers([profile('Survival')], { accounts_list: { persistent: true, desktop: true, accounts: [] } }));
    const open = vi.fn();
    useAuth.setState({ open });
    show(<Profiles />);
    await screen.findByText('Survival');
    await userEvent.click(button('Auf den Server'));
    expect(open).toHaveBeenCalled();
    expect(rust.sent('instance_create')).toEqual([]);
    expect(ACCOUNT.active).toBe(true);
  });
});
