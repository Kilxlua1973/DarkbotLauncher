import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Instance } from '../lib/instance';
import { useSettings } from '../stores/settings';
import { InstanceSettings } from './InstanceSettings';
import { groupInstances } from './InstanceList';

vi.mock('../lib/tauri', async (orig) => ({ ...(await orig<typeof import('../lib/tauri')>()), isTauri: () => true }));
const api = vi.hoisted(() => ({
  getInstance: vi.fn(),
  updateInstance: vi.fn(),
  systemMemory: vi.fn(),
  duplicateInstance: vi.fn(),
  exportInstance: vi.fn(),
  openInstanceFolder: vi.fn(),
  createShortcut: vi.fn(),
}));
vi.mock('../lib/instance', async (orig) => ({ ...(await orig<typeof import('../lib/instance')>()), ...api }));
const dialog = vi.hoisted(() => ({ open: vi.fn(), save: vi.fn() }));
vi.mock('@tauri-apps/plugin-dialog', () => dialog);
vi.mock('../lib/versions', async (orig) => ({
  ...(await orig<typeof import('../lib/versions')>()),
  listVersions: vi.fn().mockResolvedValue({ latestRelease: '26.4.1', versions: [{ id: '26.4.1', kind: 'release', releaseTime: '' }] }),
}));
vi.mock('../lib/accounts', async (orig) => ({
  ...(await orig<typeof import('../lib/accounts')>()),
  listAccounts: vi.fn().mockResolvedValue({ persistent: true, desktop: true, accounts: [{ id: 'acc-1', name: 'DB_Tester' }] }),
}));

const base: Instance = {
  id: 'i1',
  name: 'Survival',
  group: null,
  tags: [],
  favorite: false,
  game: { minecraft: '1.20.4', loader: { kind: 'fabric' } },
  java: { mode: 'auto' },
  memory: { minMb: 1024, maxMb: 4096 },
  jvmArgs: ['-XX:+UseG1GC'],
  env: {},
  resolution: null,
  account: null,
  linkedGameDir: null,
  launchBehavior: null,
  quickPlay: null,
  playtimeSecs: 0,
  lastPlayedAt: null,
};

function renderIt() {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <InstanceSettings id="i1" onClose={() => {}} />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  useSettings.setState({ language: 'de' });
  api.getInstance.mockResolvedValue(base);
  api.updateInstance.mockImplementation(async (_id: string, p: Partial<Instance>) => ({ ...base, ...p }));
  api.systemMemory.mockResolvedValue({ totalMb: 16384, recommended: { minMb: 512, maxMb: 2048 } });
});

describe('InstanceSettings', () => {
  it('saves memory, account, quick play, JVM arguments; keeps the loader', async () => {
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Empfohlen: 2.0 GB' }));
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Konto' }), 'acc-1');
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Direkt starten in' }), 'server');
    await userEvent.type(screen.getByRole('textbox', { name: 'Welt, Server-Adresse oder Realm-ID' }), 'play.example.net');
    await userEvent.click(screen.getByText('Erweitert'));
    const jvm = screen.getByRole('textbox', { name: 'JVM-Argumente' });
    await userEvent.clear(jvm);
    await userEvent.type(jvm, '-Xss2M -javaagent:x.jar');
    expect(screen.getByRole('alert')).toHaveTextContent('fremden Code');
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    // Only the changed fields; the own minimum (1024) stays because it fits under 2048.
    expect(api.updateInstance).toHaveBeenCalledWith('i1', {
      memory: { minMb: 1024, maxMb: 2048 },
      account: 'acc-1',
      quickPlay: { kind: 'server', address: 'play.example.net' },
      jvmArgs: ['-Xss2M', '-javaagent:x.jar'],
    });
    expect(await screen.findByText('Gespeichert.')).toBeInTheDocument();
  });

  it('saving an unchanged form sends nothing that could overwrite other changes', async () => {
    api.getInstance.mockResolvedValue({ ...base, jvmArgs: ['-Dx="a"'], env: { A: '1' } });
    renderIt();
    await userEvent.type(await screen.findByRole('textbox', { name: 'Name' }), '!');
    await userEvent.click(screen.getByRole('button', { name: 'Speichern' }));
    expect(api.updateInstance).toHaveBeenCalledWith('i1', { name: 'Survival!' });
  });

  it('export asks for a file, then reports where it went', async () => {
    dialog.save.mockResolvedValue('/home/u/survival.zip');
    api.exportInstance.mockResolvedValue('/home/u/survival.zip');
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Exportieren' }));
    expect(api.exportInstance).toHaveBeenCalledWith('i1', '/home/u/survival.zip');
    expect(await screen.findByText('Exportiert nach /home/u/survival.zip')).toBeInTheDocument();
  });

  it('cancelled save dialog does nothing', async () => {
    dialog.save.mockResolvedValue(null);
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Exportieren' }));
    expect(api.exportInstance).not.toHaveBeenCalled();
  });
});

describe('groupInstances', () => {
  it('favorites first, ungrouped first, then groups by name', () => {
    const v = (name: string, favorite: boolean, group: string | null) => ({ id: name, name, minecraft: '1', loader: 'vanilla', favorite, group, lastPlayedAt: null, playtimeSecs: 0, running: false });
    const g = groupInstances([v('a', false, 'Z'), v('b', true, null), v('c', false, null), v('d', true, 'A')]);
    expect(g.map((x) => [x.group, x.items.map((i) => i.name)])).toEqual([
      [null, ['b', 'c']],
      ['A', ['d']],
      ['Z', ['a']],
    ]);
  });
});
