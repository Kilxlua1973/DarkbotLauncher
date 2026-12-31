import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { UpdateStatus } from '../lib/updater';
import { useGame } from '../stores/game';
import { useSettings } from '../stores/settings';
import { UpdateBanner } from './UpdateBanner';

vi.mock('../lib/tauri', async (orig) => ({ ...(await orig<typeof import('../lib/tauri')>()), isTauri: () => true }));
const up = vi.hoisted(() => ({
  listener: null as null | ((s: UpdateStatus) => void),
  updateStatus: vi.fn(),
  installUpdate: vi.fn(),
  whatsNew: vi.fn(),
  checkForUpdate: vi.fn(),
  onUpdateStatus: vi.fn(),
}));
vi.mock('../lib/updater', () => up);

beforeEach(() => {
  vi.clearAllMocks();
  useSettings.setState({ language: 'de' });
  useGame.setState({ slots: {}, selected: null });
  up.updateStatus.mockResolvedValue({ state: 'idle' });
  up.whatsNew.mockResolvedValue(null);
  up.installUpdate.mockResolvedValue(undefined);
  up.onUpdateStatus.mockImplementation(async (cb: (s: UpdateStatus) => void) => {
    up.listener = cb;
    return () => {};
  });
});

describe('UpdateBanner', () => {
  it('ready: restart only on click, and not while a game runs', async () => {
    render(<UpdateBanner />);
    await vi.waitFor(() => expect(up.listener).not.toBeNull());
    act(() => up.listener!({ state: 'ready', version: '0.2.0', notes: 'Neu: Tray' }));
    expect(screen.getByText(/Version 0.2.0 ist bereit/)).toBeInTheDocument();
    expect(up.installUpdate).not.toHaveBeenCalled();
    act(() => useGame.setState({ slots: { x: { status: 'running', offline: false, lines: [], exit: null, error: null } } }));
    expect(screen.getByRole('button', { name: 'Jetzt neu starten' })).toBeDisabled();
    act(() => useGame.setState({ slots: {} }));
    await userEvent.click(screen.getByRole('button', { name: 'Jetzt neu starten' }));
    expect(up.installUpdate).toHaveBeenCalled();
  });

  it('a found version is loaded on click', async () => {
    up.updateStatus.mockResolvedValue({ state: 'available', version: '0.2.0', notes: null });
    up.checkForUpdate.mockResolvedValue(undefined);
    render(<UpdateBanner />);
    await userEvent.click(await screen.findByRole('button', { name: 'Herunterladen' }));
    expect(up.checkForUpdate).toHaveBeenCalledExactlyOnceWith(true);
  });

  it('shows what is new once after an update', async () => {
    up.whatsNew.mockResolvedValue('- Tray-Menü\n- Updates');
    render(<UpdateBanner />);
    expect(await screen.findByText('Update installiert. Neu in dieser Version:')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'OK' }));
    expect(screen.queryByText(/Update installiert/)).toBeNull();
  });

  it('nothing to show while idle or disabled', async () => {
    up.updateStatus.mockResolvedValue({ state: 'disabled' });
    const { container } = render(<UpdateBanner />);
    await vi.waitFor(() => expect(up.updateStatus).toHaveBeenCalled());
    expect(container).toBeEmptyDOMElement();
  });
});
