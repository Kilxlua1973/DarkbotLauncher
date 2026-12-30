import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import type { InstanceView } from '../lib/game';
import { useGame } from '../stores/game';
import { useNav } from '../stores/navigation';
import { Home } from './Home';

const inst = (name: string, loader: string): InstanceView => ({ id: name, name, minecraft: '1.21', loader, favorite: false, group: null, lastPlayedAt: null, playtimeSecs: 0, running: false });
vi.mock('../lib/game', async (orig) => ({
  ...(await orig<typeof import('../lib/game')>()),
  listInstances: async () => ({ instances: [inst('Mods', 'forge'), inst('Zuletzt', 'fabric'), inst('Davor', 'vanilla')], broken: 0 }),
}));

const renderHome = () =>
  render(
    <QueryClientProvider client={new QueryClient()}>
      <Home />
    </QueryClientProvider>,
  );

it('"Show log" opens the log of the game that was started from the tray', async () => {
  useGame.setState({ slots: {}, selected: 'Davor' });
  renderHome();
  await screen.findByRole('option', { name: /Zuletzt/ });
  act(() => useGame.getState().onStatus('Zuletzt', 'running', false));
  await userEvent.click(screen.getByRole('button', { name: 'Log anzeigen' }));
  expect(useGame.getState().selected).toBe('Zuletzt');
  expect(useNav.getState().page).toBe('instances');
});

it('"Play" begins with the last played instance that can start', async () => {
  renderHome();
  await screen.findByRole('option', { name: /Zuletzt/ });
  expect(screen.getAllByRole('option').map((o) => o.textContent)).toEqual(['Zuletzt · 1.21', 'Davor · 1.21', 'Mods · 1.21']);
  expect(screen.getByRole('combobox')).toHaveValue('Zuletzt');
});
