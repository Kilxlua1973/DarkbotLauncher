// Welche Seite ist offen? Ein eigener kleiner Store reicht, mit „Zurück“ und „Vor“ wie im Browser.
import { create } from 'zustand';

/** Die Seiten in der Leiste. Nur solche, auf denen es etwas zu tun gibt. */
export const PAGES = ['home', 'instances', 'mods', 'skins', 'capes', 'darkbot', 'settings'] as const;
export type PageId = (typeof PAGES)[number] | 'profile' | 'gallery';

export const PROFILE_TABS = ['mods', 'packs', 'shaders', 'datapacks', 'worlds', 'shots', 'logs', 'files'] as const;
export type ProfileTab = (typeof PROFILE_TABS)[number];

export interface Place {
  page: PageId;
  /** Zur Seite `profile`: welches Profil und welcher Reiter. Bei `mods`: wohin eingebaut wird. */
  profile: string | null;
  tab: ProfileTab;
}

interface NavState extends Place {
  past: Place[];
  future: Place[];
  go: (page: PageId, to?: { profile?: string; tab?: ProfileTab }) => void;
  back: () => void;
  forward: () => void;
}

/** So weit merkt sich der Launcher den Weg. */
const KEPT = 30;
const here = ({ page, profile, tab }: Place): Place => ({ page, profile, tab });

export const useNav = create<NavState>()((set) => ({
  page: 'home',
  profile: null,
  tab: 'mods',
  past: [],
  future: [],
  go: (page, to = {}) =>
    set((s) => {
      const profile = page === 'profile' ? (to.profile ?? s.profile) : page === 'mods' ? (to.profile ?? null) : null;
      const same = s.page === page && s.profile === profile;
      const next: Place = { page, profile, tab: to.tab ?? (same ? s.tab : 'mods') };
      if (same && next.tab === s.tab) return s;
      // Ein anderer Reiter ist kein neuer Ort: „Zurück“ führt zur Seite davor.
      if (same) return next;
      return { ...next, past: [...s.past, here(s)].slice(-KEPT), future: [] };
    }),
  back: () =>
    set((s) => {
      const place = s.past.at(-1);
      return place ? { ...place, past: s.past.slice(0, -1), future: [here(s), ...s.future] } : s;
    }),
  forward: () =>
    set((s) => {
      const [place, ...future] = s.future;
      return place ? { ...place, past: [...s.past, here(s)], future } : s;
    }),
}));

/** Die Seite in der Leiste, zu der die offene gehört. */
export const areaOf = (page: PageId): (typeof PAGES)[number] | null => (page === 'profile' ? 'instances' : page === 'gallery' ? null : page);
