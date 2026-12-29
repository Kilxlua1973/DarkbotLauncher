// Login dialog: choose browser or code, show the real step, cancel, open again, copy link,
// device code with countdown, translated errors. Uses the existing design tokens.
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useId, useRef, useState } from 'react';
import { MESSAGES, useT, type MessageKey } from '../i18n';
import { useSettings } from '../stores/settings';
import { useAuth } from '../stores/auth';

/** Error code → translated text (falls back to the generic text for unknown codes). */
export function useAuthErrorText() {
  const t = useT();
  return (code: string) => {
    const key = `authError.${code}` as MessageKey;
    return key in MESSAGES.de ? t(key) : t('authError.UNKNOWN_ERROR');
  };
}

/** Fixed official help pages per error (opened by Rust, never an arbitrary address). */
const HELP_PAGE: Record<string, { page: string; label: MessageKey }> = {
  XBOX_NO_PROFILE: { page: 'xbox_profile', label: 'login.xboxSite' },
  XBOX_AGE_VERIFICATION: { page: 'xbox_profile', label: 'login.xboxSite' },
  XBOX_CHILD_ACCOUNT: { page: 'family', label: 'login.familySite' },
  PROFILE_MISSING: { page: 'minecraft_launcher', label: 'login.minecraftSite' },
};

function useCountdown(expiresAt: number | undefined): number {
  const [now, setNow] = useState(() => Math.floor(Date.now() / 1000));
  useEffect(() => {
    if (!expiresAt) return;
    const t = setInterval(() => setNow(Math.floor(Date.now() / 1000)), 1000);
    return () => clearInterval(t);
  }, [expiresAt]);
  return expiresAt ? Math.max(0, expiresAt - now) : 0;
}

const mmss = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;

async function copy(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}

