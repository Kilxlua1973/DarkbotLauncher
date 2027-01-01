import { screen } from '@testing-library/react';
import { expect, it } from 'vitest';
import { show } from '../test/profiles';
import { Shop } from './Shop';

it('zeigt die Bereiche mit „Kommt bald“ und verkauft nichts', () => {
  show(<Shop />);
  const areas = screen.getAllByRole('listitem');
  expect(areas.map((a) => a.querySelector('h2')?.textContent)).toEqual(['Cosmetics', 'Emotes', 'Bundles', 'Collections', 'DarkBot Premium', 'Partner']);
  for (const a of areas) expect(a).toHaveTextContent('Kommt bald');
  const shop = screen.getByRole('region', { name: 'Shop' });
  expect(shop.querySelector('button, a, input')).toBeNull();
  expect(shop).not.toHaveTextContent(/€|\$|\d/);
});
