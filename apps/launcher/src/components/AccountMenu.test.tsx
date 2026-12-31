import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { de } from '../i18n/de';
import { en } from '../i18n/en';
import type { AccountSummary, AccountsView } from '../lib/accounts';
import { readRepoFile } from '../test/repo';
import { useAuth } from '../stores/auth';
import { AccountMenu } from './AccountMenu';
import { LoginDialog } from './LoginDialog';
import { SkinHead } from './SkinHead';

// The Rust backend is mocked; only the UI is tested.
const api = vi.hoisted(() => ({
  listAccounts: vi.fn<() => Promise<AccountsView>>(),
  startBrowserLogin: vi.fn(),
  startDeviceLogin: vi.fn(),
  cancelLogin: vi.fn(),
  openLoginAgain: vi.fn(),
  removeAccount: vi.fn(),
  setActiveAccount: vi.fn(),
}));
vi.mock('../lib/accounts', async (orig) => ({ ...(await orig<typeof import('../lib/accounts')>()), ...api }));
const retryKeychain = vi.hoisted(() => vi.fn<() => Promise<void>>());
vi.mock('../lib/darkbot', async (orig) => ({ ...(await orig<typeof import('../lib/darkbot')>()), retryKeychain }));

const acc = (name: string, extra: Partial<AccountSummary> = {}): AccountSummary => ({
  id: `${name}-id`,
  mcUuid: '069a79f444e94726a5befca90e38aaf5',
  name,
  skinUrl: 'https://textures.minecraft.net/texture/abc',
  skinModel: 'classic',
  capeUrl: null,
  status: 'ready',
  active: false,
  lastVerifiedAt: 1,
  canPlayOffline: true,
  ...extra,
});

function renderUi() {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
  return render(
    <QueryClientProvider client={qc}>
      <AccountMenu />
      <DialogHost />
    </QueryClientProvider>,
  );
}

function DialogHost() {
  const open = useAuth((s) => s.dialogOpen);
  return open ? <LoginDialog /> : null;
}

describe('AccountMenu', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useAuth.setState({ dialogOpen: false, attempt: null, starting: false, error: null, lastAccount: null });
  });

  it('signed out: offers browser and code login and explains the password', async () => {
    api.listAccounts.mockResolvedValue({ persistent: true, desktop: true, accounts: [] });
    renderUi();
    await userEvent.click(await screen.findByRole('button', { name: /Nicht angemeldet/ }));
    expect(screen.getByRole('button', { name: 'Mit Microsoft anmelden' })).toBeEnabled();
    expect(screen.getByRole('button', { name: 'Mit Code anmelden' })).toBeEnabled();
    expect(screen.getByText(/nur auf der Seite von Microsoft/)).toBeInTheDocument();
  });

  it('several accounts: shows the active one and switches', async () => {
    api.listAccounts.mockResolvedValue({ persistent: true, desktop: true, accounts: [acc('Alex'), acc('Steve', { active: true })] });
    api.setActiveAccount.mockResolvedValue(undefined);
    renderUi();
    await userEvent.click(await screen.findByRole('button', { name: /Steve/ }));
    expect(screen.getByText('Aktiv')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Verwenden: Alex' }));
    expect(api.setActiveAccount).toHaveBeenCalledWith('Alex-id', expect.anything());
    await waitFor(() => expect(api.listAccounts).toHaveBeenCalledTimes(2));
  });

  it('account that needs a new login is marked and offers "sign in again"', async () => {
    api.listAccounts.mockResolvedValue({ persistent: true, desktop: true, accounts: [acc('Alex', { active: true, status: 'needs_login' })] });
    api.startBrowserLogin.mockResolvedValue({ attemptId: 'a1' });
    renderUi();
    await userEvent.click(await screen.findByRole('button', { name: /Alex/ }));
    expect(screen.getByText('Die Anmeldung ist abgelaufen.')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Neu anmelden: Alex' }));
    expect(api.startBrowserLogin).toHaveBeenCalled();
  });

  it('removing asks first and explains it only signs out of this launcher', async () => {
    api.listAccounts.mockResolvedValue({ persistent: true, desktop: true, accounts: [acc('Alex', { active: true })] });
    api.removeAccount.mockResolvedValue(undefined);
    renderUi();
    await userEvent.click(await screen.findByRole('button', { name: /Alex/ }));
    await userEvent.click(screen.getByRole('button', { name: 'Entfernen: Alex' }));
    expect(screen.getByText(/Dein Microsoft-Konto bleibt unverändert/)).toBeInTheDocument();
    expect(api.removeAccount).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole('button', { name: 'Ja, entfernen' }));
    expect(api.removeAccount).toHaveBeenCalledWith('Alex-id', expect.anything());
  });

  it('warns when logins are not kept (no keychain)', async () => {
    api.listAccounts.mockResolvedValue({ persistent: false, desktop: true, accounts: [] });
    renderUi();
    await userEvent.click(await screen.findByRole('button', { name: /Nicht angemeldet/ }));
    expect(screen.getByText(/bis der Launcher geschlossen wird/)).toBeInTheDocument();
  });

  it('looks for the keychain again on request, without a restart', async () => {
    api.listAccounts.mockResolvedValue({ persistent: false, desktop: true, accounts: [] });
    retryKeychain.mockRejectedValueOnce({ code: 'KEYCHAIN_UNAVAILABLE', message: 'locked' }).mockResolvedValue();
    renderUi();
    await userEvent.click(await screen.findByRole('button', { name: /Nicht angemeldet/ }));
    expect(retryKeychain).not.toHaveBeenCalled();
    const again = screen.getByRole('button', { name: 'Erneut versuchen' });
    await userEvent.click(again);
    const reason = await screen.findByRole('alert');
    expect(reason).toHaveTextContent(/prüfe den Schlüsselbund/);
    // Right below the button: in a small window the end of the menu is out of sight.
    expect(reason.previousElementSibling).toContainElement(again);
    api.listAccounts.mockResolvedValue({ persistent: true, desktop: true, accounts: [acc('Alex', { active: true })] });
    await userEvent.click(again);
    await waitFor(() => expect(screen.queryByText(/bis der Launcher geschlossen wird/)).not.toBeInTheDocument());
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(screen.getAllByText('Alex').length).toBeGreaterThan(0);
  });
});

