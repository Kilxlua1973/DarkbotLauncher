// Laufender Download, global gehalten: Er überlebt einen Seitenwechsel (die Rust-Seite lädt
// ja auch weiter). Fortschritt kommt über ein Ereignis, das App.tsx einmal anmeldet.
import { create } from 'zustand';
import { isCommandError } from '../lib/accounts';
import { cancelInstall, installInstance, installVersion, type DownloadProgress, type InstallResult } from '../lib/versions';
import { useGame } from './game';

interface DownloadState {
  running: boolean;
  /** What is shown for it: the name of the instance, or the version. */
  version: string | null;
  /** The instance the files are for; null: a version on its own. */
  instance: string | null;
  progress: DownloadProgress | null;
  result: InstallResult | null;
  error: unknown;
  cancelled: boolean;
  /** "Cancel" was clicked during {@link startInstances}. */
  stop: boolean;
  start: (version: string) => Promise<void>;
  /** Installs what an instance needs (with its mod loader); `label` is shown meanwhile. Tells
   * whether everything is there now. */
  startInstance: (id: string, label: string) => Promise<boolean>;
  /** Several one after the other. One that fails does not stop the rest, its error is shown at the
   * end. Tells whether all of them are ready. */
  startInstances: (list: { id: string; name: string }[]) => Promise<boolean>;
  /** Loads something else with the same progress: mods for an instance, a modpack. Its answer, or
   * null after "Cancel" or an error (shown where the progress was). */
  work: <T>(label: string, load: () => Promise<T>, instance?: string) => Promise<T | null>;
  cancel: () => void;
  /** One install run at a time; `version` is the label shown meanwhile. Tells whether it worked. */
  run: (version: string, install: () => Promise<InstallResult>, instance?: string) => Promise<boolean>;
  setProgress: (p: DownloadProgress) => void;
  /** Rust says the install run has ended. */
  finished: () => void;
}

export const useDownloads = create<DownloadState>()((set, get) => ({
  running: false,
  version: null,
  instance: null,
  progress: null,
  result: null,
  error: null,
  cancelled: false,
  stop: false,
  start: async (version) => {
    await get().run(version, () => installVersion(version));
  },
  startInstance: (id, label) => {
    const install = async () => {
      const result = await installInstance(id);
      useGame.getState().onInstalled(id);
      return result;
    };
    return get().run(label, install, id);
  },
  startInstances: async (list) => {
    if (get().running) return false;
    set({ stop: false });
    let failed: Pick<DownloadState, 'version' | 'instance' | 'error'> | null = null;
    for (const { id, name } of list) {
      await get().startInstance(id, name);
      const { cancelled, stop, version, instance, error } = get();
      if (cancelled) return false;
      // Clicked just when this one was finished: Rust had nothing to stop any more.
      if (stop) {
        set({ cancelled: true, result: null, error: null });
        return false;
      }
      if (error == null) continue;
      // Deleted before it was its turn: nothing to load for it.
      if (isCommandError(error) && error.code === 'INSTANCE_NOT_FOUND') {
        set({ error: null });
        continue;
      }
      failed ??= { version, instance, error };
      if (isCommandError(error) && error.code === 'network') break;
    }
    if (failed) set({ ...failed, result: null });
    return failed === null;
  },
  run: async (version, install, instance) => {
    const result = await get().work(version, install, instance);
    if (result === null) return false;
    set({ result });
    return true;
  },
  work: async (version, load, instance) => {
    if (get().running) return null;
    set({ running: true, version, instance: instance ?? null, progress: null, result: null, error: null, cancelled: false });
    try {
      const answer = await load();
      set({ running: false });
      return answer;
    } catch (e) {
      // „busy“ (z. B. nach einem Neuladen der Oberfläche während eines Downloads) wird als
      // Fehler gezeigt; die Oberfläche bietet dann trotzdem „Abbrechen“ an.
      if (isCommandError(e) && e.code === 'cancelled') set({ running: false, cancelled: true });
      else set({ running: false, error: e });
      return null;
    }
  },
  cancel: () => {
    set({ stop: true });
    cancelInstall().catch(() => undefined);
    // Ein „busy“-Hinweis (verwaister Lauf nach Neuladen) ist mit dem Abbrechen erledigt.
    if (!get().running) set({ error: null });
  },
  setProgress: (progress) => set({ progress }),
  finished: () => {
    // Orphaned run (UI was reloaded meanwhile) is over: clear the "busy" note.
    const { running, error } = get();
    if (!running && isCommandError(error) && error.code === 'busy') set({ error: null });
  },
}));
