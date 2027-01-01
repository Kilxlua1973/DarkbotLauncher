// Die Spielfigur mit ihrem Skin: in 3D zum Drehen, mit ein paar Gesten, und flach für Karten.
import { useEffect, useRef, useState, type CSSProperties } from 'react';
import standard from '../assets/skins/darkbot.png';
import { useT } from '../i18n';
import { readSkin, type SkinSheet } from '../lib/face';
import { build, draw, HELD, LASTS, parts, pose, scene, type Gesture, type Model, type View } from '../lib/figure';
import type { SkinModel } from '../lib/skins';
import { useGame } from '../stores/game';
import { useSettings } from '../stores/settings';
import { Icon, type IconName } from './Icon';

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

/** Ein geladenes Bild, oder `null`, bis es da ist; `image` ist `null`, wenn es sich nicht laden ließ. Mit `read` darf man danach seine Punkte lesen, wenn sein Server das erlaubt. */
function usePicture(src: string | null, read = false): { image: HTMLImageElement | null; readable: boolean } | null {
  const [known, setKnown] = useState<{ src: string; image: HTMLImageElement | null; readable: boolean } | null>(null);
  useEffect(() => {
    if (!src) return;
    let now: HTMLImageElement | null = null;
    const load = (readable: boolean) => {
      const image = new Image();
      now = image;
      if (readable) image.crossOrigin = 'anonymous';
      image.onload = () => setKnown({ src, image, readable });
      image.onerror = () => (readable ? load(false) : setKnown({ src, image: null, readable }));
      image.src = src;
    };
    load(read);
    return () => {
      if (now) now.onload = now.onerror = null;
    };
  }, [src, read]);
  return known?.src === src ? known : null;
}

const isOld = (image: HTMLImageElement | null | undefined) => !!image && image.naturalHeight * 2 === image.naturalWidth;

function sheetOf(image: HTMLImageElement): SkinSheet | null {
  try {
    const canvas = document.createElement('canvas');
    canvas.width = image.naturalWidth;
    canvas.height = image.naturalHeight;
    const ctx = canvas.getContext('2d', { willReadFrequently: true });
    if (!ctx) return null;
    ctx.drawImage(image, 0, 0);
    return readSkin(ctx.getImageData(0, 0, canvas.width, canvas.height).data, canvas.width, canvas.height);
  } catch {
    return null;
  }
}

const CALM = '(prefers-reduced-motion: reduce)';
/** Weniger Bewegung gewünscht: im Betriebssystem oder durch das Design. */
function useCalm(): boolean {
  const [calm, setCalm] = useState(false);
  useEffect(() => {
    const asked = window.matchMedia?.(CALM);
    const look = () => setCalm(asked?.matches === true || document.documentElement.dataset.reducedMotion === 'true');
    look();
    asked?.addEventListener('change', look);
    return () => asked?.removeEventListener('change', look);
  }, []);
  return calm;
}

export const GESTURES: { id: Gesture; icon: IconName }[] = [
  { id: 'wave', icon: 'hand' },
  { id: 'blink', icon: 'eye' },
  { id: 'smile', icon: 'smile' },
  { id: 'kiss', icon: 'heart' },
];

const START: View = { yaw: 28, pitch: -8 };

/** Ein Stück weiter gedreht, aber nie auf den Kopf. */
export const turned = (v: View, yaw: number, pitch: number): View => ({ yaw: v.yaw + yaw, pitch: Math.min(35, Math.max(-35, v.pitch + pitch)) });

/** Wer winkt oder lächelt, sieht einen dabei an: auf dem kürzesten Weg nach vorn. */
export const facing = (v: View): View => ({ yaw: Math.round(v.yaw / 360) * 360 + 16, pitch: -5 });

interface Props {
  look: Look;
  /** Höhe in Punkten bei normaler Schriftgröße. */
  height: number;
  label: string;
  /** Von hinten, für Capes. */
  behind?: boolean;
  /** Mit Knöpfen zum Winken, Blinzeln, Lächeln und für einen Kuss. */
  gestures?: boolean;
  /** Winkt einmal, wenn der Launcher aufgeht. */
  greets?: boolean;
}

