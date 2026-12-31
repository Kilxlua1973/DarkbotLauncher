import { act, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from '../stores/game';
import { APPEARANCE, useSettings } from '../stores/settings';
import { Backdrop } from './Backdrop';
import { Figure3D, FigureFlat } from './Figure';

/** Merkt sich, welche Bilder geladen werden, und tut so, als wären sie so groß. */
let size = [64, 64];
beforeEach(() => {
  size = [64, 64];
  vi.stubGlobal(
    'Image',
    class {
      onload: (() => void) | null = null;
      get naturalWidth() {
        return size[0];
      }
      get naturalHeight() {
        return size[1];
      }
      set src(_: string) {
        queueMicrotask(() => this.onload?.());
      }
    },
  );
  useSettings.setState({ reducedMotion: false, appearance: APPEARANCE });
  useGame.setState({ slots: {} });
});
afterEach(() => vi.unstubAllGlobals());

const part = (key: string) => document.querySelector(`.dbl-figure__part--${key}`)!;
const position = (key: string) => (part(key).lastElementChild as HTMLElement).style.backgroundPosition;

it('jeder Körperteil zeigt seine Stelle im Skin, schmale Arme sind drei Punkte breit', async () => {
  const { rerender } = render(<Figure3D look={{ skin: 'a.png', model: 'classic' }} height={320} label="Figur" />);
  await act(async () => undefined);
  const front = (key: string) => part(key).querySelectorAll<HTMLElement>('.dbl-figure__face')[5]!;
  expect(front('head').style).toMatchObject({ width: '8em', height: '8em', backgroundPosition: '-8em -8em' });
  expect(front('armR').style).toMatchObject({ width: '4em', height: '12em', backgroundPosition: '-44em -20em' });
  expect(front('armL').style.backgroundPosition).toBe('-36em -52em');
  rerender(<Figure3D look={{ skin: 'a.png', model: 'slim' }} height={320} label="Figur" />);
  expect(front('armR').style.width).toBe('3em');
  expect(position('head')).not.toBe('');
});

it('alte Skins (64 × 32) haben links keine eigenen Teile: gespiegelt von rechts, ohne zweite Schicht', async () => {
  size = [64, 32];
  render(<Figure3D look={{ skin: 'alt.png' }} height={320} label="Figur" />);
  await act(async () => undefined);
  const faces = part('armL').querySelectorAll<HTMLElement>('.dbl-figure__face');
  expect(faces).toHaveLength(6);
  expect(faces[5]!.style.backgroundPosition).toBe('-44em -20em');
  expect(faces[5]!.style.transform).toContain('scaleX(-1)');
  // Die zweite Schicht hat dort nur der Kopf.
  expect(part('head').querySelectorAll('.dbl-figure__face')).toHaveLength(12);
});

it('lässt sich drehen, mit Maus und Pfeiltasten, aber nicht auf den Kopf', () => {
  render(<Figure3D look={{}} height={320} label="Figur" />);
  const figure = screen.getByRole('img', { name: 'Figur' });
  figure.setPointerCapture = () => undefined;
  const space = figure.firstElementChild as HTMLElement;
  expect(space.style.transform).toBe('rotateX(-8deg) rotateY(28deg)');
  fireEvent.keyDown(figure, { key: 'ArrowRight' });
  expect(space.style.transform).toBe('rotateX(-8deg) rotateY(43deg)');
  for (let n = 0; n < 10; n++) fireEvent.keyDown(figure, { key: 'ArrowDown' });
  expect(space.style.transform).toBe('rotateX(35deg) rotateY(43deg)');
});

it('steht still, wenn man das will oder ein Spiel läuft', () => {
  render(<Figure3D look={{}} height={320} label="Figur" />);
  const figure = screen.getByRole('img', { name: 'Figur' });
  expect(figure).not.toHaveClass('dbl-figure--still');
  act(() => useGame.getState().onStatus('x', 'running', false));
  expect(figure).toHaveClass('dbl-figure--still');
  act(() => useGame.setState({ slots: {} }));
  act(() => useSettings.getState().setAppearance({ figureMoves: false }));
  expect(figure).toHaveClass('dbl-figure--still');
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
