// Small bar at the top: update available / downloading / ready ("Restart now"), and once
// after an update: what's new.
import { useEffect, useState } from 'react';
import { useT } from '../i18n';
import { isTauri } from '../lib/tauri';
import { checkForUpdate, installUpdate, onUpdateStatus, updateStatus, whatsNew, type UpdateStatus } from '../lib/updater';
import { useGame } from '../stores/game';
import { useGameErrorText } from './gameText';

export function UpdateBanner() {
  const t = useT();
  const errText = useGameErrorText();
  const [status, setStatus] = useState<UpdateStatus>({ state: 'idle' });
  const [news, setNews] = useState<string | null>(null);
  // "Later" applies to this version; a newer one shows again.
  const [hiddenFor, setHiddenFor] = useState<string | null>(null);
  const [error, setError] = useState<unknown>(null);
  const playing = useGame((s) => Object.values(s.slots).some((x) => x.status !== 'idle'));

  useEffect(() => {
    if (!isTauri()) return;
    let alive = true;
    let stop: (() => void) | undefined;
    void onUpdateStatus((s) => {
      if (!alive) return;
      setStatus(s);
    }).then((fn) => {
      if (alive) stop = fn;
      else fn();
    });
    updateStatus()
      .then((s) => alive && setStatus(s))
      .catch(() => undefined);
    whatsNew()
      .then((n) => alive && n != null && setNews(n))
      .catch(() => undefined);
    return () => {
      alive = false;
      stop?.();
    };
  }, []);

  const bar = 'flex flex-wrap items-center gap-3 border-b border-border bg-surface px-4 py-2 text-sm text-text';
  if (news != null) {
    return (
      <div role="status" className={bar}>
        <span className="font-semibold">{t('update.installed')}</span>
        {news && <span className="max-h-32 flex-1 overflow-y-auto whitespace-pre-line text-text-muted">{news}</span>}
        <button type="button" onClick={() => setNews(null)} className="underline">
          {t('update.ok')}
        </button>
      </div>
    );
  }
  const version = 'version' in status ? status.version : null;
  const hidden = version != null && hiddenFor === `${status.state}:${version}`;
  const hide = () => version && setHiddenFor(`${status.state}:${version}`);
  if (hidden) return null;
  if (status.state === 'available') {
    return (
      <div role="status" className={bar}>
        <span className="flex-1">{t('update.available', { version: status.version })}</span>
        <button type="button" onClick={() => checkForUpdate(true).catch((e: unknown) => setError(e))} className="rounded-dbl border border-border px-3 py-1">
          {t('update.download')}
        </button>
        <button type="button" onClick={hide} className="underline">
          {t('update.later')}
        </button>
        {error != null && <span className="w-full text-danger">{errText(error)}</span>}
      </div>
    );
  }
  if (status.state === 'downloading') {
    const pct = status.total ? Math.floor((status.received / status.total) * 100) : null;
    return (
      <div role="status" className={bar}>
        {t('update.downloading', { version: status.version })}
        {pct != null && ` ${pct} %`}
      </div>
    );
  }
  if (status.state === 'ready') {
    return (
      <div role="status" className={bar}>
        <span className="flex-1">
          {t('update.ready', { version: status.version })} {playing && t('update.afterGame')}
        </span>
        <button
          type="button"
          disabled={playing}
          onClick={() => installUpdate().catch((e: unknown) => setError(e))}
          className="rounded-dbl bg-primary px-3 py-1 text-primary-text disabled:opacity-50"
        >
          {t('update.restart')}
        </button>
        <button type="button" onClick={hide} className="underline">
          {t('update.later')}
        </button>
        {error != null && <span className="w-full text-danger">{errText(error)}</span>}
      </div>
    );
  }
  return null;
}
