// Die Spielfigur mit ihrem Skin: in 3D zum Drehen und flach für Karten. Nur Kästen aus CSS, kein WebGL:
// Jede Fläche zeigt ihren Ausschnitt aus dem Skin. 1em ist ein Punkt des Skins, die Figur 32 hoch.
import { useEffect, useRef, useState, type CSSProperties } from 'react';
import standard from '../assets/skins/darkbot.png';
import type { SkinModel } from '../lib/skins';
import { useGame } from '../stores/game';
import { useSettings } from '../stores/settings';

/** Unser eigener Skin, wenn es keinen anderen gibt. */
export const DEFAULT_SKIN = standard;

export interface Look {
  /** Adresse des Bildes; ohne: der eigene Skin „DarkBot“. */
  skin?: string | null;
  model?: SkinModel;
  cape?: string | null;
  /** Das Cape als Flügel zeigen, wie mit Elytren. */
  wings?: boolean;
}

interface Part {
  key: string;
  /** Breite, Höhe, Tiefe. */
  size: [number, number, number];
  /** Mitte, von der Mitte der Figur aus. */
  at: [number, number];
  /** Wo es im Skin anfängt; darüber liegt die zweite Schicht. */
  uv: [number, number];
  over: [number, number];
  /** Alte Skins (64 × 32) haben links keinen eigenen Arm und kein eigenes Bein: gespiegelt von rechts. */
  old?: [number, number];
}

const parts = (slim: boolean): Part[] => [
  { key: 'head', size: [8, 8, 8], at: [0, -12], uv: [0, 0], over: [32, 0] },
  { key: 'body', size: [8, 12, 4], at: [0, -2], uv: [16, 16], over: [16, 32] },
  { key: 'armR', size: [slim ? 3 : 4, 12, 4], at: [slim ? -5.5 : -6, -2], uv: [40, 16], over: [40, 32] },
  { key: 'armL', size: [slim ? 3 : 4, 12, 4], at: [slim ? 5.5 : 6, -2], uv: [32, 48], over: [48, 48], old: [40, 16] },
  { key: 'legR', size: [4, 12, 4], at: [-2, 10], uv: [0, 16], over: [0, 32] },
  { key: 'legL', size: [4, 12, 4], at: [2, 10], uv: [16, 48], over: [0, 48], old: [0, 16] },
];

/** Ist es ein alter Skin? Bis das Bild da ist: nein. */
function useOldSkin(src: string): boolean {
  const [old, setOld] = useState<string | null>(null);
  useEffect(() => {
    const image = new Image();
    image.onload = () => setOld(image.naturalHeight * 2 === image.naturalWidth ? src : null);
    image.src = src;
    return () => {
      image.onload = null;
    };
  }, [src]);
  return old === src;
}

interface FaceProps {
  src: string;
  /** Breite und Höhe des ganzen Bildes in Punkten. */
  sheet?: number;
  tall?: number;
  uv: [number, number];
  size: [number, number];
  /** So viel größer gezeichnet (die zweite Schicht steht etwas ab). */
  grow?: number;
  mirror?: boolean;
  /** Bei Kästen: wie die Fläche im Raum steht. */
  turn?: string;
  /** Liegt ohne echte Tiefe obenauf. */
  top?: boolean;
}

function Face({ src, sheet = 64, tall = sheet, uv, size: [w, h], grow = 0, mirror = false, turn, top = false }: FaceProps) {
  const [fw, fh] = [w + 2 * grow, h + 2 * grow];
  const [sx, sy] = [fw / w, fh / h];
  const style: CSSProperties = {
    width: `${fw}em`,
    height: `${fh}em`,
    backgroundImage: `url("${src}")`,
    // Höhe aus dem Bild: 64 × 64 und 64 × 32 passen beide.
    backgroundSize: grow ? `${sheet * sx}em ${tall * sy}em` : `${sheet}em auto`,
    backgroundPosition: `${-uv[0] * sx}em ${-uv[1] * sy}em`,
    transform: [turn && `translate(-50%, -50%) ${turn}`, mirror && 'scaleX(-1)'].filter(Boolean).join(' ') || undefined,
    zIndex: top ? 1 : undefined,
  };
  return <span className={turn ? 'dbl-figure__face' : 'dbl-figure__flat'} style={style} />;
}

interface BoxProps {
  src: string;
  uv: [number, number];
  size: [number, number, number];
  /** Diese Seite ist gerade vorn. */
  near: 'front' | 'back';
  grow?: number;
  mirror?: boolean;
  tall?: number;
}

function Box({ src, uv: [u, v], size: [w, h, d], near, grow = 0, mirror = false, tall }: BoxProps) {
  const depth = (n: number) => `translateZ(${n / 2 + grow}em)`;
  const face = (key: string, uv: [number, number], size: [number, number], turn: string) => <Face key={key} src={src} tall={tall} uv={uv} size={size} grow={grow} mirror={mirror} turn={turn} top={key === near} />;
  // Gespiegelt tauschen die Seiten ihre Plätze.
  const [right, left] = mirror ? [90, -90] : [-90, 90];
  return (
    <>
      {face('top', [u + d, v], [w, d], `rotateX(90deg) ${depth(h)}`)}
      {face('bottom', [u + d + w, v], [w, d], `rotateX(-90deg) ${depth(h)}`)}
      {face('right', [u, v + d], [d, h], `rotateY(${right}deg) ${depth(w)}`)}
      {face('left', [u + d + w, v + d], [d, h], `rotateY(${left}deg) ${depth(w)}`)}
      {face('back', [u + 2 * d + w, v + d], [w, h], `rotateY(180deg) ${depth(d)}`)}
      {face('front', [u + d, v + d], [w, h], depth(d))}
    </>
  );
}

