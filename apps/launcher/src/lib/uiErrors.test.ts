import { invoke } from '@tauri-apps/api/core';
import { expect, it, vi } from 'vitest';
import { logUiErrors } from './uiErrors';

const tauri = vi.hoisted(() => ({ desktop: true }));
vi.mock('./tauri', () => ({ isTauri: () => tauri.desktop }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn().mockResolvedValue(undefined) }));

it('writes errors of the window into the launcher log, but not without end', () => {
  const target = new EventTarget() as Window;
  logUiErrors(target);
  const rejected = (reason: unknown) => target.dispatchEvent(Object.assign(new Event('unhandledrejection'), { reason }));
  target.dispatchEvent(Object.assign(new Event('error'), { error: new TypeError('x is not a function'), message: 'y' }));
  target.dispatchEvent(Object.assign(new Event('error'), { message: 'Script error.' }));
  rejected({ code: 'busy', message: 'z' });
  rejected(undefined);
  const texts = vi.mocked(invoke).mock.calls.map(([cmd, args]) => [cmd, (args as { message: string }).message]);
  expect(texts[0]).toEqual(['ui_error', expect.stringMatching(/TypeError: x is not a function[\s\S]*uiErrors\.test/)]);
  expect(texts.slice(1)).toEqual([['ui_error', 'Script error.'], ['ui_error', '{"code":"busy","message":"z"}'], ['ui_error', 'undefined']]);
  for (let i = 0; i < 50; i++) rejected(i);
  expect(invoke).toHaveBeenCalledTimes(20);
});

it('does nothing in the browser preview', () => {
  vi.mocked(invoke).mockClear();
  tauri.desktop = false;
  const target = new EventTarget() as Window;
  logUiErrors(target);
  target.dispatchEvent(new Event('error'));
  expect(invoke).not.toHaveBeenCalled();
});
