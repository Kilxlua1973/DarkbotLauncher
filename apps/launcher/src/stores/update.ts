// Launcher updates, once for the whole app. „Aktualisieren“ is a single click: it loads what is
// still missing, installs and restarts.
import { create } from 'zustand';
import { checkForUpdate, installUpdate, type UpdateStatus } from '../lib/updater';
import { useGame } from './game';

interface UpdateState {
  status: UpdateStatus;
  /** The new version, also while it is looked for again or after an error. */
  version: string | null;
  /** Clicked: installs as soon as everything is loaded. */
  wanted: boolean;
  /** „Später“ applies to this version; a newer one shows again. */
  hiddenFor: string | null;
  error: unknown;
  onStatus: (status: UpdateStatus) => void;
  update: () => Promise<void>;
  later: () => void;
}

export const gameRuns = ({ slots }: Pick<ReturnType<typeof useGame.getState>, 'slots'>) => Object.values(slots).some((s) => s.status !== 'idle');

export const useUpdate = create<UpdateState>()((set, get) => {
  const load = async () => {
    try {
      // Already loading in the background: then this does nothing, and `onStatus` goes on.
      await checkForUpdate(true);
    } catch (error) {
      set({ wanted: false, error });
    }
  };
  const install = async () => {
    // A game was started while the update was loading: the note stays, for another click.
    if (gameRuns(useGame.getState())) return set({ wanted: false });
    try {
      await installUpdate();
    } catch (error) {
      set({ wanted: false, error });
    }
  };
  return {
    status: { state: 'idle' },
    version: null,
    wanted: false,
    hiddenFor: null,
    error: null,
    onStatus: (status) => {
      set({ status });
      if ('version' in status) set({ version: status.version });
      if (status.state === 'upToDate') set({ version: null, wanted: false });
      if (!get().wanted) return;
      if (status.state === 'ready') void install();
      // Clicked during a check that only looks.
      if (status.state === 'available') void load();
      if (status.state === 'error') set({ wanted: false, error: { code: 'UPDATE_FAILED', message: status.message } });
    },
    update: async () => {
      if (get().wanted) return;
      set({ wanted: true, hiddenFor: null, error: null });
      return get().status.state === 'ready' ? install() : load();
    },
    later: () => set((s) => ({ hiddenFor: s.version, error: null })),
  };
});
