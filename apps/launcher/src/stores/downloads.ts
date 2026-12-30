// Laufender Download, global gehalten: Er überlebt einen Seitenwechsel (die Rust-Seite lädt
// ja auch weiter). Fortschritt kommt über ein Ereignis, das App.tsx einmal anmeldet.
import { create } from 'zustand';
import { isCommandError } from '../lib/accounts';
import { cancelInstall, installInstance, installVersion, type DownloadProgress, type InstallResult } from '../lib/versions';

interface DownloadState {
  running: boolean;
  version: string | null;
  progress: DownloadProgress | null;
  result: InstallResult | null;
  error: unknown;
  cancelled: boolean;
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
  start: (version) => get().run(version, () => installVersion(version)),
  startInstance: (id, label) => get().run(label, () => installInstance(id)),
  startInstances: async (list) => {
    if (get().running) return false;
    let failed: Pick<DownloadState, 'version' | 'error'> | null = null;
    for (const { id, name } of list) {
      await get().startInstance(id, name);
      const { cancelled, version, error } = get();
      if (cancelled) return false;
      if (error == null) continue;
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
