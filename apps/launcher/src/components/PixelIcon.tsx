// Eigene 8×8-Pixel-Icons für die Sidebar, passend zum Logo.
import type { PageId } from '../stores/navigation';

const ICONS: Record<PageId, string> = {
  home: 'M3 0h2v1H3z M2 1h4v1H2z M1 2h6v1H1z M0 3h8v1H0z M1 4h6v4H5V5H3v3H1z',
  instances: 'M0 0h3v3H0z M5 0h3v3H5z M0 5h3v3H0z M5 5h3v3H5z',
  darkbot: 'M3 0h2v2H3z M0 2h8v6H0z M2 4h1v2H2z M5 4h1v2H5z',
  settings: 'M3 0h2v1h1v1h1v1h1v2H7v1H6v1H5v1H3V7H2V6H1V5H0V3h1V2h1V1h1z M3 3h2v2H3z',
};

export function PixelIcon({ name, size = 16 }: { name: PageId; size?: number }) {
  return (
    <svg viewBox="0 0 8 8" width={size} height={size} shapeRendering="crispEdges" aria-hidden="true" className="pixelated shrink-0">
      <path d={ICONS[name]} fill="currentColor" fillRule="evenodd" />
    </svg>
  );
}
