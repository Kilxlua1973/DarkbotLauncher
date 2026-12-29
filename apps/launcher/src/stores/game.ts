// Running games and their logs, per instance. Global, so a page change keeps the live log.
import { create } from 'zustand';
import { isCommandError } from '../lib/accounts';
import { launchGame, stopGame, type Finding, type GameExit, type GameStatus, type LogLine } from '../lib/game';

/** Lines kept per instance in the window (the full log is in the log file). */
export const MAX_LINES = 5000;

export interface GameSlot {
  status: GameStatus | 'idle';
  offline: boolean;
  lines: LogLine[];
  exit: GameExit | null;
  /** Error of the start itself (before the game ran). */
  error: unknown;
}

const empty = (): GameSlot => ({ status: 'idle', offline: false, lines: [], exit: null, error: null });

interface GameState {
  slots: Record<string, GameSlot>;
  /** The instance whose log is shown. */
  selected: string | null;
  select: (id: string) => void;
  launch: (id: string) => Promise<void>;
  stop: (id: string) => void;
  onLog: (id: string, lines: LogLine[]) => void;
  onStatus: (id: string, status: GameStatus, offline: boolean) => void;
  onExited: (e: GameExit) => void;
  markRunning: (ids: string[]) => void;
}

const slotOf = (s: GameState, id: string) => s.slots[id] ?? empty();

export const useGame = create<GameState>()((set, get) => ({
  slots: {},
  selected: null,
  select: (id) => set({ selected: id }),
  launch: async (id) => {
    const cur = slotOf(get(), id);
    if (cur.status !== 'idle') return;
    // A new start begins with an empty log.
    set((s) => ({ selected: id, slots: { ...s.slots, [id]: { ...empty(), status: 'preparing' } } }));
    try {
      await launchGame(id);
    } catch (error) {
      // "Cancel" during the preparation is no error.
      const cancelled = isCommandError(error) && error.code === 'cancelled';
      set((s) => ({ slots: { ...s.slots, [id]: { ...slotOf(s, id), status: 'idle', error: cancelled ? null : error } } }));
    }
  },
  stop: (id) => {
    stopGame(id).catch(() => undefined);
  },
  onLog: (id, lines) =>
    set((s) => {
      const slot = slotOf(s, id);
      const all = slot.lines.concat(lines);
      return { slots: { ...s.slots, [id]: { ...slot, lines: all.length > MAX_LINES ? all.slice(-MAX_LINES) : all } } };
    }),
  onStatus: (id, status, offline) =>
    set((s) => {
      const slot = slotOf(s, id);
      // A late status after the start already failed must not bring "preparing" back.
      if (slot.status === 'idle' && slot.error != null) return s;
      return { slots: { ...s.slots, [id]: { ...slot, status, offline } } };
    }),
  onExited: (e) =>
    set((s) => ({ slots: { ...s.slots, [e.instanceId]: { ...slotOf(s, e.instanceId), status: 'idle', exit: e } } })),
  markRunning: (ids) =>
    set((s) => {
      const slots = { ...s.slots };
      for (const id of ids) slots[id] = { ...(slots[id] ?? empty()), status: 'running' };
      return { slots };
    }),
}));

export function findingsOf(slot: GameSlot | undefined): Finding[] {
  return slot?.exit?.findings ?? [];
}
