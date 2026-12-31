import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { Skin, Wardrobe } from '../lib/skins';
import { useNotices } from '../stores/notices';
import { endRust, fail, mockRust, type Answers } from '../test/darkbot';
import { ACCOUNT, answers, resetStores, show } from '../test/profiles';
import { Skins } from './Skins';

const TEXTURE = 'https://textures.minecraft.net/texture/';
const skin = (name: string, more: Partial<Skin> = {}): Skin => ({ id: `${name}-id`, name, model: 'classic', addedAt: 1, ...more });
const wardrobe = (more: Partial<Wardrobe> = {}): Wardrobe => ({
  skinUrl: `${TEXTURE}aaa`,
  skinModel: 'classic',
  capes: [
    { id: 'c1', name: 'Migrator', url: `${TEXTURE}c1`, worn: true },
    { id: 'c2', name: 'Vanilla', url: `${TEXTURE}c2`, worn: false },
  ],
  ...more,
});

function open(list: Skin[], more: Answers = {}) {
  const rust = mockRust(answers([], { skins_list: () => structuredClone(list), wardrobe_get: wardrobe(), ...more }));
  return { rust, ...show(<Skins />) };
}
const card = (name: string) => screen.findByRole('button', { name: new RegExp(`^${name}`) });
const menu = async (name: string, item: string) => {
  await userEvent.click(await screen.findByRole('button', { name: `Mehr zu ${name}` }));
  await userEvent.click(screen.getByRole('menuitem', { name: item }));
};
const notices = () => useNotices.getState().list.map((n) => n.text);

beforeEach(resetStores);
afterEach(endRust);

it('zeigt, was das Konto trägt, und zieht einen anderen Skin an', async () => {
  const { rust } = open([skin('Asche', { texture: 'aaa' }), skin('Glut')], { skin_wear: wardrobe({ skinUrl: `${TEXTURE}bbb` }) });
  expect(await screen.findByRole('img', { name: 'Spielfigur: Das trägst du' })).toBeInTheDocument();
  await waitFor(async () => expect(await card('Asche')).toHaveTextContent('AscheAngezogen'));
  await userEvent.click(await card('Glut'));
  expect(screen.getByRole('img', { name: 'Spielfigur: Glut' })).toBeInTheDocument();
  // Ansehen allein ändert am Konto nichts.
  expect(rust.sent('skin_wear')).toEqual([]);
  await userEvent.click(screen.getByRole('button', { name: 'Anziehen' }));
  expect(rust.sent('skin_wear')).toEqual([{ account: ACCOUNT.id, id: 'Glut-id' }]);
  await waitFor(() => expect(notices()).toEqual([expect.stringMatching(/^Du trägst jetzt „Glut“\./)]));
  expect(screen.getByRole('img', { name: 'Spielfigur: Das trägst du' })).toBeInTheDocument();
});

it('lehnt Minecraft ab, steht der Grund da und die Auswahl bleibt', async () => {
  open([skin('Glut')], { skin_wear: fail('SKIN_REJECTED') });
  await userEvent.click(await card('Glut'));
  await userEvent.click(screen.getByRole('button', { name: 'Anziehen' }));
  await waitFor(() => expect(notices()).toHaveLength(1));
  expect(useNotices.getState().list[0]?.bad).toBe(true);
  expect(screen.getByRole('img', { name: 'Spielfigur: Glut' })).toBeInTheDocument();
});

it('Umhänge: nur die eigenen, ansehen von hinten, anziehen und ablegen', async () => {
  const { rust } = open([], { cape_wear: (a: unknown) => wardrobe({ capes: wardrobe().capes.map((c) => ({ ...c, worn: c.id === (a as { cape: string | null }).cape })) }) });
  const capes = within(await screen.findByRole('region', { name: 'Umhänge deines Kontos' }));
  expect((await capes.findAllByRole('listitem')).map((li) => li.textContent?.trim())).toEqual(['Keiner', 'MigratorAngezogen', 'Vanilla']);
  await userEvent.click(capes.getByRole('button', { name: 'Vanilla' }));
  expect(screen.getByRole('button', { name: 'Von vorn' })).toHaveAttribute('aria-pressed', 'true');
  await userEvent.click(screen.getByRole('button', { name: 'Anziehen' }));
  expect(rust.sent('cape_wear')).toEqual([{ account: 'a', cape: 'c2' }]);
  await waitFor(() => expect(notices()).toEqual(['Du trägst jetzt den Umhang „Vanilla“.']));
  await userEvent.click(capes.getByRole('button', { name: /^Keiner/ }));
  await userEvent.click(screen.getByRole('button', { name: 'Anziehen' }));
  await waitFor(() => expect(notices()[0]).toBe('Du trägst jetzt keinen Umhang.'));
  expect(rust.sent('cape_wear').at(-1)).toEqual({ account: 'a', cape: null });
});

