import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { ReactNode } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { LauncherSettings } from '../../lib/settings';
import { APPEARANCE, useSettings } from '../../stores/settings';
import { resetSettingsSync, startSettingsSync } from '../../stores/settingsSync';
import { useGame } from '../../stores/game';
import { useUpdate } from '../../stores/update';
import { BehaviorSection, DownloadsSection } from './launcher';

vi.mock('../../lib/tauri', async (orig) => ({ ...(await orig<typeof import('../../lib/tauri')>()), isTauri: () => true }));
const api = vi.hoisted(() => ({ getSettings: vi.fn(), updateSettings: vi.fn(), settingsFileExisted: vi.fn() }));
vi.mock('../../lib/settings', async (orig) => ({ ...(await orig<typeof import('../../lib/settings')>()), ...api }));
const updater = vi.hoisted(() => ({ checkForUpdate: vi.fn(), installUpdate: vi.fn() }));
vi.mock('../../lib/updater', () => updater);

const base: LauncherSettings = {
  language: 'en',
  theme: 'nether',
  accentColor: '#EC4899',
  appearance: { font: 'mono', ownFont: '', background: '', effect: 'snow', figureMoves: false, sidebarLabels: true },
  updates: { channel: 'stable', mode: 'autoInstall', checkIntervalMin: 30 },
  downloads: { parallel: 8, speedLimitKbps: null, useMirrors: true },
  launchBehavior: 'keepOpen',
  telemetryOptIn: false,
  discordRichPresence: true,
  accessibility: { highContrast: true, fontScale: 1.2, reducedMotion: false },
  showOldVersions: false,
  showSnapshots: false,
};

beforeEach(() => {
  vi.clearAllMocks();
  useUpdate.setState({ ...useUpdate.getInitialState(), status: { state: 'disabled' } });
  updater.checkForUpdate.mockResolvedValue(undefined);
  api.getSettings.mockResolvedValue(base);
  api.settingsFileExisted.mockResolvedValue(true);
  api.updateSettings.mockImplementation(async (p: Partial<LauncherSettings>) => ({ ...base, ...p }));
});

describe('settings sync', () => {
  it('loads settings.json into the display settings and writes changes back', async () => {
    resetSettingsSync();
    useSettings.setState({ language: 'de', themeId: 'darkbot', accentColor: null, highContrast: false, reducedMotion: false, fontScale: 1 });
    await startSettingsSync();
    expect(useSettings.getState()).toMatchObject({ language: 'en', themeId: 'nether', accentColor: '#EC4899', appearance: base.appearance, highContrast: true, fontScale: 1.2 });
    expect(api.updateSettings).not.toHaveBeenCalled();
    useSettings.getState().setTheme('ozean');
    expect(api.updateSettings).toHaveBeenCalledWith({
      language: 'en',
      theme: 'ozean',
      accentColor: '#EC4899',
      appearance: base.appearance,
      accessibility: { highContrast: true, reducedMotion: false, fontScale: 1.2 },
    });
    // Back to the colors of the theme: Rust has to hear about that as well.
    useSettings.getState().setAccentColor(null);
    expect(api.updateSettings).toHaveBeenLastCalledWith(expect.objectContaining({ theme: 'ozean', accentColor: null }));
  });
});

describe('first start with settings.json', () => {
  it('takes the values chosen before instead of resetting them', async () => {
    resetSettingsSync();
    api.settingsFileExisted.mockResolvedValue(false);
    useSettings.setState({ language: 'en', themeId: 'ozean', accentColor: '#14B8A6', appearance: APPEARANCE, highContrast: false, reducedMotion: true, fontScale: 1.1 });
    await startSettingsSync();
    expect(api.getSettings).not.toHaveBeenCalled();
    expect(useSettings.getState().language).toBe('en');
    expect(api.updateSettings).toHaveBeenCalledWith({
      language: 'en',
      theme: 'ozean',
      accentColor: '#14B8A6',
      appearance: APPEARANCE,
      accessibility: { highContrast: false, reducedMotion: true, fontScale: 1.1 },
    });
  });
});

