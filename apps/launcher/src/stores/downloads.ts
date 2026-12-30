// Laufender Download, global gehalten: Er überlebt einen Seitenwechsel (die Rust-Seite lädt
// ja auch weiter). Fortschritt kommt über ein Ereignis, das App.tsx einmal anmeldet.
import { create } from 'zustand';
import { isCommandError } from '../lib/accounts';
import { cancelInstall, installInstance, installVersion, type DownloadProgress, type InstallResult } from '../lib/versions';
import { useGame } from './game';

interface DownloadState {
  running: boolean;
  version: string | null;
  progress: DownloadProgress | null;
  result: InstallResult | null;
  error: unknown;
  cancelled: boolean;
  /** "Cancel" was clicked during {@link startInstances}. */
  stop: boolean;
  start: (version: string) => Promise<void>;
  /** Installs what an instance needs (with its mod loader); `label` is shown meanwhile. */
  startInstance: (id: string, label: string) => Promise<void>;
  /** Several one after the other. One that fails does not stop the rest, its error is shown at the
   * end. Tells whether all of them are ready. */
  startInstances: (list: { id: string; name: string }[]) => Promise<boolean>;
  cancel: () => void;
  /** One install run at a time; `version` is the label shown meanwhile. */
  run: (version: string, install: () => Promise<InstallResult>) => Promise<void>;
  setProgress: (p: DownloadProgress) => void;
  /** Rust says the install run has ended. */
  finished: () => void;
}

export const useDownloads = create<DownloadState>()((set, get) => ({
  running: false,
  version: null,
  progress: null,
  result: null,
  error: null,
  cancelled: false,
  stop: false,
  start: (version) => get().run(version, () => installVersion(version)),
  startInstance: async (id, label) => {
    await get().run(label, async () => {
      const result = await installInstance(id);
      useGame.getState().onInstalled(id);
      return result;
    });
  },
  startInstances: async (list) => {
    if (get().running) return false;
    set({ stop: false });
    let failed: Pick<DownloadState, 'version' | 'error'> | null = null;
    for (const { id, name } of list) {
      await get().startInstance(id, name);
      const { cancelled, stop, version, error } = get();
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
      failed ??= { version, error };
      if (isCommandError(error) && error.code === 'network') break;
    }
    if (failed) set({ ...failed, result: null });
    return failed === null;
  },
  run: async (version, install) => {
    if (get().running) return;
    set({ running: true, version, progress: null, result: null, error: null, cancelled: false });
    try {
      const result = await install();
      set({ result });
    } catch (e) {
      // „busy“ (z. B. nach einem Neuladen der Oberfläche während eines Downloads) wird als
      // Fehler gezeigt; die Oberfläche bietet dann trotzdem „Abbrechen“ an.
      if (isCommandError(e) && e.code === 'cancelled') set({ cancelled: true });
      else set({ error: e });
    }
    set({ running: false });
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
