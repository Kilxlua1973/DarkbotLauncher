import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { OwnCapes } from '../lib/capes';
import type { Wardrobe } from '../lib/skins';
import { useNotices } from '../stores/notices';
import { endRust, fail, mockRust, type Answers } from '../test/darkbot';
import { ACCOUNT, answers, resetStores, show } from '../test/profiles';
import { Capes } from './Capes';

// Ohne Leinwand in jsdom: Hier geht es darum, was danach gespeichert wird. Die Maße prüft capeArt.test.ts.
vi.mock('../lib/capeArt', async (original) => ({
  ...(await original<object>()),
  openPicture: async (source: string) => {
    if (source === 'data:kaputt') throw new Error('decode');
    return { naturalWidth: 64, naturalHeight: 32 };
  },
  looksReady: () => true,
  edgeColor: () => '#123456',
  drawCape: (_: unknown, design: { ready: boolean; wings: boolean; fit: string }) => ({ url: 'data:image/png;base64,QQ==', data: design.ready ? 'fertig' : `bild-${design.fit}`, wings: !design.ready && design.wings }),
  drawTemplate: (scale: number) => `vorlage-${scale}`,
}));

const TEXTURE = 'https://textures.minecraft.net/texture/';
const wardrobe = (worn: string | null = 'mc1'): Wardrobe => ({
  skinUrl: null,
  skinModel: 'classic',
  capes: [
    { id: 'mc1', name: 'Migrator', url: `${TEXTURE}c1`, worn: worn === 'mc1' },
    { id: 'mc2', name: 'Vanilla', url: `${TEXTURE}c2`, worn: worn === 'mc2' },
  ],
});

/** Ein Rust mit einer kleinen Sammlung, die sich merkt, was man tut. */
function open(more: Answers = {}, start: Partial<OwnCapes> = {}) {
  let all: OwnCapes = {
    capes: [
      { id: 'a', name: 'Glut', addedAt: 2, wings: true },
      { id: 'b', name: 'Asche', addedAt: 1, wings: false },
    ],
    worn: null,
    favourites: [],
    ...start,
  };
  const change = (f: (now: OwnCapes) => Partial<OwnCapes>) => (all = { ...all, ...f(all) });
  const rust = mockRust(
    answers([], {
      capes_list: () => all,
      companion_versions: ['26.4', '26.4.1'],
      wardrobe_get: wardrobe(),
      cape_wear: (a: unknown) => wardrobe((a as { cape: string | null }).cape),
      own_cape_wear: (a: unknown) => change(() => ({ worn: (a as { id: string | null }).id })),
      cape_favourite: (a: unknown) => {
        const { id, on } = a as { id: string; on: boolean };
        return change((now) => ({ favourites: on ? [...now.favourites, id] : now.favourites.filter((f) => f !== id) }));
      },
      cape_rename: (a: unknown) => {
        const { id, name } = a as { id: string; name: string };
        return change((now) => ({ capes: now.capes.map((c) => (c.id === id ? { ...c, name } : c)) }));
      },
      cape_delete: (a: unknown) => change((now) => ({ capes: now.capes.filter((c) => c.id !== (a as { id: string }).id) })),
      cape_restore: (a: unknown) => change((now) => ({ capes: [(a as { cape: OwnCapes['capes'][number] }).cape, ...now.capes] })),
      cape_add: (a: unknown) => {
        const { name, wings } = a as { name: string; wings: boolean };
        return change((now) => ({ capes: [{ id: `neu-${name}`, name, addedAt: 3, wings }, ...now.capes] }));
      },
      ...more,
    }),
  );
  return { rust, ...show(<Capes />) };
}
const card = (name: string) => screen.findByRole('button', { name: new RegExp(`^${name}`) });
const names = () => within(screen.getByRole('tabpanel')).getAllByRole('listitem').map((li) => li.textContent?.trim());
const press = async (name: string) => userEvent.click(await screen.findByRole('button', { name }));
const figure = (name: string) => screen.findByRole('img', { name: `Spielfigur: ${name}` });
const notices = () => useNotices.getState().list.map((n) => n.text);

beforeEach(resetStores);
afterEach(endRust);

it('zeigt eigene und die vom Konto, mit echter Anzahl, und fängt mit dem getragenen an', async () => {
  open();
  await card('Migrator');
  expect(await figure('Migrator')).toBeInTheDocument();
  expect(names()).toEqual(['Kein Cape', 'Glut', 'Asche', 'MigratorAngelegt', 'Vanilla', 'Bild hierher ziehen']);
  expect(screen.getAllByRole('tab').map((t) => t.textContent)).toEqual(['Alle4', 'Meine Capes2', 'Favoriten', 'Minecraft2']);
  expect(screen.getByText('Dieses Cape sehen alle, auf jedem Server.')).toBeInTheDocument();
});