let greeted = false;

export function Figure3D({ look, height, label, behind = false, gestures = false, greets = false }: Props) {
  const t = useT();
  const own = usePicture(look.skin || DEFAULT_SKIN, true);
  const standard = usePicture(DEFAULT_SKIN, true);
  // Lässt sich ein Skin nicht laden, soll nicht der vorige stehen bleiben.
  const skin = own && !own.image ? standard : own;
  const cape = usePicture(look.cape ?? null);
  const slim = look.model === 'slim';
  const wings = look.wings === true;
  const still = useSettings((s) => s.reducedMotion || !s.appearance.figureMoves);
  const playing = useGame((s) => Object.values(s.slots).some((slot) => slot.status === 'running'));
  // Während ein Spiel läuft, bekommt es die ganze Leistung.
  const calm = useCalm();
  const rests = still || calm || playing;
  const [turn, setTurn] = useState(START);
  const [acts, setActs] = useState<{ id: Gesture } | null>(null);
  const gesture = acts?.id ?? null;
  const drag = useRef<{ x: number; y: number } | null>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [model, setModel] = useState<Model>([]);
  /** Was die Schleife gerade zeichnet, ohne sie bei jeder Drehung neu zu starten. */
  const now = useRef({ view: START, since: 0 });
  useEffect(() => setTurn({ ...START, yaw: behind ? 208 : 28 }), [behind]);
  useEffect(() => {
    if (skin?.image) setModel(build({ skin: skin.image, sheet: skin.readable ? sheetOf(skin.image) : null, slim, cape: cape?.image, wings }));
  }, [skin, cape, slim, wings]);
  useEffect(() => {
    if (!acts) return;
    const timer = setTimeout(() => setActs(null), LASTS[acts.id] * 1000);
    return () => clearTimeout(timer);
  }, [acts]);
  useEffect(() => {
    if (!greets || greeted || rests) return;
    const timer = setTimeout(() => {
      greeted = true;
      setActs({ id: 'wave' });
    }, 1200);
    return () => clearTimeout(timer);
  }, [greets, rests]);

  const view = gesture ? facing(turn) : turn;
  const wanted = useRef(view);
  wanted.current = view;
  useEffect(() => {
    now.current.since = performance.now();
  }, [acts]);
  useEffect(() => {
    const at = canvas.current;
    const ctx = at?.getContext('2d');
    if (!at || !ctx || model.length === 0) return;
    const paint = (time: number) => {
      const sharp = window.devicePixelRatio || 1;
      const [w, h] = [Math.round(at.clientWidth * sharp), Math.round(at.clientHeight * sharp)];
      if (at.width !== w || at.height !== h) [at.width, at.height] = [w, h];
      ctx.clearRect(0, 0, w, h);
      const held = rests ? pose(0, gesture, gesture ? HELD[gesture] : 0) : pose(time / 1000, gesture, (time - now.current.since) / 1000);
      // Die Leinwand ist 42 hoch: oben und an den Seiten ist Platz für den Arm und die Herzen.
      draw(ctx, scene(model, held, now.current.view, slim), held.hearts, w / 2, h / 2, h / 42);
    };
    if (rests) {
      now.current.view = wanted.current;
      paint(0);
      const sized = new ResizeObserver(() => paint(0));
      sized.observe(at);
      return () => sized.disconnect();
    }
    // Weggescrollt: nichts zeichnen.
    let visible = true;
    const watch = new IntersectionObserver((seen) => {
      visible = seen.at(-1)?.isIntersecting ?? true;
    });
    watch.observe(at);
    let last = 0;
    let next = requestAnimationFrame(function loop(time) {
      next = requestAnimationFrame(loop);
      // 30 Bilder in der Sekunde reichen; beim Drehen mit der Maus so viele wie möglich.
      if (!visible || (time - last < 30 && !drag.current)) return;
      const passed = Math.min(0.1, (time - last) / 1000);
      last = time;
      const { view } = now.current;
      const k = drag.current ? 1 : 1 - Math.exp(-passed * 9);
      now.current.view = { yaw: view.yaw + (wanted.current.yaw - view.yaw) * k, pitch: view.pitch + (wanted.current.pitch - view.pitch) * k };
      paint(time);
    });
    return () => {
      cancelAnimationFrame(next);
      watch.disconnect();
    };
    // Ohne Bewegung wird nach jeder Drehung einmal gezeichnet.
  }, [model, slim, gesture, rests, rests && view.yaw, rests && view.pitch]);

  /** Wer sie anfasst, dreht von da aus weiter, wo sie gerade hinsieht. */
  const touch = () => {
    if (!acts) return;
    setTurn(view);
    setActs(null);
  };

  const figure = (
    <div
      role="img"
      aria-label={label}
      tabIndex={0}
      data-gesture={gesture ?? undefined}
      data-cape={look.cape ?? undefined}
      className="dbl-figure"
      style={{ '--figure': `calc(${height / 32} * var(--u))` } as CSSProperties}
      onPointerDown={(e) => {
        drag.current = { x: e.clientX, y: e.clientY };
        touch();
        e.currentTarget.setPointerCapture(e.pointerId);
      }}
      onPointerMove={(e) => {
        if (!drag.current) return;
        const [x, y] = [(e.clientX - drag.current.x) * 0.6, (e.clientY - drag.current.y) * -0.4];
        setTurn((v) => turned(v, x, y));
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
        touch();
        setTurn((v) => turned(v, step[0] ?? 0, step[1] ?? 0));
      }}
    >
      <canvas ref={canvas} aria-hidden="true" />
    </div>
  );
  if (!gestures) return figure;
  return (
    <>
      {figure}
      <div role="group" aria-label={t('figure.gestures')} className="dbl-gestures">
        {GESTURES.map((g) => (
          <button key={g.id} type="button" aria-label={t(`figure.${g.id}`)} title={t(`figure.${g.id}`)} onClick={() => setActs({ id: g.id })} className="dbl-btn dbl-btn--second dbl-btn--small dbl-btn--icon">
            <Icon name={g.icon} size={12} />
          </button>
        ))}
      </div>
    </>
  );
}

