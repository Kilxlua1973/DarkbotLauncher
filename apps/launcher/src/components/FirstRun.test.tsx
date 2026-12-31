import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useAuth } from '../stores/auth';
import { useNav } from '../stores/navigation';
import { useSettings } from '../stores/settings';
import { FirstRun, showTutorialAgain, TUTORIAL_KEY } from './FirstRun';
import { StorageSettings } from './settings/StorageSettings';

vi.mock('../lib/tauri', async (orig) => ({ ...(await orig<typeof import('../lib/tauri')>()), isTauri: () => true }));
vi.mock('../lib/accounts', async (orig) => ({
  ...(await orig<typeof import('../lib/accounts')>()),
  listAccounts: vi.fn().mockResolvedValue({ persistent: true, desktop: true, accounts: [] }),
}));
vi.mock('../lib/game', async (orig) => ({
  ...(await orig<typeof import('../lib/game')>()),
  listInstances: vi.fn().mockResolvedValue({ instances: [], broken: 0 }),
}));
const storage = vi.hoisted(() => ({ storageUsage: vi.fn(), clearCache: vi.fn(), emptyTrash: vi.fn() }));
vi.mock('../lib/storage', async (orig) => ({ ...(await orig<typeof import('../lib/storage')>()), ...storage }));

const wrap = (ui: React.ReactNode) =>
  render(<QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>{ui}</QueryClientProvider>);

beforeEach(() => {
  vi.clearAllMocks();
  localStorage.clear();
  useSettings.setState({ language: 'de' });
  useNav.setState({ page: 'home' });
  storage.storageUsage.mockResolvedValue({
    items: [
      { key: 'assets', bytes: 600 * 1024 * 1024 },
      { key: 'trash', bytes: 2 * 1024 * 1024 * 1024 },
    ],
    total: 2.6 * 1024 * 1024 * 1024 + 600 * 1024 * 1024,
  });
  storage.clearCache.mockResolvedValue(undefined);
  storage.emptyTrash.mockResolvedValue(undefined);
});

describe('FirstRun', () => {
  it('walks through sign in, instance, play and is not shown again', async () => {
    const open = vi.fn();
    useAuth.setState({ open });
    const first = wrap(<FirstRun />);
    expect(screen.getByRole('dialog')).toHaveTextContent('Willkommen beim Darkbot Launcher');
    await userEvent.click(screen.getByRole('button', { name: 'Weiter' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Mit Microsoft anmelden' }));
    expect(open).toHaveBeenCalled();
    await userEvent.click(screen.getByRole('button', { name: 'Weiter' }));
    await userEvent.click(screen.getByRole('button', { name: 'Zu den Instanzen' }));
    expect(useNav.getState().page).toBe('instances');
    // There already: a button that does nothing would only confuse.
    expect(screen.queryByRole('button', { name: 'Zu den Instanzen' })).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Weiter' }));
    await userEvent.click(screen.getByRole('button', { name: 'Los geht’s' }));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(localStorage.getItem(TUTORIAL_KEY)).toBe('1');
    first.unmount();
    wrap(<FirstRun />);
    expect(screen.queryByRole('dialog')).toBeNull();
    act(() => showTutorialAgain());
    expect(screen.getByRole('dialog')).toBeInTheDocument();
  });

  it('steps aside while the login dialog is open', () => {
    useAuth.setState({ dialogOpen: true });
    wrap(<FirstRun />);
    expect(screen.queryByRole('dialog')).toBeNull();
    act(() => useAuth.setState({ dialogOpen: false }));
    expect(screen.getByRole('dialog')).toBeInTheDocument();
  });

  it('can be skipped right away', async () => {
    wrap(<FirstRun />);
    await userEvent.click(screen.getByRole('button', { name: 'Überspringen' }));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(localStorage.getItem(TUTORIAL_KEY)).toBe('1');
  });
});

describe('StorageSettings', () => {
  it('shows sizes, clears the cache and empties the trash only after asking', async () => {
    wrap(<StorageSettings />);
    expect(await screen.findByText('600 MB')).toBeInTheDocument();
    expect(screen.getByText('2 GB')).toBeInTheDocument();
    expect(screen.getByText('3,2 GB')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Cache leeren' }));
    expect(storage.clearCache).toHaveBeenCalled();
    await userEvent.click(screen.getByRole('button', { name: 'Papierkorb leeren' }));
    expect(storage.emptyTrash).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole('button', { name: 'Ja, endgültig löschen' }));
    expect(storage.emptyTrash).toHaveBeenCalled();
  });
});
