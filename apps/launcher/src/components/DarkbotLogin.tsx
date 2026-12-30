// Anmelden beim DarkBot-Konto: zwei Wege, der zweite Schritt und „Bist du das?“. Eingetippte Codes und
// Passwörter stehen nur im Eingabefeld und sind weg, sobald der Schritt vorbei ist.
import { useQueryClient } from '@tanstack/react-query';
import { useId, useRef, useState } from 'react';
import { useT } from '../i18n';
import { darkbotState, PLATFORM_NAMES, type AccountState, type LoginStep, type Platform } from '../lib/darkbot';
import { useDarkbotLogin } from '../stores/darkbotLogin';
import { CopyButton } from './CopyButton';
import { Card, Failure, LINK, PageButton, PRIMARY, SECONDARY, Waiting, Who } from './DarkbotParts';
import { mmss, useCountdown } from './useCountdown';
import { useRefocus } from './useRefocus';

const INPUT = 'rounded-dbl border border-border bg-bg px-3 py-2 text-text';

function BigNumber({ children }: { children: string }) {
  return <p className="select-all text-center font-pixel text-7xl tracking-widest text-accent">{children}</p>;
}

function Expires({ at }: { at: number }) {
  const t = useT();
  const left = useCountdown(at);
  return (
    <p role="timer" aria-live="off" className="text-xs text-text-muted">
      {t('login.expiresIn', { time: mmss(left) })}
    </p>
  );
}

/** Weg A. Die Zahl kommt mit der Antwort. */
function BrowserWay() {
  const t = useT();
  const { busy, startBrowser } = useDarkbotLogin();
  return (
    <Card title={t('darkbot.browser.title')}>
      <p className="text-sm text-text">{t('darkbot.browser.text')}</p>
      <button type="button" disabled={busy !== null} onClick={() => void startBrowser()} className={`self-start ${PRIMARY}`}>
        {t('darkbot.browser.start')}
      </button>
    </Card>
  );
}

/** Fehler, die an der Eingabe liegen: Sie stehen beim Feld. */
const CODE_FAILURES = ['CONSENT_MISSING', 'CODE_FORMAT', 'CODE_WRONG'];

/** Weg B. Der Code gilt nur einmal, darum kommt die Zustimmung vor dem Absenden. */
function CodeWay() {
  const t = useT();
  const { busy, failure, startCode } = useDarkbotLogin();
  const [code, setCode] = useState('');
  const [consent, setConsent] = useState(false);
  const box = useRef<HTMLInputElement>(null);
  const why = useId();
  return (
    <Card title={t('darkbot.code.title')}>
      <p className="text-sm text-text">{t('darkbot.code.text')}</p>
      <form
        className="flex flex-col gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          if (!consent) box.current?.focus();
          void startCode(code, consent);
        }}
      >
        <label className="flex flex-col gap-1 text-sm text-text">
          {t('darkbot.code.label')}
          <input
            value={code}
            maxLength={40}
            placeholder="DARK-XXXX-XXXX"
            autoComplete="off"
            autoCapitalize="characters"
            spellCheck={false}
            onChange={(e) => setCode(e.target.value)}
            className={`w-56 font-pixel uppercase ${INPUT}`}
          />
        </label>
        <div className="flex flex-col gap-1">
          <label className="flex items-start gap-2 text-sm text-text">
            <input ref={box} type="checkbox" checked={consent} aria-describedby={why} onChange={(e) => setConsent(e.target.checked)} className="mt-1" />
            {t('darkbot.code.consent')}
          </label>
          <p id={why} className="text-xs text-text-muted">
            {t('darkbot.code.why')}
          </p>
          <p className="flex flex-wrap gap-x-4">
            <PageButton page="privacy" className={LINK}>
              {t('darkbot.privacy')}
            </PageButton>
            <PageButton page="terms" className={LINK}>
              {t('darkbot.terms')}
            </PageButton>
          </p>
        </div>
        {failure && CODE_FAILURES.includes(failure.code) && <Failure problem={failure} />}
        <button type="submit" disabled={busy !== null || code.trim() === ''} className={`self-start ${PRIMARY}`}>
          {t('darkbot.code.submit')}
        </button>
      </form>
    </Card>
  );
}

