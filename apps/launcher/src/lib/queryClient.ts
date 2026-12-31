import { focusManager, QueryClient, type QueryKey } from '@tanstack/react-query';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { isTauri } from './tauri';

// Every call is answered by the Rust side on this computer. By default react-query would hold all of
// them back while the system reports no network, even the list of the instances.
const networkMode = 'always';

export const createQueryClient = () =>
  new QueryClient({
    defaultOptions: {
      // What Rust could not load without a network is asked for again once there is one.
      queries: { retry: 1, refetchOnWindowFocus: false, refetchOnReconnect: true, networkMode },
      mutations: { networkMode },
    },
  });

/**
 * Neu lesen, weil Rust eine Änderung meldet. Ist die allererste Antwort noch unterwegs, gäbe sich react-query
 * mit ihr zufrieden, obwohl sie schon veraltet sein kann: Die wird darum verworfen.
 */
export async function reread(client: QueryClient, queryKey: QueryKey): Promise<void> {
  await client.cancelQueries({ queryKey, predicate: (q) => q.state.data === undefined });
  await client.invalidateQueries({ queryKey });
}

/**
 * Abfragen im Takt (`refetchInterval`) ruhen, solange man das Fenster nicht sieht. Unter Windows
 * erfährt die Seite selbst aber nicht, dass es minimiert oder im Tray ist: Das weiß nur Tauri.
 */
export function watchWindow(): void {
  if (!isTauri()) return;
  focusManager.setEventListener((setVisible) => {
    const win = getCurrentWindow();
    let newest = 0;
    const check = async () => {
      const mine = ++newest;
      let visible = document.visibilityState !== 'hidden';
      if (visible) {
        const [minimized, shown] = await Promise.all([win.isMinimized(), win.isVisible()]);
        visible = shown && !minimized;
      }
      if (mine === newest) setVisible(visible);
    };
    const onChange = () => void check().catch(() => undefined);
    document.addEventListener('visibilitychange', onChange);
    const offs = [win.onResized(onChange), win.onFocusChanged(onChange)];
    // Verschwindet das Fenster im Tray, während ein anderes vorn ist, gibt es kein Ereignis.
    const timer = setInterval(onChange, 30_000);
    onChange();
    return () => {
      clearInterval(timer);
      document.removeEventListener('visibilitychange', onChange);
      for (const off of offs) void off.then((stop) => stop()).catch(() => undefined);
    };
  });
}
