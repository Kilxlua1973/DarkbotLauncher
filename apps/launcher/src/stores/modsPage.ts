// Suche und Filter der Seite „Mods“. Global: Wer kurz ein Profil ansieht, findet sie danach wieder so vor.
import { create } from 'zustand';
import type { ProjectKind, SearchQuery } from '../lib/content';

interface ModsPageState extends Pick<SearchQuery, 'text' | 'categories' | 'side' | 'sort'> {
  kind: ProjectKind;
  /** Für Modpacks und wenn nicht nur Passendes gezeigt wird. Leer: alle. */
  version: string;
  loader: string;
  /** Nur, was zum gewählten Profil passt. */
  fitting: boolean;
  set: (change: Partial<Omit<ModsPageState, 'set'>>) => void;
}

export const useModsPage = create<ModsPageState>()((set) => ({
  kind: 'mod',
  text: '',
  categories: [],
  side: null,
  sort: 'relevance',
  version: '',
  loader: '',
  fitting: true,
  set: (change) => set(change),
}));
