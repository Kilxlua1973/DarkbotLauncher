// Wie weit der Download ist und wie er ausging, dort, wo man ihn gestartet hat.
import { useT } from '../i18n';
import { isCommandError } from '../lib/accounts';
import { formatMB, percent } from '../lib/versions';
import { useDownloads } from '../stores/downloads';
import { useInstallErrorText } from './gameText';

interface Props {
  /** The place does not say itself what is loaded: with its name. */
  named?: boolean;
}

export function DownloadStatus({ named = false }: Props) {
  const t = useT();
  const { running, version, progress, result, error, cancelled, cancel } = useDownloads();
  // Java, loader and launch errors in the chosen language; otherwise Rust's message.
  const errText = useInstallErrorText();
  const name = version ?? '';
  const stop = (
    <button type="button" onClick={cancel} className="dbl-link text-sm text-text-muted">
      {t('versions.cancel')}
    </button>
  );

  if (running) {
    // The list of the files is fetched first; until then there is nothing to count.
    const counted = progress !== null && progress.totalFiles > 0;
    return (
      <div className="flex flex-col gap-1" role="status">
        {counted && (
          <div
            className="dbl-bar"
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={percent(progress)}
            aria-label={t('versions.progress')}
          >
            <div style={{ width: `${percent(progress)}%` }} />
          </div>
        )}
        <div className="flex flex-wrap items-center gap-3">
          <p className="text-xs text-text-muted">
            {counted ? (
              <>
                {named && `${name}: `}
                {progress.phase && progress.phase !== 'game' && `${t(`versions.phase.${progress.phase}`)} `}
                {/* Forge and NeoForge: first their files, then the steps of their installer. */}
                {progress.phase === 'loader' && progress.totalBytes === 0
                  ? t('versions.stepsText', { step: Math.min(progress.doneFiles + 1, progress.totalFiles), total: progress.totalFiles })
                  : t('versions.progressText', {
                      percent: percent(progress),
                      files: progress.doneFiles,
                      total: progress.totalFiles,
                      mb: formatMB(progress.doneBytes),
                      totalMb: formatMB(progress.totalBytes),
                    })}
                {progress.failedFiles > 0 && ` · ${t('versions.failedFiles', { count: progress.failedFiles })}`}
              </>
            ) : (
              t('versions.preparing', { version: name })
            )}
          </p>
          {stop}
        </div>
      </div>
    );
  }
  if (error != null) {
    return (
      <p role="alert" className="text-sm text-danger">
        {named && name && `${name}: `}
        {errText(error)} {isCommandError(error) && error.code === 'busy' && stop}
      </p>
    );
  }
  if (cancelled) return <p className="text-sm text-text-muted">{t('versions.cancelled')}</p>;
  if (!result) return null;
  return (
    <p role="status" className="text-sm text-success">
      {/* For an instance its name; the version id of a mod loader says little. */}
      {t('versions.done', { version: name || result.version, downloaded: result.downloaded, skipped: result.skipped })}
      {result.java && ` ${t('versions.javaReady', { major: result.java.major, source: t(`java.source.${result.java.source}`) })}`}
    </p>
  );
}
