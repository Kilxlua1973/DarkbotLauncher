import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from '../stores/game';
import { APPEARANCE, useSettings } from '../stores/settings';
import { Backdrop } from './Backdrop';
import { facing, Figure3D, FigureFlat, turned } from './Figure';

/** Merkt sich, welche Bilder geladen werden, und tut so, als wären sie so groß. */
let size = [64, 64];
let scrolledAway: (away: boolean) => void = () => undefined;
beforeEach(() => {
  vi.stubGlobal('ResizeObserver', class { observe() {} disconnect() {} });
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      constructor(f: (seen: { isIntersecting: boolean }[]) => void) {
        scrolledAway = (away) => f([{ isIntersecting: !away }]);
      }
      observe() {}
      disconnect() {}
    },
  );
  size = [64, 64];
  vi.stubGlobal(
    'Image',
    class {
      onload: (() => void) | null = null;
      onerror: (() => void) | null = null;
      get naturalWidth() {
        return size[0];
      }
      get naturalHeight() {
        return size[1];
      }
      set src(src: string) {
        queueMicrotask(() => (src === 'weg.png' ? this.onerror?.() : this.onload?.()));
      }
    },
  );
  useSettings.setState({ reducedMotion: false, appearance: APPEARANCE });
  useGame.setState({ slots: {} });
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

it('lässt sich drehen, aber nicht auf den Kopf', () => {
  expect(turned({ yaw: 28, pitch: -8 }, 15, 0)).toEqual({ yaw: 43, pitch: -8 });
  expect(turned({ yaw: 28, pitch: 30 }, 0, 8).pitch).toBe(35);
  expect(turned({ yaw: 28, pitch: -30 }, 0, -8).pitch).toBe(-35);
  // Nach vorn geht es auf dem kürzesten Weg.
  expect([facing({ yaw: 208, pitch: 0 }).yaw, facing({ yaw: -100, pitch: 0 }).yaw]).toEqual([376, 16]);
});

it('bewegt sich laufend, steht aber still, wenn man das will oder ein Spiel läuft', async () => {
  const painted = vi.fn();
  const pixels = new Uint8ClampedArray(64 * 64 * 4).fill(200);
  const ctx = new Proxy({} as Record<string, unknown>, { get: (o, k) => o[k as string] ?? (k === 'getImageData' ? () => ({ data: pixels }) : k === 'clearRect' ? painted : () => undefined), set: (o, k, v) => ((o[k as string] = v), true) });
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(ctx as never);
  const frames: FrameRequestCallback[] = [];
  vi.stubGlobal('requestAnimationFrame', (f: FrameRequestCallback) => frames.push(f));
  vi.stubGlobal('cancelAnimationFrame', () => frames.splice(0));
  const run = (time: number) => frames.splice(0).forEach((f) => f(time));
  render(<Figure3D look={{}} height={320} label="Figur" />);
  await act(async () => undefined);
  const figure = screen.getByRole('img', { name: 'Figur' });
  act(() => run(1000));
  act(() => run(1010));
  act(() => run(1040));
  // Nicht öfter als nötig.
  expect(painted).toHaveBeenCalledTimes(2);
  scrolledAway(true);
  act(() => run(1100));
  expect(painted).toHaveBeenCalledTimes(2);
  scrolledAway(false);
  act(() => useGame.getState().onStatus('x', 'running', false));
  expect(painted).toHaveBeenCalledTimes(3);
  expect(frames).toHaveLength(0);
  // Drehen geht trotzdem.
  fireEvent.keyDown(figure, { key: 'ArrowRight' });
  expect(painted).toHaveBeenCalledTimes(4);
  act(() => useGame.setState({ slots: {} }));
  expect(frames).toHaveLength(1);
  act(() => useSettings.getState().setAppearance({ figureMoves: false }));
  expect(frames).toHaveLength(0);
});

it('steht still, wenn das Betriebssystem weniger Bewegung möchte', () => {
  vi.stubGlobal('matchMedia', () => ({ matches: true, addEventListener: () => undefined, removeEventListener: () => undefined }));
  vi.useFakeTimers();
  try {
    render(<Figure3D look={{}} height={320} label="Figur" greets />);
    act(() => void vi.advanceTimersByTime(2000));
    expect(screen.getByRole('img', { name: 'Figur' }).dataset.gesture).toBeUndefined();
  } finally {
    vi.useRealTimers();
  }
});

