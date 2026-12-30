// The running import from other launchers. Kept globally: it goes on in Rust when the page is
// changed or the window is reloaded, so progress and result come as events (App.tsx).
import { create } from 'zustand';
import { cancelImport, runImport, type ImportProgress, type ImportResult } from '../lib/importer';

interface ImporterState {
  running: boolean;
  /** Asked to stop; what was begun is still being removed. */
  cancelling: boolean;
  progress: ImportProgress | null;
  result: ImportResult | null;
  /** The game files for everything in `result` were loaded. */
  filesReady: boolean;
  error: unknown;
  start: (ids: string[], link: boolean) => Promise<void>;
  cancel: () => void;
  onProgress: (p: ImportProgress) => void;
  onFinished: (r: ImportResult) => void;
}

export const useImporter = create<ImporterState>()((set, get) => ({
  running: false,
  cancelling: false,
  progress: null,
  result: null,
  filesReady: false,
  error: null,
  start: async (ids, link) => {
    if (get().running) return;
    set({ running: true, cancelling: false, progress: null, result: null, error: null });
    try {
      await runImport(ids, link);
    } catch (error) {
      set({ running: false, progress: null, error });
    }
  },
  cancel: () => {
    set({ cancelling: true });
    cancelImport().catch(() => set({ cancelling: false }));
  },
  onProgress: (progress) => set({ running: true, progress, result: null, error: null }),
  onFinished: (result) => set({ running: false, cancelling: false, progress: null, result, filesReady: false }),
}));
