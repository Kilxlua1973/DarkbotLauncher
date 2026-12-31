import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useSettings } from '../../stores/settings';
import { ColorPicker } from './ColorPicker';

const onApply = vi.fn();
const onClose = vi.fn();

function open(color = '#EC4899') {
  render(<ColorPicker color={color} onApply={onApply} onClose={onClose} />);
  return {
    dialog: screen.getByRole('dialog', { name: 'Farbwähler' }) as HTMLDialogElement,
    field: screen.getByRole('slider', { name: 'Sättigung und Helligkeit' }),
    hue: screen.getByRole('slider', { name: 'Farbton' }),
    input: (name: string) => screen.getByRole('textbox', { name }),
    apply: () => userEvent.click(screen.getByRole('button', { name: 'Anwenden' })),
  };
}

describe('Farbwähler', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useSettings.setState({ language: 'de' });
  });

  it('zeigt die Farbe in allen Feldern', () => {
    const { input, field, hue } = open();
    expect(['Hex', 'R', 'G', 'B'].map((n) => (input(n) as HTMLInputElement).value)).toEqual(['#EC4899', '236', '72', '153']);
    expect(field).toHaveAttribute('aria-valuetext', 'Sättigung 69 %, Helligkeit 93 %');
    expect(hue).toHaveAttribute('aria-valuenow', '330');
    // Gleich mit den Pfeiltasten loslegen, nicht auf dem Kreuz stehen.
    expect(field).toHaveFocus();
  });

  it('übernimmt, was jemand tippt, und erst mit „Anwenden“', async () => {
    const { input, apply } = open();
    await userEvent.clear(input('Hex'));
    await userEvent.type(input('Hex'), '14b8a6');
    expect(input('Hex')).toHaveValue('14b8a6');
    expect(input('G')).toHaveValue('184');
    await userEvent.clear(input('R'));
    // Ein leeres Feld ist noch keine Farbe: Die letzte gilt weiter.
    expect(input('R')).toBeInvalid();
    expect(input('Hex')).toHaveValue('#14B8A6');
    await userEvent.type(input('R'), '255');
    expect(onApply).not.toHaveBeenCalled();
    await apply();
    expect(onApply).toHaveBeenCalledExactlyOnceWith('#FFB8A6');
  });

  it('ein halber Farbcode gilt nicht, auch nicht seine ersten drei Zeichen', async () => {
    const { input, apply } = open();
    await userEvent.clear(input('Hex'));
    await userEvent.type(input('Hex'), '#3b82f');
    expect(input('G')).toHaveValue('72');
    await userEvent.type(input('Hex'), '{Enter}');
    await apply();
    expect(onApply).not.toHaveBeenCalled();
    expect(input('Hex')).toHaveValue('#3b82f');
    expect(input('Hex')).toBeInvalid();
    expect(input('Hex')).toHaveFocus();
    await userEvent.type(input('Hex'), '6');
    expect(input('Hex')).toBeValid();
    await apply();
    expect(onApply).toHaveBeenCalledExactlyOnceWith('#3B82F6');
  });

  it('Unsinn verschwindet, sobald es woanders weitergeht, zu viel wird 255, die Kurzform gilt beim Verlassen', async () => {
    const { input, field } = open();
    await userEvent.clear(input('B'));
    await userEvent.type(input('B'), 'x');
    expect(input('B')).toBeInvalid();
    fireEvent.keyDown(field, { key: 'ArrowRight' });
    expect(input('B')).toBeValid();
    for (const [name, text, after] of [['G', '999', '255'], ['Hex', '#ec4', '#EECC44']] as const) {
      await userEvent.clear(input(name));
      await userEvent.type(input(name), text);
      expect(input(name)).toHaveValue(text);
      await userEvent.tab();
      expect(input(name)).toHaveValue(after);
    }
  });

  it('die Eingabetaste wendet an', async () => {
    const { input } = open();
    await userEvent.clear(input('Hex'));
    await userEvent.type(input('Hex'), '#abc{Enter}');
    expect(onApply).toHaveBeenCalledExactlyOnceWith('#AABBCC');
  });

  it('Feld und Leiste gehen mit der Tastatur', () => {
    const { field, hue, input } = open('#FF0000');
    fireEvent.keyDown(field, { key: 'ArrowLeft', shiftKey: true });
    expect(field).toHaveAttribute('aria-valuetext', 'Sättigung 90 %, Helligkeit 100 %');
    fireEvent.keyDown(field, { key: 'ArrowDown' });
    expect(field).toHaveAttribute('aria-valuetext', 'Sättigung 90 %, Helligkeit 99 %');
    fireEvent.keyDown(field, { key: 'ArrowRight', shiftKey: true });
    fireEvent.keyDown(field, { key: 'ArrowRight', shiftKey: true });
    fireEvent.keyDown(field, { key: 'ArrowUp', shiftKey: true });
    expect(input('Hex')).toHaveValue('#FF0000');
    for (let i = 0; i < 4; i++) fireEvent.keyDown(hue, { key: 'PageDown' });
    expect(input('Hex')).toHaveValue('#00FF00');
    fireEvent.keyDown(hue, { key: 'ArrowUp' });
    expect(hue).toHaveAttribute('aria-valuenow', '119');
    fireEvent.keyDown(hue, { key: 'End' });
    expect(input('Hex')).toHaveValue('#FF0000');
  });

  it('Ziehen mit der Maus folgt dem Zeiger und bleibt im Feld', () => {
    const { field, hue, input } = open('#FF0000');
    const box = { left: 100, top: 50, width: 200, height: 100, right: 300, bottom: 150, x: 100, y: 50, toJSON: () => '' };
    for (const area of [field, hue]) {
      area.getBoundingClientRect = () => box;
      // jsdom only knows pointers that a real device has reported.
      let held = false;
      area.setPointerCapture = () => void (held = true);
      area.hasPointerCapture = () => held;
    }
    // Ohne das würde ein Ziehen über den Rand Text markieren und das nächste Ziehen ihn mitnehmen.
    hue.focus();
    expect(fireEvent.mouseDown(field)).toBe(false);
    expect(field).toHaveFocus();
    // Nur darüberfahren ändert nichts.
    fireEvent.pointerMove(field, { clientX: 150, clientY: 70 });
    expect(input('Hex')).toHaveValue('#FF0000');
    fireEvent.pointerDown(field, { button: 0, clientX: 200, clientY: 100 });
    expect(field).toHaveAttribute('aria-valuetext', 'Sättigung 50 %, Helligkeit 50 %');
    fireEvent.pointerMove(field, { clientX: 999, clientY: -20 });
    expect(field).toHaveAttribute('aria-valuetext', 'Sättigung 100 %, Helligkeit 100 %');
    fireEvent.pointerDown(hue, { button: 0, clientX: 110, clientY: 100 });
    expect(input('Hex')).toHaveValue('#00FFFF');
    // Die rechte Maustaste gehört nicht dem Wähler.
    fireEvent.pointerDown(hue, { button: 2, clientX: 110, clientY: 50 });
    expect(input('Hex')).toHaveValue('#00FFFF');
  });

  it('bei Grau und Schwarz bleibt der Farbton stehen', () => {
    const { hue, input, field } = open('#0000FF');
    fireEvent.change(input('Hex'), { target: { value: '#808080' } });
    expect(hue).toHaveAttribute('aria-valuenow', '240');
    fireEvent.change(input('Hex'), { target: { value: '#000000' } });
    expect(hue).toHaveAttribute('aria-valuenow', '240');
    expect(field).toHaveAttribute('aria-valuetext', 'Sättigung 0 %, Helligkeit 0 %');
  });

  it('Abbrechen, das Kreuz und Escape schließen, ohne etwas zu ändern', async () => {
    const { dialog } = open();
    await userEvent.click(screen.getByRole('button', { name: 'Abbrechen' }));
    await userEvent.click(screen.getByRole('button', { name: 'Farbwähler schließen' }));
    expect(onClose).toHaveBeenCalledTimes(2);
    // Escape: Das Fenster schließt sich selbst und meldet es.
    dialog.close();
    expect(onClose).toHaveBeenCalledTimes(3);
    expect(onApply).not.toHaveBeenCalled();
  });
});
