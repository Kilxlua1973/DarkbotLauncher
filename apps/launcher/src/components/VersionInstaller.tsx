// Minecraft-Version auswählen und installieren (bzw. reparieren), mit Fortschritt.
// Der laufende Download liegt im globalen Store (stores/downloads.ts), damit ein
// Seitenwechsel ihn nicht „vergisst“.
import { useQuery } from '@tanstack/react-query';
import { useId, useState } from 'react';
import { useT } from '../i18n';
import { errorMessage } from '../lib/accounts';
import { isTauri } from '../lib/tauri';
import { listVersions } from '../lib/versions';
import { useDownloads } from '../stores/downloads';
import { DownloadStatus } from './DownloadStatus';
import { DesktopOnly, Section } from './settings/parts';
import { Select } from './ui';

export function VersionInstaller() {
  const t = useT();
  const selectId = useId();
  const [snapshots, setSnapshots] = useState(false);
  const [old, setOld] = useState(false);
  const [choice, setChoice] = useState<string>('');
  const dl = useDownloads();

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

  return (
    <Section id="versions">
      <DesktopOnly>
        <div className="flex max-w-2xl flex-col gap-4 py-4">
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
        <Select id={selectId} value={selected} onChange={(e) => setChoice(e.target.value)} disabled={versions.isLoading || dl.running} className="w-64">
          {list.map((v) => (
            <option key={v.id} value={v.id}>
              {v.id}
              {v.kind !== 'release' ? ` (${t(`versions.kind.${v.kind}` as 'versions.kind.snapshot')})` : ''}
            </option>
          ))}
        </Select>
        <button
          type="button"
          disabled={!selected || dl.running}
          onClick={() => void dl.start(selected)}
          className="dbl-btn"
        >
          {t('versions.install')}
        </button>
      </div>

      {dl.instance === null ? <DownloadStatus named /> : dl.running && <p className="text-xs text-text-muted">{t('instances.waitDownload')}</p>}
      {versions.error && (
        <p role="alert" className="text-sm text-danger">
          {errorMessage(versions.error)}
        </p>
      )}
        </div>
      </DesktopOnly>
    </Section>
  );
}
