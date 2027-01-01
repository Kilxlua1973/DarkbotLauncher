import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { PACK } from '../lib/content';
import { NEWS } from '../lib/news';
import { useAuth } from '../stores/auth';
import { useDownloads } from '../stores/downloads';
import { useGame } from '../stores/game';
import { useNav } from '../stores/navigation';
import { useSettings } from '../stores/settings';
import { endRust, mockRust } from '../test/darkbot';
import { ACCOUNT, answers, profile, resetStores, show } from '../test/profiles';
import { Home } from './Home';

const { open: openLogin } = useAuth.getState();
beforeEach(() => {
  resetStores();
  useAuth.setState({ open: openLogin });
});
afterEach(endRust);

const list = () => [profile('Unbekannt', { loader: 'liteloader' }), profile('Zuletzt', { loader: 'fabric', loaderVersion: '0.20.1' }), profile('Davor')];
const NOBODY = { persistent: true, desktop: true, accounts: [] };
const play = (name: string | RegExp = 'Spielen') => screen.getByRole('button', { name });

it('beginnt mit dem zuletzt gespielten Profil, das starten kann', async () => {
  mockRust(answers(list()));
  show(<Home />);
  await screen.findByRole('option', { name: /Zuletzt/ });
  expect(screen.getAllByRole('option').map((o) => o.textContent)).toEqual(['Zuletzt · 26.4.1', 'Davor · 26.4.1', 'Unbekannt · 26.4.1']);
  expect(screen.getByRole('combobox')).toHaveValue('Zuletzt-id');
  expect(screen.getByText('26.4.1 · Fabric 0.20.1')).toBeInTheDocument();
});

it('zeigt die eigene Figur mit Namen, ohne Konto unsere', async () => {
  mockRust(answers(list()));
  const page = show(<Home />);
  expect(await screen.findByRole('img', { name: 'Spielfigur: DB_Tester' })).toBeInTheDocument();
  expect(screen.queryByText(/Melde dich an/)).toBeNull();
  page.unmount();
  mockRust(answers(list(), { accounts_list: NOBODY }));
  show(<Home />);
  expect(await screen.findByText('Melde dich an, um zu spielen.')).toBeInTheDocument();
  expect(screen.getByRole('img', { name: 'Spielfigur: DarkBot' })).toBeInTheDocument();
});

