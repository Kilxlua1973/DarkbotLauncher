import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { ContentItem, ContentView, World } from '../lib/content';
import type { InstanceView } from '../lib/game';
import { useDownloads } from '../stores/downloads';
import { useGame } from '../stores/game';
import { useModsPage } from '../stores/modsPage';
import { useNav, type ProfileTab } from '../stores/navigation';
import { useNotices } from '../stores/notices';
import { endRust, fail, mockRust, type Answers } from '../test/darkbot';
import { answers, profile, resetStores, show } from '../test/profiles';
import { Profile } from './Profile';

const mod = (name: string, more: Partial<ContentItem> = {}): ContentItem => ({
  file: `${name.toLowerCase().replaceAll(' ', '-')}.jar`,
  enabled: true,
  isFolder: false,
  bytes: 1000,
  changed: 1,
  wrongLoader: false,
  wrongVersion: false,
  id: name.toLowerCase().replaceAll(' ', '-'),
  name,
  version: '1.0',
  description: null,
  authors: [],
  loaders: ['fabric'],
  icon: null,
  needs: [],
  provides: [],
  origin: null,
  ...more,
});
const from = (title: string, version = 'v1', number = '1.0') => ({
  origin: { projectId: `p-${title}`, versionId: version, number, kind: 'release', published: '', minecraft: ['26.4.1'], needs: [], title, slug: title.toLowerCase(), iconUrl: null },
});
const view = (items: ContentItem[], more: Partial<ContentView> = {}): ContentView => ({ items, missing: [], unknown: 0, shaderModMissing: false, ...more });
const hit = (title: string) => ({ projectId: `p-${title}`, slug: title.toLowerCase(), title, author: 'jemand', description: 'Kurz gesagt.', categories: ['fabric'], iconUrl: null, downloads: 1_234_567, follows: 10, updated: '2026-12-01T00:00:00Z' });
const world = (name: string, more: Partial<World> = {}): World => ({ folder: `Ordner ${name}`, name, lastPlayed: 0, mode: 'survival', version: '26.4.1', bytes: 2048, icon: false, ...more });
const NOTHING_ADDED = { added: [], missing: [], conflicts: [] };

/** Öffnet die Seite des Profils „Fabrik“ bei diesem Reiter. */
function openAt(tab: ProfileTab, more: Answers = {}, about: Partial<InstanceView> = {}) {
  const own = profile('Fabrik', { loader: 'fabric', loaderVersion: '0.20.1', ...about });
  const others = [profile('Zweites', { loader: 'fabric' }), profile('Altes', { minecraft: '1.12.2', loader: 'forge' })];
  const rust = mockRust(
    answers([own, ...others], {
      content_list: view([]),
      content_updates: [],
      mods_search: { hits: [], total: 0 },
      mods_projects: [],
      worlds_list: [],
      shots_list: [],
      logs_list: [],
      ...more,
    }),
  );
  useNav.setState({ page: 'profile', profile: 'Fabrik-id', tab });
  return { rust, ...show(<Profile />) };
}
const byKind = (kinds: Record<string, ContentView | (() => ContentView)>) => (args: unknown) => {
  const found = kinds[(args as { kind: string }).kind] ?? view([]);
  return structuredClone(typeof found === 'function' ? found() : found);
};
const panel = () => screen.getByRole('tabpanel');
const list = (name = 'Mods in diesem Profil') => within(screen.getByRole('region', { name }));
const opened = async () => within(await screen.findByRole('region', { name: 'Mods in diesem Profil' }));
const names = (name?: string) => list(name).queryAllByRole('switch').map((s) => s.getAttribute('aria-label')?.replace(' eingeschaltet', ''));
const notices = () => useNotices.getState().list.map((n) => n.text);
const PLACE = { id: 'Fabrik-id', kind: 'mod', world: null };

beforeEach(resetStores);
afterEach(endRust);

