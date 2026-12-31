import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it } from 'vitest';
import { useNav } from '../stores/navigation';
import { endRust, mockRust } from '../test/darkbot';
import { answers, resetStores, show } from '../test/profiles';
import { Gallery } from './Gallery';

beforeEach(resetStores);
afterEach(endRust);
const shot = (n: number, profile = 'Insel') => ({ id: `${profile}-id`, profile, file: `${n}.png`, taken: 1000 - n, bytes: 1 });

it('zeigt die Bilder aller Profile und führt zum Profil', async () => {
  mockRust(answers([], { shots_all: [shot(1), shot(2, 'Wüste')] }));
  show(<Gallery />);
  const second = await screen.findByRole('button', { name: '2.png groß ansehen' });
  expect(second).toHaveTextContent('· Wüste');
  await userEvent.click(second);
  const dialog = within(screen.getByRole('dialog', { name: /· Wüste$/ }));
  expect(dialog.getByRole('img', { name: '2.png' })).toHaveAttribute('src', expect.stringMatching(/\/foto\/W%C3%BCste-id\/2\.png$|\/foto\/Wüste-id\/2\.png$/));
  await userEvent.click(dialog.getByRole('button', { name: 'Zum Profil' }));
  expect(useNav.getState()).toMatchObject({ page: 'profile', profile: 'Wüste-id', tab: 'shots' });
});

it('viele Bilder kommen in Stücken', async () => {
  mockRust(answers([], { shots_all: Array.from({ length: 70 }, (_, n) => shot(n)) }));
  show(<Gallery />);
  await waitFor(() => expect(screen.getAllByRole('button', { name: /groß ansehen$/ })).toHaveLength(60));
  await userEvent.click(screen.getByRole('button', { name: 'Mehr zeigen' }));
  expect(screen.getAllByRole('button', { name: /groß ansehen$/ })).toHaveLength(70);
});

it('sagt, wie man Bilder macht, wenn es noch keine gibt', async () => {
  mockRust(answers([], { shots_all: [] }));
  await act(async () => void show(<Gallery />));
  expect(await screen.findByText('Noch keine Bilder. Im Spiel macht die Taste F2 eins.')).toBeInTheDocument();
});
