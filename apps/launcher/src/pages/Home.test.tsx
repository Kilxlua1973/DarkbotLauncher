import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { NEWS } from '../lib/news';
import type { InstanceView } from '../lib/game';
import { useGame } from '../stores/game';
import { useNav } from '../stores/navigation';
import { useSettings } from '../stores/settings';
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

it('says "welcome back" only to somebody who already has an instance', async () => {
  renderHome();
  expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent(/^Willkommen$/);
  expect(await screen.findByRole('heading', { name: 'Willkommen zurück' })).toBeInTheDocument();
});

it('shows what is new in this version, in German only because the changelog is', () => {
  const { unmount } = renderHome();
  expect(screen.getByRole('heading', { name: `Neu in Version ${NEWS.version}` })).toBeInTheDocument();
  expect(screen.getAllByRole('listitem').map((li) => li.textContent)).toEqual(NEWS.points);
  unmount();
  useSettings.setState({ language: 'en' });
  renderHome();
  expect(screen.queryByRole('listitem')).toBeNull();
  useSettings.setState({ language: 'de' });
});
