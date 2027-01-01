import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { wishOf } from '../components/content/InstallDialog';
import type { InstanceView } from '../lib/game';
import type { InstallTarget, ProjectKind, SearchHit } from '../lib/content';
import { useGame } from '../stores/game';
import { useModsPage } from '../stores/modsPage';
import { useNav } from '../stores/navigation';
import { endRust, fail, mockRust, type Answers } from '../test/darkbot';
import { answers, profile, resetStores, show } from '../test/profiles';
import { Mods, targetOf } from './Mods';

const hit = (title: string, more: Partial<SearchHit> = {}): SearchHit => ({
  projectId: `p-${title}`,
  slug: title.toLowerCase(),
  title,
  author: 'jemand',
  description: 'Kurz gesagt.',
  categories: ['fabric', 'optimization', 'babric', '32x'],
  iconUrl: null,
  downloads: 1_234_567,
  follows: 10,
  updated: '2026-12-01T00:00:00Z',
  ...more,
});
const FABRIC = profile('Fabrik', { loader: 'fabric', loaderVersion: '0.20.1', lastPlayedAt: 5 });
const PLAIN = profile('Schlicht', { minecraft: '1.21.10', lastPlayedAt: 9 });

function open(list: InstanceView[] = [PLAIN, FABRIC], more: Answers = {}, kind: ProjectKind = 'mod') {
  const rust = mockRust(
    answers(list, {
      mods_search: { hits: [hit('Lampe'), hit('Licht')], total: 82_076 },
      content_list: { items: [], missing: [], unknown: 0, shaderModMissing: false },
      worlds_list: [],
      ...more,
    }),
  );
  useNav.setState({ page: 'mods', profile: null });
  useModsPage.setState({ ...useModsPage.getInitialState(), kind });
  return { rust, ...show(<Mods />) };
}
const last = (rust: ReturnType<typeof mockRust>) => (rust.sent('mods_search').at(-1) as { query: Record<string, unknown> }).query;
const card = (name: string) => screen.findByRole('article', { name });
const pick = (name: string, option: string) => userEvent.selectOptions(screen.getByRole('combobox', { name }), option);

beforeEach(resetStores);
afterEach(endRust);

describe('wohin', () => {
  const forge = profile('Schmiede', { loader: 'forge', lastPlayedAt: 1 });
  it('ohne Wahl ins zuletzt gespielte, bei Mods in eines mit Loader', () => {
    expect(targetOf([PLAIN, FABRIC, forge], null, 'mod')).toBe(FABRIC);
    expect(targetOf([PLAIN, FABRIC], null, 'shader')).toBe(PLAIN);
    expect(targetOf([PLAIN, FABRIC, forge], forge.id, 'mod')).toBe(forge);
    expect(targetOf([PLAIN], null, 'mod')).toBeNull();
    expect(targetOf([PLAIN, FABRIC], FABRIC.id, 'modpack')).toBeNull();
  });
});

it('zeigt, was zum Profil passt, mit Zahlen in der gewählten Sprache', async () => {
  const { rust } = open();
  const lamp = await card('Lampe');
  expect(screen.getByText('82.076 Treffer')).toBeInTheDocument();
  expect(screen.getByRole('combobox', { name: 'Profil' })).toHaveValue('Fabrik-id');
  expect(last(rust)).toMatchObject({ kind: 'mod', loaders: ['fabric'], versions: ['26.4.1'], sort: 'relevance', offset: 0, limit: 20 });
  expect(lamp).toHaveTextContent('von jemand');
  expect(lamp).toHaveTextContent('1,2 Mio.');
  // Loader mit ihrem Namen; solche, die der Launcher nicht hat, stehen nicht da.
  for (const name of ['Fabric', 'Leistung', '32x']) expect(within(lamp).getByText(name)).toBeInTheDocument();
  expect(within(lamp).queryByText('babric')).toBeNull();
});