it('umbenennen, schmale Arme, löschen und zurückholen', async () => {
  const list = [skin('Glut')];
  const { rust } = open(list, {
    skin_change: (a: unknown) => {
      const { name, model } = a as { name: string | null; model: Skin['model'] | null };
      list[0] = { ...(list[0] as Skin), ...(name ? { name } : {}), ...(model ? { model } : {}) };
      return null;
    },
    skin_delete: () => void list.pop(),
    skin_restore: (a: unknown) => void list.push((a as { skin: Skin }).skin),
  });
  await menu('Glut', 'Umbenennen');
  const name = within(screen.getByRole('dialog', { name: 'Umbenennen' })).getByRole('textbox', { name: 'Name' });
  await userEvent.clear(name);
  await userEvent.type(name, 'Feuer{Enter}');
  await card('Feuer');
  await menu('Feuer', 'Schmale Arme');
  await waitFor(async () => expect(await card('Feuer')).toHaveTextContent('FeuerSchmal'));
  await menu('Feuer', 'Löschen');
  await waitFor(() => expect(screen.queryByRole('button', { name: /^Feuer/ })).toBeNull());
  await userEvent.click(await screen.findByRole('button', { name: 'Rückgängig' }));
  await card('Feuer');
  expect(rust.sent('skin_change')).toEqual([{ id: 'Glut-id', name: 'Feuer', model: null }, { id: 'Glut-id', name: null, model: 'slim' }]);
});

it('hochladen: schmale Arme erkennt der Launcher am Bild selbst', async () => {
  vi.stubGlobal(
    'Image',
    class {
      src = '';
      onload: (() => void) | null = null;
      naturalWidth = 64;
      naturalHeight = 64;
      decode = async () => undefined;
    },
  );
  // Der vierte Punkt des Arms ist durchsichtig: schmal.
  const context = vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({ drawImage: () => undefined, getImageData: () => ({ data: new Uint8ClampedArray(2 * 12 * 4) }) } as never);
  const list: Skin[] = [];
  const { rust } = open(list, {
    'plugin:dialog|open': '/bilder/neu.PNG',
    picture_read: 'data:image/png;base64,AAAA',
    skin_add_file: (a: unknown) => {
      const added = skin('neu', { model: (a as { model: Skin['model'] }).model });
      list.push(added);
      return added;
    },
  });
  await userEvent.click(await screen.findByRole('button', { name: 'Skin hochladen' }));
  // Gleich ansehen, was dazukam.
  expect(await screen.findByRole('img', { name: 'Spielfigur: neu' })).toBeInTheDocument();
  expect(rust.sent('skin_add_file')).toEqual([{ path: '/bilder/neu.PNG', model: 'slim' }]);
  context.mockRestore();
  vi.unstubAllGlobals();
});

it('der getragene Skin kommt auf Wunsch in die Sammlung', async () => {
  const { rust } = open([skin('Glut')], { skin_add_worn: skin('DB_Tester') });
  await userEvent.click(await screen.findByRole('button', { name: 'In die Sammlung' }));
  expect(rust.sent('skin_add_worn')).toEqual([{ texture: 'aaa', name: 'DB_Tester', model: 'classic' }]);
});

it('ohne Konto: ansehen geht, anziehen erst nach dem Anmelden', async () => {
  const { rust } = open([skin('Glut')], { accounts_list: { persistent: true, desktop: true, accounts: [] } });
  await userEvent.click(await card('Glut'));
  expect(screen.queryByRole('button', { name: 'Anziehen' })).toBeNull();
  expect(screen.getByRole('button', { name: 'Mit Microsoft anmelden' })).toBeInTheDocument();
  expect(screen.getByText('Nach dem Anmelden stehen hier die Umhänge deines Kontos.')).toBeInTheDocument();
  expect(rust.sent('wardrobe_get')).toEqual([]);
});

it('ab sechs Skins gibt es eine Suche', async () => {
  const list = ['A1', 'A2', 'A3', 'B1', 'B2'].map((n) => skin(n));
  const { client } = open(list);
  await card('A1');
  expect(screen.queryByRole('textbox', { name: 'Skins suchen' })).toBeNull();
  list.push(skin('B3'));
  await act(() => client.invalidateQueries());
  await userEvent.type(await screen.findByRole('textbox', { name: 'Skins suchen' }), 'b');
  expect(screen.queryByRole('button', { name: /^A1/ })).toBeNull();
  expect(screen.getByRole('button', { name: /^B3/ })).toBeInTheDocument();
});
