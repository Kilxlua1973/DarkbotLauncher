// Short introduction at the first start: sign in, first instance, play. Can be skipped and
// shown again from the settings. Remembered in the browser storage of the app.
import { useQuery } from '@tanstack/react-query';
import { useEffect, useId, useState } from 'react';
import { useT } from '../i18n';
import { activeAccount, listAccounts } from '../lib/accounts';
import { INSTANCES_KEY, listInstances } from '../lib/game';
import { isTauri } from '../lib/tauri';
import { useAuth } from '../stores/auth';
import { useNav } from '../stores/navigation';
import { ACCOUNTS_KEY } from './AccountMenu';

export const TUTORIAL_KEY = 'dbl-tutorial-done';
export const TUTORIAL_EVENT = 'dbl-tutorial-show';

function done(): boolean {
  try {
    return localStorage.getItem(TUTORIAL_KEY) === '1';
  } catch {
    return true;
  }
}

export function showTutorialAgain() {
  try {
    localStorage.removeItem(TUTORIAL_KEY);
  } catch {
    /* nothing to do */
  }
  window.dispatchEvent(new Event(TUTORIAL_EVENT));
}

export function FirstRun() {
  const t = useT();
  const titleId = useId();
  const [open, setOpen] = useState(() => isTauri() && !done());
  const [step, setStep] = useState(0);
  const accounts = useQuery({ queryKey: ACCOUNTS_KEY, queryFn: listAccounts, enabled: open });
  const instances = useQuery({ queryKey: INSTANCES_KEY, queryFn: listInstances, enabled: open });
  const openLogin = useAuth((s) => s.open);
  const loginOpen = useAuth((s) => s.dialogOpen);
  const { page, go } = useNav();
  useEffect(() => {
    const show = () => {
      setStep(0);
      setOpen(true);
    };
    window.addEventListener(TUTORIAL_EVENT, show);
    return () => window.removeEventListener(TUTORIAL_EVENT, show);
  }, []);
  // The login dialog has priority; the introduction comes back after it.
  if (!open || loginOpen) return null;

  const finish = () => {
    try {
      localStorage.setItem(TUTORIAL_KEY, '1');
    } catch {
      /* then it shows again next time */
    }
    setOpen(false);
  };
  const signedIn = Boolean(accounts.data && activeAccount(accounts.data.accounts));
  const hasInstance = (instances.data?.instances.length ?? 0) > 0;
  const steps = [
    { title: t('tutorial.welcome.title'), text: t('tutorial.welcome.text'), action: null },
    {
      title: t('tutorial.login.title'),
      text: signedIn ? t('tutorial.login.done') : t('tutorial.login.text'),
      action: signedIn ? null : { label: t('account.signIn'), run: openLogin },
    },
    {
      title: t('tutorial.instance.title'),
      text: hasInstance ? t('tutorial.instance.done') : t('tutorial.instance.text'),
      // Already there, a click would do nothing.
      action: page === 'instances' ? null : { label: t('tutorial.instance.go'), run: () => go('instances') },
    },
    { title: t('tutorial.play.title'), text: t('tutorial.play.text'), action: null },
  ];
  const s = steps[step]!;
  const last = step === steps.length - 1;

  return (
    <div className="pointer-events-none fixed inset-x-0 bottom-0 z-30 flex justify-center p-4" role="dialog" aria-labelledby={titleId}>
      <div className="pointer-events-auto flex w-full max-w-lg flex-col gap-3 rounded-dbl border border-border bg-surface p-5 shadow-xl">
        <p className="text-xs text-text-muted">{t('tutorial.step', { n: step + 1, total: steps.length })}</p>
        <h2 id={titleId} className="font-pixel text-lg text-text">
          {s.title}
        </h2>
        <p className="text-sm text-text">{s.text}</p>
        <div className="flex flex-wrap items-center gap-3">
          {s.action && (
            <button type="button" onClick={s.action.run} className="rounded-dbl border border-border px-3 py-1 text-sm text-text">
              {s.action.label}
            </button>
          )}
          <span className="flex-1" />
          <button type="button" onClick={finish} className="text-sm text-text-muted underline">
            {t('tutorial.skip')}
          </button>
          {step > 0 && (
            <button type="button" onClick={() => setStep(step - 1)} className="text-sm text-text-muted underline">
              {t('tutorial.back')}
            </button>
          )}
          <button
            type="button"
            onClick={() => (last ? finish() : setStep(step + 1))}
            className="rounded-dbl bg-primary px-4 py-1.5 text-sm text-primary-text hover:bg-primary-hover"
          >
            {last ? t('tutorial.finish') : t('tutorial.next')}
          </button>
        </div>
      </div>
    </div>
  );
}