it('Suche und Filter gehen an Modrinth', async () => {
  const { rust } = open();
  await card('Lampe');
  await userEvent.type(screen.getByRole('textbox', { name: 'Mods suchen' }), 'karte');
  await waitFor(() => expect(last(rust)).toMatchObject({ text: 'karte' }));
  // Nicht bei jedem Buchstaben.
  expect(rust.sent('mods_search')).toHaveLength(2);
  await pick('Sortieren', 'Meiste Downloads');
  await pick('Kategorie', 'Leistung');
  await pick('Läuft auf', 'dem Server');
  await waitFor(() => expect(last(rust)).toMatchObject({ sort: 'downloads', categories: ['optimization'], side: 'server' }));
  await userEvent.click(screen.getByRole('checkbox', { name: 'Nur, was passt (26.4.1, Fabric 0.20.1)' }));
  await waitFor(() => expect(last(rust)).toMatchObject({ loaders: [], versions: [] }));
  await pick('Version', '1.21.10');
  await pick('Loader', 'NeoForge');
  await waitFor(() => expect(last(rust)).toMatchObject({ loaders: ['neoforge'], versions: ['1.21.10'] }));
  // Ein anderer Bereich beginnt ohne Kategorie, die es dort nicht gibt.
  await userEvent.click(screen.getByRole('tab', { name: 'Shader' }));
  await waitFor(() => expect(last(rust)).toMatchObject({ kind: 'shader', categories: [], side: null, loaders: [] }));
});

it('„Mehr zeigen“ holt die nächste Seite, nichts steht doppelt da', async () => {
  const { rust } = open([FABRIC], {
    mods_search: (a: unknown) => ((a as { query: { offset: number } }).query.offset === 0 ? { hits: [hit('A'), hit('B')], total: 4 } : { hits: [hit('B'), hit('C')], total: 4 }),
  });
  await card('A');
  await userEvent.click(screen.getByRole('button', { name: 'Mehr zeigen' }));
  await card('C');
  expect(screen.getAllByRole('article').map((a) => a.getAttribute('aria-label'))).toEqual(['A', 'B', 'C']);
  expect(last(rust)).toMatchObject({ offset: 2 });
  expect(screen.queryByRole('button', { name: 'Mehr zeigen' })).toBeNull();
});

const DONE = { added: ['Lampe'], missing: [], conflicts: [] };
const target = (p: InstanceView, more: Partial<InstallTarget> = {}): InstallTarget => ({ id: p.id, there: false, fits: true, ...more });
const installs = async (name: string) => {
  await userEvent.click(within(await card(name)).getByRole('button', { name: `${name} installieren` }));
  return within(await screen.findByRole('dialog', { name: `Installieren: ${name}` }));
};

