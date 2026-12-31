// Eine Zeile der Profilliste: Bild, Name, Version, Loader, zuletzt gespielt, Stern und die Knöpfe.
// Darunter steht, was gerade lädt oder warum etwas nicht ging.
import { useEffect, useRef } from 'react';
import { useT } from '../../i18n';
import { isCommandError } from '../../lib/accounts';
import { endedBadly, LOADER_NAMES, REPAIRABLE, type InstanceView } from '../../lib/game';
import { timeAgo } from '../../lib/profiles';
import { useDownloads } from '../../stores/downloads';
import { useGame } from '../../stores/game';
import { useNav } from '../../stores/navigation';
import { useSettings } from '../../stores/settings';
import { DownloadStatus } from '../DownloadStatus';
import { useGameErrorText } from '../gameText';
import { Icon } from '../Icon';
import { Picture } from '../Picture';
import { usePlay } from '../usePlay';
import { useProfileActions } from './useProfiles';

export const loaderText = (p: Pick<InstanceView, 'loader' | 'loaderVersion'>) =>
  p.loader === 'vanilla' ? 'Vanilla' : `${LOADER_NAMES[p.loader] ?? p.loader} ${p.loaderVersion ?? ''}`.trimEnd();

/** „vor 2 Stunden“, „gerade eben“ oder „noch nie gespielt“ */
export function useLastPlayed() {
  const t = useT();
  const language = useSettings((s) => s.language);
  return (p: Pick<InstanceView, 'lastPlayedAt'>, now: number) =>
    p.lastPlayedAt ? (timeAgo(p.lastPlayedAt, now, language) ?? t('profile.justNow')) : t('profile.never');
}

/** „Spielen“ oder „Beenden“, dazu „Abbrechen“, solange es noch vorbereitet wird. */
export function PlayStop({ profile, big = false, wide = true }: { profile: InstanceView; big?: boolean; wide?: boolean }) {
  const t = useT();
  const stop = useGame((s) => s.stop);
  const status = useGame((s) => s.slots[profile.id]?.status) ?? (profile.running ? 'running' : 'idle');
  const { label, disabled, onPlay } = usePlay(profile, status);
  const size = `${big ? 'dbl-btn--big' : ''} ${wide ? 'min-w-[calc(126*var(--u))]' : ''}`;
  if (status === 'running') {
    return (
      <button type="button" onClick={() => stop(profile.id)} className={`dbl-btn dbl-btn--second dbl-btn--good ${size}`}>
        <Icon name="stop" size={12} />
        {t('instances.stop')}
      </button>
    );
  }
  return (
    <>
      {(status === 'preparing' || status === 'java') && (
        <button type="button" onClick={() => stop(profile.id)} className="dbl-link text-sm">
          {t('versions.cancel')}
        </button>
      )}
      <button type="button" disabled={disabled} onClick={() => onPlay()} className={`dbl-btn ${size}`}>
        <Icon name="play" size={12} />
        {label}
      </button>
    </>
  );
}

/** Was unter einem Profil zu melden ist: Es wartet, lädt, ist abgestürzt oder konnte nicht starten. */
export function ProfileState({ profile }: { profile: InstanceView }) {
  const t = useT();
  const slot = useGame((s) => s.slots[profile.id]);
  const status = slot?.status ?? (profile.running ? 'running' : 'idle');
  const { hint } = usePlay(profile, status);
  const dl = useDownloads();
  const go = useNav((s) => s.go);
  const errText = useGameErrorText();
  if (status !== 'idle') return hint ? <p className="text-xs text-text-muted">{hint}</p> : null;
  const repairable = isCommandError(slot?.error) && REPAIRABLE.includes(slot.error.code);
  const crashed = slot?.exit != null && !slot.exit.error && endedBadly(slot.exit);
  return (
    <>
      {hint && <p className="text-xs text-text-muted">{hint}</p>}
      {dl.instance === profile.id && <DownloadStatus />}
      {slot?.error != null && (
        <p role="alert" className="text-sm text-danger">
          {errText(slot.error)}{' '}
          {repairable && (
            <button type="button" disabled={dl.running} onClick={() => void dl.startInstance(profile.id, profile.name)} className="underline">
              {t('versions.install')}
            </button>
          )}
        </p>
      )}
      {crashed && (
        <p role="alert" className="text-sm text-danger">
          {t('crash.title')}{' '}
          <button type="button" onClick={() => go('profile', { profile: profile.id, tab: 'logs' })} className="underline">
            {t('home.showLog')}
          </button>
        </p>
      )}
    </>
  );
}

