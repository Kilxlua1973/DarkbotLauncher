// Farbwähler: großes Feld für Sättigung und Helligkeit, Leiste für den Farbton, dazu Hex und RGB zum Tippen.
import { useId, useLayoutEffect, useRef, useState, type KeyboardEvent, type MouseEvent, type PointerEvent } from 'react';
import { useT } from '../../i18n';
import { hsvToRgb, parseHex, rgbToHsv, toHex, type Hsv, type Rgb } from '../../theme/accent';
import { PanelButton } from './parts';
import { SettingsIcon } from './SettingsIcon';

type Field = 'hex' | keyof Rgb;

const clamp = (v: number, max = 1) => Math.min(max, Math.max(0, v));

/** Ziehen mit Maus oder Finger: meldet, wo im Feld der Zeiger steht (0 bis 1), auch wenn er dabei hinausrutscht. */
function dragging(move: (x: number, y: number) => void) {
  const report = (e: PointerEvent<HTMLElement>) => {
    const box = e.currentTarget.getBoundingClientRect();
    move(clamp((e.clientX - box.left) / box.width), clamp((e.clientY - box.top) / box.height));
  };
  return {
    // Sonst markiert ein Ziehen über den Rand die Beschriftungen, und das nächste Ziehen nimmt den markierten Text mit.
    onMouseDown: (e: MouseEvent<HTMLElement>) => {
      e.preventDefault();
      e.currentTarget.focus();
    },
    onPointerDown: (e: PointerEvent<HTMLElement>) => {
      if (e.button !== 0) return;
      report(e);
      e.currentTarget.setPointerCapture(e.pointerId);
    },
    onPointerMove: (e: PointerEvent<HTMLElement>) => {
      if (e.currentTarget.hasPointerCapture(e.pointerId)) report(e);
    },
  };
}

