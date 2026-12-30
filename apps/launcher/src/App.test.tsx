import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { emit } from '@tauri-apps/api/event';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { act, cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { TUTORIAL_KEY } from './components/FirstRun';
import { useGame } from './stores/game';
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

describe('in the desktop app', () => {
  let failed: unknown = null;
  const survival = { id: 'a', name: 'Survival', minecraft: '1.21', loader: 'vanilla', favorite: false, group: null, lastPlayedAt: null, playtimeSecs: 0, linked: false, running: false };

  beforeEach(() => {
    localStorage.setItem(TUTORIAL_KEY, '1');
    useNav.setState({ page: 'home' });
    useSettings.setState({ language: 'de' });
    useGame.setState({ slots: {}, selected: null, reveal: null, problem: null });
    mockIPC(
      (cmd) => {
        if (cmd === 'game_failed_start') {
          const once = failed;
          failed = null;
          return once;
        }
        const answers: Record<string, unknown> = {
          game_running: [],
          instances_list: { instances: [survival], broken: 0 },
          accounts_list: { persistent: true, desktop: true, accounts: [] },
        };
        if (cmd in answers) return answers[cmd];
        throw new Error(`not part of this test: ${cmd}`);
      },
      { shouldMockEvents: true },
    );
  });
  afterEach(() => {
    // First take the page away: it still signs off from the events.
    cleanup();
    clearMocks();
    // clearMocks leaves the empty object behind, and `isTauri` only asks if it is there.
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('tells why a start by shortcut failed, also if that was before the window had loaded', async () => {
    // jsdom has no layout: only which element is asked for.
    const scrolledTo: Element[] = [];
    Element.prototype.scrollIntoView = vi.fn(function (this: Element) {
      scrolledTo.push(this);
    });
    failed = { instanceId: 'a', error: { code: 'LAUNCH_NOT_INSTALLED', message: 'x' } };
    renderApp();
    const reason = await screen.findByText(/noch nicht vollständig installiert/);
    expect(useNav.getState().page).toBe('instances');
    // The row with the reason may be far down the page.
    expect(scrolledTo).toEqual([reason.closest('li')]);

    // From the tray, while another page is open.
    await userEvent.click(screen.getByRole('button', { name: 'Start' }));
    failed = { instanceId: 'a', error: { code: 'INSTANCE_LINK_MISSING', message: 'x' } };
    await act(() => emit('game-start-failed'));
    expect(await screen.findByText(/^Der verknüpfte Ordner ist nicht da\./)).toBeInTheDocument();
    expect(scrolledTo).toHaveLength(2);
    // Once per failed start, not whenever the page is opened.
    await userEvent.click(screen.getByRole('button', { name: 'Start' }));
    await userEvent.click(screen.getByRole('button', { name: 'Instanzen' }));
    expect(await screen.findByText(/^Der verknüpfte Ordner ist nicht da\./)).toBeInTheDocument();
    expect(scrolledTo).toHaveLength(2);
  });

  it('a shortcut to an instance that was deleted says so', async () => {
    failed = { instanceId: null, error: { code: 'INSTANCE_NOT_FOUND', message: 'x' } };
    renderApp();
    expect(await screen.findByText('Diese Instanz gibt es nicht mehr.')).toBeInTheDocument();
    expect(useNav.getState().page).toBe('instances');
  });

  it('after a crash the window shows the log and the cause, wherever it was', async () => {
    Element.prototype.scrollIntoView = vi.fn();
    renderApp();
    await userEvent.click(await screen.findByRole('button', { name: 'Einstellungen' }));
    const ended = { instanceId: 'a', secs: 9, stoppedByUser: false, findings: [], error: null, log: 'a.log' };
    await act(() => emit('game-exited', { ...ended, code: 0 }));
    expect(useNav.getState().page).toBe('settings');
    await act(() => emit('game-exited', { ...ended, code: 1, findings: [{ code: 'OUT_OF_MEMORY', detail: null }] }));
    expect(useNav.getState().page).toBe('instances');
    expect(await screen.findByRole('region', { name: 'Spiel-Log' })).toHaveTextContent('Das Spiel ist abgestürzt');
  });

  it('stays on the first page if nothing failed', async () => {
    renderApp();
    await waitFor(() => expect(screen.getByRole('option', { name: 'Survival · 1.21' })).toBeInTheDocument());
    expect(useNav.getState().page).toBe('home');
  });
});
