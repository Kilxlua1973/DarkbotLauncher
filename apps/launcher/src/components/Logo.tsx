// Das Darkbot-Logo (16×16-Pixelraster). Koordinaten exakt aus branding/logo.svg.
// Einziger Unterschied für die Animation: Der cyanfarbene Pfad ist in Antenne und Augen
// aufgeteilt (gleiche Rechtecke, gleiches Bild), damit beides getrennt animiert werden kann.
// Zum Blinzeln wird kurz eine geschlossene Augenreihe gezeigt (nur während der Animation).

interface LogoProps {
  size?: number;
  /** Augen blinzeln, Antenne leuchtet. Respektiert „Weniger Bewegung“ (CSS). */
  animated?: boolean;
  title?: string;
  className?: string;
}

export function Logo({ size = 64, animated = false, title = 'Darkbot Launcher', className }: LogoProps) {
  return (
    <svg
      viewBox="0 0 16 16"
      shapeRendering="crispEdges"
      xmlns="http://www.w3.org/2000/svg"
      width={size}
      height={size}
      role="img"
      aria-label={title}
      className={['dbl-logo', 'pixelated', animated ? 'dbl-logo--animated' : '', className ?? ''].join(' ').trim()}
    >
      <path fill="#7C3AED" d="M2 4h12v8H2z M3 12h10v1H3z" />
      <path fill="#A78BFA" d="M3 3h10v1H3z" />
      <path fill="#5B21B6" d="M1 6h1v3H1z M14 6h1v3h-1z M5 13h6v1H5z M7 2h2v1H7z" />
      <path fill="#0B0A12" d="M4 5h8v6H4z" />
      <path className="dbl-logo__antenna" fill="#22D3EE" d="M7 1h2v1H7z" />
      <path className="dbl-logo__eyes" fill="#22D3EE" d="M5 6h1v2H5z M6 7h1v1H6z M10 6h1v2h-1z M9 7h1v1H9z" />
      {animated && <path className="dbl-logo__eyes-closed" fill="#22D3EE" d="M5 7h2v1H5z M9 7h2v1H9z" />}
      <path fill="#22D3EE" fillOpacity="0.5" d="M6 9h4v1H6z" />
    </svg>
  );
}
