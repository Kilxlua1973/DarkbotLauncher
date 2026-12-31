// Kurze Meldungen unten im Fenster („… ist im Papierkorb. Rückgängig“). Die letzten stehen danach noch
// unter der Glocke, mit ihrem Knopf. Nur für diesen Lauf, nichts davon wird gespeichert.
import { create } from 'zustand';

export interface Notice {
  id: number;
  text: string;
  bad: boolean;
  /** Etwas dauert noch: Die Meldung bleibt, bis `done` sie wegnimmt. */
  busy: boolean;
  /** Unix-Sekunden */
  at: number;
  /** Macht rückgängig, was die Meldung sagt. */
  undo?: () => Promise<unknown>;
}

type More = Partial<Pick<Notice, 'bad' | 'busy' | 'undo'>>;

interface NoticesState {
  /** Die neueste zuerst. */
  list: Notice[];
  /** Diese stehen gerade unten im Fenster. */
  shown: number[];
  /** Neu, seit die Glocke zuletzt offen war. */
  unread: number;
  /** Antwort: ihre Nummer. */
  add: (text: string, more?: More) => number;
  /** Fertig: Die Meldung verschwindet ganz. */
  done: (id: number) => void;
  hide: (id: number) => void;
  /** Der Knopf wurde benutzt: Es gibt nichts mehr rückgängig zu machen. */
  used: (id: number) => void;
  read: () => void;
  clear: () => void;
}

const KEPT = 30;
let next = 1;

export const useNotices = create<NoticesState>()((set) => ({
  list: [],
  shown: [],
  unread: 0,
  add: (text, { bad = false, busy = false, undo } = {}) => {
    const notice: Notice = { id: next++, text, bad, busy, at: Math.floor(Date.now() / 1000), undo };
    set((s) => ({
      list: [notice, ...s.list].slice(0, KEPT),
      // Höchstens drei auf einmal; was noch dauert, wird nicht verdrängt.
      shown: [...s.shown.filter((id) => s.list.some((n) => n.id === id && n.busy)), ...s.shown.filter((id) => !s.list.some((n) => n.id === id && n.busy)).slice(-2), notice.id],
      unread: s.unread + (busy ? 0 : 1),
    }));
    return notice.id;
  },
  done: (id) => set((s) => ({ shown: s.shown.filter((n) => n !== id), list: s.list.filter((n) => n.id !== id) })),
  hide: (id) => set((s) => ({ shown: s.shown.filter((n) => n !== id) })),
  used: (id) =>
    set((s) => ({ shown: s.shown.filter((n) => n !== id), list: s.list.map((n) => (n.id === id ? { ...n, undo: undefined } : n)) })),
  read: () => set({ unread: 0 }),
  clear: () => set((s) => ({ list: s.list.filter((n) => n.busy), shown: s.shown.filter((id) => s.list.some((n) => n.id === id && n.busy)), unread: 0 })),
}));

export const notify = (text: string, more?: More) => useNotices.getState().add(text, more);

/** Solange `work` läuft, steht `text` unten im Fenster. */
export async function whileBusy<T>(text: string, work: () => Promise<T>): Promise<T> {
  const id = notify(text, { busy: true });
  try {
    return await work();
  } finally {
    useNotices.getState().done(id);
  }
}
