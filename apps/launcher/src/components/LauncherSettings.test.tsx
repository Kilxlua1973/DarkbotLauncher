import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { LauncherSettings } from '../lib/settings';
import { useSettings } from '../stores/settings';
import { resetSettingsSync, startSettingsSync } from '../stores/settingsSync';
import { LauncherSettingsSections } from './LauncherSettings';

vi.mock('../lib/tauri', async (orig) => ({ ...(await orig<typeof import('../lib/tauri')>()), isTauri: () => true }));
const api = vi.hoisted(() => ({ getSettings: vi.fn(), updateSettings: vi.fn(), settingsFileExisted: vi.fn() }));
vi.mock('../lib/settings', async (orig) => ({ ...(await orig<typeof import('../lib/settings')>()), ...api }));
vi.mock('../lib/updater', () => ({ updateStatus: vi.fn().mockResolvedValue({ state: 'disabled' }), checkForUpdate: vi.fn() }));

const base: LauncherSettings = {
  language: 'en',
  theme: 'nether',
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
  api.getSettings.mockResolvedValue(base);
  api.settingsFileExisted.mockResolvedValue(true);
  api.updateSettings.mockImplementation(async (p: Partial<LauncherSettings>) => ({ ...base, ...p }));
});

describe('settings sync', () => {
  it('loads settings.json into the display settings and writes changes back', async () => {
    resetSettingsSync();
    useSettings.setState({ language: 'de', themeId: 'darkbot', highContrast: false, reducedMotion: false, fontScale: 1 });
    await startSettingsSync();
    expect(useSettings.getState()).toMatchObject({ language: 'en', themeId: 'nether', highContrast: true, fontScale: 1.2 });
    expect(api.updateSettings).not.toHaveBeenCalled();
    useSettings.getState().setTheme('ozean');
    expect(api.updateSettings).toHaveBeenCalledWith({
      language: 'en',
      theme: 'ozean',
      accessibility: { highContrast: true, reducedMotion: false, fontScale: 1.2 },
    });
  });
});

describe('first start with settings.json', () => {
  it('takes the values chosen before instead of resetting them', async () => {
    resetSettingsSync();
    api.settingsFileExisted.mockResolvedValue(false);
    useSettings.setState({ language: 'en', themeId: 'ozean', highContrast: false, reducedMotion: true, fontScale: 1.1 });
    await startSettingsSync();
    expect(api.getSettings).not.toHaveBeenCalled();
    expect(useSettings.getState().language).toBe('en');
    expect(api.updateSettings).toHaveBeenCalledWith({
      language: 'en',
      theme: 'ozean',
      accessibility: { highContrast: false, reducedMotion: true, fontScale: 1.1 },
    });
  });
});

describe('LauncherSettingsSections', () => {
  it('changes the behavior at game start and the downloads', async () => {
    useSettings.setState({ language: 'de' });
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    render(
      <QueryClientProvider client={client}>
        <LauncherSettingsSections />
      </QueryClientProvider>,
    );
    const select = await screen.findByRole('combobox', { name: /Was passiert mit dem Launcher/ });
    await userEvent.selectOptions(select, 'tray');
    expect(api.updateSettings).toHaveBeenCalledWith({ launchBehavior: 'tray' });
    await waitFor(() => expect(select).toHaveValue('tray'));
    const limit = screen.getByRole('spinbutton', { name: /Geschwindigkeitslimit/ });
    await userEvent.clear(limit);
    await userEvent.type(limit, '2048');
    // Not per key stroke: only when the field is left (or Enter).
    const downloadCalls = () => api.updateSettings.mock.calls.filter(([p]) => 'downloads' in (p as object));
    expect(downloadCalls()).toHaveLength(0);
    await userEvent.tab();
    expect(downloadCalls()).toEqual([[{ downloads: { speedLimitKbps: 2048 } }]]);
  });
});
