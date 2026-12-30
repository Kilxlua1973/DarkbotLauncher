// Eigene 8×8-Pixel-Icons für die Sidebar, passend zum Logo.
import type { PageId } from '../stores/navigation';

const ICONS: Record<PageId, string> = {
  home: 'M3 0h2v1H3z M2 1h4v1H2z M1 2h6v1H1z M0 3h8v1H0z M1 4h6v4H5V5H3v3H1z',
  instances: 'M0 0h3v3H0z M5 0h3v3H5z M0 5h3v3H0z M5 5h3v3H5z',
  darkbot: 'M3 0h2v2H3z M0 2h8v6H0z M2 4h1v2H2z M5 4h1v2H5z',
  mods: 'M0 2h3V0h2v2h3v6H0z',
  worlds: 'M2 0h4v1H2z M1 1h6v1H1z M0 2h8v4H0z M1 6h6v1H1z M2 7h4v1H2z',
  cosmetics: 'M0 1h2V0h4v1h2v3H6v4H2V4H0z',
  friends: 'M1 0h2v2H1z M5 0h2v2H5z M0 3h4v3H0z M4 3h4v3H4z',
  servers: 'M0 0h8v3H0z M0 4h8v3H0z',
  settings: 'M3 0h2v1h1v1h1v1h1v2H7v1H6v1H5v1H3V7H2V6H1V5H0V3h1V2h1V1h1z M3 3h2v2H3z',
  owner: 'M0 1h1v1h1v1h1V1h2v2h1V2h1V1h1v6H0z',
};

export function PixelIcon({ name, size = 16 }: { name: PageId; size?: number }) {
  return (
    <svg viewBox="0 0 8 8" width={size} height={size} shapeRendering="crispEdges" aria-hidden="true" className="pixelated shrink-0">
      <path d={ICONS[name]} fill="currentColor" fillRule="evenodd" />
    </svg>
  );
}
