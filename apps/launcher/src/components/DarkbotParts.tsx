// Bausteine, aus denen die DarkBot-Seite besteht.
import { useMutation } from '@tanstack/react-query';
import { useEffect, useId, useRef, useState, type ReactNode, type Ref } from 'react';
import { MESSAGES, useT, type MessageKey } from '../i18n';
import { openPage, retryKeychain, toProblem, type Problem } from '../lib/darkbot';
import { SkinHead } from './SkinHead';
import { mmss, useCountdown } from './useCountdown';

export const PRIMARY = 'rounded-dbl bg-primary px-4 py-2 text-primary-text hover:bg-primary-hover disabled:cursor-not-allowed disabled:opacity-50';
export const SECONDARY = 'rounded-dbl border border-border px-3 py-2 text-sm text-text hover:bg-surface-hover disabled:cursor-not-allowed disabled:opacity-50';
export const LINK = 'text-sm text-text-muted underline hover:text-text disabled:cursor-not-allowed disabled:opacity-50';

/** Karte mit Überschrift; `ref` für `useRefocus`. */
export function Card({ title, ref, children }: { title: string; ref?: Ref<HTMLElement>; children: ReactNode }) {
  return (
    <section ref={ref} tabIndex={-1} aria-label={title} className="flex min-w-0 flex-col gap-4 rounded-dbl border border-border bg-surface p-6">
      <h2 className="font-pixel text-lg text-text">{title}</h2>
      {children}
    </section>
  );
}

/** Wessen Konto: Name und Nutzername, dazu ein Pixelkopf als Bild-Ersatz. */
export function Who({ name, username, darkbotId }: { name: string; username: string; darkbotId: string | null }) {
  const t = useT();
  return (
    <div className="flex items-center gap-4">
      <span aria-hidden="true">
        <SkinHead skinUrl={null} name="" size={56} />
      </span>
      <div className="min-w-0">
        <p className="truncate text-xl text-text">{name}</p>
        <p className="truncate text-sm text-text-muted">@{username}</p>
        {darkbotId && <p className="truncate text-sm text-text-muted">{t('darkbot.id', { id: darkbotId })}</p>}
      </div>
    </div>
  );
}

export function Waiting({ children }: { children: ReactNode }) {
  return (
    <p role="status" className="flex items-center gap-2 text-sm text-text">
      <span className="dbl-spinner inline-block h-3 w-3 shrink-0 rounded-full bg-accent" aria-hidden="true" />
      {children}
    </p>
  );
}

/** Farbpunkt vor einem Zustand; der Text daneben sagt dasselbe. */
export function Dot({ tone }: { tone: 'good' | 'wait' | 'bad' | 'none' }) {
  const color = { good: 'bg-success', wait: 'bg-warning', bad: 'bg-danger', none: 'bg-text-muted' }[tone];
  return <span className={`inline-block h-2 w-2 shrink-0 ${color}`} aria-hidden="true" />;
}

interface FailureProps {
  problem: Problem;
  /** Folge eines Klicks, der weiter unten gewesen sein kann: ins Bild holen. Nicht bei Abfragen im Takt, sonst spränge die Seite beim Lesen. */
  reveal?: boolean;
  /** Knöpfe darunter; `waiting`, solange DarkBot noch bremst. */
  children?: (waiting: boolean) => ReactNode;
}

/** Ein Fehler als verständlicher Satz, mit der Wartezeit und dem Hinweis von DarkBot. */
export function Failure({ problem, reveal = false, children }: FailureProps) {
  const t = useT();
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (reveal) box.current?.scrollIntoView({ block: 'nearest' });
  }, [reveal]);
  const key = `darkbotError.${problem.code}` as MessageKey;
  const left = useCountdown(problem.retryAt);
  return (
    <div ref={box} className="flex flex-col items-start gap-2 text-sm">
      <div role="alert">
        <p className="text-danger">{t(key in MESSAGES.de ? key : 'darkbotError.UNKNOWN_ERROR')}</p>
        {problem.notice && <p className="mt-1 whitespace-pre-line text-text">{t('darkbot.notice', { text: problem.notice })}</p>}
      </div>
      {problem.retryAt && (
        // Nicht vorlesen, sonst käme jede Sekunde eine Ansage.
        <p role="timer" aria-live="off" className="text-text-muted">
          {left > 0 ? t('darkbot.wait', { time: mmss(left) }) : t('darkbot.waitOver')}
        </p>
      )}
      {children?.(left > 0)}
      {problem.detail && (
        <details className="text-xs text-text-muted">
          <summary>{t('login.details')}</summary>
          <code className="break-words">
            {problem.code} · {problem.detail}
          </code>
        </details>
      )}
    </div>
  );
}

/** Die Anmeldung gilt nur bis zum Schließen. Vielleicht war der Schlüsselbund bloß gesperrt. */
export function NotKept() {
  const t = useT();
  const again = useMutation({ mutationFn: retryKeychain });
  return (
    <div className="flex flex-col items-start gap-2 text-sm">
      <p className="text-warning">{t('account.notPersistent')}</p>
      {again.error && <Failure problem={toProblem(again.error)} />}
      <button type="button" disabled={again.isPending} onClick={() => again.mutate()} className={SECONDARY}>
        {t('login.retry')}
      </button>
    </div>
  );
}

/** Öffnet eine feste Seite von DarkBot im Browser. */
export function PageButton({ page, className, children }: { page: Parameters<typeof openPage>[0]; className: string; children: string }) {
  const t = useT();
  const [failed, setFailed] = useState(false);
  return (
    <>
      <button type="button" onClick={() => void openPage(page).then(() => setFailed(false), () => setFailed(true))} className={className}>
        {children}
      </button>
      {failed && (
        <span role="alert" className="text-sm text-danger">
          {t('darkbotError.BROWSER_OPEN_FAILED')}
        </span>
      )}
    </>
  );
}

/** Rückfrage vor dem Abmelden. Den Fokus hat „Abbrechen“: Ein zweites Enter löst nichts aus. */
export function ConfirmSignOut({ text, busy, onYes, onNo }: { text: string; busy: boolean; onYes: () => void; onNo: () => void }) {
  const t = useT();
  const id = useId();
  return (
    <div
      role="alertdialog"
      aria-label={t('darkbot.signOut')}
      aria-describedby={id}
      onKeyDown={(e) => e.key === 'Escape' && !busy && onNo()}
      className="flex flex-wrap items-center gap-3 text-sm"
    >
      <span id={id} className="w-full text-text">
        {text}
      </span>
      <button type="button" disabled={busy} onClick={onYes} className="rounded-dbl bg-danger px-3 py-1 text-primary-text disabled:cursor-not-allowed disabled:opacity-50">
        {t(busy ? 'darkbot.signingOut' : 'darkbot.signOutYes')}
      </button>
      <button type="button" autoFocus disabled={busy} onClick={onNo} className={LINK}>
        {t('login.cancel')}
      </button>
    </div>
  );
}