it('ein eigenes anlegen ändert am Minecraft-Konto nichts; abgelegt ist das vom Konto wieder da', async () => {
  const { rust } = open();
  await card('Migrator');
  await userEvent.click(await card('Glut'));
  expect(await figure('Glut')).toBeInTheDocument();
  // Ansehen allein legt es nicht an.
  expect(rust.sent('own_cape_wear')).toEqual([]);
  await press('Cape anlegen');
  await waitFor(() => expect(names()).toEqual(['Kein Cape', 'GlutAngelegt', 'Asche', 'MigratorFür andere', 'Vanilla', 'Bild hierher ziehen']));
  expect(screen.getByText('Nur du siehst dieses Cape im Spiel. Das geht in Profilen mit Fabric oder Quilt und Minecraft 26.4, 26.4.1. Andere sehen dein Cape „Migrator“.')).toBeInTheDocument();
  await press('Cape ablegen');
  await waitFor(() => expect(notices()).toEqual(['Du trägst jetzt wieder „Migrator“ aus deinem Minecraft-Konto.', 'Du trägst jetzt „Glut“.']));
  expect(rust.sent('own_cape_wear')).toEqual([{ id: 'a' }, { id: null }]);
  expect(rust.sent('cape_wear')).toEqual([]);
});

it('ein Cape vom Konto nimmt das eigene ab, „Kein Cape“ beide', async () => {
  const { rust } = open({}, { worn: 'a' });
  await userEvent.click(await card('Vanilla'));
  await press('Cape anlegen');
  await waitFor(() => expect(names()).toContain('VanillaAngelegt'));
  expect(rust.sent('cape_wear')).toEqual([{ account: ACCOUNT.id, cape: 'mc2' }]);
  expect(rust.sent('own_cape_wear')).toEqual([{ id: null }]);
  await userEvent.click(await card('Kein Cape'));
  await press('Cape ablegen');
  await waitFor(() => expect(notices()[0]).toBe('Du trägst jetzt kein Cape.'));
  expect(rust.sent('cape_wear').at(-1)).toEqual({ account: ACCOUNT.id, cape: null });
  expect(screen.getByText('Such dir ein Cape aus.')).toBeInTheDocument();
});

it('lehnt Minecraft ab, bleibt das eigene angelegt', async () => {
  const { rust } = open({ cape_wear: fail('SKIN_REJECTED') }, { worn: 'a' });
  await userEvent.click(await card('Vanilla'));
  await press('Cape anlegen');
  await waitFor(() => expect(useNotices.getState().list[0]?.bad).toBe(true));
  expect(rust.sent('own_cape_wear')).toEqual([]);
  expect(names()).toContain('GlutAngelegt');
});

it('Favoriten, Suche, Reihenfolge und Flügel', async () => {
  open();
  await card('Migrator');
  await press('Favorit: Asche');
  await press('Favorit: Vanilla');
  await waitFor(() => expect(screen.getByRole('tab', { name: /^Favoriten/ })).toHaveTextContent('Favoriten2'));
  await userEvent.click(screen.getByRole('tab', { name: /^Favoriten/ }));
  expect(names()).toEqual(['Asche', 'Vanilla']);
  await press('Favorit: Asche');
  await waitFor(() => expect(names()).toEqual(['Vanilla']));
  await userEvent.click(screen.getByRole('tab', { name: /^Alle/ }));
  await userEvent.selectOptions(screen.getByLabelText('Sortieren'), 'Name');
  expect(names()).toEqual(['Kein Cape', 'Asche', 'Glut', 'MigratorAngelegt', 'Vanilla', 'Bild hierher ziehen']);
  await userEvent.type(screen.getByRole('textbox', { name: 'Capes suchen' }), 'gl');
  expect(names()).toEqual(['Glut']);
  // „Asche“ hat keine Flügel, „Glut“ schon.
  await userEvent.click(await card('Glut'));
  await press('Als Flügel');
  expect(screen.getByRole('button', { name: 'Als Cape' })).toHaveAttribute('aria-pressed', 'true');
});

