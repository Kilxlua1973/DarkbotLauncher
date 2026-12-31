import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import type { InstanceView } from '../lib/game';
import type { ProjectKind, SearchHit } from '../lib/content';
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
  expect(screen.getByRole('combobox', { name: 'Einbauen in' })).toHaveValue('Fabrik-id');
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

it('baut ins gewählte Profil ein, auch eine bestimmte Fassung', async () => {
  const versions = [{ id: 'v9', number: '9.0', name: '', kind: 'release', loaders: ['fabric'], minecraft: ['26.4.1'], published: '2026-12-02T10:00:00Z', size: 3000 }];
  const { rust } = open(undefined, { content_install: { added: ['Lampe'], missing: [], conflicts: [] }, mods_versions: versions });
  await userEvent.click(within(await card('Lampe')).getByRole('button', { name: 'Lampe hinzufügen' }));
  const into = { id: 'Fabrik-id', kind: 'mod', world: null, optional: false };
  expect(rust.sent('content_install')).toEqual([{ ...into, wanted: [{ project: 'p-Lampe' }] }]);
  await userEvent.click(within(await card('Licht')).getByRole('button', { name: 'Fassung von Licht wählen' }));
  await userEvent.click(await screen.findByRole('button', { name: 'Nehmen' }));
  await waitFor(() => expect(rust.sent('content_install').at(-1)).toEqual({ ...into, wanted: [{ project: 'p-Licht', version: 'v9' }] }));
});

it('was schon da ist, wird nicht noch einmal geladen', async () => {
  const item = { file: 'l.jar', enabled: true, isFolder: false, bytes: 1, changed: 1, wrongLoader: false, wrongVersion: false, id: 'l', name: 'L', version: '1', description: null, authors: [], loaders: [], icon: null, needs: [], provides: [], origin: { projectId: 'p-Lampe', versionId: 'v', number: '1', kind: 'release', published: '', minecraft: [], needs: [], title: 'Lampe', slug: 'lampe', iconUrl: null } };
  open(undefined, { content_list: { items: [item], missing: [], unknown: 0, shaderModMissing: false } });
  const lamp = within(await card('Lampe'));
  expect(await lamp.findByText('Schon da')).toBeInTheDocument();
  expect(lamp.queryByRole('button', { name: 'Lampe hinzufügen' })).toBeNull();
});

it('sagt, warum es nicht geht: kein Loader, kein Profil, das Spiel läuft', async () => {
  const { unmount } = open([PLAIN]);
  expect(await screen.findByText(/brauchst du zuerst ein Profil mit Mod-Loader/)).toBeInTheDocument();
  expect(within(await card('Lampe')).getByRole('button', { name: 'Lampe hinzufügen' })).toBeDisabled();
  await pick('Einbauen in', 'Schlicht-id').catch(() => undefined);
  unmount();
  resetStores();
  open();
  await waitFor(async () => expect(within(await card('Lampe')).getByRole('button', { name: 'Lampe hinzufügen' })).toBeEnabled());
  act(() => useGame.getState().onStatus('Fabrik-id', 'running', false));
  expect(within(await card('Lampe')).getByRole('button', { name: 'Lampe hinzufügen' })).toBeDisabled();
  await pick('Einbauen in', 'Schlicht-id');
  expect(await screen.findByText(/Ohne Mod-Loader lädt Minecraft keine Mods/)).toBeInTheDocument();
});

it('ein Modpack wird ein eigenes Profil', async () => {
  const { rust } = open(undefined, { pack_install: profile('Lampenpaket') }, 'modpack');
  await card('Lampe');
  expect(screen.queryByRole('combobox', { name: 'Einbauen in' })).toBeNull();
  await userEvent.click(within(await card('Lampe')).getByRole('button', { name: 'Lampe hinzufügen' }));
  await waitFor(() => expect(rust.sent('pack_install')).toEqual([{ project: 'p-Lampe', version: null }]));
});

it('Datenpakete kommen in die gewählte Welt', async () => {
  const world = (folder: string) => ({ folder, name: folder, lastPlayed: 0, mode: 'survival', version: null, bytes: 1, icon: false });
  const { rust } = open([PLAIN], { worlds_list: [world('Insel'), world('Wüste')], content_install: { added: ['Lampe'], missing: [], conflicts: [] } }, 'datapack');
  await card('Lampe');
  await userEvent.selectOptions(await screen.findByRole('combobox', { name: 'Welt' }), await screen.findByRole('option', { name: 'Wüste' }));
  await userEvent.click(within(await card('Lampe')).getByRole('button', { name: 'Lampe hinzufügen' }));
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