it('lässt sich ein Skin nicht laden, kommt unserer', async () => {
  const drawn: string[] = [];
  const ctx = new Proxy({} as Record<string, unknown>, { get: (o, k) => o[k as string] ?? (k === 'drawImage' ? () => drawn.push('bild') : k === 'getImageData' ? () => ({ data: new Uint8ClampedArray(64 * 64 * 4) }) : () => undefined), set: (o, k, v) => ((o[k as string] = v), true) });
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(ctx as never);
  render(<Figure3D look={{ skin: 'weg.png' }} height={320} label="Figur" />);
  await act(async () => undefined);
  // Nur ein geladener Skin wird zum Lesen gemalt.
  expect(drawn).toEqual(['bild']);
});

it('dieselbe Geste fängt beim nächsten Klick von vorn an', () => {
  vi.useFakeTimers();
  try {
    render(<Figure3D look={{}} height={320} label="Figur" gestures />);
    const wave = screen.getByRole('button', { name: 'Winken' });
    fireEvent.click(wave);
    act(() => void vi.advanceTimersByTime(2000));
    fireEvent.click(wave);
    act(() => void vi.advanceTimersByTime(2000));
    expect(screen.getByRole('img', { name: 'Figur' }).dataset.gesture).toBe('wave');
    // Auch die Pfeiltasten beenden sie.
    fireEvent.keyDown(screen.getByRole('img', { name: 'Figur' }), { key: 'ArrowLeft' });
    expect(screen.getByRole('img', { name: 'Figur' }).dataset.gesture).toBeUndefined();
  } finally {
    vi.useRealTimers();
  }
});

it('winkt, blinzelt, lächelt und schickt einen Kuss, und hört wieder auf', () => {
  vi.useFakeTimers();
  try {
    render(<Figure3D look={{}} height={320} label="Figur" behind gestures />);
    const figure = screen.getByRole('img', { name: 'Figur' });
    for (const [name, kind] of [
      ['Winken', 'wave'],
      ['Blinzeln', 'blink'],
      ['Anlächeln', 'smile'],
      ['Kuss', 'kiss'],
    ] as const) {
      fireEvent.click(screen.getByRole('button', { name }));
      expect(figure.dataset.gesture).toBe(kind);
    }
    act(() => void vi.advanceTimersByTime(3300));
    expect(figure.dataset.gesture).toBeUndefined();
    // Anfassen geht vor.
    fireEvent.click(screen.getByRole('button', { name: 'Kuss' }));
    figure.setPointerCapture = () => undefined;
    fireEvent.pointerDown(figure);
    expect(figure.dataset.gesture).toBeUndefined();
  } finally {
    vi.useRealTimers();
  }
});

it('grüßt einmal, wenn der Launcher aufgeht, aber nicht, wenn die Figur stillstehen soll', () => {
  vi.useFakeTimers();
  try {
    act(() => useSettings.getState().setAppearance({ figureMoves: false }));
    const first = render(<Figure3D look={{}} height={320} label="Figur" greets />);
    const waves = () => screen.getByRole('img', { name: 'Figur' }).dataset.gesture === 'wave';
    act(() => void vi.advanceTimersByTime(2000));
    expect(waves()).toBe(false);
    act(() => useSettings.getState().setAppearance({ figureMoves: true }));
    act(() => void vi.advanceTimersByTime(1300));
    expect(waves()).toBe(true);
    first.unmount();
    render(<Figure3D look={{}} height={320} label="Figur" greets />);
    act(() => void vi.advanceTimersByTime(2000));
    expect(waves()).toBe(false);
  } finally {
    vi.useRealTimers();
  }
});

it('flach zeigt jede Karte dieselben sechs Teile', async () => {
  const { container } = render(<FigureFlat look={{ skin: 'a.png' }} height={128} />);
  await act(async () => undefined);
  expect(container.querySelectorAll('.dbl-figure-flat > span')).toHaveLength(6);
});

it('der Hintergrund: Funken, Schnee oder nichts; nie, wenn weniger Bewegung gewünscht ist', () => {
  const { container } = render(<Backdrop />);
  const flakes = (kind: string) => container.querySelector(`.dbl-flakes--${kind}`);
  expect(flakes('sparks')).not.toBeNull();
  act(() => useSettings.getState().setAppearance({ effect: 'snow' }));
  expect(flakes('snow')).not.toBeNull();
  act(() => useSettings.setState({ reducedMotion: true }));
  expect(flakes('snow')).toBeNull();
  act(() => useSettings.setState({ reducedMotion: false }));
  act(() => useGame.getState().onStatus('x', 'running', false));
  expect(flakes('snow')).toBeNull();
});
