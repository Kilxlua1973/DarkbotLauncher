// Rolle beim DarkBot-Konto. Gesetzt und wieder genommen wird sie nur in App.tsx (`useDarkbot`).
//
// Sicherheitsregel: Die Rolle kommt AUSSCHLIESSLICH aus einer Antwort des Servers. Der Launcher
// rät nie selbst (nicht über den Namen, nicht über eine UUID im Code). Ohne bestätigte Rolle
// gilt „user“. Auch wenn jemand diesen Wert lokal verändert, prüft der Server jede Anfrage selbst;
// er würde dann nur einen Menüpunkt sehen, dessen Aktionen alle abgelehnt werden.
import { create } from 'zustand';

export type Role = 'user' | 'moderator' | 'admin' | 'owner';

interface SessionState {
  /** Vom Server bestätigte Rolle, `null` = keine Sitzung. */
  confirmedRole: Role | null;
  setConfirmedRole: (r: Role | null) => void;
}

export const useSession = create<SessionState>()((set) => ({
  confirmedRole: null,
  setConfirmedRole: (confirmedRole) => set({ confirmedRole }),
}));

export const isOwner = (r: Role | null) => r === 'owner';
