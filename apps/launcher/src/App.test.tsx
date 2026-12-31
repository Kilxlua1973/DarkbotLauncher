import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { emit } from '@tauri-apps/api/event';
import { clearMocks, mockIPC, mockWindows } from '@tauri-apps/api/mocks';
import { act, cleanup, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { TUTORIAL_KEY } from './components/FirstRun';
import { useDarkbotLogin } from './stores/darkbotLogin';
import { useGame } from './stores/game';
import { useNav } from './stores/navigation';
import { useSettings } from './stores/settings';
import { endRust, mockRust, overview, problem, PROFILE, SIGNED_IN, SIGNED_OUT, step, type Answers } from './test/darkbot';

function renderApp(splashMs = 0) {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  const view = render(
    <QueryClientProvider client={qc}>
      <App splashMs={splashMs} />
    </QueryClientProvider>,
  );
  return { ...view, qc };
}

describe('App', () => {
  beforeEach(() => {
    useNav.setState({ page: 'home' });
    useSettings.setState({ themeId: 'darkbot', accentColor: null, language: 'de', highContrast: false, reducedMotion: false, fontScale: 1 });
  });

  it('zeigt zuerst den Ladebildschirm', () => {
    renderApp(900);
    expect(screen.getAllByRole('status').map((s) => s.textContent)).toContainEqual(expect.stringContaining('DARKBOT LAUNCHER'));
  });

  it('startet auf der Startseite mit Darkbot-Theme', () => {
    renderApp();
    expect(screen.getByRole('heading', { name: 'Willkommen' })).toBeInTheDocument();
    expect(document.documentElement.dataset.themeId).toBe('darkbot');
    expect(document.documentElement.style.getPropertyValue('--dbl-background')).toBe('#000000');
  });

  it('wechselt Theme und Sprache sofort, ohne Neustart', async () => {
    renderApp();
    await userEvent.click(screen.getByRole('button', { name: 'Einstellungen' }));
    await userEvent.click(screen.getByRole('button', { name: 'Design' }));
    await userEvent.click(screen.getByRole('radio', { name: 'Ozean' }));
    expect(document.documentElement.dataset.themeId).toBe('ozean');
    expect(document.documentElement.style.getPropertyValue('--dbl-primary')).toBe('#0EA5E9');

    await userEvent.click(screen.getByRole('button', { name: 'Allgemein' }));
    await userEvent.click(screen.getByRole('radio', { name: 'Pink' }));
    expect(document.documentElement.style.getPropertyValue('--dbl-primary')).toBe('#EC4899');
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Sprache' }), 'en');
    expect(screen.getByRole('heading', { name: 'Settings' })).toBeInTheDocument();
    expect(document.documentElement.lang).toBe('en');
  });

  it('zeigt auf der Über-Seite den rechtlichen Hinweis', async () => {
    renderApp();
    await userEvent.click(screen.getByRole('button', { name: 'Einstellungen' }));
    await userEvent.click(screen.getByRole('button', { name: 'Über und Rechtliches' }));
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
    useGame.setState({ slots: {}, reveal: null, problem: null });
    mockWindows('main');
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
          darkbot_state: SIGNED_OUT,
          content_list: { items: [], missing: [], unknown: 0, shaderModMissing: false },
          worlds_list: [],
          shots_list: [],
          logs_list: [],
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
    await userEvent.click(screen.getByRole('button', { name: 'Profile' }));
    expect(await screen.findByText(/^Der verknüpfte Ordner ist nicht da\./)).toBeInTheDocument();
    expect(scrolledTo).toHaveLength(2);
  });

  it('a failed start stays on the page of its profile if that is open', async () => {
    renderApp();
    await screen.findByRole('option', { name: 'Survival · 1.21' });
    act(() => useNav.getState().go('profile', { profile: 'a', tab: 'worlds' }));
    failed = { instanceId: 'a', error: { code: 'INSTANCE_LINK_MISSING', message: 'x' } };
    await act(() => emit('game-start-failed'));
    expect(await screen.findByText(/^Der verknüpfte Ordner ist nicht da\./)).toBeInTheDocument();
    expect(useNav.getState()).toMatchObject({ page: 'profile', profile: 'a', tab: 'worlds' });
  });

  it('a shortcut to a profile that was deleted says so', async () => {
    failed = { instanceId: null, error: { code: 'INSTANCE_NOT_FOUND', message: 'x' } };
    renderApp();
    expect(await screen.findByText('Dieses Profil gibt es nicht mehr.')).toBeInTheDocument();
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
    expect(useNav.getState()).toMatchObject({ page: 'profile', profile: 'a', tab: 'logs' });
    const log = await screen.findByRole('region', { name: 'Protokoll' });
    expect(log).toHaveTextContent('Das Spiel ist abgestürzt');
    expect(within(log).getByText(/^Zu wenig Arbeitsspeicher/)).toBeInTheDocument();
  });

  it('stays on the first page if nothing failed', async () => {
    renderApp();
    await waitFor(() => expect(screen.getByRole('option', { name: 'Survival · 1.21' })).toBeInTheDocument());
    expect(useNav.getState().page).toBe('home');
  });
});

describe('the DarkBot account', () => {
  const role = (name: string) => screen.queryByText(name, { selector: 'dd' });
  const page = () => useNav.getState().page;
  const owner = { ...SIGNED_IN, profile: { ...PROFILE, role: 'owner' as const } };

  function start(more: Answers) {
    const answers: Answers = {
      game_running: [],
      game_failed_start: null,
      instances_list: { instances: [], broken: 0 },
      accounts_list: { persistent: true, accounts: [] },
      darkbot_overview: () => overview(),
      darkbot_messages: { messages: [], more: false, unread: 0 },
      darkbot_devices: [],
      ...more,
    };
    return { answers, ...mockRust(answers), ...renderApp() };
  }

  beforeEach(() => {
    localStorage.setItem(TUTORIAL_KEY, '1');
    useNav.setState({ page: 'home' });
    useSettings.setState({ language: 'de' });
    useDarkbotLogin.getState().finish();
  });
  afterEach(endRust);

  it('asks DarkBot nothing until the page is opened', async () => {
    const rust = start({ darkbot_state: SIGNED_IN });
    await waitFor(() => expect(rust.sent('darkbot_state').length).toBeGreaterThan(0));
    await act(async () => undefined);
    expect(rust.asked()).toEqual([]);
    await userEvent.click(screen.getByRole('button', { name: 'DarkBot' }));
    expect(await screen.findByRole('region', { name: 'Deine Bots' })).toBeInTheDocument();
  });

  it('the role comes from the server and goes when the account goes', async () => {
    const { answers } = start({ darkbot_state: { ...SIGNED_IN, profile: null } });
    await userEvent.click(screen.getByRole('button', { name: 'DarkBot' }));
    await screen.findByRole('region', { name: 'Dein Konto' });
    // Angemeldet, aber in diesem Lauf noch nicht bestätigt.
    expect(screen.queryByText('Rolle')).toBeNull();

    answers.darkbot_state = owner;
    await act(() => emit('darkbot-changed'));
    await waitFor(() => expect(role('Owner')).toBeInTheDocument());

    answers.darkbot_state = SIGNED_OUT;
    await act(() => emit('darkbot-changed'));
    await waitFor(() => expect(role('Owner')).toBeNull());
  });

  it('a change while the very first answer is still on its way is not lost', async () => {
    const answer: ((state: unknown) => void)[] = [];
    start({ darkbot_state: () => new Promise((done) => answer.push(done)) });
    // Once by itself and once more when the listeners are there.
    await waitFor(() => expect(answer).toHaveLength(2));
    await act(() => emit('darkbot-changed'));
    await waitFor(() => expect(answer).toHaveLength(3));
    await act(async () => answer.forEach((done, i) => done(i === 2 ? { ...SIGNED_OUT, signedOut: { reason: 'ended', at: 1 } } : owner)));
    await userEvent.click(screen.getByRole('button', { name: 'DarkBot' }));
    expect(await screen.findByText(/^DarkBot hat diesen Launcher abgemeldet\./)).toBeInTheDocument();
  });

  it('without an account a left-over profile counts for nothing', async () => {
    const { sent } = start({ darkbot_state: { ...owner, account: null } });
    await waitFor(() => expect(sent('darkbot_state').length).toBeGreaterThan(0));
    await userEvent.click(screen.getByRole('button', { name: 'DarkBot' }));
    expect(await screen.findByRole('button', { name: 'Browser öffnen' })).toBeInTheDocument();
    expect(role('Owner')).toBeNull();
  });

  it('confirmed in the browser: the launcher shows the page where it goes on', async () => {
    start({ darkbot_state: SIGNED_OUT, darkbot_login_browser: () => step.browser() });
    await userEvent.click(screen.getByRole('button', { name: 'DarkBot' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Browser öffnen' }));
    await screen.findByText('42');
    await userEvent.click(screen.getByRole('button', { name: 'Start' }));

    await act(() => emit('darkbot-login', step.browser({ seen: true })));
    expect(page()).toBe('home');
    await act(() => emit('darkbot-login', { ...step.confirm(), attemptId: 'older' }));
    expect(page()).toBe('home');
    await act(() => emit('darkbot-login', step.confirm()));
    expect(page()).toBe('darkbot');
    expect(screen.getByRole('region', { name: 'Bist du das?' })).toBeInTheDocument();
  });

  it('an attempt that fails in the background says why', async () => {
    start({ darkbot_state: SIGNED_OUT, darkbot_login_browser: () => step.browser() });
    await userEvent.click(screen.getByRole('button', { name: 'DarkBot' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Browser öffnen' }));
    await screen.findByText('42');
    await act(() => emit('darkbot-login-failed', { attemptId: 'a1', ...problem('LOGIN_EXPIRED') }));
    expect(screen.getByRole('alert')).toHaveTextContent('Diese Anmeldung ist abgelaufen. Bitte fang noch einmal an.');
    expect(screen.queryByText('42')).toBeNull();
  });

  it('ended on another device: back to the login, with the reason, and nothing of the account is left', async () => {
    const { answers, qc } = start({ darkbot_state: SIGNED_IN });
    await userEvent.click(screen.getByRole('button', { name: 'DarkBot' }));
    await screen.findByRole('region', { name: 'Deine Bots' });
    expect(qc.getQueryCache().findAll({ queryKey: ['darkbot', 'data'] })).toHaveLength(3);
    answers.darkbot_state = { ...SIGNED_OUT, signedOut: { reason: 'ended', at: 1 } };
    await act(() => emit('darkbot-changed'));
    expect(await screen.findByText(/^DarkBot hat diesen Launcher abgemeldet\./)).toBeInTheDocument();
    expect(qc.getQueryCache().findAll({ queryKey: ['darkbot', 'data'] })).toEqual([]);
  });
});
