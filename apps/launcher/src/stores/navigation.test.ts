import { beforeEach, expect, it } from 'vitest';
import { areaOf, useNav } from './navigation';

const at = () => {
  const { page, profile, tab } = useNav.getState();
  return [page, profile, tab];
};
beforeEach(() => useNav.setState({ page: 'home', profile: null, tab: 'mods', past: [], future: [] }));

it('goes back and forward like a browser', () => {
  const { go, back, forward } = useNav.getState();
  back();
  forward();
  expect(at()).toEqual(['home', null, 'mods']);
  go('instances');
  go('profile', { profile: 'a', tab: 'worlds' });
  // The same page is no new place, another tab neither.
  go('profile', { profile: 'a', tab: 'worlds' });
  go('profile', { tab: 'logs' });
  expect(at()).toEqual(['profile', 'a', 'logs']);
  back();
  expect(at()).toEqual(['instances', null, 'mods']);
  forward();
  expect(at()).toEqual(['profile', 'a', 'logs']);
  back();
  back();
  expect(at()).toEqual(['home', null, 'mods']);
  // From here another way: what was ahead is gone.
  go('skins');
  expect(useNav.getState().future).toEqual([]);
});

it('another profile opens on its mods', () => {
  const { go } = useNav.getState();
  go('profile', { profile: 'a', tab: 'files' });
  go('profile', { profile: 'b' });
  expect(at()).toEqual(['profile', 'b', 'mods']);
  for (let i = 0; i < 100; i += 1) go(i % 2 ? 'home' : 'mods');
  expect(useNav.getState().past).toHaveLength(30);
});

it('a profile belongs to the list of the profiles', () => {
  expect([areaOf('profile'), areaOf('gallery'), areaOf('mods')]).toEqual(['instances', null, 'mods']);
});
