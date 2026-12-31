import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { NEWS } from '../lib/news';
import type { InstanceView } from '../lib/game';
import { useAuth } from '../stores/auth';
import { useDownloads } from '../stores/downloads';
import { useGame } from '../stores/game';
import { useNav } from '../stores/navigation';
import { usePlayer } from '../stores/player';
import { useSettings } from '../stores/settings';
import { Home } from './Home';

const inst = (name: string, loader: string): InstanceView => ({ id: name, name, minecraft: '1.21', loader, favorite: false, group: null, lastPlayedAt: null, playtimeSecs: 0, running: false });
const api = vi.hoisted(() => ({ listInstances: vi.fn(), listAccounts: vi.fn(), play: vi.fn(), playNewest: vi.fn() }));
vi.mock('../lib/game', async (orig) => ({ ...(await orig<typeof import('../lib/game')>()), listInstances: api.listInstances }));
vi.mock('../lib/accounts', async (orig) => ({ ...(await orig<typeof import('../lib/accounts')>()), listAccounts: api.listAccounts }));

const { open } = useAuth.getState();
beforeEach(() => {
  vi.clearAllMocks();
  api.listInstances.mockResolvedValue({ instances: [inst('Mods', 'forge'), inst('Zuletzt', 'fabric'), inst('Davor', 'vanilla')], broken: 0 });
  api.listAccounts.mockResolvedValue({ persistent: true, desktop: true, accounts: [{ id: 'a', name: 'DB_Tester', active: true, status: 'ready' }] });
  useAuth.setState({ open });
  useGame.setState({ slots: {}, selected: null });
  usePlayer.setState({ pending: null, error: null, play: api.play, playNewest: api.playNewest });
  useDownloads.setState({ running: false, version: null, instance: null, progress: null, result: null, error: null, cancelled: false });
});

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

describe('"Play" on the start page', () => {
  const progress = { totalFiles: 10, doneFiles: 4, failedFiles: 0, totalBytes: 200, doneBytes: 84 };

  it('plays the newest version for somebody who has no instance yet', async () => {
    api.listInstances.mockResolvedValue({ instances: [], broken: 0 });
    renderHome();
    // Nobody knows yet whether there is one.
    expect(screen.getByRole('button', { name: 'Spielen' })).toBeDisabled();
    expect(await screen.findByText(/Der Launcher lädt die neueste Minecraft-Version/)).toBeInTheDocument();
    expect(screen.getByRole('combobox')).toHaveDisplayValue('Neueste Version');
    await waitFor(() => expect(screen.queryByText(/Melde dich an/)).toBeNull());
    await userEvent.click(screen.getByRole('button', { name: 'Spielen' }));
    expect(api.playNewest).toHaveBeenCalled();
    act(() => usePlayer.setState({ pending: 'new' }));
    expect(screen.getByRole('button', { name: 'Wird vorbereitet …' })).toBeDisabled();
    act(() => usePlayer.setState({ pending: null, error: { code: 'network', message: 'x' } }));
    expect(screen.getByRole('alert')).toHaveTextContent('Keine Verbindung');
  });

  it('asks for the account first', async () => {
    api.listAccounts.mockResolvedValue({ persistent: true, desktop: true, accounts: [] });
    api.listInstances.mockResolvedValue({ instances: [], broken: 0 });
    const openLogin = vi.fn();
    useAuth.setState({ open: openLogin });
    renderHome();
    await screen.findByText(/Der Launcher lädt die neueste/);
    await userEvent.click(screen.getByRole('button', { name: 'Spielen' }));
    expect(openLogin).toHaveBeenCalled();
    expect(api.playNewest).not.toHaveBeenCalled();
  });

  it('plays the chosen instance and shows how far its files are', async () => {
    renderHome();
    await userEvent.selectOptions(screen.getByRole('combobox'), await screen.findByRole('option', { name: /Davor/ }));
    await waitFor(() => expect(api.listAccounts).toHaveBeenCalled());
    await userEvent.click(screen.getByRole('button', { name: 'Spielen' }));
    expect(api.play).toHaveBeenCalledWith({ id: 'Davor', name: 'Davor', version: '1.21' });
    act(() => useDownloads.setState({ running: true, version: 'Davor', instance: 'Davor', progress }));
    expect(screen.getByRole('button', { name: 'Wird geladen …' })).toBeDisabled();
    expect(screen.getByText(/^Davor: 42 % · 4\/10 Dateien/)).toBeInTheDocument();
    // Another instance has to wait, and says so.
    await userEvent.selectOptions(screen.getByRole('combobox'), 'Zuletzt');
    expect(screen.getByRole('button', { name: 'Spielen' })).toBeDisabled();
    expect(screen.getByText('Erst warten, bis der Download fertig ist.')).toBeInTheDocument();
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '42');
  });

  it('a problem with the files stands at the instance it belongs to', async () => {
    useDownloads.setState({ version: 'Zuletzt', instance: 'Zuletzt', error: { code: 'network', message: 'x' } });
    renderHome();
    expect(await screen.findByRole('alert')).toHaveTextContent(/^Zuletzt: Keine Verbindung/);
    await userEvent.selectOptions(screen.getByRole('combobox'), 'Davor');
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('is off while the game runs', async () => {
    renderHome();
    await screen.findByRole('option', { name: /Zuletzt/ });
    act(() => useGame.getState().onStatus('Zuletzt', 'running', false));
    expect(screen.getByRole('button', { name: 'Spielen' })).toBeDisabled();
    expect(screen.getByRole('status')).toHaveTextContent('Minecraft läuft.');
  });
});

it('says why a start did not work', async () => {
  renderHome();
  await screen.findByRole('option', { name: /Zuletzt/ });
  act(() => useGame.getState().showError('Zuletzt', { code: 'KEYCHAIN_UNAVAILABLE', message: 'x' }));
  expect(screen.getByRole('alert')).toHaveTextContent(/Start hat nicht geklappt\. Deine Anmeldung kann nicht sicher gespeichert werden/);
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
