// Angemeldet: das Konto, was DarkBot über Plattformen und Bots weiß, Meldungen und Geräte. Gefragt wird
// nur, solange diese Seite offen und das Fenster zu sehen ist.
import { useMutation, useQuery } from '@tanstack/react-query';
import { useState, type Dispatch, type SetStateAction } from 'react';
import { useT } from '../i18n';
import {
  darkbotData,
  loadOverview,
  PLATFORM_NAMES,
  pollIn,
  retryKeychain,
  toProblem,
  unlessSlowedDown,
  type AccountState,
  type Bot,
  type Overview,
  type Platform,
} from '../lib/darkbot';
import { useDarkbotLogin } from '../stores/darkbotLogin';
import { DarkbotDevices } from './DarkbotDevices';
import { DarkbotMessages } from './DarkbotMessages';
import { Card, ConfirmSignOut, Dot, Failure, NotKept, PageButton, PRIMARY, SECONDARY, Waiting, Who } from './DarkbotParts';
import { useRefocus } from './useRefocus';
import { useWhen } from './useWhen';

export type Account = NonNullable<AccountState['account']>;

interface Props {
  state: AccountState;
  account: Account;
  /** Meldet den Launcher ab; fertig, wenn diese Ansicht nicht mehr gilt. `anyway`: auch ohne Schlüsselbund. */
  signOut: (anyway: boolean) => Promise<void>;
}

interface AskProps {
  /** So oft wurde gefragt, ob man sich abmelden will; 0, solange die Rückfrage zu ist. */
  asked: number;
  setAsked: Dispatch<SetStateAction<number>>;
}

const NO_KEYCHAIN = 'KEYCHAIN_UNAVAILABLE';

function AccountCard({ state, account, signOut, asked, setAsked }: Props & AskProps) {
  const t = useT();
  const when = useWhen();
  const { signingOut, signOutFailure, stay } = useDarkbotLogin();
  const asking = asked > 0 || signingOut;
  const area = useRefocus(asking);
  const cancel = () => {
    stay();
    setAsked(0);
  };
  return (
    <Card title={t('darkbot.account')} ref={area}>
      <Who {...account} />
      <dl className="flex flex-col gap-1 text-sm">
        {state.profile && (
          <div className="flex gap-2">
            <dt className="text-text-muted">{t('darkbot.role')}</dt>
            <dd className="text-text">{t(`darkbot.role.${state.profile.role}`)}</dd>
          </div>
        )}
        <div className="flex gap-2">
          <dt className="text-text-muted">{t('darkbot.since')}</dt>
          <dd className="text-text">{when(account.signedInAt)}</dd>
        </div>
      </dl>
      {!account.kept && <NotKept />}
      {asking ? (
        <ConfirmSignOut key={asked} text={t('darkbot.signOutConfirm')} busy={signingOut} onYes={() => void signOut(false)} onNo={cancel} />
      ) : (
        <div className="flex flex-wrap items-center gap-2">
          <PageButton page="account" className={PRIMARY}>
            {t('darkbot.openAccount')}
          </PageButton>
          <button type="button" onClick={() => setAsked(1)} className={SECONDARY}>
            {t('darkbot.signOut')}
          </button>
        </div>
      )}
      {signOutFailure && <Failure problem={signOutFailure} />}
      {signOutFailure?.code === NO_KEYCHAIN && (
        <div className="flex flex-col items-start gap-2 text-sm">
          <p className="text-text">{t('darkbot.signOutAnywayWhy')}</p>
          <button type="button" onClick={() => void signOut(true)} className={SECONDARY}>
            {t('darkbot.signOutAnyway')}
          </button>
        </div>
      )}
    </Card>
  );
}

function StatusCard({ data }: { data: Overview }) {
  const t = useT();
  const when = useWhen();
  const { value: status, error } = data.platforms;
  const linked = data.profile.value?.platforms;
  return (
    <Card title={t('darkbot.status')}>
      <ul className="flex flex-col gap-2">
        {(Object.keys(PLATFORM_NAMES) as Platform[]).map((p) => {
          // Was DarkBot nicht meldet, ist unbekannt, nicht offline.
          const online = status?.platforms.find((s) => s.platform === p)?.online;
          const link = linked?.find((l) => l.platform === p);
          return (
            <li key={p} className="flex items-baseline gap-3">
              <Dot tone={online === undefined ? 'none' : online ? 'good' : 'bad'} />
              <div className="min-w-0">
                <p className="flex flex-wrap gap-x-3 text-text">
                  <span className="w-20">{PLATFORM_NAMES[p]}</span>
                  {t(online === undefined ? 'darkbot.unknown' : online ? 'darkbot.online' : 'darkbot.offline')}
                </p>
                {linked && (
                  <p className="break-words text-sm text-text-muted">
                    {!link ? t('darkbot.notLinked') : link.name ? t('darkbot.linkedAs', { name: link.name }) : t('darkbot.linked')}
                  </p>
                )}
              </div>
            </li>
          );
        })}
      </ul>
      {status && status.bridge !== 'ok' && <p className="text-sm text-text-muted">{t(`darkbot.bridge.${status.bridge}`)}</p>}
      {status?.checkedAt && <p className="text-xs text-text-muted">{t('darkbot.checked', { time: when(status.checkedAt) })}</p>}
      {error && <Failure problem={error} />}
    </Card>
  );
}