const clamp = (n: number, min: number, max: number) => Math.min(max, Math.max(min, n));
const START = { yaw: 28, pitch: -8 };

interface Props {
  look: Look;
  /** Höhe in Punkten bei normaler Schriftgröße. */
  height: number;
  label: string;
  /** Von hinten, für Capes. */
  behind?: boolean;
}

export function Figure3D({ look, height, label, behind = false }: Props) {
  const src = look.skin || DEFAULT_SKIN;
  const old = useOldSkin(src);
  const still = useSettings((s) => s.reducedMotion || !s.appearance.figureMoves);
  const playing = useGame((s) => Object.values(s.slots).some((slot) => slot.status === 'running'));
  const [turn, setTurn] = useState(START);
  const drag = useRef<{ x: number; y: number } | null>(null);
  useEffect(() => setTurn({ ...START, yaw: behind ? 208 : 28 }), [behind]);
  // Tiefe sortiert der Browser selbst. Ohne Grafikkarte kann er das nicht immer: Dann gilt diese Reihenfolge.
  const away = Math.cos((turn.yaw * Math.PI) / 180) < 0;
  const near = away ? 'back' : 'front';
  const by = (yaw: number, pitch: number) => setTurn((t) => ({ yaw: t.yaw + yaw, pitch: clamp(t.pitch + pitch, -35, 35) }));
  return (
    <div
      role="img"
      aria-label={label}
      tabIndex={0}
      // Während ein Spiel läuft, bekommt es die ganze Leistung.
      className={`dbl-figure ${still || playing ? 'dbl-figure--still' : ''}`}
      style={{ '--figure': `calc(${height / 32} * var(--u))` } as CSSProperties}
      onPointerDown={(e) => {
        drag.current = { x: e.clientX, y: e.clientY };
        e.currentTarget.setPointerCapture(e.pointerId);
      }}
      onPointerMove={(e) => {
        if (!drag.current) return;
        by((e.clientX - drag.current.x) * 0.6, (e.clientY - drag.current.y) * -0.4);
        drag.current = { x: e.clientX, y: e.clientY };
      }}
      onPointerUp={() => {
        drag.current = null;
      }}
      onPointerCancel={() => {
        drag.current = null;
      }}
      onKeyDown={(e) => {
        const step = { ArrowLeft: [-15, 0], ArrowRight: [15, 0], ArrowUp: [0, -8], ArrowDown: [0, 8] }[e.key];
        if (!step) return;
        e.preventDefault();
        by(step[0] ?? 0, step[1] ?? 0);
      }}
    >
      <div className="dbl-figure__space" style={{ transform: `rotateX(${turn.pitch}deg) rotateY(${turn.yaw}deg)` }}>
        {parts(look.model === 'slim').map((p) => (
          <div key={p.key} className={`dbl-figure__part dbl-figure__part--${p.key}`} style={{ '--x': `${p.at[0]}em`, '--y': `${p.at[1]}em` } as CSSProperties}>
            <Box src={src} uv={old && p.old ? p.old : p.uv} size={p.size} near={near} mirror={old && p.old !== undefined} />
            {(!old || p.key === 'head') && <Box src={src} uv={p.over} size={p.size} near={near} grow={p.key === 'head' ? 0.5 : 0.25} />}
          </div>
        ))}
        {look.cape && !look.wings && (
          <div className="dbl-figure__part dbl-figure__part--cape" style={{ zIndex: away ? 1 : -1 }}>
            <Box src={look.cape} uv={[0, 0]} size={[10, 16, 1]} near={away ? 'front' : 'back'} />
          </div>
        )}
        {look.cape &&
          look.wings &&
          (['L', 'R'] as const).map((side) => (
            <div key={side} className={`dbl-figure__part dbl-figure__part--wing${side}`} style={{ zIndex: away ? 1 : -1 }}>
              <Box src={look.cape as string} uv={[22, 0]} size={[10, 20, 2]} near={near} grow={1} tall={32} mirror={side === 'R'} />
            </div>
          ))}
      </div>
    </div>
  );
}

/** Von vorn und ohne Tiefe: für viele Figuren nebeneinander. */
export function FigureFlat({ look, height }: { look: Look; height: number }) {
  const src = look.skin || DEFAULT_SKIN;
  const old = useOldSkin(src);
  return (
    <span aria-hidden="true" className="dbl-figure-flat" style={{ fontSize: `calc(${height / 32} * var(--u))` }}>
      {parts(look.model === 'slim').map((p) => {
        const [w, h, d] = p.size;
        const box = { left: `${8 + p.at[0] - w / 2}em`, top: `${16 + p.at[1] - h / 2}em`, width: `${w}em`, height: `${h}em` };
        const [u, v] = old && p.old ? p.old : p.uv;
        return (
          <span key={p.key} style={box}>
            <Face src={src} uv={[u + d, v + d]} size={[w, h]} mirror={old && p.old !== undefined} />
            {(!old || p.key === 'head') && <Face src={src} uv={[p.over[0] + d, p.over[1] + d]} size={[w, h]} />}
          </span>
        );
      })}
    </span>
  );
}

/** Die Außenseite eines Capes. */
export function CapePicture({ src, height }: { src: string; height: number }) {
  return (
    <span aria-hidden="true" className="dbl-figure-flat dbl-figure-flat--cape" style={{ fontSize: `calc(${height / 16} * var(--u))` }}>
      <span style={{ left: 0, top: 0, width: '10em', height: '16em' }}>
        <Face src={src} uv={[1, 1]} size={[10, 16]} />
      </span>
    </span>
  );
}