export function ColorPicker({ color, onApply, onClose }: { color: string; onApply: (hex: string) => void; onClose: () => void }) {
  const t = useT();
  const titleId = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const area = useRef<HTMLDivElement>(null);
  const [hsv, setHsv] = useState<Hsv>(() => rgbToHsv(parseHex(color) ?? { r: 0, g: 0, b: 0 }));
  // Was gerade getippt wird, auch wenn es noch keine ganze Farbe ist.
  const [typed, setTyped] = useState<{ field: Field; text: string } | null>(null);
  const rgb = hsvToRgb(hsv);
  const hex = toHex(rgb);

  // `close` gibt den Fokus an den Knopf zurück, der den Wähler geöffnet hat. Dafür muss das Fenster noch da sein.
  useLayoutEffect(() => {
    const window = dialog.current;
    window?.showModal();
    area.current?.focus();
    return () => window?.close();
  }, []);

  const pick = (next: Partial<Hsv>) => {
    setTyped(null);
    setHsv((now) => ({ ...now, ...next }));
  };

  const read = (field: Field, text: string): Rgb | null => {
    if (field === 'hex') return parseHex(text);
    return /^\s*\d{1,3}\s*$/.test(text) ? { ...rgb, [field]: Math.min(255, Number(text)) } : null;
  };
  const take = (color: Rgb) => {
    const next = rgbToHsv(color);
    // Grau hat keinen Farbton und Schwarz auch keine Sättigung: Dann bleiben die Regler stehen.
    setHsv((now) => ({ h: next.s === 0 ? now.h : next.h, s: next.v === 0 ? now.s : next.s, v: next.v }));
  };
  const type = (field: Field, text: string) => {
    setTyped({ field, text });
    const color = read(field, text);
    // „#3b8“ kann auch der Anfang von „#3b82f6“ sein: Die Kurzform gilt erst, wenn das Feld fertig ist.
    const short = field === 'hex' && text.trim().replace('#', '').length === 3;
    if (color && !short) take(color);
  };
  /** Das Feld ist fertig. Etwas Halbes bleibt rot stehen, bis es stimmt oder jemand anders weitermacht. */
  const finish = () => {
    const color = typed && read(typed.field, typed.text);
    if (!color) return;
    take(color);
    setTyped(null);
  };

  const onFieldKey = (e: KeyboardEvent) => {
    const step = e.shiftKey ? 0.1 : 0.01;
    if (e.key === 'ArrowLeft') pick({ s: clamp(hsv.s - step) });
    else if (e.key === 'ArrowRight') pick({ s: clamp(hsv.s + step) });
    else if (e.key === 'ArrowUp') pick({ v: clamp(hsv.v + step) });
    else if (e.key === 'ArrowDown') pick({ v: clamp(hsv.v - step) });
    else return;
    e.preventDefault();
  };
  // Die Leiste läuft von oben nach unten: Pfeil nach unten bewegt auch den Griff nach unten.
  const onHueKey = (e: KeyboardEvent) => {
    const step = e.shiftKey ? 10 : 1;
    if (e.key === 'ArrowDown' || e.key === 'ArrowRight') pick({ h: clamp(hsv.h + step, 360) });
    else if (e.key === 'ArrowUp' || e.key === 'ArrowLeft') pick({ h: clamp(hsv.h - step, 360) });
    else if (e.key === 'PageDown') pick({ h: clamp(hsv.h + 30, 360) });
    else if (e.key === 'PageUp') pick({ h: clamp(hsv.h - 30, 360) });
    else if (e.key === 'Home') pick({ h: 0 });
    else if (e.key === 'End') pick({ h: 360 });
    else return;
    e.preventDefault();
  };

  const percent = (v: number) => Math.round(v * 100);
  const fields: { field: Field; label: string; value: string }[] = [
    { field: 'hex', label: 'Hex', value: hex },
    { field: 'r', label: 'R', value: String(rgb.r) },
    { field: 'g', label: 'G', value: String(rgb.g) },
    { field: 'b', label: 'B', value: String(rgb.b) },
  ];

  return (
    <dialog
      ref={dialog}
      aria-labelledby={titleId}
      // Escape schließt das Fenster von selbst, die Seite muss es nur erfahren.
      onClose={(e) => !e.currentTarget.open && onClose()}
      className="m-auto max-h-[calc(100vh-2rem)] w-[min(46rem,calc(100vw-2rem))] overflow-auto border border-b-2 border-accent bg-panel text-text backdrop:bg-black/70"
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          const color = typed ? read(typed.field, typed.text) : rgb;
          if (color) onApply(toHex(color));
          else e.currentTarget.querySelector<HTMLElement>('[aria-invalid=true]')?.focus();
        }}
      >
        <div className="flex items-center justify-between gap-4 border-b-2 border-accent bg-panel-head px-5 py-3">
          <h2 id={titleId} className="font-pixel text-base uppercase">
            {t('picker.title')}
          </h2>
          <button type="button" aria-label={t('picker.close')} onClick={onClose} className="flex size-10 items-center justify-center bg-panel-active hover:brightness-125">
            <SettingsIcon name="close" size={12} />
          </button>
        </div>

        <div className="flex flex-col gap-5 p-5">
          <div className="flex h-48 gap-5">
            <div
              ref={area}
              role="slider"
              tabIndex={0}
              aria-label={t('picker.field')}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={percent(hsv.s)}
              aria-valuetext={t('picker.fieldValue', { s: percent(hsv.s), v: percent(hsv.v) })}
              onKeyDown={onFieldKey}
              {...dragging((x, y) => pick({ s: x, v: 1 - y }))}
              className="relative min-w-0 flex-1 cursor-crosshair touch-none border border-accent"
              style={{ background: `linear-gradient(to top, #000, transparent), linear-gradient(to right, #fff, transparent), hsl(${hsv.h} 100% 50%)` }}
            >
              <span
                className="pointer-events-none absolute size-4 -translate-x-1/2 -translate-y-1/2 border-2 border-white outline outline-1 outline-black"
                style={{ left: `${hsv.s * 100}%`, top: `${(1 - hsv.v) * 100}%` }}
              />
            </div>
            <div
              role="slider"
              tabIndex={0}
              aria-label={t('picker.hue')}
              aria-orientation="vertical"
              aria-valuemin={0}
              aria-valuemax={360}
              aria-valuenow={Math.round(hsv.h)}
              aria-valuetext={`${Math.round(hsv.h)}°`}
              onKeyDown={onHueKey}
              {...dragging((_, y) => pick({ h: y * 360 }))}
              className="relative w-8 shrink-0 cursor-ns-resize touch-none"
              style={{ background: 'linear-gradient(to bottom, #f00, #ff0, #0f0, #0ff, #00f, #f0f, #f00)' }}
            >
              <span
                className="pointer-events-none absolute inset-x-0 h-1.5 -translate-y-1/2 border border-black bg-white"
                style={{ top: `${(hsv.h / 360) * 100}%` }}
              />
            </div>
          </div>

          <div className="grid grid-cols-4 gap-4">
            {fields.map(({ field, label, value }) => {
              const text = typed?.field === field ? typed.text : value;
              return (
                <label key={field} className="flex min-w-0 flex-col gap-1 text-sm text-text-muted">
                  {label}
                  <input
                    value={text}
                    inputMode={field === 'hex' ? 'text' : 'numeric'}
                    maxLength={field === 'hex' ? 9 : 3}
                    spellCheck={false}
                    autoComplete="off"
                    aria-invalid={read(field, text) === null}
                    onChange={(e) => type(field, e.target.value)}
                    onBlur={finish}
                    className="min-h-11 w-full border border-border bg-bg px-3 text-base text-text aria-invalid:border-danger"
                  />
                </label>
              );
            })}
          </div>

          <div className="flex flex-wrap items-center gap-4 border border-border p-4">
            <span className="size-12 border border-text" style={{ background: hex }} aria-hidden="true" />
            <p className="min-w-0 flex-1 text-sm">
              <span className="font-pixel block text-xs uppercase">{t('picker.selected')}</span>
              <span className="text-base text-text-muted">{hex}</span>
            </p>
            <button type="button" onClick={onClose} className="font-pixel min-h-11 px-4 text-sm uppercase hover:underline">
              {t('picker.cancel')}
            </button>
            <PanelButton type="submit" icon={<SettingsIcon name="check" size={12} />}>
              {t('picker.apply')}
            </PanelButton>
          </div>
        </div>
      </form>
    </dialog>
  );
}