interface Props {
  profile: InstanceView;
  now: number;
  /** Zuletzt gespielt: hervorgehoben. */
  marked: boolean;
  onSettings: () => void;
}

export function ProfileRow({ profile, now, marked, onSettings }: Props) {
  const t = useT();
  const go = useNav((s) => s.go);
  const { change } = useProfileActions();
  const lastPlayed = useLastPlayed();
  const since = useGame((s) => s.slots[profile.id]?.since);
  const status = useGame((s) => s.slots[profile.id]?.status) ?? (profile.running ? 'running' : 'idle');
  const running = status === 'running';
  // Ein Start von außen ging schief: Der Grund steht in dieser Zeile, vielleicht weit unten.
  const box = useRef<HTMLLIElement>(null);
  const reveal = useGame((s) => s.reveal === profile.id);
  useEffect(() => {
    if (!reveal) return;
    box.current?.scrollIntoView({ block: 'nearest' });
    useGame.setState({ reveal: null });
  }, [reveal]);

  const started = profile.runningSince ?? since;
  const minutes = started ? Math.max(1, Math.floor((now - started) / 60)) : null;
  return (
    <li ref={box} aria-label={profile.name} className={`dbl-row ${running ? 'dbl-row--running' : marked ? 'dbl-row--marked' : ''}`}>
      <div className="flex min-h-[calc(74*var(--u))] items-center gap-2 px-2.5">
        <button type="button" onClick={() => go('profile', { profile: profile.id })} className="flex min-w-0 flex-1 cursor-pointer items-center gap-3 py-2 text-left">
          <Picture profile={profile} />
          <span className="min-w-0">
            <span className="dbl-px block truncate">{profile.name}</span>
            <span className="dbl-info mt-0.5">
              <span className="text-text">
                <Icon name="cube" size={11} />
                {profile.minecraft}
              </span>
              <span className="text-text">
                <Icon name="layers" size={11} />
                {loaderText(profile)}
              </span>
              {running ? (
                <span className="font-semibold text-success">{minutes ? t('profile.runningFor', { minutes }) : t('profile.running')}</span>
              ) : (
                <span title={t('instances.playtime', { hours: (profile.playtimeSecs / 3600).toFixed(1) })}>
                  <Icon name="clock" size={11} />
                  {lastPlayed(profile, now)}
                </span>
              )}
              {profile.linked && (
                <span>
                  <Icon name="link" size={11} />
                  {t('instances.linked')}
                </span>
              )}
            </span>
          </span>
        </button>
        <button
          type="button"
          aria-pressed={profile.favorite}
          aria-label={t('profile.favorite', { name: profile.name })}
          title={t('instanceSettings.favorite')}
          onClick={() => void change(profile.id, { favorite: !profile.favorite })}
          className="dbl-ico"
        >
          <Icon name={profile.favorite ? 'star' : 'starline'} size={16} />
        </button>
        <PlayStop profile={profile} />
        <button
          type="button"
          aria-label={t('profile.modsOf', { name: profile.name })}
          title={t('tab.mods')}
          onClick={() => go('profile', { profile: profile.id, tab: 'mods' })}
          className="dbl-btn dbl-btn--second"
        >
          <Icon name="mods" size={12} />
          <span className="hidden @[52rem]/main:inline">{t('tab.mods')}</span>
        </button>
        <button
          type="button"
          aria-label={t('profile.settingsOf', { name: profile.name })}
          title={t('instanceSettings.title')}
          onClick={onSettings}
          className="dbl-btn dbl-btn--second dbl-btn--icon"
        >
          <Icon name="gear" size={14} />
        </button>
      </div>
      <div className="flex flex-col gap-2 px-4 pb-3 empty:hidden">
        <ProfileState profile={profile} />
      </div>
    </li>
  );
}
