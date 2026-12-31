import { beforeEach, expect, it } from 'vitest';
import { problem } from '../test/darkbot';
import { useDownloads } from './downloads';

beforeEach(() => useDownloads.setState(useDownloads.getInitialState(), true));
const store = () => useDownloads.getState();

it('etwas anderes laden: Der Fortschritt gehört zu seinem Profil, die Antwort kommt zurück', async () => {
  let ready = (_: string) => {};
  const run = store().work('Sodium', () => new Promise<string>((r) => (ready = r)), 'p1');
  expect(store()).toMatchObject({ running: true, version: 'Sodium', instance: 'p1', progress: null });
  // Ein zweites wartet nicht heimlich, es beginnt gar nicht.
  expect(await store().work('Iris', () => Promise.resolve('nie'))).toBeNull();
  expect(store().version).toBe('Sodium');
  ready('da');
  expect(await run).toBe('da');
  expect(store()).toMatchObject({ running: false, error: null, cancelled: false });
});

it('Abbrechen ist kein Fehler, ein Fehler bleibt stehen', async () => {
  expect(await store().work('Sodium', () => Promise.reject(problem('cancelled')))).toBeNull();
  expect(store()).toMatchObject({ running: false, cancelled: true, error: null });
  expect(await store().work('Sodium', () => Promise.reject(problem('MODRINTH_NETWORK')), 'p1')).toBeNull();
  expect(store()).toMatchObject({ running: false, cancelled: false, instance: 'p1', error: { code: 'MODRINTH_NETWORK' } });
  // Der nächste Lauf fängt ohne den alten Fehler an.
  expect(await store().work('Iris', () => Promise.resolve(1))).toBe(1);
  expect(store().error).toBeNull();
});
