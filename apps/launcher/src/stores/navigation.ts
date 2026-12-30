// Welche Seite ist offen? Ein eigener kleiner Store reicht, ein Router lohnt sich erst später.
import { create } from 'zustand';

export const PAGES = ['home', 'instances', 'darkbot', 'mods', 'worlds', 'cosmetics', 'friends', 'servers', 'settings', 'owner'] as const;
export type PageId = (typeof PAGES)[number];

interface NavState {
  page: PageId;
  go: (p: PageId) => void;
}

export const useNav = create<NavState>()((set) => ({ page: 'home', go: (page) => set({ page }) }));
