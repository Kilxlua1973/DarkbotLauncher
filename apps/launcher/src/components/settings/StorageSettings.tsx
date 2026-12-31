// Settings → Storage: how much each folder uses, clear the download cache, empty the trash.
import { useMutation, useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { useT, type MessageKey } from '../../i18n';
import { clearCache, emptyTrash, formatBytes, storageUsage } from '../../lib/storage';
import { isTauri } from '../../lib/tauri';
import { useGameErrorText } from '../gameText';
import { DesktopOnly, PanelButton, Section } from './parts';

export function StorageSettings() {
  const t = useT();
  const errText = useGameErrorText();
  const usage = useQuery({ queryKey: ['storage'], queryFn: storageUsage, enabled: isTauri() });
  const [confirmTrash, setConfirmTrash] = useState(false);
  const cache = useMutation({ mutationFn: () => clearCache(), onSuccess: () => void usage.refetch() });
  const trash = useMutation({
    mutationFn: () => emptyTrash(),
    onSuccess: () => {
      setConfirmTrash(false);
      void usage.refetch();
    },
  });
  const items = usage.data?.items ?? [];
  const total = usage.data?.total ?? 0;

  return (
    <Section id="storage">
      <DesktopOnly>
        <div className="flex flex-col gap-4 py-4">
          {usage.isLoading && <p className="text-sm text-text-muted">{t('storage.counting')}</p>}
          {items.length > 0 && (
            <table className="w-full max-w-xl text-sm">
              <tbody>
                {items.map((i) => (
                  <tr key={i.key}>
                    <td className="py-0.5 text-text">{t(`storage.${i.key}` as MessageKey)}</td>
                    <td className="py-0.5 text-right tabular-nums text-text-muted">{formatBytes(i.bytes)}</td>
                  </tr>
                ))}
                <tr>
                  <td className="pt-1 font-semibold text-text">{t('storage.total')}</td>
                  <td className="pt-1 text-right font-semibold tabular-nums text-text">{formatBytes(total)}</td>
                </tr>
              </tbody>
            </table>
          )}
          <div className="flex flex-wrap items-center gap-3 text-sm">
            <PanelButton disabled={cache.isPending} onClick={() => cache.mutate()}>
              {t('storage.clearCache')}
            </PanelButton>
            {!confirmTrash ? (
              <PanelButton onClick={() => setConfirmTrash(true)}>{t('storage.emptyTrash')}</PanelButton>
            ) : (
              <>
                <span className="text-text">{t('storage.emptyTrashConfirm')}</span>
                <button type="button" onClick={() => trash.mutate()} className="font-pixel min-h-11 border-2 border-danger px-4 text-sm text-text uppercase hover:bg-panel-active">
                  {t('storage.emptyTrashYes')}
                </button>
                <button type="button" onClick={() => setConfirmTrash(false)} className="text-text-muted underline">
                  {t('versions.cancel')}
                </button>
              </>
            )}
          </div>
          {(cache.error ?? trash.error) != null && (
            <p role="alert" className="text-sm text-danger">
              {errText(cache.error ?? trash.error)}
            </p>
          )}
        </div>
      </DesktopOnly>
    </Section>
  );
}
