// „Spielen“ tut überall dasselbe. Geht es gerade nicht, sagt der Knopf oder `hint`, warum.
import { useQuery } from '@tanstack/react-query';
import { useT } from '../i18n';
import { activeAccount, listAccounts } from '../lib/accounts';
import type { GameStatus, InstanceView, LaunchTarget } from '../lib/game';
import { useAuth } from '../stores/auth';
import { useDownloads } from '../stores/downloads';
import { usePlayer } from '../stores/player';
import { ACCOUNTS_KEY } from './AccountMenu';

export function useSignedIn(): boolean {
  const accounts = useQuery({ queryKey: ACCOUNTS_KEY, queryFn: listAccounts });
  return Boolean(accounts.data && activeAccount(accounts.data.accounts));
}

/** Without an instance (null), "Play" creates one with the newest version. */
export function usePlay(inst: Pick<InstanceView, 'id' | 'name'> | null, status: GameStatus | 'idle') {
  const t = useT();
  const signedIn = useSignedIn();
  const openLogin = useAuth((s) => s.open);
  const { pending, play, playNewest } = usePlayer();
  const { running, instance } = useDownloads();
  const loading = running && inst !== null && instance === inst.id;
  const preparing = status === 'preparing' || (pending !== null && pending === (inst?.id ?? 'new'));
  return {
    label: t(preparing ? 'instances.preparing' : status === 'java' ? 'instances.javaLoading' : loading ? 'home.loading' : 'home.play'),
    // While a download runs, the start would wait for the same files.
    disabled: status !== 'idle' || running || pending !== null,
    hint: running && !loading && status === 'idle' ? t('instances.waitDownload') : null,
    // Without an account the login opens. After signing in the player clicks again: the game never
    // starts on its own.
    /** `target`: directly into a world or onto a server, only this time. */
    onPlay: (target?: LaunchTarget) => {
      if (!signedIn) openLogin();
      else void (inst ? play(inst, target) : playNewest());
    },
  };
}
