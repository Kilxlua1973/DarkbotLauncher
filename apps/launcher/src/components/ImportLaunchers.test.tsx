import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, cleanup, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { de } from '../i18n/de';
import { en } from '../i18n/en';
import type { InstanceView } from '../lib/game';
import { HINTS, LAUNCHER_NAMES, REASONS, type FoundInstance, type ImportResult } from '../lib/importer';
import { useDownloads } from '../stores/downloads';
import { useImporter } from '../stores/importer';
import { readRepoFile } from '../test/repo';
import { ImportLaunchers } from './ImportLaunchers';

const api = vi.hoisted(() => ({ scanImports: vi.fn(), runImport: vi.fn(), cancelImport: vi.fn() }));
vi.mock('../lib/importer', async (orig) => ({ ...(await orig<typeof import('../lib/importer')>()), ...api }));
const versions = vi.hoisted(() => ({ installInstance: vi.fn(), cancelInstall: vi.fn() }));
vi.mock('../lib/versions', async (orig) => ({ ...(await orig<typeof import('../lib/versions')>()), ...versions }));
const dialog = vi.hoisted(() => ({ open: vi.fn() }));
vi.mock('@tauri-apps/plugin-dialog', () => dialog);

const found = (name: string, extra: Partial<FoundInstance> = {}): FoundInstance => ({
  id: `${name}-id`,
  launcher: 'prism',
  name,
  group: null,
  minecraft: '1.21',
  loader: 'vanilla',
  lastPlayedAt: null,
  hints: [],
  folder: `/x/${name}`,
  ...extra,
});
const here = (name: string): InstanceView => ({ id: name, name, minecraft: '1.21', loader: 'vanilla', favorite: false, group: null, lastPlayedAt: null, playtimeSecs: 0, running: false });
const result = (r: Partial<ImportResult>): ImportResult => ({ imported: [], failed: [], cancelled: false, noSpace: null, ...r });
const taken = (name: string, loader = 'vanilla', links: string[] = []) => ({ id: `neu-${name}`, name, loader, links });

function renderIt(instances: InstanceView[] = []) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={client}>
      <ImportLaunchers instances={instances} />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
  useImporter.setState({ running: false, cancelling: false, progress: null, result: null, filesReady: false, error: null });
  useDownloads.setState({ running: false, version: null, progress: null, result: null, error: null, cancelled: false });
  api.runImport.mockResolvedValue(undefined);
  api.cancelImport.mockResolvedValue(undefined);
  api.scanImports.mockResolvedValue({
    found: [
      found('Survival'),
      found('Schon da'),
      found('Technik', { launcher: 'curseforge', loader: 'forge', hints: ['gameModified'] }),
      found('Alt', { launcher: 'curseforge', loader: 'liteloader' }),
    ],
    problems: [{ launcher: 'modrinth', name: '', why: 'openOnce' }],
  });
});