export function LoginDialog() {
  const t = useT();
  const errText = useAuthErrorText();
  const titleId = useId();
  const a = useAuth();
  const lang = useSettings((s) => s.language);
  const [copied, setCopied] = useState<'link' | 'code' | null>(null);
  const firstButton = useRef<HTMLButtonElement>(null);
  const left = useCountdown(a.attempt?.expiresAt);

  useEffect(() => {
    firstButton.current?.focus();
  }, [a.attempt?.kind, a.error, a.lastAccount]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && a.close();
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [a]);

  const flash = (what: 'link' | 'code') => {
    setCopied(what);
    setTimeout(() => setCopied(null), 1500);
  };

  const attempt = a.attempt;
  return (
    <div className="fixed inset-0 z-40 flex items-center justify-center bg-black/60 p-4" role="presentation">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        lang={lang}
        className="flex w-full max-w-md flex-col gap-4 rounded-dbl border border-border bg-surface p-6 text-text shadow-2xl"
      >
        <h2 id={titleId} className="font-pixel text-xl">
          {t('login.title')}
        </h2>

        {/* Choose how to sign in */}
        {!attempt && !a.error && !a.lastAccount && (
          <div className="flex flex-col gap-3">
            <button
              ref={firstButton}
              type="button"
              disabled={a.starting}
              onClick={() => void a.startBrowser()}
              className="rounded-dbl bg-primary px-4 py-3 text-primary-text hover:bg-primary-hover disabled:opacity-50"
            >
              {t('account.signIn')}
            </button>
            <button
              type="button"
              disabled={a.starting}
              onClick={() => void a.startDevice()}
              className="rounded-dbl border border-border px-4 py-2 text-sm hover:bg-surface-hover disabled:opacity-50"
            >
              {t('account.signInCode')}
            </button>
            <p className="text-xs text-text-muted">{t('account.passwordNote')}</p>
          </div>
        )}

        {/* Browser login running */}
        {attempt?.kind === 'browser' && (
          <div className="flex flex-col gap-3">
            <p role="status" aria-live="polite" className="flex items-center gap-2">
              <span className="dbl-spinner inline-block h-3 w-3 rounded-full bg-accent" aria-hidden="true" />
              {t(`login.step.${attempt.step}` as MessageKey)}
            </p>
            {attempt.browserFailed && <p className="text-sm text-warning">{t('login.browserFailed')}</p>}
            <div className="flex flex-wrap gap-2">
              <button ref={firstButton} type="button" onClick={a.cancel} className="rounded-dbl border border-border px-3 py-2 text-sm hover:bg-surface-hover">
                {t('login.cancel')}
              </button>
              {attempt.step === 'waiting_for_browser' && attempt.url && (
                <>
                  <button type="button" onClick={a.openAgain} className="rounded-dbl border border-border px-3 py-2 text-sm hover:bg-surface-hover">
                    {t('login.openAgain')}
                  </button>
                  <button
                    type="button"
                    onClick={() => void copy(attempt.url ?? '').then((ok) => ok && flash('link'))}
                    className="rounded-dbl border border-border px-3 py-2 text-sm hover:bg-surface-hover"
                  >
                    {copied === 'link' ? t('login.copied') : t('login.copyLink')}
                  </button>
                </>
              )}
            </div>
          </div>
        )}

        {/* Device code login running */}
        {attempt?.kind === 'device' && (
          <div className="flex flex-col gap-3">
            {attempt.step === 'waiting_for_code' ? (
              <>
                <p className="text-sm">{t('login.codeIntro')}</p>
                <p className="font-pixel select-all text-center text-3xl tracking-widest text-accent" aria-label={attempt.userCode}>
                  {attempt.userCode}
                </p>
                <p className="text-center text-xs text-text-muted">{attempt.verificationUri}</p>
                <p className="text-center text-xs text-text-muted" role="timer" aria-live="off">
                  {t('login.expiresIn', { time: mmss(left) })}
                </p>
              </>
            ) : (
              <p role="status" aria-live="polite">
                {t(`login.step.${attempt.step}` as MessageKey)}
              </p>
            )}
            <div className="flex flex-wrap gap-2">
              <button ref={firstButton} type="button" onClick={a.openAgain} className="rounded-dbl bg-primary px-3 py-2 text-sm text-primary-text hover:bg-primary-hover">
                {t('login.openPage')}
              </button>
              <button
                type="button"
                onClick={() => void copy(attempt.userCode ?? '').then((ok) => ok && flash('code'))}
                className="rounded-dbl border border-border px-3 py-2 text-sm hover:bg-surface-hover"
              >
                {copied === 'code' ? t('login.copied') : t('login.copyCode')}
              </button>
              <button type="button" onClick={a.cancel} className="rounded-dbl border border-border px-3 py-2 text-sm hover:bg-surface-hover">
                {t('login.cancel')}
              </button>
            </div>
          </div>
        )}

        {/* Error */}
        {a.error && (
          <div className="flex flex-col gap-3">
            <p role="alert" className="text-danger">
              {errText(a.error.code)}
            </p>
            {a.error.detail && (
              <details className="text-xs text-text-muted">
                <summary>{t('login.details')}</summary>
                <code>
                  {a.error.code} · {a.error.detail}
                </code>
              </details>
            )}
            <div className="flex flex-wrap gap-2">
              {a.error.code === 'DEVICE_CODE_EXPIRED' ? (
                <button ref={firstButton} type="button" onClick={() => void a.startDevice()} className="rounded-dbl bg-primary px-3 py-2 text-sm text-primary-text">
                  {t('login.newCode')}
                </button>
              ) : (
                <button
                  ref={firstButton}
                  type="button"
                  disabled={a.starting}
                  onClick={() => void (a.lastKind === 'device' ? a.startDevice() : a.startBrowser())}
                  className="rounded-dbl bg-primary px-3 py-2 text-sm text-primary-text disabled:opacity-50"
                >
                  {t('login.retry')}
                </button>
              )}
              {a.error.code === 'CALLBACK_PORT_FAILED' && (
                <button type="button" onClick={() => void a.startDevice()} className="rounded-dbl border border-border px-3 py-2 text-sm">
                  {t('account.signInCode')}
                </button>
              )}
              {HELP_PAGE[a.error.code] && (
                <button
                  type="button"
                  onClick={() => invoke('account_open_help', { page: HELP_PAGE[a.error!.code]!.page }).catch(() => undefined)}
                  className="rounded-dbl border border-border px-3 py-2 text-sm"
                >
                  {t(HELP_PAGE[a.error.code]!.label)}
                </button>
              )}
              <button type="button" onClick={a.close} className="rounded-dbl border border-border px-3 py-2 text-sm">
                {t('login.close')}
              </button>
            </div>
          </div>
        )}

        {/* Success */}
        {a.lastAccount && !attempt && !a.error && (
          <div className="flex flex-col gap-3">
            <p role="status" className="text-success">
              {t('login.success', { name: a.lastAccount.name })}
            </p>
            <button ref={firstButton} type="button" onClick={a.close} className="self-start rounded-dbl bg-primary px-3 py-2 text-sm text-primary-text">
              {t('login.close')}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
