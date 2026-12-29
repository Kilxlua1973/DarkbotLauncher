// Settings → Storage: how much each folder uses, clear the download cache, empty the trash.
import { useMutation, useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { useT, type MessageKey } from '../i18n';
import { clearCache, emptyTrash, formatBytes, storageUsage } from '../lib/storage';
import { isTauri } from '../lib/tauri';
import { useGameErrorText } from './gameText';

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
  if (!isTauri()) return null;
  const items = usage.data?.items ?? [];
  const total = usage.data?.total ?? 0;

  return (
    <section className="flex flex-col gap-3 rounded-dbl border border-border bg-surface p-6" aria-label={t('storage.title')}>
      <h2 className="font-pixel text-lg text-text">{t('storage.title')}</h2>
      {usage.isLoading && <p className="text-sm text-text-muted">{t('storage.counting')}</p>}
      {items.length > 0 && (
        <table className="w-full max-w-md text-sm">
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
        <button type="button" disabled={cache.isPending} onClick={() => cache.mutate()} className="rounded-dbl border border-border px-3 py-1 text-text disabled:opacity-50">
          {t('storage.clearCache')}
        </button>
        {!confirmTrash ? (
          <button type="button" onClick={() => setConfirmTrash(true)} className="rounded-dbl border border-border px-3 py-1 text-text">
            {t('storage.emptyTrash')}
          </button>
        ) : (
          <>
            <span className="text-text">{t('storage.emptyTrashConfirm')}</span>
            <button type="button" onClick={() => trash.mutate()} className="rounded-dbl bg-danger px-3 py-1 text-primary-text">
              {t('storage.emptyTrashYes')}
            </button>
            <button type="button" onClick={() => setConfirmTrash(false)} className="text-text-muted underline">
              {t('versions.cancel')}
            </button>
          </>
        )}
      </div>
      <p className="text-xs text-text-muted">{t('storage.hint')}</p>
      {(cache.error ?? trash.error) != null && (
        <p role="alert" className="text-sm text-danger">
          {errText(cache.error ?? trash.error)}
        </p>
      )}
    </section>
  );
}