describe('Kopf und Reiter', () => {
  it('zeigt Name, Version, Loader und wie viel in jedem Reiter steckt', async () => {
    openAt('mods', { content_list: byKind({ mod: view([mod('A'), mod('B')]), shader: view([mod('S')]) }), worlds_list: [world('W')], shots_list: [{ file: 'a.png', taken: 1, bytes: 1 }] }, { playtimeSecs: 7200 });
    expect(await screen.findByRole('heading', { level: 1, name: 'Fabrik' })).toBeInTheDocument();
    expect(screen.getByText('Fabric 0.20.1')).toBeInTheDocument();
    expect(screen.getByText(/noch nie gespielt · 2\.0/)).toBeInTheDocument();
    await waitFor(() => expect(screen.getAllByRole('tab').map((tab) => tab.textContent)).toEqual(['Mods2', 'Ressourcenpakete', 'Shader1', 'Datenpakete', 'Welten1', 'Bilder1', 'Protokoll', 'Dateien']));
  });

  it('mit den Pfeiltasten geht es durch die Reiter', async () => {
    openAt('mods');
    const first = await screen.findByRole('tab', { name: 'Mods' });
    first.focus();
    await userEvent.keyboard('{ArrowRight}');
    expect(screen.getByRole('tab', { name: 'Ressourcenpakete' })).toHaveFocus();
    expect(panel()).toHaveAccessibleName('Ressourcenpakete');
    await userEvent.keyboard('{ArrowLeft}{ArrowLeft}');
    expect(screen.getByRole('tab', { name: 'Dateien' })).toHaveFocus();
  });

  it('ein Profil, das es nicht mehr gibt, führt zur Liste', async () => {
    openAt('mods', { instances_list: { instances: [], broken: 0 } });
    await waitFor(() => expect(useNav.getState().page).toBe('instances'));
  });

  it('das Menü macht es zum Favoriten und löscht erst nach einer Frage', async () => {
    const { rust } = openAt('mods', { instance_update: null, instance_delete: 'k1', trash_restore: null });
    await userEvent.click(await screen.findByRole('button', { name: 'Mehr zu Fabrik' }));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Favorit' }));
    await waitFor(() => expect(rust.sent('instance_update')).toEqual([{ id: 'Fabrik-id', patch: { favorite: true } }]));
    await userEvent.click(screen.getByRole('button', { name: 'Mehr zu Fabrik' }));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Löschen' }));
    expect(rust.sent('instance_delete')).toEqual([]);
    await userEvent.click(within(screen.getByRole('dialog', { name: 'Löschen' })).getByRole('button', { name: 'Ja, löschen' }));
    await waitFor(() => expect(rust.sent('instance_delete')).toEqual([{ id: 'Fabrik-id' }]));
    await userEvent.click(await screen.findByRole('button', { name: 'Rückgängig' }));
    await waitFor(() => expect(rust.sent('trash_restore')).toEqual([{ key: 'k1' }]));
  });
});

