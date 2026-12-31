// Startseite: Begrüßung, großer Spielen-Knopf, Neuigkeiten. Standard-Hintergrund: Pixelraster
// mit violettem Schein (reines CSS, siehe .dbl-home-bg in styles.css).
import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { ACCOUNTS_KEY } from '../components/AccountMenu';
import { DownloadStatus } from '../components/DownloadStatus';
import { useInstallErrorText } from '../components/gameText';
import { PlayButton, type InstanceOption } from '../components/PlayButton';
import { usePlay } from '../components/usePlay';
import { useT } from '../i18n';
import { activeAccount, listAccounts } from '../lib/accounts';
import { canStart, INSTANCES_KEY, listInstances } from '../lib/game';
import { NEWS } from '../lib/news';
import { useAuth } from '../stores/auth';
import { useDownloads } from '../stores/downloads';
import { useGame } from '../stores/game';
import { useNav } from '../stores/navigation';
import { usePlayer } from '../stores/player';
import { useSettings } from '../stores/settings';

export function Home() {
  const t = useT();
  const [selected, setSelected] = useState<string | null>(null);
  const accounts = useQuery({ queryKey: ACCOUNTS_KEY, queryFn: listAccounts });
  // Most recently played first (sorted in Rust), so the default is the last one played.
  const list = useQuery({ queryKey: INSTANCES_KEY, queryFn: listInstances });
  // What cannot start yet comes last, so "Play" never begins with it.
  const instances: InstanceOption[] = [...(list.data?.instances ?? [])]
    .sort((a, b) => Number(canStart(b)) - Number(canStart(a)))
    .map((i) => ({ id: i.id, name: i.name, version: i.minecraft }));
  const game = useGame();
  const go = useNav((s) => s.go);
  const language = useSettings((s) => s.language);
  // A deleted selection falls back to the first instance (like the play button does).
  const current = instances.find((i) => i.id === selected) ?? instances[0] ?? null;
  const slot = current ? game.slots[current.id] : undefined;
  const status = slot?.status ?? 'idle';
  const { label, disabled, hint, onPlay } = usePlay(current, status);
  const { running, instance } = useDownloads();
  const createError = usePlayer((s) => s.error);
  const errText = useInstallErrorText();
  const crashed = status === 'idle' && slot?.exit != null && !slot.exit.stoppedByUser && slot.exit.code !== 0 && !slot.exit.error;
  const openLogin = useAuth((s) => s.open);
  const signedIn = Boolean(accounts.data && activeAccount(accounts.data.accounts));
  // Started from the tray, or another log was open: the page would show that one, or none.
  const showLog = () => {
    if (current) game.select(current.id);
    go('instances');
  };

  return (
    <section className="dbl-home-bg relative flex h-full flex-col gap-8 overflow-auto p-10">
      <header>
        <h1 className="font-pixel text-4xl text-text">{t(instances.length > 0 ? 'home.welcome' : 'home.welcomeNew')}</h1>
        {list.data && instances.length === 0 && <p className="mt-2 max-w-xl text-text-muted">{t('home.newestHint')}</p>}
      </header>

      {accounts.data?.desktop && !signedIn && (
        <div className="flex max-w-xl items-center gap-4 rounded-dbl border border-border bg-surface/80 p-4">
          <p className="flex-1 text-text">{t('account.playPrompt')}</p>
          <button type="button" onClick={openLogin} className="rounded-dbl bg-primary px-4 py-2 text-primary-text hover:bg-primary-hover">
            {t('account.signIn')}
          </button>
        </div>
      )}

      <PlayButton
        instances={instances}
        selected={current}
        onSelect={setSelected}
        // Until the list is there, nobody knows whether there is an instance already.
        disabled={disabled || list.isPending}
        label={label}
        onPlay={onPlay}
      />
      {hint && <p className="text-sm text-text-muted">{hint}</p>}
      {(running || (current !== null && instance === current.id && status === 'idle')) && (
        <div className="w-full max-w-xl shrink-0 rounded-dbl border border-border bg-surface/80 p-4 empty:hidden">
          <DownloadStatus named />
        </div>
      )}
      {createError != null && (
        <p role="alert" className="text-sm text-danger">
          {errText(createError)}
        </p>
      )}
      {status !== 'idle' && (
        <p role="status" className="text-sm text-text-muted">
          {status === 'running' ? t('home.running') : status === 'java' ? t('instances.javaLoading') : t('instances.preparing')}{' '}
          <button type="button" onClick={showLog} className="underline">
            {t('home.showLog')}
          </button>
        </p>
      )}
      {crashed && (
        <p role="alert" className="text-sm text-danger">
          {t('crash.title')}{' '}
          <button type="button" onClick={showLog} className="underline">
            {t('home.showLog')}
          </button>
        </p>
      )}
      {current && (slot?.error != null || slot?.exit?.error != null) && status === 'idle' && (
        <p role="alert" className="text-sm text-danger">
          {t('home.startFailed')} {errText(slot.error ?? slot.exit?.error)}{' '}
          <button type="button" onClick={showLog} className="underline">
            {t('home.showLog')}
          </button>
        </p>
      )}

      {/* Den CHANGELOG gibt es nur auf Deutsch. */}
      {language === 'de' && (
        <article className="max-w-2xl rounded-dbl border border-border bg-surface/80 p-6">
          <h2 className="font-pixel mb-2 text-lg text-text">{t('home.news', { version: NEWS.version })}</h2>
          <ul className="flex list-disc flex-col gap-1 pl-5 text-text-muted">
            {NEWS.points.map((point) => (
              <li key={point}>{point}</li>
            ))}
          </ul>
        </article>
      )}
    </section>
  );
}
