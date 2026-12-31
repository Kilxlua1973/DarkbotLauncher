import { focusManager, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { de } from '../i18n/de';
import { en } from '../i18n/en';
import { BOT_REASONS, BOT_STATES, END_REASONS, SECOND_WAYS, type Device, type Message } from '../lib/darkbot';
import { createQueryClient } from '../lib/queryClient';
import { useDarkbotLogin } from '../stores/darkbotLogin';
import { useSettings } from '../stores/settings';
import { blocked, endRust, fail, mockRust, no, ok, overview, problem, PROFILE, SIGNED_IN, SIGNED_OUT, step, type Answers } from '../test/darkbot';
import { readRepoFile } from '../test/repo';
import { DarkBot } from './DarkBot';

const message = (id: number, more: Partial<Message> = {}): Message => ({
  id,
  category: 'system',
  title: `Meldung ${id}`,
  text: `Text ${id}`,
  read: true,
  at: 1_798_000_000,
  ...more,
});
const device = (id: string, more: Partial<Device> = {}): Device => ({
  id,
  name: `Gerät ${id}`,
  platform: 'android',
  appVersion: null,
  createdAt: null,
  lastSeenAt: 1_798_000_000,
  current: false,
  ...more,
});

const HERE = device('1', { name: 'DarkBot Launcher (Linux)', platform: 'andere', current: true });

/** Alles in Ordnung, ein Bot, keine Meldung, nur dieses Gerät. */
const signedIn = (more: Answers = {}): Answers => ({
  darkbot_state: SIGNED_IN,
  darkbot_overview: () => overview(),
  darkbot_messages: { messages: [], more: false, unread: 0 },
  darkbot_devices: [HERE],
  ...more,
});

function show(answers: Answers) {
  const rust = mockRust(answers);
  const client = createQueryClient();
  const open = () =>
    render(
      <QueryClientProvider client={client}>
        <DarkBot />
      </QueryClientProvider>,
    );
  let page = open();
  /** Auf eine andere Seite des Launchers und wieder zurück; `meanwhile` passiert dazwischen. */
  const lookElsewhere = async (meanwhile?: () => void) => {
    page.unmount();
    await act(async () => meanwhile?.());
    page = open();
  };
  return { ...rust, lookElsewhere };
}

const button = (name: string | RegExp) => screen.getByRole('button', { name });
const click = async (name: string | RegExp) => userEvent.click(await screen.findByRole('button', { name }));
const card = (name: string) => within(screen.getByRole('region', { name }));

/** Was ins Bild geholt wurde: jsdom hat kein Layout. */
let revealed: Element[];

beforeEach(() => {
  revealed = [];
  Element.prototype.scrollIntoView = function () {
    revealed.push(this);
  };
  useSettings.setState({ language: 'de' });
  useDarkbotLogin.getState().finish();
  useDarkbotLogin.setState({ cancelled: false, leftBehind: false, signingOut: false, signOutFailure: null });
});
afterEach(() => {
  endRust();
  focusManager.setFocused(undefined);
  vi.useRealTimers();
});

describe('signed out', () => {
  it('says what signing in brings and asks DarkBot nothing by itself', async () => {
    const rust = show({ darkbot_state: SIGNED_OUT });
    expect(await screen.findByText(/^Melde dich mit deinem DarkBot-Konto an\./)).toBeInTheDocument();
    expect(screen.getByRole('region', { name: 'Im Browser bestätigen' })).toBeInTheDocument();
    expect(screen.getByRole('region', { name: 'Code aus \\login eingeben' })).toBeInTheDocument();
    expect(rust.asked()).toEqual([]);
  });

  it.each(END_REASONS)('ended by DarkBot (%s): tells why', async (reason) => {
    show({ darkbot_state: { ...SIGNED_OUT, signedOut: { reason, at: 1 } } });
    expect(await screen.findByText(de[`darkbot.ended.${reason}`])).toBeInTheDocument();
  });

  it('warns before the login if it cannot be kept, and looks for the keychain again on a click', async () => {
    const answers: Answers = { darkbot_state: { ...SIGNED_OUT, persistent: false }, darkbot_keychain_retry: fail('KEYCHAIN_UNAVAILABLE') };
    const rust = show(answers);
    expect(await screen.findByText(de['account.notPersistent'])).toBeInTheDocument();
    expect(rust.asked()).toEqual([]);
    await click('Erneut versuchen');
    expect(await screen.findByRole('alert')).toHaveTextContent(/Schlüsselbund/);
    answers.darkbot_keychain_retry = null;
    await click('Erneut versuchen');
    await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
    expect(rust.asked()).toEqual(['darkbot_keychain_retry', 'darkbot_keychain_retry']);
  });

  it('an unreadable state can be tried again', async () => {
    const answers: Answers = { darkbot_state: fail('STORAGE_ERROR') };
    show(answers);
    // Einmal versucht es react-query selbst noch einmal.
    expect(await screen.findByRole('alert', {}, { timeout: 4000 })).toHaveTextContent(/^Die Angaben zur Anmeldung/);
    answers.darkbot_state = SIGNED_OUT;
    await click('Erneut versuchen');
    expect(await screen.findByRole('button', { name: 'Browser öffnen' })).toBeInTheDocument();
  });

  it('in the browser preview there is no account', async () => {
    render(
      <QueryClientProvider client={createQueryClient()}>
        <DarkBot />
      </QueryClientProvider>,
    );
    expect(await screen.findByText(de['darkbot.desktopOnly'])).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Browser öffnen' })).toBeNull();
  });
});

describe('confirming in the browser', () => {
  it('shows the number and how long it is valid, and can be cancelled', async () => {
    const rust = show({ darkbot_state: SIGNED_OUT, darkbot_login_browser: () => step.browser(), darkbot_login_open_browser: null, darkbot_login_cancel: { confirmed: true } });
    await click('Browser öffnen');
    expect(await screen.findByText('42')).toBeInTheDocument();
    expect(screen.getByRole('timer')).toHaveTextContent(/^Gültig noch (2:00|1:5\d)$/);
    expect(screen.queryByRole('alert')).toBeNull();
    // Der benutzte Knopf ist weg, der Fokus steht beim neuen Schritt.
    expect(screen.getByRole('region', { name: 'Im Browser bestätigen' })).toHaveFocus();

    await click('Browser erneut öffnen');
    expect(rust.sent('darkbot_login_open_browser')).toEqual([{ attemptId: 'a1' }]);
    await click('Abbrechen');
    expect(rust.sent('darkbot_login_cancel')).toEqual([{ attemptId: 'a1' }]);
    expect(screen.getByRole('status')).toHaveTextContent('Abgebrochen. In diesem Launcher wurde nichts gespeichert.');
  });

  it('once the page is open only the number is missing', async () => {
    show({ darkbot_state: SIGNED_OUT, darkbot_login_browser: () => step.browser() });
    await click('Browser öffnen');
    await screen.findByText('42');
    act(() => useDarkbotLogin.getState().onStep(step.browser({ seen: true })));
    expect(screen.getByRole('status')).toHaveTextContent('Die Seite ist offen. Es fehlt nur noch die Zahl.');
  });

  it('without a browser the link is there to copy', async () => {
    show({ darkbot_state: SIGNED_OUT, darkbot_login_browser: () => step.browser({ browserOpened: false }) });
    await click('Browser öffnen');
    expect(await screen.findByRole('alert')).toHaveTextContent('Der Browser hat sich nicht geöffnet.');
    expect(screen.getByText('https://dark-bot.eu/app/#/x')).toBeInTheDocument();
    expect(button('Link kopieren')).toBeInTheDocument();
  });

  it('the same if opening it again fails', async () => {
    show({ darkbot_state: SIGNED_OUT, darkbot_login_browser: () => step.browser(), darkbot_login_open_browser: fail('BROWSER_OPEN_FAILED') });
    await click('Browser öffnen');
    await click('Browser erneut öffnen');
    expect(await screen.findByText('https://dark-bot.eu/app/#/x')).toBeInTheDocument();
    expect(screen.getByText('42')).toBeInTheDocument();
  });

  it.each([
    ['NETWORK_OFFLINE', {}, /^Keine Verbindung zu DarkBot\./],
    ['SERVICE_UNAVAILABLE', {}, /^DarkBot ist gerade nicht erreichbar\./],
    ['MAINTENANCE', { notice: 'Ab 21 Uhr wieder da.' }, /gewartet.*DarkBot schreibt dazu: Ab 21 Uhr wieder da\./],
    ['LOGIN_REJECTED', {}, /^Die Anmeldung wurde abgelehnt\.$/],
    ['SECOND_STEP_UNKNOWN', {}, /^DarkBot verlangt hier noch einen Schritt, den dieser Launcher nicht kennt\./],
    ['BRAND_NEW_CODE', {}, /^Etwas ist schiefgelaufen\./],
  ])('%s: says so, and one can start again', async (code, more, text) => {
    show({ darkbot_state: SIGNED_OUT, darkbot_login_browser: fail(code, more) });
    await click('Browser öffnen');
    expect(await screen.findByRole('alert')).toHaveTextContent(text);
    expect(button('Browser öffnen')).toBeEnabled();
  });

  it('without the page at DarkBot the code is one click away', async () => {
    show({ darkbot_state: SIGNED_OUT, darkbot_login_browser: fail('BROWSER_PAGE_MISSING', { retryable: false }) });
    await click('Browser öffnen');
    expect(await screen.findByRole('alert')).toHaveTextContent(/^Im Browser bestätigen geht gerade nicht.*Nimm stattdessen den Code aus \\login\.$/);
    expect(screen.queryByText('42')).toBeNull();
    await click('Code aus \\login eingeben');
    expect(screen.getByRole('textbox', { name: 'Dein Code' })).toHaveFocus();
  });

  it('when DarkBot slows down it says for how long', async () => {
    show({ darkbot_state: SIGNED_OUT, darkbot_login_browser: fail('RATE_LIMITED', { retryAfter: 90 }) });
    await click('Browser öffnen');
    const reason = await screen.findByRole('alert');
    expect(reason).toHaveTextContent(/^Zu viele Anfragen/);
    expect(screen.getByRole('timer')).toHaveTextContent(/^Weiter geht es in 1:(3[01]|2\d)\.$/);
    expect(revealed).toEqual([reason.parentElement]);
  });
});

describe('with the code from the bot', () => {
  it('without consent nothing is sent, not even with Enter', async () => {
    const rust = show({ darkbot_state: SIGNED_OUT, darkbot_login_code: () => step.confirm() });
    await userEvent.type(await screen.findByRole('textbox', { name: 'Dein Code' }), 'dark-abcd-efgh');
    await click('Anmelden');
    expect(screen.getByRole('alert')).toHaveTextContent(/^Bitte setz zuerst das Häkchen\. Es wurde nichts gesendet/);
    const consent = screen.getByRole('checkbox', { name: /Datenschutzerklärung.*Nutzungsbedingungen.*mindestens 12 Jahre/ });
    expect(consent).toHaveFocus();
    await userEvent.type(screen.getByRole('textbox', { name: 'Dein Code' }), '{Enter}');
    expect(rust.asked()).toEqual([]);

    await userEvent.click(consent);
    await click('Anmelden');
    expect(await screen.findByRole('region', { name: 'Bist du das?' })).toBeInTheDocument();
    expect(rust.sent('darkbot_login_code')).toEqual([{ code: 'dark-abcd-efgh', consent: true }]);
  });

  it('what one agrees to can be read', async () => {
    const answers: Answers = { darkbot_state: SIGNED_OUT, darkbot_open_page: null };
    const rust = show(answers);
    await click('Datenschutzerklärung lesen');
    await click('Nutzungsbedingungen lesen');
    expect(rust.sent('darkbot_open_page')).toEqual([{ page: 'privacy' }, { page: 'terms' }]);
    answers.darkbot_open_page = fail('BROWSER_OPEN_FAILED');
    await click('Datenschutzerklärung lesen');
    expect(await screen.findByRole('alert')).toHaveTextContent('Der Browser konnte nicht geöffnet werden.');
  });

  it.each([
    ['CODE_FORMAT', /DARK-XXXX-XXXX/],
    ['CODE_WRONG', /stimmt nicht oder ist abgelaufen/],
  ])('%s is told next to the field, and the input stays', async (code, text) => {
    show({ darkbot_state: SIGNED_OUT, darkbot_login_code: fail(code) });
    await userEvent.type(await screen.findByRole('textbox', { name: 'Dein Code' }), 'DARK-AAAA-BBBB');
    await userEvent.click(screen.getByRole('checkbox'));
    await click('Anmelden');
    expect(await card('Code aus \\login eingeben').findByRole('alert')).toHaveTextContent(text);
    expect(screen.getByRole('textbox', { name: 'Dein Code' })).toHaveValue('DARK-AAAA-BBBB');
  });
});

describe('second step', () => {
  /** Mit dem Code angemeldet, jetzt fehlt noch `next`. */
  async function reach(next: () => unknown, more: Answers = {}) {
    const rust = show({ darkbot_state: SIGNED_OUT, darkbot_login_code: next, ...more });
    await userEvent.type(await screen.findByRole('textbox', { name: 'Dein Code' }), 'DARK-ABCD-EFGH');
    await userEvent.click(screen.getByRole('checkbox'));
    await click('Anmelden');
    await screen.findByRole('region', { name: 'Noch ein Schritt' });
    return rust;
  }

  it.each([
    ['password', 'Passwort deines DarkBot-Kontos', 'PASSWORD_WRONG', 'Das Passwort stimmt nicht.'],
    ['app', 'Code oder Reservecode', 'CODE_WRONG', 'Der Code stimmt nicht oder ist abgelaufen.'],
  ] as const)('%s: a typo can be corrected', async (way, label, code, text) => {
    const answers: Answers = { darkbot_login_second: fail(code) };
    const rust = await reach(() => step.second(way), answers);
    const field = screen.getByLabelText(label);
    expect(field).toHaveAttribute('type', way === 'password' ? 'password' : 'text');
    expect(field).toHaveFocus();
    expect(button('Weiter')).toBeDisabled();
    await userEvent.type(field, 'geheim 1{Enter}');
    expect(await screen.findByRole('alert')).toHaveTextContent(text);
    expect(rust.sent('darkbot_login_second')).toEqual([{ attemptId: 'a1', input: 'geheim 1' }]);
  });

  it('after a right one: is this you?', async () => {
    await reach(() => step.second('app'), { darkbot_login_second: () => step.confirm() });
    await userEvent.type(screen.getByLabelText('Code oder Reservecode'), '123456');
    await click('Weiter');
    expect(await screen.findByRole('region', { name: 'Bist du das?' })).toHaveFocus();
  });

  it('the password step also fits after the browser: nobody typed in a code there', async () => {
    show({ darkbot_state: SIGNED_OUT, darkbot_login_browser: () => step.browser() });
    await click('Browser öffnen');
    await screen.findByText('42');
    act(() => useDarkbotLogin.getState().onStep(step.second('password')));
    const ask = screen.getByRole('region', { name: 'Noch ein Schritt' });
    expect(ask).toHaveTextContent('Der erste Schritt ist geschafft.');
    for (const texts of [de, en]) expect(texts['darkbot.second.password']).not.toMatch(/code/i);
  });

  it('too many wrong codes: back to the start, with the reason from DarkBot', async () => {
    const notice = 'Zu viele falsche Codes. Bitte melde dich neu an.';
    await reach(() => step.second('app'), { darkbot_login_second: fail('LOGIN_REJECTED', { notice }) });
    await userEvent.type(screen.getByLabelText('Code oder Reservecode'), '000000{Enter}');
    expect(await screen.findByRole('alert')).toHaveTextContent(`Die Anmeldung wurde abgelehnt.DarkBot schreibt dazu: ${notice}`);
    expect(button('Browser öffnen')).toBeEnabled();
  });

  it('expired: back to the start', async () => {
    await reach(() => step.second('app'), { darkbot_login_second: fail('LOGIN_EXPIRED') });
    await userEvent.type(screen.getByLabelText('Code oder Reservecode'), '123456{Enter}');
    expect(await screen.findByRole('alert')).toHaveTextContent('Diese Anmeldung ist abgelaufen. Bitte fang noch einmal an.');
    expect(button('Browser öffnen')).toBeEnabled();
  });

  it('a new device: the number for the known one, or the code from the e-mail', async () => {
    await reach(() => step.second('device', { number: '73', mail: true, approval: true }));
    expect(screen.getByLabelText('Code aus der E-Mail')).toBeInTheDocument();
    expect(screen.getByText('73')).toBeInTheDocument();
    expect(screen.getByText(/Einstellungen → Sicherheit → Anmeldung freigeben/)).toBeInTheDocument();
  });

  it('without an e-mail there is nothing to type in', async () => {
    await reach(() => step.second('device', { number: '73', approval: true }));
    expect(screen.queryByRole('textbox')).toBeNull();
    expect(screen.queryByRole('button', { name: 'Weiter' })).toBeNull();
    expect(screen.getByRole('status')).toHaveTextContent('Warte auf die Freigabe …');
  });
});

describe('is this you?', () => {
  async function reach(answers: Answers) {
    const rust = show({ darkbot_state: SIGNED_OUT, darkbot_login_browser: () => step.confirm(), ...answers });
    await click('Browser öffnen');
    await screen.findByRole('region', { name: 'Bist du das?' });
    return rust;
  }

  it('shows whose account it is, and yes keeps it', async () => {
    const answers = signedIn({ darkbot_state: SIGNED_OUT, darkbot_login_browser: () => step.confirm({ newAccount: true }) });
    answers.darkbot_login_confirm = () => {
      answers.darkbot_state = SIGNED_IN;
      return null;
    };
    const rust = show(answers);
    await click('Browser öffnen');
    const ask = await screen.findByRole('region', { name: 'Bist du das?' });
    for (const text of ['Nyx', '@nyx.dark', 'DarkBot-ID DB-4F7K', de['darkbot.confirm.new']]) expect(within(ask).getByText(text)).toBeInTheDocument();
    await click('Ja, das bin ich');
    expect(await screen.findByRole('region', { name: 'Dein Konto' })).toBeInTheDocument();
    expect(rust.sent('darkbot_login_confirm')).toEqual([{ attemptId: 'a1' }]);
    expect(rust.sent('darkbot_login_cancel')).toEqual([]);
  });

  it('no: nothing is kept', async () => {
    const rust = await reach({ darkbot_login_cancel: { confirmed: true } });
    await click('Nein, das bin ich nicht');
    expect(rust.sent('darkbot_login_cancel')).toEqual([{ attemptId: 'a1' }]);
    expect(rust.sent('darkbot_login_confirm')).toEqual([]);
    expect(screen.getByRole('status')).toHaveTextContent(de['darkbot.cancelled']);
  });

  it('no, but DarkBot does not know: says that the device may still be listed there', async () => {
    // Auch neben dem Grund, aus dem DarkBot die vorige Anmeldung beendet hat.
    const ended = { ...SIGNED_OUT, signedOut: { reason: 'expired', at: 1 } };
    await reach({ darkbot_state: ended, darkbot_login_cancel: { confirmed: false } });
    await click('Nein, das bin ich nicht');
    expect(await screen.findByText(de['darkbot.leftBehind'])).toBeInTheDocument();
    expect(screen.getByText(de['darkbot.cancelled'])).toBeInTheDocument();
    expect(screen.getByText(de['darkbot.ended.expired'])).toBeInTheDocument();
  });

  it('if it cannot be stored, a second yes is possible', async () => {
    await reach({ darkbot_login_confirm: fail('KEYCHAIN_UNAVAILABLE') });
    await click('Ja, das bin ich');
    expect(await screen.findByRole('alert')).toHaveTextContent(/Schlüsselbund/);
    expect(button('Ja, das bin ich')).toBeEnabled();
  });
});

describe('signed in', () => {
  it('shows account, platforms and bots as DarkBot reports them', async () => {
    show(signedIn());
    await screen.findByRole('region', { name: 'DarkBot-Status' });
    const account = card('Dein Konto');
    expect(account.getByText('@nyx.dark')).toBeInTheDocument();
    expect(account.getByText('Nutzer')).toBeInTheDocument();
    const rows = card('DarkBot-Status').getAllByRole('listitem').map((li) => li.textContent);
    // Von Telegram sagt DarkBot nichts: unbekannt, nicht offline.
    expect(rows).toEqual(['WhatsAppOnlineverknüpft als •••95', 'DiscordOfflinenicht verknüpft', 'TelegramUnbekanntnicht verknüpft']);
    expect(card('Deine Bots').getByRole('listitem')).toHaveTextContent(/^DarkBot•••95Verbunden · seit /);
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('claims no role before DarkBot has confirmed one', async () => {
    show(signedIn({ darkbot_state: { ...SIGNED_IN, profile: null } }));
    await screen.findByRole('region', { name: 'DarkBot-Status' });
    expect(card('Dein Konto').queryByText('Rolle')).toBeNull();
  });

  it('without a connection to the bot nothing is called offline', async () => {
    show(signedIn({ darkbot_overview: () => overview({ platforms: ok({ bridge: 'unreachable', platforms: [], checkedAt: null }) }) }));
    expect(await screen.findByText(/^Der Bot meldet sich gerade nicht\./)).toBeInTheDocument();
    expect(card('DarkBot-Status').getAllByText('Unbekannt')).toHaveLength(3);
    expect(card('DarkBot-Status').queryByText('Offline')).toBeNull();
  });

  it('no bot assigned is a normal state', async () => {
    show(signedIn({ darkbot_overview: () => overview({ bots: ok({ scope: 'none', bots: [] }) }) }));
    expect(await screen.findByText(/^Deinem Konto ist kein Bot zugeordnet\./)).toBeInTheDocument();
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('if one part fails, the others stay', async () => {
    show(signedIn({ darkbot_overview: () => overview({ bots: no(problem('BOT_UNREACHABLE', { detail: 'HTTP 502' })) }) }));
    expect(await screen.findByRole('alert')).toHaveTextContent(/^Der Bot antwortet gerade nicht\./);
    expect(card('Deine Bots').getByText('BOT_UNREACHABLE · HTTP 502')).toBeInTheDocument();
    expect(card('DarkBot-Status').getByText('Online')).toBeInTheDocument();
  });

  it.each([
    ['email', 'EMAIL_UNCONFIRMED', 'Bestätige deine E-Mail-Adresse'],
    ['secondFactor', 'SECOND_FACTOR_REQUIRED', 'Richte die zweistufige Anmeldung ein'],
  ] as const)('%s missing: says what to do and asks only for the devices', async (gate, code, title) => {
    const locked = no(problem(code));
    const rust = show(signedIn({ darkbot_overview: () => overview({ profile: ok({ ...PROFILE, gate }), platforms: locked, bots: locked }) }));
    expect(await screen.findByRole('region', { name: title })).toHaveTextContent('auf der Seite deines DarkBot-Kontos');
    expect(await screen.findByText('DarkBot Launcher (Linux)')).toBeInTheDocument();
    expect(screen.queryByRole('alert')).toBeNull();
    expect(screen.queryByRole('region', { name: 'Deine Bots' })).toBeNull();
    expect(rust.sent('darkbot_messages')).toEqual([]);
  });

  it('during maintenance the team still sees everything, with a note', async () => {
    show(signedIn({ darkbot_overview: () => overview({ service: ok({ version: null, maintenance: true, notice: 'Wir bauen um.' }) }) }));
    expect(await screen.findByText(/^DarkBot wird gerade gewartet\./)).toBeInTheDocument();
    expect(screen.getByText('DarkBot schreibt dazu: Wir bauen um.')).toBeInTheDocument();
    expect(card('DarkBot-Status').getByText('Online')).toBeInTheDocument();
  });

  it.each([
    ['NETWORK_OFFLINE', {}, /^Keine Verbindung zu DarkBot\./],
    ['MAINTENANCE', { notice: 'Wir bauen um.' }, /gewartet.*Wir bauen um\./],
    ['ACCOUNT_LOCKED', {}, /gesperrt/],
  ])('%s: one notice instead of old numbers, and it goes on by a click', async (code, more, text) => {
    const answers = signedIn();
    const rust = show(answers);
    await screen.findByRole('region', { name: 'DarkBot-Status' });
    await screen.findByText('Noch keine Meldungen.');
    // Die nächste Abfrage geht schief.
    const { darkbot_overview: good } = answers;
    answers.darkbot_overview = () => blocked(problem(code, more));
    const before = rust.sent('darkbot_messages').length;
    act(() => void focusManager.setFocused(false));
    vi.spyOn(Date, 'now').mockReturnValue(Date.now() + 31_000);
    act(() => void focusManager.setFocused(true));
    expect(await screen.findByRole('alert')).toHaveTextContent(text);
    vi.restoreAllMocks();
    expect(screen.getAllByRole('alert')).toHaveLength(1);
    for (const name of ['DarkBot-Status', 'Deine Bots', 'Meldungen', 'Angemeldete Geräte']) expect(screen.queryByRole('region', { name })).toBeNull();
    expect(rust.sent('darkbot_messages')).toHaveLength(before);

    answers.darkbot_overview = good;
    await click('Erneut versuchen');
    expect(await screen.findByRole('region', { name: 'DarkBot-Status' })).toBeInTheDocument();
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it.each([true, false])('"only until the launcher closes" stands there only if it is true (kept: %s)', async (kept) => {
    // Dass der Schlüsselbund gerade fehlt, heißt noch nichts: Die Anmeldung kann trotzdem darin liegen.
    show(signedIn({ darkbot_state: { ...SIGNED_IN, persistent: false, account: { ...SIGNED_IN.account, kept } } }));
    await screen.findByRole('region', { name: 'Dein Konto' });
    expect(screen.queryAllByText(de['account.notPersistent'])).toHaveLength(kept ? 0 : 1);
  });

  it('without the keychain "try again" looks for it first', async () => {
    const locked = () => blocked(problem('KEYCHAIN_UNAVAILABLE'));
    const answers = signedIn({ darkbot_overview: locked, darkbot_keychain_retry: fail('KEYCHAIN_UNAVAILABLE') });
    const rust = show(answers);
    await click('Erneut versuchen');
    await waitFor(() => expect(rust.asked()).toEqual(['darkbot_overview', 'darkbot_keychain_retry', 'darkbot_overview']));
    expect(await screen.findByRole('alert')).toHaveTextContent(/Schlüsselbund/);
    answers.darkbot_keychain_retry = () => ((answers.darkbot_overview = () => overview()), null);
    await waitFor(() => expect(button('Erneut versuchen')).toBeEnabled());
    await click('Erneut versuchen');
    expect(await screen.findByRole('region', { name: 'DarkBot-Status' })).toBeInTheDocument();
  });

  it('opens the page where one manages the account', async () => {
    const rust = show(signedIn({ darkbot_open_page: null }));
    await click('Zu deinem DarkBot-Konto');
    expect(rust.sent('darkbot_open_page')).toEqual([{ page: 'account' }]);
  });
});

describe('messages', () => {
  it('the newest first, older ones on demand', async () => {
    const pages: Record<string, unknown> = {
      null: { messages: Array.from({ length: 30 }, (_, i) => message(100 - i)), more: true, unread: 0 },
      71: { messages: [message(70)], more: false, unread: 0 },
    };
    const rust = show(signedIn({ darkbot_messages: ({ before }: { before: number | null }) => pages[String(before)] }));
    expect(await screen.findByText('Meldung 100')).toBeInTheDocument();
    expect(screen.queryByText('Meldung 95')).toBeNull();
    await click('Mehr anzeigen');
    expect(screen.getByText('Meldung 71')).toBeInTheDocument();
    expect(rust.sent('darkbot_messages')).toEqual([{ before: null }]);
    await click('Mehr anzeigen');
    expect(await screen.findByText('Meldung 70')).toBeInTheDocument();
    expect(rust.sent('darkbot_messages')).toEqual([{ before: null }, { before: 71 }]);
    expect(screen.queryByRole('button', { name: 'Mehr anzeigen' })).toBeNull();
  });

  it('the focus stays in the card when the button has done its job', async () => {
    show(signedIn({ darkbot_messages: { messages: Array.from({ length: 6 }, (_, i) => message(6 - i)), more: false, unread: 0 } }));
    await click('Mehr anzeigen');
    expect(screen.getByText('Meldung 1')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Mehr anzeigen' })).toBeNull();
    expect(screen.getByRole('region', { name: 'Meldungen' })).toHaveFocus();
  });

  it('if older ones do not load, the reason stands at the button', async () => {
    const newest = { messages: Array.from({ length: 6 }, (_, i) => message(100 - i)), more: true, unread: 0 };
    show(signedIn({ darkbot_messages: ({ before }: { before: number | null }) => (before === null ? newest : fail('NETWORK_OFFLINE')()) }));
    await click('Mehr anzeigen');
    await click('Mehr anzeigen');
    const reason = await screen.findByRole('alert');
    expect(reason).toHaveTextContent(/^Keine Verbindung zu DarkBot\./);
    expect(reason.parentElement!.previousElementSibling).toHaveTextContent('Meldung 95');
    expect(reason.parentElement!.nextElementSibling).toBe(button('Mehr anzeigen'));
    expect(button('Mehr anzeigen')).toBeEnabled();
  });

  it('one or all can be marked as read', async () => {
    const list = [message(3, { read: false }), message(2, { read: false }), message(1)];
    const rust = show(
      signedIn({
        darkbot_messages: () => ({ messages: list.map((m) => ({ ...m })), more: false, unread: list.filter((m) => !m.read).length }),
        darkbot_messages_read: ({ ids }: { ids: number[] | null }) => {
          for (const m of list) m.read ||= !ids || ids.includes(m.id);
          return 0;
        },
      }),
    );
    expect(await screen.findByText('2 ungelesen')).toBeInTheDocument();
    await click('Als gelesen markieren: Meldung 3');
    expect(await screen.findByText('1 ungelesen')).toBeInTheDocument();
    expect(screen.getByRole('region', { name: 'Meldungen' })).toHaveFocus();
    await click('Alle als gelesen markieren');
    await waitFor(() => expect(screen.queryByText(/ungelesen$/)).toBeNull());
    expect(rust.sent('darkbot_messages_read')).toEqual([{ ids: [3] }, { ids: null }]);
  });

  it('if marking fails, it says so and the message stays unread', async () => {
    show(signedIn({ darkbot_messages: { messages: [message(1, { read: false })], more: false, unread: 1 }, darkbot_messages_read: fail('NETWORK_OFFLINE') }));
    await click('Als gelesen markieren: Meldung 1');
    const reason = await screen.findByRole('alert');
    expect(reason).toHaveTextContent(/^Keine Verbindung zu DarkBot\./);
    // Der Knopf kann weit darunter stehen.
    expect(revealed).toEqual([reason.parentElement]);
    expect(button('Als gelesen markieren: Meldung 1')).toBeEnabled();
  });
});

describe('devices', () => {
  const two = () => [HERE, device('2', { name: 'Pixel 9', appVersion: '0.9.1' })];

  it('another one is signed out only after a yes', async () => {
    const answers = signedIn({ darkbot_devices: two(), darkbot_device_end: () => ((answers.darkbot_devices = [HERE]), { current: false }) });
    const rust = show(answers);
    await click('Abmelden: Pixel 9');
    expect(screen.getByRole('alertdialog')).toHaveTextContent('„Pixel 9“ abmelden?');
    // Ein zweites Enter bricht ab.
    expect(button('Abbrechen')).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(rust.sent('darkbot_device_end')).toEqual([]);

    await click('Abmelden: Pixel 9');
    await click('Ja, abmelden');
    await waitFor(() => expect(screen.queryByText('Pixel 9')).toBeNull());
    expect(rust.sent('darkbot_device_end')).toEqual([{ deviceId: '2' }]);
    expect(card('Angemeldete Geräte').getByText('Dieser Launcher')).toBeInTheDocument();
  });

  it('if it is gone already, the list says so too', async () => {
    const answers = signedIn({ darkbot_devices: two() });
    answers.darkbot_device_end = () => {
      answers.darkbot_devices = [HERE];
      fail('NOT_FOUND')();
    };
    show(answers);
    await click('Abmelden: Pixel 9');
    await click('Ja, abmelden');
    const reason = await screen.findByRole('alert');
    expect(reason).toHaveTextContent('Das gibt es bei DarkBot nicht mehr.');
    expect(revealed).toEqual([reason.parentElement]);
    expect(screen.queryByText('Pixel 9')).toBeNull();
  });

  it('this launcher signs out the same way as with its own button', async () => {
    const answers = signedIn();
    answers.darkbot_logout = () => ((answers.darkbot_state = SIGNED_OUT), { confirmed: true });
    const rust = show(answers);
    await click('Abmelden');
    // Die Rückfrage oben ist schon offen: Der Knopf in der Liste führt zu ihr.
    await click('Abmelden: DarkBot Launcher (Linux)');
    expect(card('Dein Konto').getByRole('button', { name: 'Abbrechen' })).toHaveFocus();
    await click('Ja, abmelden');
    expect(await screen.findByRole('button', { name: 'Browser öffnen' })).toBeInTheDocument();
    expect(rust.sent('darkbot_device_end')).toEqual([]);
  });
});

describe('signing out', () => {
  async function signOut(answers: Answers) {
    const rust = show(answers);
    await click('Abmelden');
    expect(rust.sent('darkbot_logout')).toEqual([]);
    await click('Ja, abmelden');
    return rust;
  }

  it('asks first, then shows the login again', async () => {
    const answers = signedIn();
    answers.darkbot_logout = () => ((answers.darkbot_state = SIGNED_OUT), { confirmed: true });
    const rust = await signOut(answers);
    expect(await screen.findByRole('button', { name: 'Browser öffnen' })).toBeInTheDocument();
    expect(rust.sent('darkbot_logout')).toHaveLength(1);
    expect(screen.queryByText(/^Hier bist du abgemeldet\./)).toBeNull();
    expect(screen.getByRole('region', { name: 'DarkBot' })).toHaveFocus();
  });

  it('without a connection it says that DarkBot may still list this device', async () => {
    const answers = signedIn();
    answers.darkbot_logout = () => ((answers.darkbot_state = SIGNED_OUT), { confirmed: false });
    await signOut(answers);
    expect(await screen.findByText(/^Hier bist du abgemeldet\. DarkBot hat das aber nicht bestätigt/)).toBeInTheDocument();
  });

  it('if it fails, one is still signed in and knows why', async () => {
    await signOut(signedIn({ darkbot_logout: fail('STORAGE_ERROR') }));
    expect(await screen.findByRole('alert')).toHaveTextContent(de['darkbotError.STORAGE_ERROR']);
    expect(button('Ja, abmelden')).toBeEnabled();
    expect(screen.queryByRole('button', { name: 'Hier trotzdem abmelden' })).toBeNull();
    await click('Abbrechen');
    expect(screen.queryByRole('alert')).toBeNull();
    expect(screen.getByRole('region', { name: 'Dein Konto' })).toHaveFocus();
  });

  it('without the keychain one can sign out here anyway, knowing what may stay at DarkBot', async () => {
    const answers = signedIn();
    answers.darkbot_logout = ({ anyway }: { anyway: boolean }) => {
      if (!anyway) throw problem('KEYCHAIN_UNAVAILABLE');
      answers.darkbot_state = SIGNED_OUT;
      return { confirmed: false };
    };
    const rust = await signOut(answers);
    expect(await screen.findByText(de['darkbot.signOutAnywayWhy'])).toBeInTheDocument();
    await click('Hier trotzdem abmelden');
    expect(await screen.findByText(de['darkbot.leftBehind'])).toBeInTheDocument();
    expect(rust.sent('darkbot_logout')).toEqual([{ anyway: false }, { anyway: true }]);
  });

  describe('while one looks at another page', () => {
    /** Beim Abmelden weggegangen; DarkBot antwortet erst, wenn `finish` oder `refuse` gerufen wird. */
    async function leaving() {
      const answers = signedIn();
      let settle!: { finish: (confirmed: boolean) => void; refuse: (code: string) => void };
      answers.darkbot_logout = () =>
        new Promise((done, no) => {
          settle = {
            finish: (confirmed) => ((answers.darkbot_state = SIGNED_OUT), done({ confirmed })),
            refuse: (code) => no(problem(code)),
          };
        });
      const rust = await signOut(answers);
      await rust.lookElsewhere();
      return { ...rust, ...settle };
    }

    it('it goes on, and only once', async () => {
      const { sent } = await leaving();
      expect(await screen.findByRole('button', { name: 'Wird abgemeldet …' })).toBeDisabled();
      expect(screen.queryByRole('button', { name: 'Abmelden' })).toBeNull();
      expect(await screen.findByRole('button', { name: /^Abmelden: DarkBot Launcher/ })).toBeDisabled();
      expect(sent('darkbot_logout')).toHaveLength(1);
    });

    it('the hint that DarkBot may still list this device waits, and stays', async () => {
      const { lookElsewhere, finish } = await leaving();
      await lookElsewhere(() => finish(false));
      expect(await screen.findByText(de['darkbot.leftBehind'])).toBeInTheDocument();
      await lookElsewhere();
      expect(await screen.findByText(de['darkbot.leftBehind'])).toBeInTheDocument();
    });

    it('a failure waits as well', async () => {
      const { lookElsewhere, refuse } = await leaving();
      await lookElsewhere(() => refuse('KEYCHAIN_UNAVAILABLE'));
      expect(await screen.findByRole('alert')).toHaveTextContent(/Schlüsselbund/);
      expect(button('Abmelden')).toBeEnabled();
    });
  });

  it('Escape is a no, too', async () => {
    const rust = show(signedIn());
    await click('Abmelden');
    await userEvent.keyboard('{Escape}');
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(rust.sent('darkbot_logout')).toEqual([]);
  });
});

describe('asking again', () => {
  const settle = (ms = 0) => act(() => vi.advanceTimersByTimeAsync(ms));
  /** Aus dem Fenster hinaus und gleich wieder zurück. */
  const comeBack = async () => {
    act(() => focusManager.setFocused(false));
    act(() => focusManager.setFocused(true));
    await settle(100);
  };

  it('the status every 30 seconds, messages every 60, and only while the window can be seen', async () => {
    vi.useFakeTimers();
    const rust = show(signedIn());
    await settle(100);
    const asked = () => [rust.sent('darkbot_overview').length, rust.sent('darkbot_messages').length, rust.sent('darkbot_devices').length];
    expect(asked()).toEqual([1, 1, 1]);
    await settle(29_000);
    expect(asked()).toEqual([1, 1, 1]);
    await settle(1_500);
    expect(asked()).toEqual([2, 1, 1]);
    await settle(30_000);
    expect(asked()).toEqual([3, 2, 1]);

    act(() => focusManager.setFocused(false));
    await settle(600_000);
    expect(asked()).toEqual([3, 2, 1]);
    // Wieder da: Der Stand ist alt, also gleich nachsehen.
    act(() => focusManager.setFocused(true));
    await settle(100);
    expect(asked()).toEqual([4, 3, 2]);
  });

  it('never while DarkBot slows down', async () => {
    vi.useFakeTimers();
    const answers = signedIn({ darkbot_overview: () => blocked(problem('RATE_LIMITED', { retryAfter: 90 })) });
    const rust = show(answers);
    await settle(100);
    expect(screen.getByRole('timer')).toHaveTextContent(/^Weiter geht es in 1:(3[01]|29)\.$/);
    expect(button('Erneut versuchen')).toBeDisabled();
    answers.darkbot_overview = () => overview();
    await settle(60_000);
    await comeBack();
    await settle(25_000);
    expect(rust.sent('darkbot_overview')).toHaveLength(1);
    await settle(6_000);
    expect(rust.sent('darkbot_overview')).toHaveLength(2);
    expect(screen.queryByRole('timer')).toBeNull();
    // Was von selbst kommt, verschiebt die Seite nicht.
    expect(revealed).toEqual([]);
  });

  it('never for the keychain, because that can open a dialog', async () => {
    vi.useFakeTimers();
    const rust = show(signedIn({ darkbot_overview: () => blocked(problem('KEYCHAIN_UNAVAILABLE')) }));
    await settle(300_000);
    expect(rust.sent('darkbot_overview').length).toBeGreaterThan(5);
    expect(rust.sent('darkbot_keychain_retry')).toEqual([]);
  });

  it('messages and devices wait as well', async () => {
    vi.useFakeTimers();
    const slow = fail('RATE_LIMITED', { retryAfter: 90 });
    const rust = show(signedIn({ darkbot_messages: slow, darkbot_devices: slow }));
    const asked = () => [rust.sent('darkbot_messages').length, rust.sent('darkbot_devices').length];
    await settle(80_000);
    await comeBack();
    expect(asked()).toEqual([1, 1]);
    await settle(12_000);
    await comeBack();
    expect(asked()).toEqual([2, 2]);
  });
});

describe('what Rust can say', () => {
  /** Die Varianten eines Rust-Enums, geschrieben wie im JSON. */
  const variants = (file: string, name: string) => {
    const rust = readRepoFile(`crates/dbl-darkbot/src/${file}`);
    const body = rust.split(`pub enum ${name} {`)[1]!.split('\n}')[0]!;
    return [...body.matchAll(/^ {4}([A-Z]\w*),$/gm)].map(([, v]) => v![0]!.toLowerCase() + v!.slice(1));
  };

  it('every value is known here (each has a text, or this would not compile)', () => {
    expect(variants('error.rs', 'EndReason')).toEqual([...END_REASONS]);
    expect(variants('api.rs', 'SecondWay')).toEqual([...SECOND_WAYS]);
    expect(variants('view.rs', 'BotState')).toEqual([...BOT_STATES]);
    expect(variants('view.rs', 'BotReasonKind')).toEqual([...BOT_REASONS]);
  });

  it('every error code has a text in both languages', () => {
    const list = readRepoFile('crates/dbl-darkbot/src/error.rs').split('pub const ALL_CODES')[1]!.split('];')[0]!;
    const codes = [...list.matchAll(/"([A-Z_]+)"/g)].map((m) => m[1]!);
    expect(codes).toHaveLength(25);
    for (const code of codes) {
      expect(de, code).toHaveProperty([`darkbotError.${code}`]);
      expect(en, code).toHaveProperty([`darkbotError.${code}`]);
    }
  });
});
