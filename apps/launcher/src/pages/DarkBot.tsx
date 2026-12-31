// Das DarkBot-Konto: anmelden oder sehen, was DarkBot über Konto, Bots, Meldungen und Geräte weiß.
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { DarkbotAccount } from '../components/DarkbotAccount';
import { DarkbotLogin } from '../components/DarkbotLogin';
import { Failure, SECONDARY, Waiting } from '../components/DarkbotParts';
import { Header } from '../components/Header';
import { useRefocus } from '../components/useRefocus';
import { useT } from '../i18n';
import { darkbotState, toProblem } from '../lib/darkbot';
import { reread } from '../lib/queryClient';
import { useDarkbotLogin } from '../stores/darkbotLogin';

export function DarkBot() {
  const t = useT();
  const qc = useQueryClient();
  const state = useQuery(darkbotState);
  const { attempt, signOut } = useDarkbotLogin();
  // Bis „Ja, das bin ich“ ganz fertig ist, bleibt die Anmeldung stehen.
  const account = attempt ? null : (state.data?.account ?? null);
  const area = useRefocus(account !== null);

  return (
    <>
    <Header title={t('nav.darkbot')} />
    <section ref={area} tabIndex={-1} aria-label={t('nav.darkbot')} className="dbl-scroll relative flex min-h-0 flex-1 flex-col gap-6 overflow-auto px-6 py-5">
      {state.isPending ? (
        <Waiting>{t('darkbot.loading')}</Waiting>
      ) : !state.data ? (
        <Failure problem={toProblem(state.error)}>
          {() => (
            <button type="button" disabled={state.isFetching} onClick={() => void state.refetch()} className={SECONDARY}>
              {t('login.retry')}
            </button>
          )}
        </Failure>
      ) : !state.data.desktop ? (
        <p className="text-text">{t('darkbot.desktopOnly')}</p>
      ) : account ? (
        <DarkbotAccount key={account.signedInAt} state={state.data} account={account} signOut={(anyway) => signOut(() => reread(qc, darkbotState.queryKey), anyway)} />
      ) : (
        <DarkbotLogin state={state.data} />
      )}
    </section>
    </>
  );
}
