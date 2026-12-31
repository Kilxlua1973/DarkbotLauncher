// Bar at the top of every page: a new version is there, one click updates. After an update it says so once.
import { useEffect, useState } from 'react';
import { useT } from '../i18n';
import { NEWS } from '../lib/news';
import { isTauri } from '../lib/tauri';
import { onUpdateStatus, updateStatus, whatsNew } from '../lib/updater';
import { useGame } from '../stores/game';
import { gameRuns, useUpdate } from '../stores/update';
import { useGameErrorText } from './gameText';

export function UpdateBanner() {
  const t = useT();
  const errText = useGameErrorText();
  const { status, version, wanted, hiddenFor, error, update, later } = useUpdate();
  const playing = useGame(gameRuns);
  const [updated, setUpdated] = useState(false);

  useEffect(() => {
    if (!isTauri()) return;
    let alive = true;
    let stop: (() => void) | undefined;
    const { onStatus } = useUpdate.getState();
    void onUpdateStatus((s) => alive && onStatus(s)).then((fn) => {
      if (!alive) return fn();
      stop = fn;
      // Asked only once the listener is there, so nothing in between is lost.
      updateStatus()
        .then((s) => alive && onStatus(s))
        .catch(() => undefined);
    });
    whatsNew()
      .then((notes) => alive && setUpdated(notes != null))
      .catch(() => undefined);
    return () => {
      alive = false;
      stop?.();
    };
  }, []);

  if (wanted) {
    const percent = status.state === 'downloading' && status.total ? Math.min(100, Math.floor((status.received / status.total) * 100)) : null;
    return (
      <Bar>
        {/* As high as the button that was clicked: nothing below jumps. */}
        <p role="status" className="flex min-h-11 flex-1 items-center">
          {t(status.state === 'ready' ? 'update.installing' : 'update.downloading', { version: version ?? '' })}
        </p>
        {percent != null && (
          <div
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={percent}
            aria-label={t('update.title')}
            className="h-3 w-48 overflow-hidden rounded bg-surface-hover"
          >
            <div className="h-full bg-accent transition-[width]" style={{ width: `${percent}%` }} />
          </div>
        )}
      </Bar>
    );
  }
  if (version != null && version !== hiddenFor) {
    return (
      <Bar>
        <div role="status" className="min-w-0 flex-1">
          <p className="font-pixel text-lg">{t('update.title')}</p>
          <p className="text-text-muted">
            {t(status.state === 'ready' ? 'update.ready' : 'update.available', { version })} {playing && t('update.afterGame')}
          </p>
        </div>
        <button
          type="button"
          disabled={playing}
          onClick={() => void update()}
          className="font-pixel min-h-11 rounded-dbl bg-primary px-6 py-2 text-base text-primary-text hover:bg-primary-hover disabled:cursor-not-allowed disabled:opacity-50"
        >
          {t('update.now')}
        </button>
        <button type="button" onClick={later} className="underline">
          {t('update.later')}
        </button>
        {error != null && (
          <p role="alert" className="w-full text-danger">
            {errText(error)}
          </p>
        )}
      </Bar>
    );
  }
  if (updated) {
    return (
      <Bar>
        <p role="status" className="flex-1">
          {t('update.installed', { version: NEWS.version })}
        </p>
        <button type="button" onClick={() => setUpdated(false)} className="underline">
          {t('update.ok')}
        </button>
      </Bar>
    );
  }
  return null;
}

function Bar({ children }: { children: React.ReactNode }) {
  return <div className="flex flex-wrap items-center gap-4 border-b-2 border-accent bg-panel px-6 py-3 text-sm text-text">{children}</div>;
}
