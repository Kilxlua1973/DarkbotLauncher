// Welche Seite ist offen? Ein eigener kleiner Store reicht, ein Router lohnt sich erst später.
import { create } from 'zustand';

/** Nur Seiten, auf denen es etwas zu tun gibt. */
export const PAGES = ['home', 'instances', 'darkbot', 'settings'] as const;
export type PageId = (typeof PAGES)[number];

interface NavState {
  page: PageId;
  /** Die Seite davor: Dorthin führt „Schließen“ in den Einstellungen. */
  previous: PageId;
  go: (p: PageId) => void;
}

export const useNav = create<NavState>()((set) => ({
  page: 'home',
  previous: 'home',
  go: (page) => set((s) => (s.page === page ? s : { page, previous: s.page })),
}));
