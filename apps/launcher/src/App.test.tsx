import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import { App } from './App';
import { useNav } from './stores/navigation';
import { useSettings } from './stores/settings';

function renderApp(splashMs = 0) {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={qc}>
      <App splashMs={splashMs} />
    </QueryClientProvider>,
  );
}

describe('App', () => {
  beforeEach(() => {
    useNav.setState({ page: 'home' });
    useSettings.setState({ themeId: 'darkbot', language: 'de', highContrast: false, reducedMotion: false, fontScale: 1 });
  });

  it('zeigt zuerst den Ladebildschirm', () => {
    renderApp(900);
    expect(screen.getByRole('status')).toHaveTextContent('DARKBOT LAUNCHER');
  });

  it('startet auf der Startseite mit Darkbot-Theme', () => {
    renderApp();
    expect(screen.getByRole('heading', { name: 'Willkommen zurück' })).toBeInTheDocument();
    expect(document.documentElement.dataset.themeId).toBe('darkbot');
    expect(document.documentElement.style.getPropertyValue('--dbl-background')).toBe('#130F20');
  });

  it('wechselt Theme und Sprache sofort, ohne Neustart', async () => {
    renderApp();
    await userEvent.click(screen.getByRole('button', { name: 'Einstellungen' }));
    await userEvent.click(screen.getByRole('radio', { name: 'Ozean' }));
    expect(document.documentElement.dataset.themeId).toBe('ozean');
    expect(document.documentElement.style.getPropertyValue('--dbl-primary')).toBe('#0EA5E9');

    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Sprache' }), 'en');
    expect(screen.getByRole('heading', { name: 'Settings' })).toBeInTheDocument();
    expect(document.documentElement.lang).toBe('en');
  });

  it('zeigt auf der Über-Seite den rechtlichen Hinweis', async () => {
    renderApp();
    await userEvent.click(screen.getByRole('button', { name: 'Einstellungen' }));
    expect(await screen.findByText(/Nicht von Mojang oder Microsoft genehmigt/)).toBeInTheDocument();
  });
});
