// Running games and their logs, per instance. Global, so a page change keeps the live log.
import { create } from 'zustand';
import { isCommandError } from '../lib/accounts';
import { endedBadly, launchGame, REPAIRABLE, stopGame, type Finding, type GameExit, type GameStatus, type LaunchTarget, type LogLine } from '../lib/game';

/** Lines kept per instance in the window (the full log is in the log file). */
export const MAX_LINES = 5000;

export interface GameSlot {
  status: GameStatus | 'idle';
  offline: boolean;
  /** Unix seconds: when the game began to run. */
  since?: number | null;
  lines: LogLine[];
  exit: GameExit | null;
  /** Error of the start itself (before the game ran). */
  error: unknown;
}

const empty = (): GameSlot => ({ status: 'idle', offline: false, since: null, lines: [], exit: null, error: null });

interface GameState {
  slots: Record<string, GameSlot>;
  /** The instance the list has to scroll to. */
  reveal: string | null;
  /** An error that belongs to no instance in the list. */
  problem: unknown;
  /** `target`: directly into this world or onto this server, only this time. */
  launch: (id: string, target?: LaunchTarget) => Promise<void>;
  stop: (id: string) => void;
  onLog: (id: string, lines: LogLine[]) => void;
  onStatus: (id: string, status: GameStatus, offline: boolean) => void;
  onExited: (e: GameExit) => void;
  /** An error the player cannot have seen yet (a start from the tray or a shortcut, a copy whose
   * page was closed): the list shows it, with its instance if there is one. */
  showError: (id: string | null, error: unknown) => void;
  /** Everything the instance needs is there now: an error about missing files is over. */
  onInstalled: (id: string) => void;
  /** The last start's error is over: the settings were saved, or it is played again. */
  clearError: (id: string) => void;
  markRunning: (ids: string[]) => void;
}

const slotOf = (s: GameState, id: string) => s.slots[id] ?? empty();
const repairable = (e: unknown) => isCommandError(e) && REPAIRABLE.includes(e.code);

/** Takes the error of the last start away if it is `over`. A crash stays readable. */
const without = (s: GameState, id: string, over: (e: unknown) => boolean) => {
  const slot = s.slots[id];
  if (!slot) return s;
  const error = over(slot.error) ? null : slot.error;
  const exit = slot.exit?.error && over(slot.exit.error) ? null : slot.exit;
  return { slots: { ...s.slots, [id]: { ...slot, error, exit } } };
};

export const useGame = create<GameState>()((set, get) => ({
  slots: {},
  reveal: null,
  problem: null,
  launch: async (id, target) => {
    const cur = slotOf(get(), id);
    if (cur.status !== 'idle') return;
    // A new start begins with an empty log.
    set((s) => ({ slots: { ...s.slots, [id]: { ...empty(), status: 'preparing' } } }));
    try {
      await launchGame(id, target);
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
      // Every start begins with "preparing", also one from the tray: nothing of the last one stays.
      // It can come after the answer that this start has failed; then its end follows right away
      // and brings the error back (events keep their order).
      const slot = status === 'preparing' ? empty() : slotOf(s, id);
      const since = status === 'running' ? (slot.since ?? Math.floor(Date.now() / 1000)) : null;
      return { slots: { ...s.slots, [id]: { ...slot, status, offline, since } } };
    }),
  onExited: (e) =>
    set((s) => ({
      ...(endedBadly(e) ? { reveal: e.instanceId } : {}),
      slots: { ...s.slots, [e.instanceId]: { ...slotOf(s, e.instanceId), status: 'idle', since: null, exit: e, error: e.error } },
    })),
  showError: (id, error) =>
    set((s) =>
      id === null ? { problem: error } : { reveal: id, slots: { ...s.slots, [id]: { ...slotOf(s, id), error } } },
    ),
  onInstalled: (id) => set((s) => without(s, id, repairable)),
  clearError: (id) => set((s) => without(s, id, () => true)),
  markRunning: (ids) =>
    set((s) => {
      const slots = { ...s.slots };
      for (const id of ids) {
        const slot = slots[id] ?? empty();
        // What the events told is newer than this answer: a start that goes on, or its end.
        if (slot.status === 'idle' && !slot.exit) slots[id] = { ...slot, status: 'running' };
      }
      return { slots };
    }),
}));

export function findingsOf(slot: GameSlot | undefined): Finding[] {
  return slot?.exit?.findings ?? [];
}