describe('the sections from settings.json', () => {
  function show(sections: ReactNode, saved = base) {
    let now = saved;
    api.getSettings.mockImplementation(async () => now);
    api.updateSettings.mockImplementation(
      async (p: { updates?: object; downloads?: object }) =>
        (now = { ...now, ...p, updates: { ...now.updates, ...p.updates }, downloads: { ...now.downloads, ...p.downloads } }),
    );
    useSettings.setState({ language: 'de' });
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(<QueryClientProvider client={client}>{sections}</QueryClientProvider>);
  }

  it('changes the behavior at game start and the downloads', async () => {
    show(
      <>
        <BehaviorSection />
        <DownloadsSection />
      </>,
    );
    const select = await screen.findByRole('combobox', { name: 'Beim Spielstart' });
    await userEvent.selectOptions(select, 'tray');
    expect(api.updateSettings).toHaveBeenCalledWith({ launchBehavior: 'tray' });
    await waitFor(() => expect(select).toHaveValue('tray'));
    const limit = screen.getByRole('spinbutton', { name: 'Geschwindigkeitslimit' });
    expect(limit).toHaveAccessibleDescription(/0 = unbegrenzt/);
    await userEvent.clear(limit);
    await userEvent.type(limit, '2048');
    // Not per key stroke: only when the field is left (or Enter).
    const downloadCalls = () => api.updateSettings.mock.calls.filter(([p]) => 'downloads' in (p as object));
    expect(downloadCalls()).toHaveLength(0);
    await userEvent.tab();
    expect(downloadCalls()).toEqual([[{ downloads: { speedLimitKbps: 2048 } }]]);
  });

  it('one switch for automatic updates, a second one for the note', async () => {
    useUpdate.setState({ status: { state: 'upToDate' } });
    show(<BehaviorSection />);
    const auto = await screen.findByRole('switch', { name: 'Automatische Updates' });
    expect(auto).toBeChecked();
    expect(screen.queryByRole('switch', { name: 'Bei neuer Version Bescheid sagen' })).toBeNull();
    // Without the automatic the player is still told, unless that is turned off too.
    await userEvent.click(auto);
    expect(api.updateSettings).toHaveBeenLastCalledWith({ updates: { mode: 'notifyOnly' } });
    const note = await screen.findByRole('switch', { name: 'Bei neuer Version Bescheid sagen' });
    expect(auto).not.toBeChecked();
    expect(note).toBeChecked();
    await userEvent.click(note);
    expect(api.updateSettings).toHaveBeenLastCalledWith({ updates: { mode: 'off' } });
    await waitFor(() => expect(note).not.toBeChecked());
    await userEvent.click(auto);
    expect(api.updateSettings).toHaveBeenLastCalledWith({ updates: { mode: 'autoInstall' } });
    await waitFor(() => expect(note).not.toBeInTheDocument());

    expect(screen.getByRole('status')).toHaveTextContent('Du hast die neueste Version.');
    await userEvent.click(screen.getByRole('button', { name: 'Jetzt prüfen' }));
    expect(updater.checkForUpdate).toHaveBeenCalledExactlyOnceWith(true);
  });

  it('without automatic updates a check only looks; one click on what it found updates', async () => {
    useUpdate.setState({ status: { state: 'upToDate' } });
    updater.checkForUpdate.mockImplementation(async (download: boolean) => {
      useUpdate.getState().onStatus({ state: download ? 'ready' : 'available', version: '9.9.9', notes: null });
    });
    show(<BehaviorSection />);
    await userEvent.click(await screen.findByRole('switch', { name: 'Automatische Updates' }));
    await screen.findByRole('switch', { name: 'Bei neuer Version Bescheid sagen' });
    await userEvent.click(screen.getByRole('button', { name: 'Jetzt prüfen' }));
    expect(updater.checkForUpdate).toHaveBeenLastCalledWith(false);
    const button = await screen.findByRole('button', { name: 'Aktualisieren' });
    expect(screen.getByRole('status')).toHaveTextContent('Version 9.9.9 gefunden.');
    act(() => useGame.setState({ slots: { x: { status: 'running', offline: false, lines: [], exit: null, error: null } } }));
    expect(button).toBeDisabled();
    act(() => useGame.setState({ slots: {} }));
    await userEvent.click(button);
    expect(updater.checkForUpdate).toHaveBeenLastCalledWith(true);
    expect(updater.installUpdate).toHaveBeenCalledOnce();
  });

  it('saving the speed limit does not take back a slider that is being moved', async () => {
    show(<DownloadsSection />);
    const limit = await screen.findByRole('spinbutton', { name: 'Geschwindigkeitslimit' });
    await userEvent.clear(limit);
    await userEvent.type(limit, '2048');
    const slider = screen.getByRole('slider', { name: 'Gleichzeitige Downloads' });
    // Pressing the slider leaves the field: the limit is saved while the slider already moves.
    fireEvent.blur(limit);
    fireEvent.change(slider, { target: { value: '26' } });
    await waitFor(() => expect(api.updateSettings).toHaveBeenCalledWith({ downloads: { speedLimitKbps: 2048 } }));
    await waitFor(() => expect(limit).toHaveValue(2048));
    await new Promise((r) => setTimeout(r, 20));
    expect(slider).toHaveValue('26');
    fireEvent.pointerUp(slider);
    await waitFor(() => expect(api.updateSettings).toHaveBeenLastCalledWith({ downloads: { parallel: 26 } }));
  });

  it('a development build says that it gets no updates, and has no switch that does nothing', async () => {
    show(<BehaviorSection />);
    expect(await screen.findByText(/bekommt keine Updates/)).toBeInTheDocument();
    expect(screen.queryByRole('switch')).toBeNull();
  });
});
