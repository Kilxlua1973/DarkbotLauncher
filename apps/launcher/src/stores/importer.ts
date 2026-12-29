// The running import from other launchers. Kept globally: it goes on in Rust when the page is
// changed or the window is reloaded, so progress and result come as events (App.tsx).
import { create } from 'zustand';
import { cancelImport, runImport, type ImportProgress, type ImportResult } from '../lib/importer';

interface ImporterState {
  running: boolean;
  progress: ImportProgress | null;
  result: ImportResult | null;
  error: unknown;
  start: (ids: string[]) => Promise<void>;
  cancel: () => void;
  onProgress: (p: ImportProgress) => void;
  onFinished: (r: ImportResult) => void;
}

export const useImporter = create<ImporterState>()((set, get) => ({
  running: false,
  progress: null,
  result: null,
  error: null,
  start: async (ids) => {
    if (get().running) return;
    set({ running: true, progress: null, result: null, error: null });
    try {
      await runImport(ids);
    } catch (error) {
      set({ running: false, progress: null, error });
    }
  },
  cancel: () => void cancelImport().catch(() => undefined),
  onProgress: (progress) => set({ running: true, progress, result: null, error: null }),
  onFinished: (result) => set({ running: false, progress: null, result }),
}));