function BrowserStep({ step }: { step: Extract<LoginStep, { kind: 'browser' }> }) {
  const t = useT();
  const { failure, openBrowser, cancel } = useDarkbotLogin();
  const notOpened = failure?.code === 'BROWSER_OPEN_FAILED';
  return (
    <>
      <p className="text-text">{t('darkbot.browser.number')}</p>
      <BigNumber>{step.number}</BigNumber>
      <Waiting>{t(step.seen ? 'darkbot.browser.seen' : 'login.step.waiting_for_browser')}</Waiting>
      <Expires at={step.expiresAt} />
      {(notOpened || !step.browserOpened) && !step.seen && (
        <div role="alert" className="flex flex-col gap-1 text-sm">
          <p className="text-warning">{t('login.browserFailed')}</p>
          <p className="select-all break-all text-text">{step.url}</p>
        </div>
      )}
      {failure && !notOpened && <Failure problem={failure} />}
      <div className="flex flex-wrap gap-2">
        <button type="button" onClick={() => void openBrowser()} className={SECONDARY}>
          {t('login.openAgain')}
        </button>
        <CopyButton text={step.url} label={t('login.copyLink')} />
        <button type="button" onClick={cancel} className={SECONDARY}>
          {t('login.cancel')}
        </button>
      </div>
    </>
  );
}

function SecondStep({ step }: { step: Extract<LoginStep, { kind: 'second' }> }) {
  const t = useT();
  const { busy, failure, second, resend, cancel } = useDarkbotLogin();
  const [input, setInput] = useState('');
  const [sent, setSent] = useState<{ channel: string | null; again: number } | null>(null);
  const wait = useCountdown(sent?.again);
  const byInput = step.way !== 'device' || step.mail;
  const sendAgain = async () => {
    const answer = await resend();
    if (answer) setSent({ channel: answer.channel, again: Math.floor(Date.now() / 1000) + (answer.nextIn ?? 0) });
  };
  return (
    <>
      <p className="text-text">{t(`darkbot.second.${step.way}`)}</p>
      {step.way === 'device' && step.mail && <p className="text-text">{t('darkbot.second.mail')}</p>}
      {byInput && (
        <form
          className="flex flex-col items-start gap-3"
          onSubmit={(e) => {
            e.preventDefault();
            void second(input);
          }}
        >
          <label className="flex flex-col gap-1 text-sm text-text">
            {t(`darkbot.second.${step.way}.label`)}
            <input
              autoFocus
              type={step.way === 'password' ? 'password' : 'text'}
              value={input}
              maxLength={200}
              autoComplete="off"
              spellCheck={false}
              onChange={(e) => setInput(e.target.value)}
              className={`w-72 max-w-full ${INPUT}`}
            />
          </label>
          <button type="submit" disabled={busy !== null || input.trim() === ''} className={PRIMARY}>
            {t(busy === 'second' ? 'darkbot.second.checking' : 'darkbot.second.submit')}
          </button>
        </form>
      )}
      {failure && <Failure problem={failure} />}
      {step.approval && (
        <div className="flex flex-col gap-3">
          {byInput && <p className="text-text">{t('darkbot.second.or')}</p>}
          <p className="text-text">{t('darkbot.second.approve')}</p>
          {step.number && (
            <>
              <p className="text-text">{t('darkbot.second.approveNumber')}</p>
              <BigNumber>{step.number}</BigNumber>
            </>
          )}
          <Waiting>{t('darkbot.second.waiting')}</Waiting>
        </div>
      )}
      <Expires at={step.expiresAt} />
      {sent && (
        <p role="status" className="text-sm text-text">
          {sent.channel ? t('darkbot.second.resentBy', { channel: PLATFORM_NAMES[sent.channel as Platform] ?? sent.channel }) : t('darkbot.second.resent')}
        </p>
      )}
      <div className="flex flex-wrap gap-2">
        {step.way === 'bot' && (
          <button type="button" disabled={busy !== null || wait > 0} onClick={() => void sendAgain()} className={SECONDARY}>
            {wait > 0 ? t('darkbot.second.resendIn', { time: mmss(wait) }) : t('darkbot.second.resend')}
          </button>
        )}
        <button type="button" onClick={cancel} className={SECONDARY}>
          {t('login.cancel')}
        </button>
      </div>
    </>
  );
}