const BOT_TONES = { connected: 'good', connecting: 'wait', needsQr: 'wait', disconnected: 'bad', signedOut: 'bad', stopped: 'none', unknown: 'none' } as const;

function BotRow({ bot }: { bot: Bot }) {
  const t = useT();
  const when = useWhen();
  const { reason } = bot;
  return (
    <li className="flex items-baseline gap-3">
      <Dot tone={BOT_TONES[bot.state]} />
      <div className="flex min-w-0 flex-col gap-1">
        <p className="flex flex-wrap items-baseline gap-x-3">
          <span className="min-w-0 break-words text-text">{bot.name}</span>
          {bot.number && <span className="text-sm text-text-muted">{bot.number}</span>}
        </p>
        <p className="text-sm text-text">
          {t(`darkbot.bot.${bot.state}`)}
          {bot.since && <span className="text-text-muted"> · {t('darkbot.bot.since', { time: when(bot.since) })}</span>}
        </p>
        {reason && (
          <p className="text-xs text-text-muted">
            {t('darkbot.bot.lastReason', {
              reason: [
                t(`darkbot.botReason.${reason.kind}`),
                reason.code !== null && t('darkbot.botReason.code', { code: reason.code }),
                reason.at && when(reason.at),
              ]
                .filter(Boolean)
                .join(' · '),
            })}
          </p>
        )}
      </div>
    </li>
  );
}

function BotsCard({ data }: { data: Overview }) {
  const t = useT();
  const { value, error } = data.bots;
  return (
    <Card title={t('darkbot.bots')}>
      {value?.scope === 'all' && <p className="text-sm text-text-muted">{t('darkbot.bots.all')}</p>}
      {value && value.bots.length > 0 && (
        <ul className="flex flex-col gap-4">
          {value.bots.map((bot) => (
            <BotRow key={bot.name} bot={bot} />
          ))}
        </ul>
      )}
      {value?.bots.length === 0 && <p className="text-sm text-text">{t(value.scope === 'none' ? 'darkbot.bots.none' : 'darkbot.bots.empty')}</p>}
      {error && <Failure problem={error} />}
    </Card>
  );
}

/** Was fehlt, bevor DarkBot etwas herausgibt. */
const GATES = { email: 'darkbotError.EMAIL_UNCONFIRMED', secondFactor: 'darkbotError.SECOND_FACTOR_REQUIRED' } as const;

/** Alle 30 Sekunden, außer DarkBot bremst. */
const nextLook = ({ state: { data, error } }: { state: { data?: Overview; error: unknown } }) =>
  pollIn(30_000, error, data?.service.error, data?.profile.error, data?.platforms.error, data?.bots.error);

export function DarkbotAccount(props: Props) {
  const t = useT();
  const [asked, setAsked] = useState(0);
  const overview = useQuery({
    queryKey: [...darkbotData(props.account), 'overview'],
    queryFn: loadOverview,
    refetchInterval: nextLook,
    staleTime: nextLook,
    refetchOnWindowFocus: unlessSlowedDown,
    retry: false, // Kurze Aussetzer hat Rust schon wiederholt.
  });
  // Nur auf Klick: Dabei kann ein Entsperr-Dialog aufgehen.
  const keychain = useMutation({ mutationFn: retryKeychain, onSettled: () => overview.refetch() });
  const { data } = overview;
  // Ohne das Konto geht auch alles andere nicht: ein Hinweis statt vier. Alte Werte stehen dann nicht
  // mehr da, sonst sähen sie aus wie der jetzige Stand.
  const blocked = overview.error ? toProblem(overview.error) : data?.profile.error;
  const gate = data?.profile.value?.gate;
  const service = data?.service.value;

  return (
    <div className="flex max-w-6xl flex-col gap-6">
      {!blocked && service?.maintenance && (
        <div role="status" className="rounded-dbl border border-warning p-4 text-sm text-text">
          <p>{t('darkbot.maintenance')}</p>
          {service.notice && <p className="mt-1 whitespace-pre-line">{t('darkbot.notice', { text: service.notice })}</p>}
        </div>
      )}
      <div className="grid grid-cols-[repeat(auto-fit,minmax(min(22rem,100%),1fr))] items-start gap-6">
        <AccountCard {...props} asked={asked} setAsked={setAsked} />
        {blocked ? (
          <Card title={t('darkbot.trouble')}>
            <Failure problem={blocked}>
              {(waiting) => (
                <button
                  type="button"
                  disabled={waiting || overview.isFetching || keychain.isPending}
                  onClick={() => (blocked.code === NO_KEYCHAIN ? keychain.mutate() : void overview.refetch())}
                  className={SECONDARY}
                >
                  {t('login.retry')}
                </button>
              )}
            </Failure>
          </Card>
        ) : !data ? (
          <Waiting>{t('darkbot.loading')}</Waiting>
        ) : (
          <>
            {gate ? (
              <Card title={t(`darkbot.gate.${gate}`)}>
                <p className="text-sm text-text">{t(GATES[gate])}</p>
              </Card>
            ) : (
              <>
                <StatusCard data={data} />
                <BotsCard data={data} />
                <DarkbotMessages account={props.account} />
              </>
            )}
            <DarkbotDevices account={props.account} onSignOut={() => setAsked((n) => n + 1)} />
          </>
        )}
      </div>
    </div>
  );
}
