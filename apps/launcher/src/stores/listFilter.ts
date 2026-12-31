// Suche, Sortierung und Filter der Profilliste. Global: Nach einem Blick auf eine andere Seite steht
// alles noch so da. Über einen Neustart hinweg bleibt nur die Sortierung.
import { create } from 'zustand';
import { createJSONStorage, persist } from 'zustand/middleware';
import { SORTS, type Filter, type Sort } from '../lib/profiles';

interface ListFilterState extends Filter {
  set: (change: Partial<Filter>) => void;
}

const isSort = (v: unknown): v is Sort => (SORTS as readonly unknown[]).includes(v);

export const useListFilter = create<ListFilterState>()(
  persist(
    (set) => ({ query: '', sort: 'recent', version: '', loader: '', group: 'all', set: (change) => set(change) }),
    {
      name: 'dbl-profile-list',
      storage: createJSONStorage(() => localStorage),
      partialize: ({ sort }) => ({ sort }),
      merge: (saved, current) => {
        const sort = (saved as { sort?: unknown } | undefined)?.sort;
        return isSort(sort) ? { ...current, sort } : current;
      },
    },
  ),
);
