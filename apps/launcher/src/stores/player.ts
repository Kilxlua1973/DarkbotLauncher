// „Spielen“ heißt spielen: Was fehlt, wird zuerst geladen. Ohne Instanz entsteht eine mit der neuesten
// Version. Global wie der Download, damit es nach einem Seitenwechsel weitergeht.
import { create } from 'zustand';
import { createInstance, needsFiles, type InstanceView, type LaunchTarget } from '../lib/game';
import { listVersions } from '../lib/versions';
import { useDownloads } from './downloads';
import { useGame } from './game';

interface PlayerState {
  /** Clicked, but nothing loads or starts yet: the instance that is looked at, or `new` while the
   * first one is created. */
  pending: string | null;
  /** Why the first instance could not be created. */
  error: unknown;
  /** Loads what is missing and starts the instance; `target`: directly into a world or onto a
   * server, only this time. */
  play: (inst: Pick<InstanceView, 'id' | 'name'>, target?: LaunchTarget) => Promise<void>;
  /** Creates an instance with the newest version and plays it. */
  playNewest: () => Promise<void>;
}

export const usePlayer = create<PlayerState>()((set, get) => {
  const busy = () => get().pending !== null || useDownloads.getState().running;
  return {
    pending: null,
    error: null,
    play: async ({ id, name }, target) => {
      if (busy()) return;
      set({ pending: id, error: null });
      useGame.getState().clearError(id);
      // Whatever else is wrong with it, the start itself tells.
      const missing = await needsFiles(id).catch(() => false);
      set({ pending: null });
      if (missing) {
        // An error or "Cancel" is shown where the progress was.
        if (!(await useDownloads.getState().startInstance(id, name))) return;
        useDownloads.setState({ result: null });
      }
      await useGame.getState().launch(id, target);
    },
    playNewest: async () => {
      if (busy()) return;
      set({ pending: 'new', error: null });
      let inst: InstanceView | null = null;
      try {
        const version = (await listVersions(false, false))?.latestRelease;
        if (version) inst = await createInstance(`Minecraft ${version}`, version);
      } catch (error) {
        set({ error });
      }
      set({ pending: null });
      if (inst) await get().play(inst);
    },
  };
});