/** Erst mit dem Ja wird gespeichert. Klappt das nicht, geht ein zweites Ja. */
function ConfirmStep({ step }: { step: Extract<LoginStep, { kind: 'confirm' }> }) {
  const t = useT();
  const qc = useQueryClient();
  const { busy, failure, confirm, finish, cancel } = useDarkbotLogin();
  const yes = async () => {
    if (!(await confirm())) return;
    // Erst das neue Konto lesen, dann den Schritt schließen: Sonst blitzte „Anmelden“ noch einmal auf.
    await qc.invalidateQueries({ queryKey: darkbotState.queryKey });
    finish();
  };
  return (
    <>
      <Who {...step.profile} />
      {step.newAccount && <p className="text-sm text-warning">{t('darkbot.confirm.new')}</p>}
      <p className="text-sm text-text">{t('darkbot.confirm.text')}</p>
      {failure && <Failure problem={failure} />}
      <div className="flex flex-wrap gap-2">
        <button type="button" disabled={busy !== null} onClick={() => void yes()} className={PRIMARY}>
          {t(busy === 'confirm' ? 'darkbot.confirm.saving' : 'darkbot.confirm.yes')}
        </button>
        <button type="button" disabled={busy !== null} onClick={cancel} className={SECONDARY}>
          {t('darkbot.confirm.no')}
        </button>
      </div>
    </>
  );
}

const TITLES = { browser: 'darkbot.browser.title', second: 'darkbot.second.title', confirm: 'darkbot.confirm.title' } as const;

/** `leftBehind`: Hier abgemeldet, aber DarkBot weiß davon noch nichts. */
export function DarkbotLogin({ state, leftBehind }: { state: AccountState; leftBehind: boolean }) {
  const t = useT();
  const { attempt, busy, failure, cancelled, cancel } = useDarkbotLogin();
  const step = attempt?.step;
  const area = useRefocus(`${step?.kind} ${busy}`);

  if (step) {
    return (
      <div className="max-w-xl">
        <Card title={t(TITLES[step.kind])} ref={area}>
          {step.kind === 'browser' && <BrowserStep step={step} />}
          {step.kind === 'second' && <SecondStep key={step.way} step={step} />}
          {step.kind === 'confirm' && <ConfirmStep step={step} />}
        </Card>
      </div>
    );
  }
  return (
    <section ref={area} tabIndex={-1} aria-label={t('darkbot.signIn')} className="flex max-w-5xl flex-col gap-6">
      <div className="flex max-w-3xl flex-col gap-2">
        {state.signedOut ? (
          <p className="text-warning">{t(`darkbot.ended.${state.signedOut.reason}`)}</p>
        ) : (
          leftBehind && <p className="text-warning">{t('darkbot.leftBehind')}</p>
        )}
        <p className="text-text">{t('darkbot.intro')}</p>
        <p className="text-sm text-text-muted">{t('darkbot.optional')}</p>
        {!state.persistent && <p className="text-sm text-warning">{t('account.notPersistent')}</p>}
      </div>
      {cancelled && (
        <p role="status" className="text-sm text-text">
          {t('darkbot.cancelled')}
        </p>
      )}
      {failure && !CODE_FAILURES.includes(failure.code) && <Failure problem={failure} />}
      <div className="grid grid-cols-[repeat(auto-fit,minmax(min(20rem,100%),1fr))] items-start gap-6">
        <BrowserWay />
        <CodeWay />
      </div>
      {busy === 'start' && (
        <div className="flex items-center gap-4">
          <Waiting>{t('darkbot.starting')}</Waiting>
          <button type="button" onClick={cancel} className={LINK}>
            {t('login.cancel')}
          </button>
        </div>
      )}
    </section>
  );
}