/** Ein Ausschnitt aus einem Bild, das 64 Punkte breit ist. */
function Cut({ src, uv, size: [w, h], mirror = false }: { src: string; uv: [number, number]; size: [number, number]; mirror?: boolean }) {
  const style: CSSProperties = {
    width: `${w}em`,
    height: `${h}em`,
    backgroundImage: `url("${src}")`,
    // Höhe aus dem Bild: 64 × 64 und 64 × 32 passen beide.
    backgroundSize: '64em auto',
    backgroundPosition: `${-uv[0]}em ${-uv[1]}em`,
    transform: mirror ? 'scaleX(-1)' : undefined,
  };
  return <span className="dbl-figure__flat" style={style} />;
}

/** Von vorn und ohne Tiefe: für viele Figuren nebeneinander. */
export function FigureFlat({ look, height }: { look: Look; height: number }) {
  const src = look.skin || DEFAULT_SKIN;
  const old = isOld(usePicture(src)?.image);
  return (
    <span aria-hidden="true" className="dbl-figure-flat" style={{ fontSize: `calc(${height / 32} * var(--u))` }}>
      {parts(look.model === 'slim').map((p) => {
        const [w, h, d] = p.size;
        const box = { left: `${8 + p.at[0] - w / 2}em`, top: `${16 + p.at[1] - h / 2}em`, width: `${w}em`, height: `${h}em` };
        const [u, v] = old && p.old ? p.old : p.uv;
        return (
          <span key={p.key} style={box}>
            <Cut src={src} uv={[u + d, v + d]} size={[w, h]} mirror={old && p.old !== undefined} />
            {(!old || p.key === 'head') && <Cut src={src} uv={[p.over[0] + d, p.over[1] + d]} size={[w, h]} />}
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
        <Cut src={src} uv={[1, 1]} size={[10, 16]} />
      </span>
    </span>
  );
}
