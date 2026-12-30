// Das DarkBot-Konto: anmelden oder sehen, was DarkBot über Konto, Bots, Meldungen und Geräte weiß.
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { DarkbotAccount } from '../components/DarkbotAccount';
import { DarkbotLogin } from '../components/DarkbotLogin';
import { Failure, SECONDARY, Waiting } from '../components/DarkbotParts';
import { useRefocus } from '../components/useRefocus';
import { useT } from '../i18n';
import { darkbotState, logout, toProblem } from '../lib/darkbot';
import { useDarkbotLogin } from '../stores/darkbotLogin';

export function DarkBot() {
  const t = useT();
  const qc = useQueryClient();
  const state = useQuery(darkbotState);
  const attempt = useDarkbotLogin((s) => s.attempt);
  /** Beim Abmelden war DarkBot nicht erreichbar. */
  const [leftBehind, setLeftBehind] = useState(false);
  // Bis „Ja, das bin ich“ ganz fertig ist, bleibt die Anmeldung stehen.
  const account = attempt ? null : (state.data?.account ?? null);
  const area = useRefocus(account !== null);

  const signOut = async () => {
    const { confirmed } = await logout();
    setLeftBehind(!confirmed);
    await qc.invalidateQueries({ queryKey: darkbotState.queryKey });
  };

  return (
    <section ref={area} tabIndex={-1} aria-label={t('nav.darkbot')} className="relative flex h-full flex-col gap-6 overflow-auto p-10">
      <h1 className="font-pixel text-3xl text-text">{t('nav.darkbot')}</h1>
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
        <DarkbotAccount key={account.signedInAt} state={state.data} account={account} signOut={signOut} />
      ) : (
        <DarkbotLogin state={state.data} leftBehind={leftBehind} />
      )}
    </section>
  );
}