describe('ImportLaunchers', () => {
  it('lists what was found, imports the chosen ones and shows progress and result', async () => {
    renderIt([here('Schon da')]);
    const prism = await screen.findByRole('group', { name: 'Prism Launcher' });
    expect(api.scanImports).toHaveBeenCalledWith(null);
    expect(within(prism).getAllByRole('checkbox')).toHaveLength(2);
    expect(within(prism).getByRole('checkbox', { name: /Schon da/ })).toHaveAccessibleName(/schon da/);
    expect(screen.getByRole('checkbox', { name: /Technik/ })).toHaveAccessibleName(/1\.21 · Forge · Änderungen am Spiel selbst/);
    expect(screen.getByRole('checkbox', { name: /Alt/ })).toHaveAccessibleName(/1\.21 · LiteLoader/);
    expect(screen.getByText(/Bei manchen kennt der Launcher den Mod-Loader nicht/)).toBeInTheDocument();
    expect(screen.getByText(/^Modrinth App: Nicht alles ist lesbar/)).toBeInTheDocument();

    // Nothing is chosen at first; "all" leaves out what is there already.
    expect(screen.getByRole('button', { name: 'Importieren (0)' })).toBeDisabled();
    await userEvent.click(screen.getByRole('button', { name: 'Alle auswählen' }));
    expect(screen.getByRole('checkbox', { name: /Schon da/ })).not.toBeChecked();
    await userEvent.click(screen.getByRole('checkbox', { name: /Technik/ }));
    await userEvent.click(screen.getByRole('checkbox', { name: /Alt/ }));
    await userEvent.click(screen.getByRole('checkbox', { name: /Schon da/ }));
    expect(screen.getByRole('radio', { name: /^Kopieren/ })).toBeChecked();
    await userEvent.click(screen.getByRole('button', { name: 'Importieren (2)' }));
    expect(api.runImport).toHaveBeenCalledWith(['Survival-id', 'Schon da-id'], false);
    // The button is gone; the keyboard goes on right here, not at the top of the page.
    const panel = screen.getByRole('region', { name: 'Aus einem anderen Launcher' });
    expect(panel).toHaveFocus();

    // The command is answered; it is only over with the event.
    const s = useImporter.getState();
    act(() => s.onProgress({ phase: 'counting', index: 1, count: 2, name: 'Survival', doneBytes: 0, totalBytes: 0 }));
    expect(screen.getByRole('status')).toHaveTextContent('Dateien werden gezählt … Survival');
    act(() => s.onProgress({ phase: 'copying', index: 2, count: 2, name: 'Schon da', doneBytes: 3 * 1024 ** 3, totalBytes: 4 * 1024 ** 3 }));
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '75');
    // Only the instance is read aloud, not every number.
    expect(screen.getByRole('status')).toHaveTextContent(/^2 von 2: Schon da$/);
    expect(screen.getByText('3 GB von 4 GB kopiert')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Abbrechen' }));
    expect(api.cancelImport).toHaveBeenCalled();
    expect(screen.getByRole('status')).toHaveTextContent('Wird abgebrochen …');
    expect(screen.queryByRole('button', { name: 'Abbrechen' })).toBeNull();
    expect(panel).toHaveFocus();
    act(() =>
      s.onFinished(
        result({
          imported: [taken('Survival', 'vanilla', ['saves'])],
          failed: [{ name: 'Schon da', code: 'INSTANCE_IN_USE', path: 'saves/Welt/session.lock' }],
          cancelled: true,
        }),
      ),
    );
    const status = screen.getByRole('status');
    expect(status).toHaveTextContent('1 importiert: Survival');
    expect(status).toHaveTextContent('„Survival“: Nur verknüpft und darum nicht mitkopiert: saves');
    expect(status).toHaveTextContent(/„Schon da“ hat nicht geklappt: Eine Datei ist noch geöffnet.*\(saves\/Welt\/session\.lock\)/);
    expect(status).toHaveTextContent('Abgebrochen');
    expect(screen.queryByRole('progressbar')).toBeNull();
    expect(screen.getByRole('button', { name: 'Importieren (0)' })).toBeDisabled();
  });

  it('links instead of copying if the player wants that', async () => {
    renderIt();
    await userEvent.click(await screen.findByRole('checkbox', { name: /Survival/ }));
    await userEvent.click(screen.getByRole('radio', { name: /^Verknüpfen\s*Beide Launcher benutzen denselben Ordner/ }));
    await userEvent.click(screen.getByRole('button', { name: 'Importieren (1)' }));
    expect(api.runImport).toHaveBeenCalledWith(['Survival-id'], true);
  });

  it('loads the game files afterwards, one instance after the other', async () => {
    const ends: ((ok: boolean) => void)[] = [];
    versions.installInstance.mockImplementation(
      () => new Promise((yes, no) => ends.push((ok) => (ok ? yes({}) : no({ code: 'LOADER_NOT_AVAILABLE', message: 'x' })))),
    );
    const load = () => screen.queryByRole('button', { name: 'Spieldateien jetzt laden' });
    useImporter.setState({ result: result({ imported: [taken('Technik', 'liteloader')] }) });
    renderIt();
    expect(load()).toBeNull(); // The launcher cannot start this one, so nothing is missing for it.
    act(() => useImporter.setState({ result: result({ imported: [taken('A', 'fabric'), taken('Technik', 'liteloader'), taken('B')] }) }));

    await userEvent.click(load()!);
    expect(versions.installInstance.mock.calls).toEqual([['neu-A']]);
    expect(screen.getByText('Spieldateien werden geladen: A …')).toBeInTheDocument();
    // One that fails does not stop the rest, but it is told at the end.
    await act(async () => ends[0]!(false));
    expect(versions.installInstance.mock.calls).toEqual([['neu-A'], ['neu-B']]);
    await act(async () => ends[1]!(true));
    expect(useDownloads.getState()).toMatchObject({ running: false, version: 'A', error: { code: 'LOADER_NOT_AVAILABLE' }, result: null });

    // Again; what is there already takes no time. Then there is nothing left to do.
    await userEvent.click(load()!);
    await act(async () => ends[2]!(true));
    await act(async () => ends[3]!(true));
    expect(load()).toBeNull();
    // Also after a change of the page; the next import asks again.
    cleanup();
    renderIt();
    expect(screen.getByText('3 importiert: A, Technik, B')).toBeInTheDocument();
    expect(load()).toBeNull();
    act(() => useImporter.getState().onFinished(result({ imported: [taken('C')] })));
    expect(load()).toBeInTheDocument();
    // One more import is done before the files of this one: its files are still missing.
    await userEvent.click(load()!);
    act(() => useImporter.getState().onFinished(result({ imported: [taken('D')] })));
    await act(async () => ends[4]!(true));
    expect(load()).toBeInTheDocument();
  });

  it('stops loading when it is cancelled or there is no network', async () => {
    const { startInstances } = useDownloads.getState();
    const list = [taken('A'), taken('B')];
    for (const code of ['cancelled', 'network']) {
      versions.installInstance.mockReset().mockRejectedValue({ code, message: code });
      expect(await startInstances(list)).toBe(false);
      expect(versions.installInstance).toHaveBeenCalledTimes(1);
    }
    expect(useDownloads.getState()).toMatchObject({ version: 'A', error: { code: 'network' } });

    // "Cancel" just when the first one was finished: the next one does not begin.
    versions.cancelInstall.mockResolvedValue(undefined);
    versions.installInstance.mockReset().mockImplementation(async () => {
      useDownloads.getState().cancel();
      return {};
    });
    expect(await startInstances(list)).toBe(false);
    expect(versions.installInstance).toHaveBeenCalledTimes(1);
    expect(useDownloads.getState()).toMatchObject({ running: false, cancelled: true, result: null, error: null });
  });

  it('an instance that was deleted meanwhile needs no files', async () => {
    versions.installInstance.mockRejectedValueOnce({ code: 'INSTANCE_NOT_FOUND', message: 'x' }).mockResolvedValue({});
    expect(await useDownloads.getState().startInstances([taken('A'), taken('B')])).toBe(true);
    expect(versions.installInstance.mock.calls).toEqual([['neu-A'], ['neu-B']]);
    expect(useDownloads.getState().error).toBeNull();
  });

  it('does not count or offer what is no longer in the list', async () => {
    let answer: (r: unknown) => void = () => {};
    renderIt([here('Survival')]);
    await userEvent.click(await screen.findByRole('checkbox', { name: /Technik/ }));
    api.scanImports.mockReturnValue(new Promise((r) => (answer = r)));
    await userEvent.click(screen.getByRole('button', { name: 'Überall suchen' }));
    expect(screen.getByText('Suche nach anderen Launchern …')).toBeInTheDocument();
    expect(screen.queryByRole('checkbox')).toBeNull();
    await act(async () => answer({ found: [found('Survival')], problems: [] }));
    expect(await screen.findByRole('checkbox', { name: /Survival/ })).not.toBeChecked();
    expect(screen.getByRole('button', { name: 'Importieren (0)' })).toBeDisabled();
    // Only something that is here already is left.
    expect(screen.getByRole('button', { name: 'Alle auswählen' })).toBeDisabled();
  });

  it('searches in a folder the user picks, and everywhere again', async () => {
    api.scanImports.mockResolvedValue({ found: [], problems: [] });
    renderIt();
    expect(await screen.findByText(/Nichts gefunden/)).toBeInTheDocument();
    dialog.open.mockResolvedValue(null);
    await userEvent.click(screen.getByRole('button', { name: 'Ordner auswählen …' }));
    expect(api.scanImports).toHaveBeenCalledTimes(1);
    dialog.open.mockResolvedValue('/usb/MultiMC');
    await userEvent.click(screen.getByRole('button', { name: 'Ordner auswählen …' }));
    expect(await screen.findByText(/In diesem Ordner ist nichts, was der Launcher kennt/)).toBeInTheDocument();
    expect(api.scanImports).toHaveBeenLastCalledWith('/usb/MultiMC');
    expect(screen.getByText('Gesucht in: /usb/MultiMC')).toBeInTheDocument();
    // The same folder again: searched again, not taken from memory.
    await userEvent.click(screen.getByRole('button', { name: 'Ordner auswählen …' }));
    await waitFor(() => expect(api.scanImports).toHaveBeenCalledTimes(3));
    api.scanImports.mockResolvedValue({ found: [found('Neu')], problems: [] });
    await userEvent.click(screen.getByRole('button', { name: 'Überall suchen' }));
    expect(await screen.findByRole('checkbox', { name: /Neu/ })).toBeInTheDocument();
    expect(api.scanImports).toHaveBeenLastCalledWith(null);
  });

  it('shows errors and too little space', async () => {
    api.runImport.mockRejectedValue({ code: 'IMPORT_RUNNING', message: 'x' });
    renderIt();
    await userEvent.click(await screen.findByRole('checkbox', { name: /Survival/ }));
    await userEvent.click(screen.getByRole('button', { name: 'Importieren (1)' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Gerade läuft ein Import');
    // It really runs (the window was reloaded): the progress appears by itself.
    act(() => useImporter.getState().onProgress({ phase: 'copying', index: 1, count: 1, name: 'A', doneBytes: 1, totalBytes: 2 }));
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '50');
    expect(screen.queryByRole('alert')).toBeNull();
    act(() => useImporter.getState().onFinished(result({ noSpace: { needed: 5 * 1024 ** 3, free: 1024 ** 3 } })));
    expect(screen.getByRole('status')).toHaveTextContent('Zu wenig Speicherplatz: 5 GB nötig, 1 GB frei');
  });

  it('knows every launcher, hint and reason of the Rust side, in both languages', () => {
    const rust = readRepoFile('crates/dbl-import/src/lib.rs');
    const variants = (name: string) =>
      [...rust.slice(rust.indexOf(`pub enum ${name} {`), rust.indexOf('\n}', rust.indexOf(`pub enum ${name} {`))).matchAll(/^ {4}([A-Z]\w+),/gm)].map((m) => m[1]!);
    const camel = (s: string) => s[0]!.toLowerCase() + s.slice(1);
    expect(variants('Launcher').map((v) => v.toLowerCase()).sort()).toEqual(Object.keys(LAUNCHER_NAMES).sort());
    expect(variants('Hint').map(camel).sort()).toEqual([...HINTS].sort());
    expect(variants('Why').map(camel).sort()).toEqual([...REASONS].sort());
    for (const key of [...HINTS.map((h) => `import.hint.${h}`), ...REASONS.map((w) => `import.why.${w}`)]) {
      expect(de).toHaveProperty([key]);
      expect(en).toHaveProperty([key]);
    }
  });
});
