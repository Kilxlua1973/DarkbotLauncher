// Protokoll eines Profils: das laufende Spiel live, mit Filter und Suche, und es folgt dem Ende. Nach
// einem Absturz stehen darunter Ursache und Abhilfe. Zu mclo.gs geht es erst nach einem Ja, denn dort
// ist es öffentlich.
import { useMutation, useQuery } from '@tanstack/react-query';
import { useEffect, useMemo, useRef, useState } from 'react';
import { useT, type MessageKey } from '../i18n';
import { listLogs, logsKey, readLog, type LogFile } from '../lib/content';
import { openLogPage, uploadLog, type Finding, type LogLine } from '../lib/game';
import { formatBytes } from '../lib/profiles';
import { findingsOf, useGame } from '../stores/game';
import { useSettings } from '../stores/settings';
import { CopyButton } from './CopyButton';
import { useGameErrorText } from './gameText';
import { Icon } from './Icon';
import { Alert, Pick, SearchField, Waiting } from './ui';
import { UpdateLoader } from './profiles/UpdateLoader';
import { useWhen } from './useWhen';

type Level = 'all' | 'warn' | 'error';

export function levelOf(l: LogLine): 'info' | 'warn' | 'error' {
  const s = l.text;
  if (/\/(ERROR|FATAL)\]|\bERROR\b|Exception|^\s+at |^Caused by:/.test(s)) return 'error';
  if (/\/WARN\]|\bWARN(ING)?\b/.test(s)) return 'warn';
  return 'info';
}

/** So viele Zeilen werden höchstens gezeichnet (die Datei hat alle). */
const SHOWN = 2000;
const COLOR = { error: 'text-danger', warn: 'text-warning' } as const;

function LogText({ lines: all, empty }: { lines: LogLine[]; empty: string }) {
  const t = useT();
  const [level, setLevel] = useState<Level>('all');
  const [query, setQuery] = useState('');
  const box = useRef<HTMLDivElement>(null);
  const follow = useRef(true);
  const lines = useMemo(() => {
    const q = query.trim().toLowerCase();
    const filtered = all.filter((l) => {
      const lv = levelOf(l);
      if (level === 'error' && lv !== 'error') return false;
      if (level === 'warn' && lv === 'info') return false;
      return !q || l.text.toLowerCase().includes(q);
    });
    return filtered.slice(-SHOWN);
  }, [all, level, query]);
  useEffect(() => {
    const el = box.current;
    if (el && follow.current) el.scrollTop = el.scrollHeight;
  }, [lines]);
  return (
    <>
      <div className="flex flex-wrap items-center gap-2">
        <SearchField label={t('log.search')} value={query} onChange={setQuery} className="dbl-field--small min-w-40 flex-1" />
        <Pick label={t('log.filter')} value={level} onChange={(e) => setLevel(e.target.value as Level)}>
          <option value="all">{t('log.all')}</option>
          <option value="warn">{t('log.warnings')}</option>
          <option value="error">{t('log.errors')}</option>
        </Pick>
        <CopyButton small text={() => lines.map((l) => l.text).join('\n')} label={t('log.copy')} />
      </div>
      <div
        ref={box}
        role="log"
        aria-label={t('log.title')}
        tabIndex={0}
        onScroll={(e) => {
          const el = e.currentTarget;
          follow.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
        }}
        className="dbl-row dbl-scroll relative min-h-64 flex-1 overflow-auto p-3 font-mono text-xs leading-relaxed"
      >
        {lines.length === 0 ? (
          <p className="text-text-muted">{empty}</p>
        ) : (
          lines.map((l, i) => {
            const lv = levelOf(l);
            return (
              <div key={i} className={`break-all whitespace-pre-wrap ${lv === 'info' ? (l.stream === 'launcher' ? 'text-accent' : 'text-text') : COLOR[lv]}`}>
                {l.text}
              </div>
            );
          })
        )}
      </div>
    </>
  );
}

/** Hochladen, erst nach einem Ja. `log`: der Dateiname. */
function Upload({ id, log }: { id: string; log: string }) {
  const t = useT();
  const errText = useGameErrorText();
  const [asking, setAsking] = useState(false);
  const upload = useMutation({ mutationFn: () => uploadLog(id, log) });
  return (
    <div className="flex flex-wrap items-center gap-3 text-sm">
      {upload.data ? (
        <>
          <span>{t('log.uploaded')}</span>
          <code className="dbl-row px-2 py-1 select-all">{upload.data}</code>
          <button type="button" onClick={() => void openLogPage(upload.data)} className="dbl-link">
            {t('log.open')}
          </button>
        </>
      ) : asking ? (
        <>
          <span className="min-w-56 flex-1">{t('log.uploadConfirm')}</span>
          <button type="button" onClick={() => setAsking(false)} className="dbl-btn dbl-btn--second dbl-btn--small">
            {t('versions.cancel')}
          </button>
          <button type="button" disabled={upload.isPending} onClick={() => upload.mutate()} className="dbl-btn dbl-btn--small">
            {t('log.uploadYes')}
          </button>
        </>
      ) : (
        <button type="button" onClick={() => setAsking(true)} className="dbl-link text-text-muted">
          {t('log.upload')}
        </button>
      )}
      {upload.error != null && (
        <div className="w-full">
          <Alert>{errText(upload.error)}</Alert>
        </div>
      )}
    </div>
  );
}

