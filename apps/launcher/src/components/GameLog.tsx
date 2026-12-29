// Live log of the selected instance: filter, search, follows the end. After a crash: cause
// and fix. Upload to mclo.gs only after the user confirmed (the log becomes public).
import { useMutation } from '@tanstack/react-query';
import { useEffect, useId, useMemo, useRef, useState } from 'react';
import { useT, type MessageKey } from '../i18n';
import { openLogPage, uploadLog, type LogLine } from '../lib/game';
import { findingsOf, useGame } from '../stores/game';
import { useGameErrorText } from './gameText';

type Level = 'all' | 'warn' | 'error';

export function levelOf(l: LogLine): 'info' | 'warn' | 'error' {
  const s = l.text;
  if (/\/(ERROR|FATAL)\]|\bERROR\b|Exception|^\s+at |^Caused by:/.test(s)) return 'error';
  if (/\/WARN\]|\bWARN(ING)?\b/.test(s)) return 'warn';
  return 'info';
}

/** Lines drawn at most (the file has all). */
const SHOWN = 2000;

export function GameLog() {
  const t = useT();
  const searchId = useId();
  const filterId = useId();
  const game = useGame();
  const id = game.selected;
  const slot = id ? game.slots[id] : undefined;
  const [level, setLevel] = useState<Level>('all');
  const [query, setQuery] = useState('');
  const [confirmUpload, setConfirmUpload] = useState(false);
  const errText = useGameErrorText();
  const box = useRef<HTMLDivElement>(null);
  const follow = useRef(true);
  const upload = useMutation({ mutationFn: ({ instance, log }: { instance: string; log: string }) => uploadLog(instance, log) });

  const lines = useMemo(() => {
    const q = query.trim().toLowerCase();
    const all = slot?.lines ?? [];
    const filtered = all.filter((l) => {
      const lv = levelOf(l);
      if (level === 'error' && lv !== 'error') return false;
      if (level === 'warn' && lv === 'info') return false;
      return !q || l.text.toLowerCase().includes(q);
    });
    return filtered.slice(-SHOWN);
  }, [slot?.lines, level, query]);

  // Another instance or a new run: the earlier upload no longer applies.
  const exitKey = slot?.exit;
  useEffect(() => {
    upload.reset();
    setConfirmUpload(false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [id, exitKey]);

  useEffect(() => {
    const el = box.current;
    if (el && follow.current) el.scrollTop = el.scrollHeight;
  }, [lines]);

  if (!id) return null;
  const findings = findingsOf(slot);
  const exit = slot?.exit;

  return (
    <section className="flex max-w-5xl flex-col gap-3 rounded-dbl border border-border bg-surface p-6" aria-label={t('log.title')}>
      <div className="flex flex-wrap items-center gap-3">
        <h2 className="font-pixel flex-1 text-lg text-text">{t('log.title')}</h2>
        <label htmlFor={filterId} className="sr-only">
          {t('log.filter')}
        </label>
        <select id={filterId} value={level} onChange={(e) => setLevel(e.target.value as Level)} className="rounded-dbl border border-border bg-bg px-2 py-1 text-sm text-text">
          <option value="all">{t('log.all')}</option>
          <option value="warn">{t('log.warnings')}</option>
          <option value="error">{t('log.errors')}</option>
        </select>
        <label htmlFor={searchId} className="sr-only">
          {t('log.search')}
        </label>
        <input
          id={searchId}
          type="search"
          value={query}
          placeholder={t('log.search')}
          onChange={(e) => setQuery(e.target.value)}
          className="w-48 rounded-dbl border border-border bg-bg px-2 py-1 text-sm text-text"
        />
      </div>

      {slot?.offline && slot.status === 'running' && <p className="text-sm text-text-muted">{t('log.offline')}</p>}

      <div
        ref={box}
        role="log"
        aria-label={t('log.title')}
        onScroll={(e) => {
          const el = e.currentTarget;
          follow.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
        }}
        className="h-80 overflow-auto rounded-dbl bg-bg p-3 font-mono text-xs leading-relaxed"
      >
        {lines.length === 0 ? (
          <p className="text-text-muted">{t('log.empty')}</p>
        ) : (
          lines.map((l, i) => {
            const lv = levelOf(l);
            const color = lv === 'error' ? 'text-danger' : lv === 'warn' ? 'text-accent' : l.stream === 'launcher' ? 'text-primary' : 'text-text';
            return (
              <div key={i} className={`whitespace-pre-wrap break-all ${color}`}>
                {l.text}
              </div>
            );
          })
        )}
      </div>

      {exit && !exit.stoppedByUser && (exit.code !== 0 || exit.error) && (
        <div role="alert" className="flex flex-col gap-2 rounded-dbl border border-danger p-4">
          <h3 className="font-semibold text-danger">{exit.error ? t('home.startFailed') : t('crash.title')}</h3>
          {exit.error && <p className="text-sm text-text">{errText(exit.error)}</p>}
          {findings.map((f) => (
            <div key={f.code} className="text-sm">
              <p className="text-text">{t(`crash.${f.code}.cause` as MessageKey, { detail: f.detail ?? '' })}</p>
              <p className="text-text-muted">{t(`crash.${f.code}.fix` as MessageKey, { detail: f.detail ?? '' })}</p>
            </div>
          ))}
        </div>
      )}

      {exit?.log && slot?.status === 'idle' && (
        <div className="flex flex-wrap items-center gap-3 text-sm">
          {!confirmUpload && !upload.data && (
            <button type="button" onClick={() => setConfirmUpload(true)} className="text-text-muted underline">
              {t('log.upload')}
            </button>
          )}
          {confirmUpload && !upload.data && (
            <>
              <span className="text-text">{t('log.uploadConfirm')}</span>
              <button
                type="button"
                disabled={upload.isPending}
                onClick={() => exit.log && upload.mutate({ instance: id, log: exit.log })}
                className="rounded-dbl bg-primary px-3 py-1 text-primary-text disabled:opacity-50"
              >
                {t('log.uploadYes')}
              </button>
              <button type="button" onClick={() => setConfirmUpload(false)} className="text-text-muted underline">
                {t('versions.cancel')}
              </button>
            </>
          )}
          {upload.data && (
            <>
              <span className="text-text">{t('log.uploaded')}</span>
              <code className="rounded bg-bg px-2 py-1 text-text">{upload.data}</code>
              <button type="button" onClick={() => void openLogPage(upload.data)} className="underline text-text">
                {t('log.open')}
              </button>
            </>
          )}
          {upload.error != null && (
            <p role="alert" className="w-full text-danger">
              {errText(upload.error)}
            </p>
          )}
        </div>
      )}
    </section>
  );
}
