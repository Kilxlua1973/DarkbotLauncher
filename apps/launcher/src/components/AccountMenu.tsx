// Account menu in the header: active account with its head, switching, adding, removing,
// "sign in again" for expired accounts. Login itself happens in the LoginDialog.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useRef, useState } from 'react';
import { useT } from '../i18n';
import { activeAccount, isCommandError, listAccounts, removeAccount, setActiveAccount, type AccountSummary } from '../lib/accounts';
import { retryKeychain } from '../lib/darkbot';
import { useAuth } from '../stores/auth';
import { Icon } from './Icon';
import { useAuthErrorText } from './LoginDialog';
import { SkinHead } from './SkinHead';
import { useDismiss } from './ui';

export const ACCOUNTS_KEY = ['accounts'] as const;

export function AccountMenu() {
  const t = useT();
  const errText = useAuthErrorText();
  const qc = useQueryClient();
  const auth = useAuth();
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  useDismiss(box, open, () => setOpen(false));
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
    <div ref={box} className="relative">
      <button type="button" aria-expanded={open} onClick={() => setOpen((o) => !o)} className="dbl-box max-w-60 cursor-pointer pr-3 pl-1.5 font-semibold hover:bg-surface-hover">
        {active ? (
          <>
            <SkinHead skinUrl={active.skinUrl} name={active.name} size={30} />
            <span className="hidden min-w-0 flex-1 truncate @[52rem]/main:inline">{active.name}</span>
            {(active.status === 'needs_login' || listError) && <Icon name="warn" size={14} className="text-warning" />}
          </>
        ) : (
          <span className="flex items-center gap-2 pl-1.5 whitespace-nowrap">
            <Icon name="person" size={16} className="text-text-muted" />
            {t('account.none')}
          </span>
        )}
        <span className="sr-only">{t('account.menu')}</span>
        <Icon name="down" size={12} className="text-text-muted" />
      </button>

      {open && (
        <div role="region" aria-label={t('account.menu')} className="dbl-popup top-full right-0 mt-1 flex w-80 flex-col gap-3 p-3">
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
                className="dbl-btn"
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
