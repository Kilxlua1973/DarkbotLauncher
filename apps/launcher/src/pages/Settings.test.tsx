import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import pkg from '../../package.json';
import { useSettings } from '../stores/settings';
import { Settings } from './Settings';

it('shows the licenses of everything the launcher contains', async () => {
  useSettings.setState({ language: 'de' });
  render(
    <QueryClientProvider client={new QueryClient()}>
      <Settings />
    </QueryClientProvider>,
  );
  const button = screen.getByRole('button', { name: 'Lizenzen der verwendeten Bausteine' });
  await userEvent.click(button);
  const list = await screen.findByRole('region', { name: 'Lizenzen der verwendeten Bausteine' });
  for (const [name, version] of Object.entries(pkg.dependencies)) expect(list).toHaveTextContent(`${name} ${version} (`);
  expect(list).toHaveTextContent(/\btauri 2\.\S+ \(/);
  await userEvent.click(button);
  expect(list).not.toBeInTheDocument();
});
