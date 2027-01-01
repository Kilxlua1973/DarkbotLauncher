// Startseite: die eigene Figur, der große Spielen-Knopf mit Profilauswahl und rechts, was neu ist.
import { useState } from 'react';
import { Backdrop } from '../components/Backdrop';
import { ModBar } from '../components/content/ModBar';
import { DownloadStatus } from '../components/DownloadStatus';
import { Figure3D } from '../components/Figure';
import { useInstallErrorText } from '../components/gameText';
import { Header } from '../components/Header';
import { PlayButton } from '../components/PlayButton';
import { useProfiles } from '../components/profiles/useProfiles';
import { useAccount } from '../components/useAccount';
import { usePlay } from '../components/usePlay';
import { useSeenCape } from '../components/wardrobe/useWardrobe';
import { useT } from '../i18n';
import { canStart } from '../lib/game';
import { NEWS } from '../lib/news';
import { isTauri } from '../lib/tauri';
import { useAuth } from '../stores/auth';
import { useDownloads } from '../stores/downloads';
import { useGame } from '../stores/game';
import { useNav } from '../stores/navigation';
import { usePlayer } from '../stores/player';
import { useSettings } from '../stores/settings';

export function Home() {
  const t = useT();
  const [selected, setSelected] = useState<string | null>(null);
  const account = useAccount();
  const cape = useSeenCape(account?.capeUrl);
  // Zuletzt gespielt steht oben (sortiert Rust). Was noch nicht starten kann, kommt zuletzt, damit
  // „Spielen“ nie damit anfängt.
  const list = useProfiles();
  const profiles = [...(list.data?.instances ?? [])].sort((a, b) => Number(canStart(b)) - Number(canStart(a)));
  const go = useNav((s) => s.go);
  const language = useSettings((s) => s.language);
  // Wurde das gewählte gelöscht, gilt wieder das erste.
  const current = profiles.find((i) => i.id === selected) ?? profiles[0] ?? null;
  const slot = useGame((s) => (current ? s.slots[current.id] : undefined));
  const status = slot?.status ?? 'idle';
  const { label, disabled, hint, onPlay } = usePlay(current, status);
  const { running, instance } = useDownloads();
  const createError = usePlayer((s) => s.error);
  const errText = useInstallErrorText();
  const openLogin = useAuth((s) => s.open);
  const crashed = status === 'idle' && slot?.exit != null && !slot.exit.stoppedByUser && slot.exit.code !== 0 && !slot.exit.error;
  const problem = slot?.error ?? slot?.exit?.error;
  const showLog = current && (
    <button type="button" onClick={() => go('profile', { profile: current.id, tab: 'logs' })} className="dbl-link">
      {t('home.showLog')}
    </button>
  );
  const loads = running || (current !== null && instance === current.id && status === 'idle');

  return (
    <>
      <Header title={t('nav.home')} />
      <section aria-label={t('nav.home')} className="dbl-home">
        <Backdrop />
        <div className="dbl-scroll dbl-home__body">
          <div className="flex min-w-0 flex-col items-center gap-3 self-stretch">
            <h2 className="dbl-px dbl-px-32 dbl-glow-text text-center">{t(profiles.length > 0 ? 'home.welcome' : 'home.welcomeNew')}</h2>
            {list.data && profiles.length === 0 && <p className="max-w-xl text-center">{t('home.newestHint')}</p>}
            <div className="my-auto flex flex-col items-center">
              <p className="dbl-name dbl-px">{account?.name ?? 'DarkBot'}</p>
              <Figure3D look={{ skin: account?.skinUrl, model: account?.skinModel, cape }} height={300} label={t('skins.figure', { name: account?.name ?? 'DarkBot' })} gestures greets />
            </div>
            {account === null && isTauri() && (
              <div className="dbl-row flex flex-wrap items-center justify-center gap-3 px-4 py-3">
                <p>{t('account.playPrompt')}</p>
                <button type="button" onClick={openLogin} className="dbl-btn dbl-btn--second">
                  {t('account.signIn')}
                </button>
              </div>
            )}
            {loads && (
              <div className="dbl-row w-full max-w-xl px-4 py-3 empty:hidden">
                <DownloadStatus named />
              </div>
            )}
            {hint && <p className="text-sm">{hint}</p>}
            {createError != null && (
              <p role="alert" className="text-sm text-danger">
                {errText(createError)}
              </p>
            )}
            {status !== 'idle' && (
              <p role="status" className="text-sm">
                {t(status === 'running' ? 'home.running' : status === 'java' ? 'instances.javaLoading' : 'instances.preparing')} {showLog}
              </p>
            )}
            {crashed && (
              <p role="alert" className="text-sm text-danger">
                {t('crash.title')} {showLog}
              </p>
            )}
            {problem != null && status === 'idle' && (
              <p role="alert" className="text-sm text-danger">
                {t('home.startFailed')} {errText(problem)} {showLog}
              </p>
            )}
            {current && <ModBar key={current.id} profile={current} />}
            <PlayButton
              profiles={profiles}
              selected={current}
              onSelect={setSelected}
              // Bis die Liste da ist, weiß niemand, ob es schon ein Profil gibt.
              disabled={disabled || (list.isPending && isTauri())}
              label={label}
              onPlay={() => onPlay()}
            />
          </div>

          {/* Den CHANGELOG gibt es nur auf Deutsch. */}
          {language === 'de' && (
            <article className="dbl-row dbl-news">
              <h2 className="dbl-px mb-3 border-b border-border pb-3">{t('home.news', { version: NEWS.version })}</h2>
              <ul className="grid grid-cols-1 gap-2.5 text-sm">
                {NEWS.points.map((point) => (
                  <li key={point}>{point}</li>
                ))}
              </ul>
            </article>
          )}
        </div>
      </section>
    </>
  );
}