/** Was in die Sätze zu einem Befund eingesetzt wird. */
function wordsOf({ detail, mismatch: m }: Finding, t: ReturnType<typeof useT>): Record<string, string> {
  if (!m) return { detail: detail ?? '' };
  return { by: m.by, what: m.what, has: m.has, wants: m.orLater ? t('crash.orLater', { version: m.wants }) : m.wants };
}

/** Das laufende oder zuletzt beendete Spiel dieses Launcher-Laufs. */
export function GameLog({ id }: { id: string }) {
  const t = useT();
  const errText = useGameErrorText();
  const slot = useGame((s) => s.slots[id]);
  const exit = slot?.exit;
  return (
    <section className="flex min-h-0 flex-1 flex-col gap-3" aria-label={t('log.title')}>
      {exit && !exit.stoppedByUser && (exit.code !== 0 || exit.error) && (
        <div role="alert" className="flex flex-col gap-2 border border-danger p-4">
          <h3 className="dbl-px text-danger">{exit.error ? t('home.startFailed') : t('crash.title')}</h3>
          {exit.error && <p className="text-sm">{errText(exit.error)}</p>}
          {findingsOf(slot).map((f, i) => (
            <div key={i} className="text-sm">
              <p>{t(`crash.${f.code}.cause` as MessageKey, wordsOf(f, t))}</p>
              <p className="text-text-muted">{t(`crash.${f.code}.fix` as MessageKey, wordsOf(f, t))}</p>
              {f.code === 'LOADER_TOO_OLD' && f.mismatch && <UpdateLoader id={id} needs={f.mismatch.wants} />}
            </div>
          ))}
        </div>
      )}
      {slot?.offline && slot.status === 'running' && <p className="text-sm text-text-muted">{t('log.offline')}</p>}
      <LogText lines={slot?.lines ?? []} empty={t('log.empty')} />
      {/* Ein neuer Lauf: Was vorher hochgeladen wurde, gilt nicht mehr. */}
      {exit?.log && slot?.status === 'idle' && <Upload key={exit.log} id={id} log={exit.log} />}
    </section>
  );
}

function OldLog({ id, log }: { id: string; log: LogFile }) {
  const t = useT();
  const errText = useGameErrorText();
  const text = useQuery({ queryKey: ['log', id, log.kind, log.file, log.changed], queryFn: () => readLog(id, log), staleTime: Infinity, gcTime: 0 });
  const lines = useMemo<LogLine[]>(() => (text.data ?? '').split(/\r?\n/).map((line) => ({ stream: 'out', text: line })), [text.data]);
  return (
    <section className="flex min-h-0 flex-1 flex-col gap-3" aria-label={log.file}>
      {text.isPending ? <Waiting /> : text.error ? <Alert>{errText(text.error)}</Alert> : <LogText lines={lines} empty={t('log.emptyFile')} />}
      {log.kind === 'run' && <Upload key={log.file} id={id} log={log.file} />}
    </section>
  );
}

/** Reiter „Protokoll“: links die Läufe, rechts der Text. */
export function LogsTab({ id }: { id: string }) {
  const t = useT();
  const when = useWhen();
  const errText = useGameErrorText();
  const language = useSettings((s) => s.language);
  const slot = useGame((s) => s.slots[id]);
  const [chosen, setChosen] = useState<string | null>(null);
  // Nach jedem Ende gibt es eine Datei mehr.
  const list = useQuery({ queryKey: [...logsKey(id), slot?.exit?.log ?? null], queryFn: () => listLogs(id) });
  const live = slot !== undefined && (slot.status !== 'idle' || slot.lines.length > 0 || slot.exit !== null);
  // Der Lauf, der oben schon live dasteht, steht nicht noch einmal als Datei da.
  const files = (list.data ?? []).filter((l) => !(live && l.kind === 'run' && l.file === slot?.exit?.log));
  const key = (l: LogFile) => `${l.kind}/${l.file}`;
  const old = files.find((l) => key(l) === chosen) ?? (live ? null : (files[0] ?? null));
  const item = (id: string, label: string, detail: string, active: boolean, bad = false) => (
    <li key={id}>
      <button type="button" aria-pressed={active} onClick={() => setChosen(id)} className="dbl-group py-1.5">
        <Icon name={bad ? 'warn' : 'page'} size={13} />
        <span className="min-w-0">
          <span className="block truncate">{label}</span>
          <span className="block truncate text-xs text-text-muted">{detail}</span>
        </span>
      </button>
    </li>
  );
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4 pt-4 @[52rem]/main:flex-row">
      <div className="dbl-scroll relative max-h-44 flex-none overflow-y-auto @[52rem]/main:max-h-none @[52rem]/main:w-60">
        {list.error != null && <Alert>{errText(list.error)}</Alert>}
        <ul>
          {live && item('live', t(slot.status === 'idle' ? 'log.last' : 'log.now'), t(slot.status === 'running' ? 'profile.running' : 'log.thisRun'), old === null)}
          {files.map((l) => item(key(l), when(l.changed), `${t(l.kind === 'crash' ? 'log.crashReport' : 'log.run')} · ${formatBytes(l.bytes, language)}`, l === old, l.kind === 'crash'))}
        </ul>
        {list.data && files.length === 0 && !live && <p className="px-2 text-sm text-text-muted">{t('log.none')}</p>}
      </div>
      {old ? <OldLog key={key(old)} id={id} log={old} /> : list.isPending && !live ? <Waiting /> : <GameLog id={id} />}
    </div>
  );
}