it('umbenennen, löschen und zurückholen', async () => {
  const { rust } = open({}, { worn: 'a', favourites: ['a'] });
  await press('Mehr zu Glut');
  await userEvent.click(screen.getByRole('menuitem', { name: 'Umbenennen' }));
  const field = within(screen.getByRole('dialog', { name: 'Umbenennen' })).getByRole('textbox', { name: 'Name' });
  await userEvent.clear(field);
  await userEvent.type(field, 'Feuer{Enter}');
  await card('Feuer');
  await press('Mehr zu Feuer');
  await userEvent.click(screen.getByRole('menuitem', { name: 'Löschen' }));
  await waitFor(() => expect(screen.queryByRole('button', { name: /^Feuer/ })).toBeNull());
  await press('Rückgängig');
  await card('Feuer');
  expect(rust.sent('cape_restore')).toEqual([{ cape: { id: 'a', name: 'Feuer', addedAt: 2, wings: true }, worn: true, favourite: true }]);
});

it('hochladen: ein Bild nach dem anderen, anprobieren, speichern und anlegen', async () => {
  const { rust } = open({
    'plugin:dialog|open': ['/bilder/Mein Cape.png', '/bilder/notiz.png', '/bilder/Foto.jpg'],
    picture_read: (a: unknown) => ((a as { path: string }).path.includes('notiz') ? 'data:kaputt' : 'data:image/png;base64,AAAA'),
  });
  await card('Migrator');
  await press('Hochladen');
  const dialog = async (name: string) => {
    const box = within(await screen.findByRole('dialog', { name: 'Neues Cape' }));
    await waitFor(() => expect(box.getByRole('textbox', { name: 'Name' })).toHaveValue(name));
    return box;
  };
  // Ein fertiges Cape bringt seine Flügel selbst mit oder hat keine.
  const first = await dialog('Mein Cape');
  expect(first.getByText('Flügel für Elytren sind in der Datei keine. Dann bleiben deine normalen.')).toBeInTheDocument();
  await userEvent.click(first.getByRole('button', { name: 'Speichern und anlegen' }));
  const second = await dialog('Foto');
  await userEvent.click(second.getByRole('radio', { name: 'Ein Motiv' }));
  await userEvent.click(second.getByRole('radio', { name: 'Ganzes Bild' }));
  await userEvent.click(second.getByRole('button', { name: 'Nur speichern' }));
  await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  expect(rust.sent('cape_add')).toEqual([
    { name: 'Mein Cape', data: 'fertig', wings: false },
    { name: 'Foto', data: 'bild-whole', wings: true },
  ]);
  expect(rust.sent('own_cape_wear')).toEqual([{ id: 'neu-Mein Cape' }]);
  // Was kein Bild ist, hält die übrigen nicht auf.
  expect(notices()).toContain('Dieses Bild geht nicht. Nimm PNG, JPG, WebP oder GIF mit höchstens 20 MB.');
  expect(await figure('Foto')).toBeInTheDocument();
});

it('die Vorlage gibt es klein und groß', async () => {
  const { rust } = open({ 'plugin:dialog|save': '/ablage/vorlage.png', cape_template_save: null });
  await press('Vorlage');
  await userEvent.click(screen.getByRole('menuitem', { name: 'Groß (1024 × 512), beschriftet' }));
  await waitFor(() => expect(rust.sent('cape_template_save')).toEqual([{ path: '/ablage/vorlage.png', data: 'vorlage-16' }]));
});

it('ohne Konto gehen die eigenen, und der Launcher fragt Minecraft nicht', async () => {
  const { rust } = open({ accounts_list: { persistent: true, desktop: true, accounts: [] } });
  await userEvent.click(await card('Glut'));
  await press('Cape anlegen');
  await waitFor(() => expect(rust.sent('own_cape_wear')).toEqual([{ id: 'a' }]));
  await userEvent.click(screen.getByRole('tab', { name: 'Minecraft' }));
  expect(screen.getByText('Nach dem Anmelden stehen hier auch die Capes deines Minecraft-Kontos.')).toBeInTheDocument();
  expect(rust.sent('wardrobe_get')).toEqual([]);
});

it('ohne Netz steht der Grund da, und die eigenen gehen weiter', async () => {
  const { client } = open({ wardrobe_get: fail('NETWORK') });
  await card('Glut');
  expect(await screen.findByRole('alert')).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Erneut versuchen' })).toBeInTheDocument();
  act(() => void client.setQueryData(['capes'], (now: OwnCapes) => ({ ...now, worn: 'b' })));
  await waitFor(() => expect(names()).toContain('AscheAngelegt'));
});
