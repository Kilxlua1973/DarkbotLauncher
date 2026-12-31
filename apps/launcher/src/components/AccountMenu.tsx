// Account menu at the bottom of the sidebar: active account, switching, adding, removing,
// "sign in again" for expired accounts. Login itself happens in the LoginDialog.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { useT } from '../i18n';
import { activeAccount, isCommandError, listAccounts, removeAccount, setActiveAccount, type AccountSummary } from '../lib/accounts';
import { retryKeychain } from '../lib/darkbot';
import { useAuth } from '../stores/auth';
import { useAuthErrorText } from './LoginDialog';
import { SkinHead } from './SkinHead';

export const ACCOUNTS_KEY = ['accounts'] as const;

export function AccountMenu() {
  const t = useT();
  const errText = useAuthErrorText();
  const qc = useQueryClient();
  const auth = useAuth();
  const [open, setOpen] = useState(false);
  const [confirmRemove, setConfirmRemove] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const accounts = useQuery({ queryKey: ACCOUNTS_KEY, queryFn: listAccounts });
  const refresh = () => qc.invalidateQueries({ queryKey: ACCOUNTS_KEY });
  const handlers = {
    onMutate: () => setActionError(null),
    onError: (e: unknown) => setActionError(isCommandError(e) ? e.code : 'UNKNOWN_ERROR'),
    onSettled: refresh,
  };
  const makeActive = useMutation({ mutationFn: setActiveAccount, ...handlers });
  // Only on click: this can open the system's unlock dialog.
  const keychain = useMutation({ mutationFn: retryKeychain, ...handlers });
  const remove = useMutation({
    mutationFn: removeAccount,
    ...handlers,
    onSettled: () => {
      setConfirmRemove(null);
      return refresh();
    },
  });

  const view = accounts.data;
  const list = view?.accounts ?? [];
  const active = activeAccount(list);
  const listError = accounts.error ? (isCommandError(accounts.error) ? accounts.error.code : 'UNKNOWN_ERROR') : null;

  return (
    <div className="dbl-account mt-auto flex flex-col gap-2 border-t border-border pt-3">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
        className="flex min-h-12 items-center gap-3 rounded-dbl px-2 py-2 text-left hover:bg-surface-hover"
      >
        {/* fixed height: no layout jump while accounts load */}
        {active ? (
          <>
            <SkinHead skinUrl={active.skinUrl} name={active.name} />
            <span className="min-w-0 flex-1 truncate text-text">{active.name}</span>
            {active.status === 'needs_login' && <span className="text-xs text-warning">!</span>}
          </>
        ) : (
          <span className="text-text-muted">{t('account.none')}</span>
        )}
        <span className="sr-only">{t('account.menu')}</span>
      </button>
      {listError && !open && (
        <p role="alert" className="px-2 text-xs text-danger">
          {errText(listError)}
        </p>
      )}

      {open && (
        <div role="region" aria-label={t('account.menu')} className="flex flex-col gap-2 rounded-dbl border border-border bg-bg p-2">
          {view && !view.persistent && (
            <p className="text-xs text-warning">
              {t('account.notPersistent')}{' '}
              <button type="button" disabled={keychain.isPending} onClick={() => keychain.mutate()} className="underline hover:text-text disabled:opacity-50">
                {t('login.retry')}
              </button>
            </p>
          )}
          {(actionError ?? listError) && (
            <p role="alert" className="text-xs text-danger">
              {errText((actionError ?? listError)!)}
            </p>
          )}
          <ul className="flex flex-col gap-1">
            {list.map((a: AccountSummary) => (
              <li key={a.id} className="flex flex-col gap-1 rounded-dbl px-2 py-1">
                <div className="flex items-center gap-2">
                  <SkinHead skinUrl={a.skinUrl} name={a.name} size={24} />
                  <span className="min-w-0 flex-1 truncate text-sm text-text">{a.name}</span>
                  {a.status === 'needs_login' ? (
                    <button
                      type="button"
                      className="text-xs text-warning underline"
                      onClick={() => void auth.startBrowser()}
                      aria-label={`${t('account.needsLogin')}: ${a.name}`}
                    >
                      {t('account.needsLogin')}
                    </button>
                  ) : a.active ? (
                    <span className="text-xs text-accent">{t('account.active')}</span>
                  ) : (
                    <button
                      type="button"
                      className="text-xs text-text-muted hover:text-text"
                      onClick={() => makeActive.mutate(a.id)}
                      aria-label={`${t('account.makeActive')}: ${a.name}`}
                    >
                      {t('account.makeActive')}
                    </button>
                  )}
                  {confirmRemove !== a.id && (
                    <button
                      type="button"
                      className="text-xs text-text-muted hover:text-danger"
                      onClick={() => setConfirmRemove(a.id)}
                      aria-label={`${t('account.remove')}: ${a.name}`}
                    >
                      {t('account.remove')}
                    </button>
                  )}
                </div>
                {a.status === 'needs_login' && <p className="text-xs text-text-muted">{t('account.needsLoginHint')}</p>}
                {confirmRemove === a.id && (
                  <div className="flex flex-col gap-1 text-xs">
                    <p className="text-text">{t('account.removeConfirm', { name: a.name })}</p>
                    <span className="flex gap-2">
                      <button type="button" className="text-danger" onClick={() => remove.mutate(a.id)}>
                        {t('account.yes')}
                      </button>
                      <button type="button" className="text-text-muted" onClick={() => setConfirmRemove(null)}>
                        {t('account.no')}
                      </button>
                    </span>
                  </div>
                )}
              </li>
            ))}
          </ul>

          {view && !view.desktop ? (
            <p className="text-xs text-text-muted">{t('account.desktopOnly')}</p>
          ) : (
            <>
              <button
                type="button"
                disabled={!view || auth.starting}
                onClick={() => void auth.startBrowser()}
                className="rounded-dbl bg-primary px-3 py-2 text-sm text-primary-text hover:bg-primary-hover disabled:cursor-not-allowed disabled:opacity-50"
              >
                {list.length === 0 ? t('account.signIn') : t('account.add')}
              </button>
              <button
                type="button"
                disabled={!view || auth.starting}
                onClick={() => void auth.startDevice()}
                className="text-xs text-text-muted underline hover:text-text disabled:opacity-50"
              >
                {t('account.signInCode')}
              </button>
              <p className="text-xs text-text-muted">{t('account.passwordNote')}</p>
            </>
          )}
        </div>
      )}
    </div>
  );
}