describe('Mods', () => {
  it('sucht, filtert und sortiert', async () => {
    const items = [
      mod('Berg', { changed: 3, bytes: 5 }),
      mod('Apfel', { enabled: false, file: 'apfel.jar.disabled', changed: 2, bytes: 9 }),
      mod('Zaun', { wrongVersion: true, authors: ['Maurer'], changed: 9 }),
      mod('Dach', { name: null, file: 'dach-3.jar', id: null }),
    ];
    openAt('mods', { content_list: byKind({ mod: view(items) }) });
    await waitFor(() => expect(names()).toEqual(['Apfel', 'Berg', 'dach-3', 'Zaun']));
    const pick = (name: string, option: string) => userEvent.selectOptions(list().getByRole('combobox', { name }), option);
    await pick('Zeigen', 'Ausgeschaltet');
    expect(names()).toEqual(['Apfel']);
    await pick('Zeigen', 'Mit Problem');
    expect(names()).toEqual(['Zaun']);
    expect(list().getByText('Passt nicht zur Minecraft-Version dieses Profils.')).toBeInTheDocument();
    await pick('Zeigen', 'Alle');
    await pick('Sortieren', 'Neueste zuerst');
    expect(names()).toEqual(['Zaun', 'Berg', 'Apfel', 'dach-3']);
    await pick('Sortieren', 'Größe');
    expect(names().at(-1)).toBe('Berg');
    // Auch der Autor zählt.
    await userEvent.type(list().getByRole('textbox', { name: 'Hier suchen' }), 'maur');
    expect(names()).toEqual(['Zaun']);
    await userEvent.type(list().getByRole('textbox', { name: 'Hier suchen' }), 'x');
    expect(list().getByText('Dazu passt hier nichts.')).toBeInTheDocument();
  });

  it('schaltet aus und an', async () => {
    const items = [mod('Berg')];
    const { rust } = openAt('mods', {
      content_list: byKind({ mod: () => view(items) }),
      content_set_enabled: () => {
        items[0] = mod('Berg', { enabled: false, file: 'berg.jar.disabled' });
        return 'berg.jar.disabled';
      },
    });
    await userEvent.click(await screen.findByRole('switch', { name: 'Berg eingeschaltet' }));
    expect(rust.sent('content_set_enabled')).toEqual([{ ...PLACE, file: 'berg.jar', on: false }]);
    await waitFor(() => expect(screen.getByRole('switch', { name: 'Berg eingeschaltet' })).not.toBeChecked());
  });

  it('entfernt mit „Rückgängig“', async () => {
    const items = [mod('Berg')];
    const { rust } = openAt('mods', {
      content_list: byKind({ mod: () => view(items) }),
      content_remove: () => {
        items.length = 0;
        return 'k7';
      },
      content_restore: () => {
        items.push(mod('Berg'));
        return 'berg.jar';
      },
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Mehr zu Berg' }));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Entfernen' }));
    expect(await screen.findByText('„Berg“ ist entfernt.')).toBeInTheDocument();
    await waitFor(() => expect(names()).toEqual([]));
    await userEvent.click(screen.getByRole('button', { name: 'Rückgängig' }));
    expect(rust.sent('content_restore')).toEqual([{ ...PLACE, key: 'k7' }]);
    await waitFor(() => expect(names()).toEqual(['Berg']));
  });

  it('aktualisiert eine oder alle', async () => {
    const updates = ['Berg', 'Zaun'].map((n) => ({ file: `${n.toLowerCase()}.jar`, projectId: `p-${n}`, versionId: 'v2', number: '2.0' }));
    const { rust } = openAt('mods', {
      content_list: byKind({ mod: view([mod('Berg', from('Berg')), mod('Zaun', from('Zaun')), mod('Eigene')]) }),
      content_updates: updates,
      content_install: { added: ['Berg'], missing: [], conflicts: [] },
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Berg aktualisieren' }));
    expect(rust.sent('content_install')).toEqual([{ ...PLACE, wanted: [{ project: 'p-Berg', version: 'v2' }], optional: false }]);
    expect(await screen.findByText('Dazugekommen: Berg')).toBeInTheDocument();
    await userEvent.selectOptions(list().getByRole('combobox', { name: 'Zeigen' }), 'Mit Update');
    expect(names()).toEqual(['Berg', 'Zaun']);
    await userEvent.click(screen.getByRole('button', { name: 'Alle aktualisieren (2)' }));
    await waitFor(() => expect(rust.sent('content_install')).toHaveLength(2));
    expect(rust.sent('content_install')[1]).toMatchObject({ wanted: [{ project: 'p-Berg' }, { project: 'p-Zaun' }] });
  });

  it('sagt, was fehlt, und holt es; Ausgeschaltetes wird nur eingeschaltet', async () => {
    const missing = [
      { id: 'fabric-api', neededBy: ['berg'], disabled: null },
      { id: 'cloth', neededBy: ['berg', 'zaun'], disabled: 'cloth.jar.disabled' },
    ];
    const { rust } = openAt('mods', {
      content_list: byKind({ mod: view([mod('Berg'), mod('Zaun')], { missing }) }),
      content_add_missing: { added: ['Fabric API'], missing: ['cloth'], conflicts: [['Berg', 'Zaun']] },
      content_set_enabled: 'cloth.jar',
    });
    const [lacking, off] = await (await opened()).findAllByRole('alert');
    expect(lacking).toHaveTextContent('Fehlt noch: fabric-api.');
    expect(off).toHaveTextContent('cloth ist ausgeschaltet, wird aber gebraucht von: berg, zaun.');
    await userEvent.click(within(lacking!).getByRole('button', { name: 'Fehlendes laden' }));
    expect(rust.sent('content_add_missing')).toEqual([{ id: 'Fabrik-id' }]);
    await waitFor(() => expect(notices()).toEqual(['Berg und Zaun vertragen sich nicht. Schalte eins davon aus.', 'Dazu gibt es nichts Passendes: cloth', 'Dazugekommen: Fabric API']));
    await userEvent.click(within(off!).getByRole('button', { name: 'Einschalten' }));
    expect(rust.sent('content_set_enabled')).toEqual([{ ...PLACE, file: 'cloth.jar.disabled', on: true }]);
  });

  it('warnt vor dem Start, wenn der Fabric Loader zu alt ist', async () => {
    openAt('mods', { content_list: byKind({ mod: view([mod('Kotlin')], { loaderTooOld: { has: '0.19.2', needs: '0.19.5', neededBy: ['Fabric Language Kotlin'] } }) }) });
    const note = await (await opened()).findByRole('alert');
    expect(note).toHaveTextContent('Fabric Language Kotlin braucht 0.19.5 oder neuer, dieses Profil hat 0.19.2.');
    expect(within(note).getByRole('button', { name: 'Fabric Loader aktualisieren' })).toBeEnabled();
  });

  it('sucht rechts nur, was passt, und baut es ein', async () => {
    const { rust } = openAt('mods', {
      content_list: byKind({ mod: view([mod('Sodium', from('Sodium'))]) }),
      mods_search: { hits: [hit('Sodium'), hit('Iris')], total: 2 },
      content_install: { ...NOTHING_ADDED, added: ['Iris', 'Abhängigkeit'] },
    });
    const finder = within(await screen.findByRole('region', { name: 'Hinzufügen' }));
    await userEvent.click(await finder.findByRole('button', { name: 'Iris hinzufügen' }));
    expect(finder.queryByRole('button', { name: 'Sodium hinzufügen' })).toBeNull();
    expect(finder.getByText('Schon da')).toBeInTheDocument();
    expect(finder.getAllByText(/^1,2 Mio\. Downloads/)).toHaveLength(2);
    expect(rust.sent('mods_search')[0]).toMatchObject({ query: { kind: 'mod', loaders: ['fabric'], versions: ['26.4.1'], sort: 'downloads', offset: 0 } });
    // Ohne eigene Wahl nimmt Rust die neueste fertige, die passt.
    expect(rust.sent('content_install')).toEqual([{ ...PLACE, wanted: [{ project: 'p-Iris' }], optional: false }]);
    expect(await screen.findByText('Dazugekommen: Iris, Abhängigkeit')).toBeInTheDocument();
    await userEvent.type(finder.getByRole('textbox', { name: 'Mods suchen' }), 'lampe');
    await waitFor(() => expect(rust.sent('mods_search').at(-1)).toMatchObject({ query: { text: 'lampe', sort: 'relevance' } }));
    await userEvent.click(finder.getByRole('button', { name: 'Mehr Filter' }));
    expect(useNav.getState()).toMatchObject({ page: 'mods', profile: 'Fabrik-id' });
    expect(useModsPage.getState()).toMatchObject({ kind: 'mod', text: 'lampe' });
  });

  it('ein Download, der nicht klappt, sagt warum', async () => {
    openAt('mods', { mods_search: { hits: [hit('Iris')], total: 1 }, content_install: fail('MODRINTH_DOWN') });
    await userEvent.click(await screen.findByRole('button', { name: 'Iris hinzufügen' }));
    expect(await list().findByRole('alert')).toHaveTextContent(/Modrinth/);
    expect(useDownloads.getState().running).toBe(false);
  });

  it('die Mods aus dem DarkBot-Paket kommen zusammen dazu und verschwinden, wenn sie da sind', async () => {
    const some = [{ projectId: 'p1', slug: 'sodium', title: 'Sodium', iconUrl: null }, { projectId: 'p2', slug: 'lithium', title: 'Lithium', iconUrl: null }];
    const items: ContentItem[] = [];
    const { rust } = openAt('mods', {
      content_list: byKind({ mod: () => view(items) }),
      mods_projects: some,
      content_install: () => {
        for (const s of some) items.push(mod(s.title, { origin: { ...from(s.title).origin, slug: s.slug } }));
        return { ...NOTHING_ADDED, added: ['Sodium', 'Lithium'] };
      },
    });
    const box = await screen.findByRole('region', { name: 'DarkBot-Mods' });
    expect(box).toHaveTextContent('Sodium, Lithium');
    await userEvent.click(within(box).getByRole('button', { name: 'Alle dazu (2)' }));
    // Was es davon für diese Version nicht gibt, hält den Rest nicht auf.
    expect(rust.sent('content_install')).toEqual([{ ...PLACE, wanted: [{ project: 'p1' }, { project: 'p2' }], optional: true }]);
    await waitFor(() => expect(screen.queryByRole('region', { name: 'DarkBot-Mods' })).toBeNull());
  });

  it('eine andere Fassung wählen: die passenden, auf Wunsch alle', async () => {
    const versions = [
      { id: 'v2', number: '2.0-beta', name: '', kind: 'beta', loaders: ['fabric'], minecraft: ['26.4', '26.4.1'], published: '2026-12-02T10:00:00Z', size: 3000 },
      { id: 'v1', number: '1.0', name: '', kind: 'release', loaders: ['fabric'], minecraft: ['26.4.1'], published: '2026-11-02T10:00:00Z', size: 3000 },
    ];
    const { rust } = openAt('mods', { content_list: byKind({ mod: view([mod('Berg', from('Berg'))]) }), mods_versions: versions, content_install: { ...NOTHING_ADDED, added: ['Berg'] } });
    await userEvent.click(await screen.findByRole('button', { name: 'Mehr zu Berg' }));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Andere Fassung' }));
    const dialog = within(screen.getByRole('dialog', { name: 'Fassungen von Berg' }));
    expect((await dialog.findAllByRole('listitem')).map((li) => li.textContent)).toEqual([expect.stringContaining('2.0-betaBeta'), expect.stringMatching(/^1\.0.*Schon da$/)]);
    expect(rust.sent('mods_versions')).toEqual([{ project: 'p-Berg', loaders: ['fabric'], minecraft: ['26.4.1'] }]);
    await userEvent.click(dialog.getByRole('checkbox'));
    await waitFor(() => expect(rust.sent('mods_versions').at(-1)).toMatchObject({ minecraft: [] }));
    await userEvent.click(await dialog.findByRole('button', { name: 'Nehmen' }));
    expect(rust.sent('content_install')).toEqual([{ ...PLACE, wanted: [{ project: 'p-Berg', version: 'v2' }], optional: false }]);
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('eigene Dateien: was nicht passt, wird einzeln genannt', async () => {
    const { rust } = openAt('mods', {
      'plugin:dialog|open': ['/d/gut.jar', '/d/bild.jar'],
      content_add_files: { files: ['gut.jar'], failed: [{ file: 'bild.jar', error: { code: 'CONTENT_BAD_FILE', message: 'x' } }] },
    });
    await userEvent.click(await (await opened()).findByRole('button', { name: 'Mehr' }));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Dateien vom Computer' }));
    await waitFor(() => expect(rust.sent('content_add_files')).toEqual([{ ...PLACE, paths: ['/d/gut.jar', '/d/bild.jar'] }]));
    await waitFor(() => expect(notices()).toEqual([expect.stringMatching(/^bild\.jar: /), 'Dazugekommen: gut.jar']));
  });

  it('holt aus einem anderen Profil, zuerst aus dem ähnlichsten', async () => {
    const { rust } = openAt('mods', { content_take: { files: 12, kept: 2, bytes: 2048 } });
    await userEvent.click(await (await opened()).findByRole('button', { name: 'Mehr' }));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Aus anderem Profil holen' }));
    const dialog = within(screen.getByRole('dialog', { name: 'Aus anderem Profil holen' }));
    expect(dialog.getByRole('combobox')).toHaveValue('Zweites-id');
    expect(dialog.queryByText(/Mods passen dann oft nicht/)).toBeNull();
    await userEvent.selectOptions(dialog.getByRole('combobox'), 'Altes-id');
    expect(dialog.getByText(/Mods passen dann oft nicht/)).toBeInTheDocument();
    await userEvent.click(dialog.getByRole('checkbox', { name: 'Mods' }));
    expect(dialog.queryByText(/Mods passen dann oft nicht/)).toBeNull();
    await userEvent.click(dialog.getByRole('checkbox', { name: 'Welten' }));
    await userEvent.click(dialog.getByRole('button', { name: 'Kopieren' }));
    expect(rust.sent('content_take')).toEqual([{ id: 'Fabrik-id', from: 'Altes-id', parts: ['config', 'worlds'] }]);
    expect(await screen.findByText('Kopiert: 12 Dateien, 2 KB. 2 waren schon da.')).toBeInTheDocument();
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('ohne Mod-Loader steht nur da, was zu tun ist', async () => {
    const { rust } = openAt('mods', {}, { loader: 'vanilla', loaderVersion: null });
    expect(await screen.findByText('Dieses Profil hat keinen Mod-Loader')).toBeInTheDocument();
    expect(screen.queryByRole('region', { name: 'Hinzufügen' })).toBeNull();
    expect(rust.sent('mods_search')).toEqual([]);
  });

  it('solange das Spiel läuft, bleiben die Mods, wie sie sind; Pakete gehen', async () => {
    openAt('mods', { content_list: byKind({ mod: view([mod('Berg')]), 'resource-pack': view([mod('Bunt', { file: 'bunt.zip' })]) }), mods_search: { hits: [hit('Iris')], total: 1 } });
    await screen.findByRole('switch', { name: 'Berg eingeschaltet' });
    act(() => useGame.getState().onStatus('Fabrik-id', 'running', false));
    expect(screen.getByRole('switch', { name: 'Berg eingeschaltet' })).toBeDisabled();
    expect(await screen.findByRole('button', { name: 'Iris hinzufügen' })).toBeDisabled();
    expect(screen.getByText('Das Spiel läuft. Mods kannst du danach wieder ändern.')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('tab', { name: /^Ressourcenpakete/ }));
    expect(await screen.findByRole('switch', { name: 'Bunt eingeschaltet' })).toBeEnabled();
  });

  it('unbekannte Dateien werden einmal bei Modrinth nachgefragt', async () => {
    const { rust } = openAt('mods', { content_list: byKind({ mod: view([mod('Berg')], { unknown: 1 }) }), content_identify: view([mod('Berg', { ...from('Berg der Berge') })], { unknown: 1 }) });
    await waitFor(() => expect(names()).toEqual(['Berg der Berge']));
    expect(rust.sent('content_identify')).toEqual([PLACE]);
  });
});

it('Shader brauchen eine Mod: Die kommt mit einem Klick', async () => {
  const { rust } = openAt('shaders', { content_list: byKind({ shader: view([mod('Sonne', { file: 'sonne.zip' })], { shaderModMissing: true }) }), content_install: { ...NOTHING_ADDED, added: ['Iris'] } });
  await userEvent.click(await screen.findByRole('button', { name: 'Fehlendes laden' }));
  expect(rust.sent('content_install')).toEqual([{ ...PLACE, wanted: [{ project: 'iris' }], optional: false }]);
});

describe('Welten', () => {
  it('startet direkt in eine Welt, ab Minecraft 1.20', async () => {
    const { rust, unmount } = openAt('worlds', { worlds_list: [world('Insel', { mode: 'hardcore' })] });
    const row = within(await screen.findByRole('article', { name: 'Insel' }));
    expect(row.getByText('Hardcore')).toBeInTheDocument();
    await waitFor(() => expect(row.getByRole('button', { name: 'Insel spielen' })).toBeEnabled());
    await userEvent.click(row.getByRole('button', { name: 'Insel spielen' }));
    await waitFor(() => expect(rust.sent('game_launch')).toEqual([{ id: 'Fabrik-id', target: { kind: 'world', name: 'Ordner Insel' } }]));
    unmount();
    resetStores();
    openAt('worlds', { worlds_list: [world('Insel')] }, { minecraft: '1.19.4' });
    await screen.findByRole('article', { name: 'Insel' });
    expect(screen.queryByRole('button', { name: 'Insel spielen' })).toBeNull();
  });

  it('sichert, löscht nach einer Frage und holt zurück', async () => {
    const worlds = [world('Insel')];
    let done: (path: string) => void = () => {};
    const { rust } = openAt('worlds', {
      worlds_list: () => structuredClone(worlds),
      world_backup: () => new Promise((r) => (done = r)),
      world_delete: () => {
        worlds.length = 0;
        return 'k3';
      },
      world_restore: () => {
        worlds.push(world('Insel'));
        return 'Ordner Insel';
      },
    });
    const menu = async (item: string) => {
      await userEvent.click(await screen.findByRole('button', { name: 'Mehr zu Insel' }));
      await userEvent.click(screen.getByRole('menuitem', { name: item }));
    };
    await menu('Sichern');
    expect(await screen.findByText('„Insel“ wird gesichert …')).toBeInTheDocument();
    await act(async () => done('/sicherung/insel.zip'));
    expect(await screen.findByText('Gesichert: /sicherung/insel.zip')).toBeInTheDocument();
    expect(screen.queryByText('„Insel“ wird gesichert …')).toBeNull();
    await menu('Löschen');
    expect(rust.sent('world_delete')).toEqual([]);
    await userEvent.click(screen.getByRole('button', { name: 'Ja, löschen' }));
    expect(await screen.findByText('Noch keine Welten. Sie entstehen im Spiel unter „Einzelspieler“.')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Rückgängig' }));
    expect(await screen.findByRole('article', { name: 'Insel' })).toBeInTheDocument();
    expect(rust.sent('world_restore')).toEqual([{ id: 'Fabrik-id', key: 'k3' }]);
  });

  it('Datenpakete gehören zu einer Welt', async () => {
    const { rust } = openAt('worlds', { worlds_list: [world('Insel'), world('Wüste')] });
    await userEvent.click(await screen.findByRole('button', { name: 'Mehr zu Wüste' }));
    await userEvent.click(screen.getByRole('menuitem', { name: 'Datenpakete' }));
    const choice = await screen.findByRole('combobox', { name: 'Welt' });
    expect(choice).toHaveValue('Ordner Wüste');
    await waitFor(() => expect(rust.sent('content_list')).toContainEqual({ id: 'Fabrik-id', kind: 'data-pack', world: 'Ordner Wüste' }));
    await userEvent.selectOptions(choice, 'Ordner Insel');
    await waitFor(() => expect(rust.sent('content_list')).toContainEqual({ id: 'Fabrik-id', kind: 'data-pack', world: 'Ordner Insel' }));
  });

  it('ohne Welt gibt es keine Datenpakete', async () => {
    openAt('datapacks');
    expect(await screen.findByText(/dieses Profil hat noch keine/)).toBeInTheDocument();
  });
});

it('Bilder: groß ansehen, blättern, löschen und zurückholen', async () => {
  const shots = ['c.png', 'b.png', 'a.png'].map((file, n) => ({ file, taken: 100 - n, bytes: 1 }));
  const { rust } = openAt('shots', {
    shots_list: () => structuredClone(shots),
    shot_delete: (a: unknown) => {
      shots.splice(shots.findIndex((s) => s.file === (a as { file: string }).file), 1);
      return 'k9';
    },
    shot_restore: () => {
      shots.push({ file: 'a.png', taken: 98, bytes: 1 });
      return 'a.png';
    },
  });
  await userEvent.click(await screen.findByRole('button', { name: 'b.png groß ansehen' }));
  const dialog = within(screen.getByRole('dialog'));
  expect(dialog.getByRole('img', { name: 'b.png' })).toBeInTheDocument();
  expect(dialog.getByText('2 / 3')).toBeInTheDocument();
  await userEvent.keyboard('{ArrowRight}');
  expect(dialog.getByRole('img', { name: 'a.png' })).toBeInTheDocument();
  expect(dialog.getByRole('button', { name: 'Nächstes Bild' })).toBeDisabled();
  await userEvent.click(dialog.getByRole('button', { name: 'Löschen' }));
  // Danach steht das Bild davor da.
  expect(await dialog.findByRole('img', { name: 'b.png' })).toBeInTheDocument();
  await waitFor(() => expect(dialog.getByText('2 / 2')).toBeInTheDocument());
  expect(rust.sent('shot_delete')).toEqual([{ id: 'Fabrik-id', file: 'a.png' }]);
  const [undo] = useNotices.getState().list;
  expect(undo?.text).toBe('Das Bild ist im Papierkorb.');
  await act(async () => void (await undo?.undo?.()));
  await waitFor(() => expect(dialog.getByText('2 / 3')).toBeInTheDocument());
});

describe('Protokoll', () => {
  const logs = [
    { kind: 'run', file: '2026-12-31_20-00-00.log', changed: 200, bytes: 2048 },
    { kind: 'crash', file: 'crash-1.txt', changed: 100, bytes: 10 },
  ];

  it('zeigt den letzten Lauf, dann den gewählten; hochladen geht nur mit einem Lauf', async () => {
    const { rust } = openAt('logs', { logs_list: logs, log_read: (a: unknown) => ((a as { kind: string }).kind === 'crash' ? 'Absturz\n[x/ERROR]: au' : 'erste Zeile\nzweite Zeile') });
    expect(await screen.findByRole('log')).toHaveTextContent('erste Zeilezweite Zeile');
    expect(screen.getByRole('button', { name: 'Protokoll zu mclo.gs hochladen' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: /Absturzbericht/ }));
    await waitFor(() => expect(screen.getByRole('log')).toHaveTextContent('Absturz'));
    expect(screen.queryByRole('button', { name: 'Protokoll zu mclo.gs hochladen' })).toBeNull();
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Filter' }), 'Nur Fehler');
    expect(screen.getByRole('log')).toHaveTextContent(/^\[x\/ERROR\]: au$/);
    expect(rust.sent('log_read')).toEqual([{ id: 'Fabrik-id', kind: 'run', file: logs[0]!.file }, { id: 'Fabrik-id', kind: 'crash', file: 'crash-1.txt' }]);
  });

  it('das laufende Spiel steht oben, ohne doppelt dazustehen', async () => {
    openAt('logs', { logs_list: logs, log_read: 'alt' });
    await screen.findByRole('log');
    act(() => {
      useGame.getState().onStatus('Fabrik-id', 'running', false);
      useGame.getState().onLog('Fabrik-id', [{ stream: 'out', text: 'live dabei' }]);
    });
    expect(screen.getByRole('log')).toHaveTextContent('live dabei');
    expect(screen.getByRole('button', { name: /Läuft gerade/ })).toHaveAttribute('aria-pressed', 'true');
    act(() => useGame.getState().onExited({ instanceId: 'Fabrik-id', code: 0, secs: 1, stoppedByUser: false, findings: [], error: null, log: logs[0]!.file }));
    await waitFor(() => expect(within(panel()).getAllByRole('button', { name: /^(Zuletzt gespielt|.*(Protokoll|Absturzbericht) · )/ }).map((b) => b.getAttribute('aria-pressed'))).toEqual(['true', 'false']));
  });
});

it('Dateien: durch die Ordner und wieder hinauf', async () => {
  const { rust } = openAt('files', {
    files_list: (a: unknown) => ((a as { path: string }).path === '' ? [{ name: 'config', folder: true, bytes: 0 }, { name: 'options.txt', folder: false, bytes: 2048 }] : []),
    files_open: null,
  });
  expect(await screen.findByText('options.txt')).toBeInTheDocument();
  // Dateien öffnet der Launcher nicht: Sie könnten Programme sein.
  expect(screen.queryByRole('button', { name: /options\.txt/ })).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'config' }));
  expect(await screen.findByText('Dieser Ordner ist leer.')).toBeInTheDocument();
  await userEvent.click(within(panel()).getByRole('button', { name: 'Ordner öffnen' }));
  expect(rust.sent('files_open')).toEqual([{ id: 'Fabrik-id', path: 'config' }]);
  await userEvent.click(screen.getByRole('button', { name: '.minecraft' }));
  expect(await screen.findByText('options.txt')).toBeInTheDocument();
});