describe('Spielen', () => {
  const progress = { totalFiles: 10, doneFiles: 4, failedFiles: 0, totalBytes: 200, doneBytes: 84 };

  it('ohne Profil die neueste Version', async () => {
    const own: ReturnType<typeof profile>[] = [];
    let ready: () => void = () => {};
    let create: (p: unknown) => void = () => {};
    const rust = mockRust(
      answers(own, {
        instances_list: () => new Promise((done) => (ready = () => done({ instances: own, broken: 0 }))),
        instance_create: () => new Promise((done) => (create = done)),
      }),
    );
    show(<Home />);
    // Noch weiß niemand, ob es eins gibt.
    await waitFor(() => expect(rust.sent('accounts_list')).not.toHaveLength(0));
    expect(play()).toBeDisabled();
    await act(async () => ready());
    expect(await screen.findByText(/Der Launcher lädt die neueste Minecraft-Version/)).toBeInTheDocument();
    expect(screen.getByRole('combobox')).toHaveDisplayValue('Neueste Version');
    await userEvent.click(play());
    expect(play('Wird vorbereitet …')).toBeDisabled();
    await waitFor(() => expect(rust.sent('instance_create')).toEqual([expect.objectContaining({ version: '26.4.1', loader: null })]));
    await act(async () => create(profile('Minecraft 26.4.1')));
    await waitFor(() => expect(rust.sent('game_launch')).toEqual([{ id: 'Minecraft 26.4.1-id', target: null }]));
  });

  it('sagt, wenn das nicht ging', async () => {
    mockRust(
      answers([], {
        versions_list: () => {
          throw { code: 'network', message: 'x' };
        },
      }),
    );
    show(<Home />);
    await screen.findByText(/Der Launcher lädt die neueste/);
    await waitFor(() => expect(play()).toBeEnabled());
    await userEvent.click(play());
    expect(await screen.findByRole('alert')).toHaveTextContent('Keine Verbindung');
  });

  it('fragt zuerst nach dem Konto', async () => {
    const rust = mockRust(answers([], { accounts_list: NOBODY }));
    const open = vi.fn();
    useAuth.setState({ open });
    show(<Home />);
    await screen.findByText(/Der Launcher lädt die neueste/);
    await userEvent.click(play());
    expect(open).toHaveBeenCalled();
    expect(rust.sent('instance_create')).toEqual([]);
  });

  it('startet das gewählte Profil und zeigt, wie weit seine Dateien sind', async () => {
    let done: (r: unknown) => void = () => {};
    const rust = mockRust(answers(list(), { instance_needs_files: true, instance_install: () => new Promise((r) => (done = r)) }));
    show(<Home />);
    await userEvent.selectOptions(screen.getByRole('combobox'), await screen.findByRole('option', { name: /Davor/ }));
    await screen.findByRole('img', { name: 'Spielfigur: DB_Tester' });
    await userEvent.click(play());
    await waitFor(() => expect(rust.sent('instance_install')).toEqual([{ id: 'Davor-id' }]));
    act(() => useDownloads.getState().setProgress(progress));
    expect(play('Wird geladen …')).toBeDisabled();
    expect(screen.getByText(/^Davor: 42 % · 4\/10 Dateien/)).toBeInTheDocument();
    // Ein anderes muss warten und sagt das auch.
    await userEvent.selectOptions(screen.getByRole('combobox'), 'Zuletzt-id');
    expect(play()).toBeDisabled();
    expect(screen.getByText('Erst warten, bis der Download fertig ist.')).toBeInTheDocument();
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '42');
    await act(async () => done({}));
    await waitFor(() => expect(rust.sent('game_launch')).toEqual([{ id: 'Davor-id', target: null }]));
  });

  it('ein Problem mit den Dateien steht bei seinem Profil', async () => {
    mockRust(answers(list()));
    useDownloads.setState({ version: 'Zuletzt', instance: 'Zuletzt-id', error: { code: 'network', message: 'x' } });
    show(<Home />);
    expect(await screen.findByRole('alert')).toHaveTextContent(/^Zuletzt: Keine Verbindung/);
    await userEvent.selectOptions(screen.getByRole('combobox'), 'Davor-id');
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('ist aus, solange das Spiel läuft; von dort geht es zum Protokoll', async () => {
    mockRust(answers(list()));
    show(<Home />);
    await screen.findByRole('option', { name: /Zuletzt/ });
    act(() => useGame.getState().onStatus('Zuletzt-id', 'running', false));
    expect(play()).toBeDisabled();
    const text = screen.getByText(/^Minecraft läuft\./);
    await userEvent.click(screen.getByRole('button', { name: 'Protokoll ansehen' }));
    expect(text).toHaveAttribute('role', 'status');
    expect(useNav.getState()).toMatchObject({ page: 'profile', profile: 'Zuletzt-id', tab: 'logs' });
  });
});

it('sagt, warum ein Start nicht ging', async () => {
  mockRust(answers(list()));
  show(<Home />);
  await screen.findByRole('option', { name: /Zuletzt/ });
  act(() => useGame.getState().showError('Zuletzt-id', { code: 'KEYCHAIN_UNAVAILABLE', message: 'x' }));
  expect(screen.getByRole('alert')).toHaveTextContent(/Start hat nicht geklappt\. Deine Anmeldung kann nicht sicher gespeichert werden/);
});

it('„Willkommen zurück“ nur, wenn es schon ein Profil gibt', async () => {
  mockRust(answers(list()));
  show(<Home />);
  expect(screen.getByRole('heading', { level: 2, name: 'Willkommen' })).toBeInTheDocument();
  expect(await screen.findByRole('heading', { name: 'Willkommen zurück' })).toBeInTheDocument();
});

it('was neu ist, steht nur auf Deutsch da, denn nur so gibt es den CHANGELOG', () => {
  mockRust(answers(list()));
  const { unmount } = show(<Home />);
  expect(screen.getByRole('heading', { name: `Neu in Version ${NEWS.version}` })).toBeInTheDocument();
  expect(screen.getAllByRole('listitem').map((li) => li.textContent)).toEqual(NEWS.points);
  unmount();
  useSettings.setState({ language: 'en' });
  show(<Home />);
  expect(screen.queryByRole('listitem')).toBeNull();
  expect(ACCOUNT.name).toBe('DB_Tester');
});

describe('Mods des gewählten Profils', () => {
  const item = (name: string, more: object = {}) => ({
    file: `${name}.jar`, enabled: true, isFolder: false, bytes: 1, changed: 1, wrongLoader: false, wrongVersion: false, id: name, name, version: '1.0',
    description: null, authors: [], loaders: ['fabric'], icon: null, needs: [], provides: [], origin: null, ...more,
  });
  const many = (n: number) => Array.from({ length: n }, (_, i) => item(`Mod${i}`));
  const open = (items: unknown, more: object = {}) => {
    const rust = mockRust(answers(list(), { content_list: typeof items === 'function' ? items : { items, missing: [], unknown: 3, shaderModMissing: false }, ...more }));
    show(<Home />);
    return rust;
  };
  const bar = () => screen.findByRole('group', { name: 'Mods in Zuletzt' });

  it('zeigt Bilder, Anzahl und die Liste, auch mit der Tastatur', async () => {
    const rust = open([...many(20), item('Lampe', { icon: 'a/b.png' }), item('Netz', { origin: { title: 'Netz', number: '1', iconUrl: 'https://cdn.modrinth.com/x.png' } }), item('Aus', { enabled: false, file: 'aus.jar.disabled' }), item('Forge-Mod', { wrongLoader: true })]);
    const row = within(await bar());
    const toggle = row.getByRole('button', { name: '22 Mods dabei' });
    expect(toggle).toHaveTextContent('+16');
    // Ein echtes Bild steht vor den Anfangsbuchstaben.
    expect(toggle.querySelector('.dbl-picture')?.querySelector('img')).not.toBeNull();
    expect(toggle.querySelectorAll('.dbl-picture')).toHaveLength(6);

    toggle.focus();
    await userEvent.keyboard('{Enter}');
    expect(toggle).toHaveAttribute('aria-expanded', 'true');
    const entries = within(row.getByRole('region')).getAllByRole('listitem');
    expect(entries).toHaveLength(24);
    expect(entries.find((e) => e.textContent?.includes('Aus'))).toHaveTextContent('aus');
    expect(entries.find((e) => e.textContent?.includes('Forge-Mod'))).toHaveTextContent('anderer Loader');
    // Auch Bilder holt sie nicht aus dem Netz.
    expect([...document.querySelectorAll('.dbl-modbar img')].map((i) => i.getAttribute('src')).join()).not.toContain('modrinth');
    await userEvent.tab();
    await userEvent.tab();
    expect(row.getByRole('region')).toHaveFocus();
    await userEvent.keyboard('{Escape}');
    expect(row.queryByRole('region')).toBeNull();
    expect(toggle).toHaveFocus();
    // Die Startseite fragt Modrinth nicht nach unbekannten Dateien.
    expect(rust.sent('content_identify')).toHaveLength(0);

    await userEvent.click(row.getByRole('button', { name: 'Mods von Zuletzt ändern' }));
    expect(useNav.getState()).toMatchObject({ page: 'profile', profile: 'Zuletzt-id', tab: 'mods' });
  });

  const packed = (name: string, slug: keyof typeof PACK, more: object = {}) => item(name, { origin: { projectId: PACK[slug], title: name, number: '1', slug, iconUrl: null }, ...more });

  it('nennt die Mods von DarkBot und schaltet jede einzeln', async () => {
    const items = [packed('Sodium', 'sodium'), packed('Lithium', 'lithium')];
    const rust = open(() => ({ items: [...items], missing: [], unknown: 0, shaderModMissing: false }), {
      content_set_enabled: () => {
        items[0] = packed('Sodium', 'sodium', { file: 'Sodium.jar.disabled', enabled: false });
        return 'Sodium.jar.disabled';
      },
    });
    const row = within(await bar());
    await userEvent.click(row.getByRole('button', { name: '2 Mods von DarkBot dabei' }));
    const one = row.getByRole('switch', { name: 'Sodium eingeschaltet' });
    await userEvent.click(one);
    expect(rust.sent('content_set_enabled')).toEqual([{ id: 'Zuletzt-id', kind: 'mod', world: null, file: 'Sodium.jar', on: false }]);
    expect(await row.findByRole('button', { name: '1 Mod dabei' })).toBeInTheDocument();
    // Derselbe Schalter, obwohl die Datei jetzt anders heißt: Wer tippt, behält seine Stelle.
    expect(row.getByRole('switch', { name: 'Sodium eingeschaltet' })).toBe(one);
    expect(one).not.toBeChecked();
  });

  it('eigene Mods daneben zählen nicht als Mods von DarkBot', async () => {
    open([packed('Sodium', 'sodium'), packed('Lithium', 'lithium'), item('Lampe')]);
    expect(await bar()).toHaveTextContent('3 Mods, 2 von DarkBot');
  });

  it('unsere eigene Mod steht mit da und lässt sich ausschalten', async () => {
    let gameMenu = true;
    const mine = {
      companion_versions: ['26.4.1'],
      instance_get: () => ({ gameMenu }),
      instance_update: ({ patch }: { patch: { gameMenu: boolean } }) => ({ gameMenu: (gameMenu = patch.gameMenu) }),
    };
    const rust = open([packed('Sodium', 'sodium')], mine);
    const row = within(await bar());
    const toggle = await row.findByRole('button', { name: '2 Mods von DarkBot dabei' });
    expect(toggle.querySelectorAll('.dbl-picture')).toHaveLength(2);
    await userEvent.click(toggle);
    expect(row.getAllByRole('listitem')[0]).toHaveTextContent('DarkBot-Modvon uns');
    await userEvent.click(row.getByRole('switch', { name: 'DarkBot-Mod eingeschaltet' }));
    expect(rust.sent('instance_update')).toEqual([{ id: 'Zuletzt-id', patch: { gameMenu: false } }]);
    expect(await row.findByRole('button', { name: '1 Mod dabei' })).toBeInTheDocument();
    // Auch ganz ohne andere Mods lässt sie sich wieder einschalten.
    endRust();
    open([], mine);
    const empty = within(await bar());
    await userEvent.click(await empty.findByRole('button', { name: 'Keine Mods dabei' }));
    await userEvent.click(empty.getByRole('switch'));
    expect(await empty.findByRole('button', { name: '1 Mod dabei' })).toBeInTheDocument();
  });

  it('nur mit Fabric heißt es „von DarkBot“', async () => {
    mockRust(answers([profile('Zuletzt', { loader: 'neo-forge', loaderVersion: '1', lastPlayedAt: 9 })], { content_list: { items: [packed('Sodium', 'sodium'), packed('Lithium', 'lithium')], missing: [], unknown: 0, shaderModMissing: false } }));
    show(<Home />);
    expect(await bar()).toHaveTextContent('2 Mods dabei');
  });

  it('während noch Mods dazukommen, bleiben die Schalter aus', async () => {
    useDownloads.setState({ running: true, instance: 'Zuletzt-id' });
    open([item('Lampe')]);
    const row = within(await bar());
    await userEvent.click(row.getByRole('button', { name: '1 Mod dabei' }));
    expect(row.getByRole('switch')).toBeDisabled();
  });

  it('während das Spiel läuft, bleiben die Schalter aus', async () => {
    useGame.setState({ slots: { 'Zuletzt-id': { status: 'running' } } } as never);
    open([item('Lampe')]);
    const row = within(await bar());
    await userEvent.click(row.getByRole('button', { name: '1 Mod dabei' }));
    expect(row.getByRole('switch')).toBeDisabled();
  });

  it('geht mit einer, ohne und mit unlesbaren Mods', async () => {
    open([item('Lampe')]);
    expect(await bar()).toHaveTextContent('1 Mod dabei');
    endRust();
    open([]);
    expect(await bar()).toHaveTextContent('Keine Mods dabei');
    expect(within(await bar()).getAllByRole('button')).toHaveLength(1);
    endRust();
    open(() => {
      throw { code: 'INSTANCE_IO', message: 'x' };
    });
    expect(await bar()).toHaveTextContent('Die Mods lassen sich gerade nicht lesen');
  });

  it('steht nicht da, wenn das Profil keinen Mod-Loader hat', async () => {
    const rust = open(many(2));
    await bar();
    await userEvent.selectOptions(screen.getByRole('combobox'), 'Davor-id');
    expect(screen.queryByRole('group', { name: /Mods in/ })).toBeNull();
    expect(rust.sent('content_list')).toEqual([{ id: 'Zuletzt-id', kind: 'mod', world: null }]);
  });
});
