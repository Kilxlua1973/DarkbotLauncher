import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { formatMB, percent } from '../lib/versions';
import { useDownloads } from '../stores/downloads';
import { useSettings } from '../stores/settings';
import { VersionInstaller } from './VersionInstaller';

const tauri = vi.hoisted(() => ({ desktop: true }));
vi.mock('../lib/tauri', async (orig) => ({
  ...(await orig<typeof import('../lib/tauri')>()),
  isTauri: () => tauri.desktop,
}));

const api = vi.hoisted(() => ({
  listVersions: vi.fn(),
  installVersion: vi.fn(),
  cancelInstall: vi.fn(),
}));
vi.mock('../lib/versions', async (orig) => ({
  ...(await orig<typeof import('../lib/versions')>()),
  listVersions: api.listVersions,
  installVersion: api.installVersion,
  cancelInstall: api.cancelInstall,
}));

const qc = () => new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
function renderIt(client = qc()) {
  return render(
    <QueryClientProvider client={client}>
      <VersionInstaller />
    </QueryClientProvider>,
  );
}

describe('VersionInstaller', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    tauri.desktop = true;
    useDownloads.setState({ running: false, version: null, progress: null, result: null, error: null, cancelled: false });
    useSettings.setState({ language: 'de' });
    api.listVersions.mockImplementation(async (snapshots: boolean) => ({
      latestRelease: '26.4.1',
      versions: [
        ...(snapshots ? [{ id: '26.5-snapshot-1', kind: 'snapshot', releaseTime: '' }] : []),
        { id: '26.4.1', kind: 'release', releaseTime: '' },
        { id: '1.12.2', kind: 'release', releaseTime: '' },
      ],
    }));
  });

  it('wählt die neueste Release-Version vor und lädt sie mit Fortschritt', async () => {
    let finish: (v: unknown) => void = () => {};
    api.installVersion.mockReturnValue(new Promise((r) => (finish = r)));
    renderIt();
    await screen.findByRole('option', { name: '26.4.1' });
    expect(screen.getByRole('combobox')).toHaveDisplayValue('26.4.1');

    await userEvent.click(screen.getByRole('button', { name: 'Installieren / Reparieren' }));
    expect(api.installVersion).toHaveBeenCalledWith('26.4.1');
    expect(screen.getByRole('status')).toHaveTextContent('26.4.1 wird vorbereitet');
    act(() => useDownloads.getState().setProgress({ totalFiles: 10, doneFiles: 5, failedFiles: 1, totalBytes: 2_000_000, doneBytes: 500_000 }));
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '25');
    expect(screen.getByText('26.4.1: 25 % · 5/10 Dateien · 0,5/2,0 MB · 1 fehlgeschlagen')).toBeInTheDocument();

    // Afterwards the Java phase.
    act(() => useDownloads.getState().setProgress({ phase: 'java', totalFiles: 4, doneFiles: 1, failedFiles: 0, totalBytes: 0, doneBytes: 0 }));
    expect(screen.getByText(/Java wird geladen … 25 % · 1\/4 Dateien/)).toBeInTheDocument();

    const java = { major: 25, version: '25.0.5', source: 'mojang', path: '/x/bin/java' };
    await act(async () => finish({ version: '26.4.1', javaMajor: 25, java, downloaded: 9, skipped: 1, bytes: 2_000_000 }));
    expect(
      await screen.findByText('26.4.1 ist bereit: 9 Dateien geladen, 1 waren schon da. Java 25 ist bereit (Mojang).'),
    ).toBeInTheDocument();
  });

  it('übersetzt Java-Fehler', async () => {
    api.installVersion.mockRejectedValue({ code: 'java_unavailable', message: 'deutscher Rust-Text' });
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Installieren / Reparieren' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Für dieses System gibt es kein passendes Java');
  });

  it('übersetzt Modloader-Fehler einer Instanz-Installation', async () => {
    useSettings.setState({ language: 'en' });
    renderIt();
    await screen.findByRole('option', { name: '26.4.1' });
    const fail = Promise.reject({ code: 'LOADER_NOT_AVAILABLE', message: 'deutscher Rust-Text' });
    await act(async () => useDownloads.getState().run('Mods', () => fail));
    expect(await screen.findByRole('alert')).toHaveTextContent('Mods: This loader version does not exist for this Minecraft version');
    expect(screen.getByRole('alert')).not.toHaveTextContent('deutscher Rust-Text');
  });

  it('allgemeine Fehler behalten die Ursache aus Rust', async () => {
    api.installVersion.mockRejectedValue({ code: 'error', message: 'piston-data.mojang.com hat mit HTTP 503 geantwortet.' });
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Installieren / Reparieren' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('HTTP 503');
  });

  it('der Download überlebt einen Seitenwechsel', async () => {
    api.installVersion.mockReturnValue(new Promise(() => {}));
    const client = qc();
    const first = renderIt(client);
    await screen.findByRole('option', { name: '26.4.1' });
    await userEvent.click(screen.getByRole('button', { name: 'Installieren / Reparieren' }));
    first.unmount(); // Seite verlassen
    renderIt(client); // und zurück
    expect(await screen.findByRole('button', { name: 'Abbrechen' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Installieren / Reparieren' })).toBeDisabled();
  });

  it('installiert nie eine ausgefilterte (unsichtbare) Version', async () => {
    api.installVersion.mockResolvedValue({ version: '26.4.1', javaMajor: 25, downloaded: 0, skipped: 1, bytes: 0 });
    renderIt();
    await userEvent.click(await screen.findByRole('checkbox', { name: 'Snapshots anzeigen' }));
    await screen.findByRole('option', { name: '26.5-snapshot-1 (Snapshot)' });
    await userEvent.selectOptions(screen.getByRole('combobox'), '26.5-snapshot-1');
    await userEvent.click(screen.getByRole('checkbox', { name: 'Snapshots anzeigen' }));
    await waitFor(() => expect(screen.queryByRole('option', { name: /snapshot/ })).toBeNull());
    expect(screen.getByRole('combobox')).toHaveDisplayValue('26.4.1');
    await userEvent.click(screen.getByRole('button', { name: 'Installieren / Reparieren' }));
    expect(api.installVersion).toHaveBeenCalledWith('26.4.1');
  });

  it('Abbrechen ist kein Fehler', async () => {
    let fail: (e: unknown) => void = () => {};
    api.installVersion.mockReturnValue(new Promise((_, r) => (fail = r)));
    api.cancelInstall.mockImplementation(async () => fail({ code: 'cancelled', message: 'Download abgebrochen.' }));
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Installieren / Reparieren' }));
    await userEvent.click(screen.getByRole('button', { name: 'Abbrechen' }));
    expect(await screen.findByText(/Beim nächsten Mal geht es dort weiter/)).toBeInTheDocument();
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('zeigt Fehler verständlich, Listenfehler getrennt', async () => {
    api.installVersion.mockRejectedValue({ code: 'network', message: 'Keine Verbindung zu piston-data.mojang.com.' });
    renderIt();
    await userEvent.click(await screen.findByRole('button', { name: 'Installieren / Reparieren' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Keine Verbindung');
  });

  it('erklärt die Browser-Vorschau', () => {
    tauri.desktop = false;
    renderIt();
    expect(screen.getByText(/nur in der Desktop-App/)).toBeInTheDocument();
  });
});

describe('Fortschritt rechnen', () => {
  it('Prozent und MB', () => {
    expect(percent({ totalFiles: 4, doneFiles: 1, failedFiles: 0, totalBytes: 0, doneBytes: 0 })).toBe(25);
    expect(percent({ totalFiles: 1, doneFiles: 1, failedFiles: 0, totalBytes: 100, doneBytes: 150 })).toBe(100);
    expect(percent({ totalFiles: 0, doneFiles: 0, failedFiles: 0, totalBytes: 0, doneBytes: 0 })).toBe(0);
    expect(formatMB(42_629_497)).toBe('42,6');
  });
});

describe('busy-Hinweis', () => {
  it('verschwindet nach Abbrechen oder wenn der verwaiste Lauf fertig ist', () => {
    api.cancelInstall.mockResolvedValue(undefined);
    const busy = { code: 'busy', message: 'Es läuft schon ein Download.' };
    useDownloads.setState({ running: false, error: busy });
    useDownloads.getState().cancel();
    expect(useDownloads.getState().error).toBeNull();

    // Progress alone does not end it (the game files come first, then Java) …
    useDownloads.setState({ running: false, error: busy });
    useDownloads.getState().setProgress({ phase: 'game', totalFiles: 3, doneFiles: 3, failedFiles: 0, totalBytes: 0, doneBytes: 0 });
    expect(useDownloads.getState().error).toEqual(busy);
    // … only the "finished" event from Rust does.
    useDownloads.getState().finished();
    expect(useDownloads.getState().error).toBeNull();
    // A real error of the own run stays.
    const net = { code: 'network', message: 'x' };
    useDownloads.setState({ running: false, error: net });
    useDownloads.getState().finished();
    expect(useDownloads.getState().error).toEqual(net);
  });
});
