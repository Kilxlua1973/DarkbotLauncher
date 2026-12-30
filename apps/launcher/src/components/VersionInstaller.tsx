// Minecraft-Version auswählen und installieren (bzw. reparieren), mit Fortschritt.
// Der laufende Download liegt im globalen Store (stores/downloads.ts), damit ein
// Seitenwechsel ihn nicht „vergisst“.
import { useQuery } from '@tanstack/react-query';
import { useId, useState } from 'react';
import { useT } from '../i18n';
import { errorMessage, isCommandError } from '../lib/accounts';
import { isTauri } from '../lib/tauri';
import { formatMB, listVersions, percent } from '../lib/versions';
import { useDownloads } from '../stores/downloads';
import { useInstallErrorText } from './gameText';

export function VersionInstaller() {
  const t = useT();
  const selectId = useId();
  const [snapshots, setSnapshots] = useState(false);
  const [old, setOld] = useState(false);
  const [choice, setChoice] = useState<string>('');
  const dl = useDownloads();
  // Java, loader and launch errors in the chosen language; otherwise Rust's message.
  const errText = useInstallErrorText();

  const versions = useQuery({
    queryKey: ['versions', snapshots, old],
    queryFn: () => listVersions(snapshots, old),
    staleTime: 10 * 60 * 1000,
    enabled: isTauri(),
  });

  const list = versions.data?.versions ?? [];
  // Nur eine Auswahl gilt, die auch in der (gefilterten) Liste steht. Sonst würde eine
  // unsichtbare Version installiert.
  const selected = list.some((v) => v.id === choice) ? choice : (versions.data?.latestRelease ?? list[0]?.id ?? '');
  const busy = isCommandError(dl.error) && dl.error.code === 'busy';

  if (!isTauri()) {
    return <p className="text-text-muted">{t('versions.desktopOnly')}</p>;
  }

  return (
    <section className="flex max-w-2xl flex-col gap-4 rounded-dbl border border-border bg-surface p-6" aria-label={t('versions.title')}>
      <h2 className="font-pixel text-lg text-text">{t('versions.title')}</h2>

      <div className="flex flex-wrap items-center gap-4 text-sm text-text">
        <label className="flex items-center gap-2">
          <input type="checkbox" checked={snapshots} onChange={(e) => setSnapshots(e.target.checked)} />
          {t('versions.snapshots')}
        </label>
        <label className="flex items-center gap-2">
          <input type="checkbox" checked={old} onChange={(e) => setOld(e.target.checked)} />
          {t('versions.old')}
        </label>
      </div>

      <div className="flex flex-wrap items-center gap-3">
        <label htmlFor={selectId} className="sr-only">
          {t('versions.choose')}
        </label>
        <select
          id={selectId}
          value={selected}
          onChange={(e) => setChoice(e.target.value)}
          disabled={versions.isLoading || dl.running}
          className="min-w-56 rounded-dbl border border-border bg-bg px-3 py-2 text-text"
        >
          {list.map((v) => (
            <option key={v.id} value={v.id}>
              {v.id}
              {v.kind !== 'release' ? ` (${t(`versions.kind.${v.kind}` as 'versions.kind.snapshot')})` : ''}
            </option>
          ))}
        </select>
        <button
          type="button"
          disabled={!selected || dl.running}
          onClick={() => void dl.start(selected)}
          className="rounded-dbl bg-primary px-4 py-2 text-primary-text hover:bg-primary-hover disabled:cursor-not-allowed disabled:opacity-50"
        >
          {t('versions.install')}
        </button>
        {(dl.running || busy) && (
          <button type="button" onClick={dl.cancel} className="text-sm text-text-muted underline">
            {t('versions.cancel')}
          </button>
        )}
      </div>

      {dl.running && !dl.progress && (
        <p role="status" className="text-xs text-text-muted">
          {t('versions.preparing', { version: dl.version ?? '' })}
        </p>
      )}
      {dl.running && dl.progress && (
        <div className="flex flex-col gap-1" role="status">
          <div
            className="h-3 overflow-hidden rounded bg-bg"
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={percent(dl.progress)}
            aria-label={t('versions.progress')}
          >
            <div className="h-full bg-accent transition-[width]" style={{ width: `${percent(dl.progress)}%` }} />
          </div>
          <p className="text-xs text-text-muted">
            {dl.progress.phase === 'java' && `${t('versions.javaPhase')} `}
            {t('versions.progressText', {
              percent: percent(dl.progress),
              files: dl.progress.doneFiles,
              total: dl.progress.totalFiles,
              mb: formatMB(dl.progress.doneBytes),
              totalMb: formatMB(dl.progress.totalBytes),
            })}
            {dl.progress.failedFiles > 0 && ` · ${t('versions.failedFiles', { count: dl.progress.failedFiles })}`}
          </p>
        </div>
      )}

      {dl.result && !dl.running && (
        <p role="status" className="text-sm text-success">
          {t('versions.done', {
            // For an instance its name; the version id of a mod loader says little.
            version: dl.version ?? dl.result.version,
            downloaded: dl.result.downloaded,
            skipped: dl.result.skipped,
          })}
          {dl.result.java && (
            <>
              {' '}
              {t('versions.javaReady', {
                major: dl.result.java.major,
                source: t(`java.source.${dl.result.java.source}`),
              })}
            </>
          )}
        </p>
      )}
      {dl.cancelled && !dl.running && <p className="text-sm text-text-muted">{t('versions.cancelled')}</p>}
      {versions.error && (
        <p role="alert" className="text-sm text-danger">
          {errorMessage(versions.error)}
        </p>
      )}
      {dl.error != null && !dl.running && (
        <p role="alert" className="text-sm text-danger">
          {dl.version && `${dl.version}: `}
          {errText(dl.error)}
        </p>
      )}
    </section>
  );
}