it('fragt beim Installieren, in welches Profil, und macht einen Haken daran', async () => {
  const old = profile('Alt', { minecraft: '1.12.2', loader: 'forge', lastPlayedAt: 1 });
  const other = profile('Zweites', { minecraft: '26.3', loader: 'quilt', lastPlayedAt: 3 });
  const there = new Set<string>([other.id]);
  const { rust } = open([old, PLAIN, FABRIC, other], {
    content_targets: () => [target(old, { fits: false }), target(PLAIN, { fits: false }), target(FABRIC, { there: there.has(FABRIC.id) }), target(other, { there: there.has(other.id) })],
    content_install: (a: unknown) => {
      there.add((a as { id: string }).id);
      return DONE;
    },
  });
  const box = await installs('Lampe');
  expect(rust.sent('content_targets')).toEqual([{ project: 'p-Lampe', kind: 'mod' }]);
  // Zuerst das oben gewählte, dann die zuletzt gespielten.
  const names = () => box.getAllByRole('listitem').map((li) => li.getAttribute('aria-label'));
  expect(names()).toEqual(['Fabrik', 'Schlicht', 'Zweites', 'Alt']);
  const row = (name: string) => within(box.getByRole('listitem', { name }));
  expect(await row('Zweites').findByRole('img', { name: 'Schon da' })).toBeInTheDocument();
  expect(box.getByRole('listitem', { name: 'Schlicht' })).toHaveTextContent('SchlichtMinecraft 1.21.10Zuletzt gespieltOhne Mod-Loader gehen keine Mods');
  expect(box.getByRole('listitem', { name: 'Alt' })).toHaveTextContent('Minecraft 1.12.2 · ForgeDafür gibt es keine Fassung');
  expect(box.getAllByRole('button', { name: /installieren$/ })).toHaveLength(1);
  await userEvent.click(row('Fabrik').getByRole('button', { name: 'In „Fabrik“ installieren' }));
  expect(rust.sent('content_install')).toEqual([{ id: 'Fabrik-id', kind: 'mod', world: null, wanted: [{ project: 'p-Lampe' }], optional: false }]);
  // Das Fenster bleibt offen: Dasselbe kann gleich noch in ein anderes.
  expect(await row('Fabrik').findByRole('img', { name: 'Schon da' })).toBeInTheDocument();
  await userEvent.type(box.getByRole('textbox', { name: 'Profil suchen' }), 'zwei');
  expect(names()).toEqual(['Zweites']);
  await userEvent.click(box.getByRole('button', { name: 'Schließen' }));
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('läuft das Spiel, gehen dort keine Mods hinein, Pakete schon', async () => {
  const more = { content_targets: [target(FABRIC)] };
  const { unmount } = open([FABRIC], more);
  act(() => useGame.getState().onStatus('Fabrik-id', 'running', false));
  const box = await installs('Lampe');
  expect(await box.findByText('Hier läuft gerade das Spiel')).toBeInTheDocument();
  expect(box.getByRole('button', { name: 'In „Fabrik“ installieren' })).toBeDisabled();
  unmount();
  open([FABRIC], more, 'resourcepack');
  const packs = await installs('Lampe');
  expect(await packs.findByRole('button', { name: 'In „Fabrik“ installieren' })).toBeEnabled();
});

it('ohne Antwort von Modrinth steht der Grund im Fenster, und man kann es noch einmal versuchen', async () => {
  let down = true;
  open([FABRIC], { content_targets: () => (down ? fail('MODRINTH_DOWN')() : [target(FABRIC)]) });
  const box = await installs('Lampe');
  expect(await box.findByRole('alert')).toHaveTextContent(/Modrinth/);
  expect(box.queryByRole('button', { name: 'In „Fabrik“ installieren' })).toBeNull();
  down = false;
  await userEvent.click(box.getByRole('button', { name: 'Erneut versuchen' }));
  expect(await box.findByRole('button', { name: 'In „Fabrik“ installieren' })).toBeEnabled();
});

it('ein neues Profil aus dem Fenster passt schon zum Mod und bekommt ihn gleich', async () => {
  const list: InstanceView[] = [];
  const version = { id: 'v', number: '1', name: '', kind: 'release', published: '', size: 1 };
  const { rust } = open(list, {
    content_targets: () => list.map((p) => target(p)),
    content_install: DONE,
    mods_versions: [
      { ...version, kind: 'beta', loaders: ['neoforge'], minecraft: ['26.4.1'] },
      { ...version, loaders: ['quilt', 'fabric'], minecraft: ['1.21.9', '1.21.10', '25w45a'] },
    ],
    loader_versions: [{ version: '0.20.1', stable: true }],
    instance_create: () => {
      const made = profile('Laterne', { loader: 'fabric', minecraft: '1.21.10' });
      list.push(made);
      return made;
    },
  });
  const box = await installs('Lampe');
  expect(box.getByText('Es gibt noch kein Profil. Leg eines an, dann kommt es gleich dort hinein.')).toBeInTheDocument();
  await userEvent.click(box.getByRole('button', { name: 'Neues Profil' }));
  const form = within(await screen.findByRole('dialog', { name: 'Neues Profil' }));
  expect(form.getByRole('radio', { name: 'Fabric' })).toBeChecked();
  await waitFor(() => expect(form.getByRole('combobox', { name: 'Minecraft-Version' })).toHaveValue('1.21.10'));
  expect(form.getByText('„Lampe“ kommt gleich mit hinein. Alles andere lädt „Spielen“.')).toBeInTheDocument();
  await waitFor(() => expect(form.getByRole('button', { name: 'Profil anlegen' })).toBeEnabled());
  await userEvent.click(form.getByRole('button', { name: 'Profil anlegen' }));
  await waitFor(() => expect(rust.sent('content_install')).toMatchObject([{ id: 'Laterne-id', wanted: [{ project: 'p-Lampe' }] }]));
  // Man bleibt hier und kann weiter aussuchen.
  expect(useNav.getState().page).toBe('mods');
  expect(await box.findByRole('listitem', { name: 'Laterne' })).toBeInTheDocument();
});

it('schlägt Fabric vor, wenn es den Mod für dieselbe Version auch dafür gibt', () => {
  const v = (loaders: string[], minecraft: string[], kind = 'release') => ({ id: '', number: '', name: '', kind, loaders, minecraft, published: '', size: 1 });
  expect(wishOf('mod', [v(['neoforge'], ['26.4', '26.4.1']), v(['fabric', 'quilt'], ['26.4.1']), v(['fabric'], ['1.20.1'])])).toEqual({ loader: 'fabric', minecraft: '26.4.1' });
  expect(wishOf('mod', [v(['fabric'], ['26.4.1'], 'beta'), v(['neoforge'], ['26.3']), v(['fabric'], ['1.20.1'])])).toEqual({ loader: 'neo-forge', minecraft: '26.3' });
  expect(wishOf('resourcepack', [v(['minecraft'], ['26.4.1'])])).toEqual({ minecraft: '26.4.1' });
  expect(wishOf('shader', [v(['iris'], ['26.4.1', '26w50a'])])).toEqual({ loader: 'fabric', minecraft: '26.4.1' });
  expect(wishOf('mod', [])).toEqual({});
});

it('eine bestimmte Fassung kommt ins gewählte Profil', async () => {
  const versions = [{ id: 'v9', number: '9.0', name: '', kind: 'release', loaders: ['fabric'], minecraft: ['26.4.1'], published: '2026-12-02T10:00:00Z', size: 3000 }];
  const { rust } = open(undefined, { content_install: DONE, mods_versions: versions });
  await userEvent.click(within(await card('Licht')).getByRole('button', { name: 'Fassung von Licht wählen' }));
  expect(await screen.findByText('Kommt in das Profil „Fabrik“.')).toBeInTheDocument();
  await userEvent.click(await screen.findByRole('button', { name: 'Nehmen' }));
  await waitFor(() => expect(rust.sent('content_install')).toEqual([{ id: 'Fabrik-id', kind: 'mod', world: null, optional: false, wanted: [{ project: 'p-Licht', version: 'v9' }] }]));
});

it('sagt, was im gewählten Profil schon da ist', async () => {
  const item = { file: 'l.jar', enabled: true, isFolder: false, bytes: 1, changed: 1, wrongLoader: false, wrongVersion: false, id: 'l', name: 'L', version: '1', description: null, authors: [], loaders: [], icon: null, needs: [], provides: [], origin: { projectId: 'p-Lampe', versionId: 'v', number: '1', kind: 'release', published: '', minecraft: [], needs: [], title: 'Lampe', slug: 'lampe', iconUrl: null } };
  open(undefined, { content_list: { items: [item], missing: [], unknown: 0, shaderModMissing: false } });
  expect(await within(await card('Lampe')).findByText('Schon da')).toBeInTheDocument();
  // In ein anderes Profil kann es trotzdem.
  expect(within(await card('Lampe')).getByRole('button', { name: 'Lampe installieren' })).toBeEnabled();
  await pick('Profil', 'Schlicht-id');
  expect(await screen.findByText(/Ohne Mod-Loader lädt Minecraft keine Mods/)).toBeInTheDocument();
});

it('ein Modpack wird ein eigenes Profil', async () => {
  const { rust } = open(undefined, { pack_install: profile('Lampenpaket') }, 'modpack');
  await card('Lampe');
  expect(screen.queryByRole('combobox', { name: 'Profil' })).toBeNull();
  await userEvent.click(within(await card('Lampe')).getByRole('button', { name: 'Lampe installieren' }));
  await waitFor(() => expect(rust.sent('pack_install')).toEqual([{ project: 'p-Lampe', version: null }]));
});

it('Datenpakete kommen in die gewählte Welt', async () => {
  const world = (folder: string) => ({ folder, name: folder, lastPlayed: 0, mode: 'survival', version: null, bytes: 1, icon: false });
  const { rust } = open([PLAIN], { worlds_list: [world('Insel'), world('Wüste')], content_install: { added: ['Lampe'], missing: [], conflicts: [] } }, 'datapack');
  await card('Lampe');
  await userEvent.selectOptions(await screen.findByRole('combobox', { name: 'Welt' }), await screen.findByRole('option', { name: 'Wüste' }));
  await userEvent.click(within(await card('Lampe')).getByRole('button', { name: 'Lampe installieren' }));
  expect(rust.sent('content_install')).toEqual([{ id: 'Schlicht-id', kind: 'data-pack', world: 'Wüste', wanted: [{ project: 'p-Lampe' }], optional: false }]);
});

it('ohne Internet: der Grund und „Erneut versuchen“', async () => {
  const more: Answers = { mods_search: fail('MODRINTH_DOWN') };
  const { rust } = open([FABRIC], more);
  const alert = await screen.findByRole('alert');
  expect(alert).toHaveTextContent(/Modrinth/);
  const before = rust.sent('mods_search').length;
  await userEvent.click(within(alert).getByRole('button', { name: 'Erneut versuchen' }));
  await waitFor(() => expect(rust.sent('mods_search').length).toBeGreaterThan(before));
});
