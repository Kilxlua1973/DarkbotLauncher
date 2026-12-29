import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import type { InstanceView } from '../lib/game';
import { Home } from './Home';

const inst = (name: string, loader: string): InstanceView => ({ id: name, name, minecraft: '1.21', loader, favorite: false, group: null, lastPlayedAt: null, playtimeSecs: 0, running: false });
vi.mock('../lib/game', async (orig) => ({
  ...(await orig<typeof import('../lib/game')>()),
  listInstances: async () => ({ instances: [inst('Mods', 'forge'), inst('Zuletzt', 'vanilla'), inst('Davor', 'vanilla')], broken: 0 }),
}));

it('"Play" begins with the last played instance that can start', async () => {
  render(
    <QueryClientProvider client={new QueryClient()}>
      <Home />
    </QueryClientProvider>,
  );
  await screen.findByRole('option', { name: /Zuletzt/ });
  expect(screen.getAllByRole('option').map((o) => o.textContent)).toEqual(['Zuletzt · 1.21', 'Davor · 1.21', 'Mods · 1.21']);
  expect(screen.getByRole('combobox')).toHaveValue('Zuletzt');
});
