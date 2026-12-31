// Hintergrund der Startseite: unsere Welt oder ein eigenes Bild, davor Funken oder Schnee.
import type { CSSProperties } from 'react';
import world from '../assets/welt-1280.webp';
import { backgroundPicture } from '../lib/pictures';
import { useGame } from '../stores/game';
import { useSettings } from '../stores/settings';

/** Verteilt wie gewürfelt, aber bei jedem Öffnen gleich. */
const FLAKES = Array.from({ length: 22 }, (_, n) => {
  const at = (step: number) => ((n + 1) * step) % 1;
  return {
    left: `${(at(0.618) * 100).toFixed(1)}%`,
    '--weg': `${((at(0.377) - 0.5) * 12).toFixed(1)}em`,
    '--gross': (2 + Math.floor(at(0.733) * 3)).toString(),
    animationDuration: `${(9 + at(0.414) * 10).toFixed(1)}s`,
    animationDelay: `${(-at(0.854) * 19).toFixed(1)}s`,
  } as CSSProperties;
});

export function Backdrop() {
  const { effect, background } = useSettings((s) => s.appearance);
  const reduced = useSettings((s) => s.reducedMotion);
  // Während ein Spiel läuft, bekommt es die ganze Leistung.
  const playing = useGame((s) => Object.values(s.slots).some((slot) => slot.status === 'running'));
  const picture = backgroundPicture(background) ?? world;
  return (
    <div aria-hidden="true" className="dbl-backdrop">
      <div className="dbl-backdrop__picture" style={{ backgroundImage: `url("${picture}")` }} />
      {effect !== 'none' && !reduced && !playing && (
        <div className={`dbl-flakes dbl-flakes--${effect}`}>
          {FLAKES.map((style, n) => (
            <i key={n} style={style} />
          ))}
        </div>
      )}
    </div>
  );
}
