import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { UpdateStatus } from '../lib/updater';
import { useGame } from '../stores/game';
import { useSettings } from '../stores/settings';
import { useUpdate } from '../stores/update';
import { UpdateBanner } from './UpdateBanner';

vi.mock('../lib/tauri', async (orig) => ({ ...(await orig<typeof import('../lib/tauri')>()), isTauri: () => true }));
const up = vi.hoisted(() => ({
  tell: (_: UpdateStatus): void => undefined,
  updateStatus: vi.fn(),
  installUpdate: vi.fn(),
  whatsNew: vi.fn(),
  checkForUpdate: vi.fn(),
  onUpdateStatus: vi.fn(),
}));
vi.mock('../lib/updater', () => up);

const RUNNING = { x: { status: 'running' as const, offline: false, lines: [], exit: null, error: null } };
const NEW = { version: '0.2.0', notes: null };
const button = () => screen.getByRole('button', { name: 'Aktualisieren' });
const rust = (status: UpdateStatus) => act(async () => up.tell(status));

async function show(status: UpdateStatus) {
  up.updateStatus.mockResolvedValue(status);
  const view = render(<UpdateBanner />);
  await vi.waitFor(() => expect(useUpdate.getState().status).toEqual(status));
  return view;
}

beforeEach(() => {
  vi.clearAllMocks();
  useSettings.setState({ language: 'de' });
  useGame.setState({ slots: {}, selected: null });
  useUpdate.setState(useUpdate.getInitialState());
  up.whatsNew.mockResolvedValue(null);
  up.installUpdate.mockResolvedValue(undefined);
  up.checkForUpdate.mockResolvedValue(undefined);
  up.onUpdateStatus.mockImplementation(async (cb: (s: UpdateStatus) => void) => {
    up.tell = cb;
    return () => undefined;
  });
});

describe('UpdateBanner', () => {
  it('ready: one click installs, but never by itself and not while a game runs', async () => {
    await show({ state: 'ready', ...NEW });
    expect(screen.getByRole('status')).toHaveTextContent('Update verfügbar');
    expect(screen.getByRole('status')).toHaveTextContent('Version 0.2.0 ist bereit');
    expect(up.installUpdate).not.toHaveBeenCalled();
    act(() => useGame.setState({ slots: RUNNING }));
    expect(button()).toBeDisabled();
    expect(screen.getByRole('status')).toHaveTextContent('Erst das Spiel beenden');
    act(() => useGame.setState({ slots: {} }));
    await userEvent.click(button());
    expect(up.installUpdate).toHaveBeenCalledOnce();
    expect(up.checkForUpdate).not.toHaveBeenCalled();
    expect(screen.getByRole('status')).toHaveTextContent('wird installiert');
  });

  it('only found: the same single click loads, shows how far it is, and installs', async () => {
    await show({ state: 'available', ...NEW });
    await userEvent.click(button());
    expect(up.checkForUpdate).toHaveBeenCalledExactlyOnceWith(true);
    await rust({ state: 'checking' });
    await rust({ state: 'downloading', version: '0.2.0', received: 3, total: 4 });
    expect(screen.getByRole('status')).toHaveTextContent('Version 0.2.0 wird geladen');
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '75');
    expect(screen.queryByRole('button')).toBeNull();
    expect(up.installUpdate).not.toHaveBeenCalled();
    await rust({ state: 'ready', ...NEW });
    expect(up.installUpdate).toHaveBeenCalledOnce();
  });

  it('loading in the background: can be clicked already, installs when it is loaded', async () => {
    await show({ state: 'downloading', version: '0.2.0', received: 1, total: 4 });
    expect(screen.queryByRole('progressbar')).toBeNull();
    await userEvent.click(button());
    await rust({ state: 'ready', ...NEW });
    expect(up.installUpdate).toHaveBeenCalledOnce();
  });

  it('clicked during a check that only looks: loads afterwards', async () => {
    await show({ state: 'available', ...NEW });
    await rust({ state: 'checking' });
    await userEvent.click(button());
    await rust({ state: 'available', ...NEW });
    expect(up.checkForUpdate).toHaveBeenCalledTimes(2);
    await rust({ state: 'ready', ...NEW });
    expect(up.installUpdate).toHaveBeenCalledOnce();
  });

  it('a game started meanwhile is not interrupted, and its end does not restart the launcher', async () => {
    await show({ state: 'available', ...NEW });
    await userEvent.click(button());
    act(() => useGame.setState({ slots: RUNNING }));
    await rust({ state: 'ready', ...NEW });
    act(() => useGame.setState({ slots: {} }));
    expect(up.installUpdate).not.toHaveBeenCalled();
    await userEvent.click(button());
    expect(up.installUpdate).toHaveBeenCalledOnce();
  });

  it('what goes wrong is said, and can be tried again', async () => {
    const failed = { code: 'UPDATE_FAILED', message: 'offline' };
    await show({ state: 'available', ...NEW });
    up.checkForUpdate.mockImplementationOnce(async () => {
      up.tell({ state: 'error', message: 'offline' });
      throw failed;
    });
    await userEvent.click(button());
    expect(screen.getByRole('alert')).toHaveTextContent('hat nicht geklappt');
    await userEvent.click(button());
    expect(screen.queryByRole('alert')).toBeNull();
    up.installUpdate.mockRejectedValueOnce(failed);
    await rust({ state: 'ready', ...NEW });
    expect(screen.getByRole('alert')).toBeInTheDocument();
    // The download in the background fails after the click: no waiting forever.
    useUpdate.setState({ status: { state: 'downloading', version: '0.2.0', received: 1, total: 4 } });
    await userEvent.click(button());
    await rust({ state: 'error', message: 'offline' });
    expect(screen.getByRole('alert')).toBeInTheDocument();
    expect(button()).toBeEnabled();
  });

  it('"Später" hides this version, a newer one shows again', async () => {
    await show({ state: 'available', ...NEW });
    // Looked for again in the background: the note does not flicker.
    await rust({ state: 'checking' });
    await userEvent.click(screen.getByRole('button', { name: 'Später' }));
    await rust({ state: 'available', ...NEW });
    expect(screen.queryByText('Update verfügbar')).toBeNull();
    await rust({ state: 'available', version: '0.3.0', notes: null });
    expect(screen.getByRole('status')).toHaveTextContent('Version 0.3.0 ist da');
    await rust({ state: 'upToDate' });
    expect(screen.queryByText('Update verfügbar')).toBeNull();
  });

  it('says once after an update that it worked', async () => {
    up.whatsNew.mockResolvedValue('- Tray-Menü');
    await show({ state: 'idle' });
    expect(await screen.findByText(/^Update installiert: Du hast jetzt Version \d+\.\d+\.\d+\.$/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'OK' }));
    expect(screen.queryByText(/Update installiert/)).toBeNull();
  });

  it('nothing to show without an update', async () => {
    const { container } = await show({ state: 'disabled' });
    expect(container).toBeEmptyDOMElement();
    await rust({ state: 'error', message: 'offline' });
    expect(container).toBeEmptyDOMElement();
  });
});