describe('LoginDialog', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    useAuth.setState({ dialogOpen: false, attempt: null, starting: false, error: null, lastAccount: null, lastKind: 'browser' });
    api.listAccounts.mockResolvedValue({ persistent: true, desktop: true, accounts: [] });
  });

  it('in progress: shows the real step, open again, copy link, cancel', async () => {
    api.startBrowserLogin.mockResolvedValue({ attemptId: 'a1' });
    api.openLoginAgain.mockResolvedValue(undefined);
    renderUi();
    await act(() => useAuth.getState().startBrowser());
    expect(screen.getByRole('dialog')).toBeInTheDocument();
    expect(screen.getByRole('status')).toHaveTextContent('Warte auf den Browser');
    act(() => useAuth.getState().onUrl('a1', 'https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize?x=1'));
    expect(screen.getByRole('button', { name: 'Link kopieren' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Browser erneut öffnen' }));
    expect(api.openLoginAgain).toHaveBeenCalledWith('a1');

    act(() => useAuth.getState().onProgress('a1', 'xbox_live'));
    expect(screen.getByRole('status')).toHaveTextContent('Verbinde mit Xbox Live');
    // events of an older attempt are ignored
    act(() => useAuth.getState().onProgress('old', 'profile'));
    expect(screen.getByRole('status')).toHaveTextContent('Verbinde mit Xbox Live');

    api.cancelLogin.mockResolvedValue(undefined);
    await userEvent.click(screen.getByRole('button', { name: 'Abbrechen' }));
    expect(api.cancelLogin).toHaveBeenCalledWith('a1');
    act(() => useAuth.getState().onFailed('a1', { code: 'LOGIN_CANCELLED', message: '' }));
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('error: translated message, details, retry', async () => {
    api.startBrowserLogin.mockResolvedValue({ attemptId: 'a2' });
    renderUi();
    await act(() => useAuth.getState().startBrowser());
    act(() => useAuth.getState().onFailed('a2', { code: 'APP_NOT_APPROVED', message: 'x', retryable: false, detail: null }));
    expect(screen.getByRole('alert')).toHaveTextContent('Mojang lässt den Darkbot Launcher gerade nicht zu');
    act(() => useAuth.setState({ error: { code: 'XBOX_ERROR', message: '', detail: 'XErr 42' } }));
    expect(screen.getByText(/XErr 42/)).toBeInTheDocument();
    api.startBrowserLogin.mockResolvedValue({ attemptId: 'a3' });
    await userEvent.click(screen.getByRole('button', { name: 'Erneut versuchen' }));
    expect(api.startBrowserLogin).toHaveBeenCalledTimes(2);
  });

  it('events that arrive before the start command answered are not lost', async () => {
    let resolve: (v: { attemptId: string }) => void = () => {};
    api.startBrowserLogin.mockReturnValue(new Promise((r) => (resolve = r)));
    renderUi();
    const started = useAuth.getState().startBrowser();
    act(() => useAuth.getState().onUrl('early', 'https://login.microsoftonline.com/x'));
    await act(async () => {
      resolve({ attemptId: 'early' });
      await started;
    });
    expect(useAuth.getState().attempt?.url).toBe('https://login.microsoftonline.com/x');
  });

  it('device code: big code, countdown, finished account', async () => {
    api.startDeviceLogin.mockResolvedValue({
      attemptId: 'd1',
      userCode: 'ABCD-EFGH',
      verificationUri: 'https://www.microsoft.com/link',
      expiresAt: Math.floor(Date.now() / 1000) + 125,
    });
    renderUi();
    await act(() => useAuth.getState().startDevice());
    expect(screen.getByText('ABCD-EFGH')).toBeInTheDocument();
    expect(screen.getByRole('timer')).toHaveTextContent(/Gültig noch 2:0[45]/);
    act(() => useAuth.getState().onFinished('d1', acc('DB_Tester')));
    expect(screen.getByText('Angemeldet als DB_Tester.')).toBeInTheDocument();
  });

  it('a click beside it closes the dialog, but never a running login', async () => {
    api.startBrowserLogin.mockResolvedValue({ attemptId: 'a1' });
    renderUi();
    await act(() => useAuth.getState().startBrowser());
    const beside = screen.getByRole('presentation');
    await userEvent.click(beside);
    expect(useAuth.getState().attempt?.id).toBe('a1');
    act(() => useAuth.getState().onFinished('a1', acc('DB_Tester')));
    await userEvent.click(screen.getByText('Angemeldet als DB_Tester.'));
    expect(screen.getByRole('dialog')).toBeInTheDocument();
    await userEvent.click(beside);
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('a replaced start never overwrites the running login; retry repeats the last way', async () => {
    let failDevice: (e: unknown) => void = () => {};
    api.startDeviceLogin.mockReturnValue(new Promise((_, r) => (failDevice = r)));
    api.startBrowserLogin.mockResolvedValue({ attemptId: 'b1' });
    renderUi();
    const device = useAuth.getState().startDevice();
    await act(() => useAuth.getState().startBrowser());
    await act(async () => {
      failDevice({ code: 'LOGIN_CANCELLED', message: '' });
      await device;
    });
    expect(useAuth.getState().attempt?.id).toBe('b1');
    expect(useAuth.getState().error).toBeNull();

    act(() => useAuth.setState({ attempt: null, lastKind: 'device', error: { code: 'NETWORK_OFFLINE', message: '' } }));
    api.startDeviceLogin.mockResolvedValue({ attemptId: 'd9', userCode: 'X', verificationUri: 'https://www.microsoft.com/link', expiresAt: 0 });
    await userEvent.click(screen.getByRole('button', { name: 'Erneut versuchen' }));
    expect(api.startDeviceLogin).toHaveBeenCalledTimes(2);
  });

  it('closing while the start is still on its way cancels that login', async () => {
    let resolve: (v: { attemptId: string }) => void = () => {};
    api.startBrowserLogin.mockReturnValue(new Promise((r) => (resolve = r)));
    api.cancelLogin.mockResolvedValue(undefined);
    renderUi();
    const started = useAuth.getState().startBrowser();
    act(() => useAuth.getState().close());
    await act(async () => {
      resolve({ attemptId: 'late' });
      await started;
    });
    expect(api.cancelLogin).toHaveBeenCalledWith('late');
    expect(useAuth.getState().attempt).toBeNull();
    expect(useAuth.getState().dialogOpen).toBe(false);
  });

  it('expired device code offers a new code', async () => {
    renderUi();
    act(() => useAuth.setState({ dialogOpen: true, error: { code: 'DEVICE_CODE_EXPIRED', message: '' } }));
    expect(screen.getByRole('button', { name: 'Neuen Code anfordern' })).toBeInTheDocument();
  });
});

describe('texts for every error code', () => {
  it('German and English exist for all codes from Rust', () => {
    const rust = readRepoFile('crates/dbl-auth/src/error.rs');
    const block = rust.slice(rust.indexOf('pub const ALL_CODES'), rust.indexOf('];', rust.indexOf('pub const ALL_CODES')));
    const codes = [...block.matchAll(/"([A-Z_]+)"/g)].map((m) => m[1]!);
    expect(codes.length).toBeGreaterThan(20);
    for (const code of codes) {
      expect(de, code).toHaveProperty(`authError.${code}`);
      expect(en, code).toHaveProperty(`authError.${code}`);
    }
  });
});

describe('SkinHead', () => {
  it('only official skins, pixel-exact, fallback head otherwise', () => {
    const { rerender } = render(<SkinHead name="Steve" skinUrl="https://textures.minecraft.net/texture/abc" size={32} />);
    const face = screen.getByTestId('skin-face');
    expect(face.style.backgroundImage).toContain('textures.minecraft.net');
    expect(face.style.backgroundSize).toBe('256px 256px');
    expect(face.style.backgroundPosition).toBe('-32px -32px');
    rerender(<SkinHead name="Steve" skinUrl="https://tracker.example/x.png" />);
    expect(screen.queryByTestId('skin-face')).toBeNull();
    expect(screen.getByRole('img', { name: 'Steve' })).toBeInTheDocument();
  });
});
