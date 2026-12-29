// Settings sections that live in settings.json: behavior at game start, downloads.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useId, useState } from 'react';
import { useT } from '../i18n';
import { errorMessage } from '../lib/accounts';
import { getSettings, SETTINGS_KEY, updateSettings, type LaunchBehavior, type LauncherSettings, type UpdateMode } from '../lib/settings';
import { checkForUpdate, updateStatus } from '../lib/updater';
import { isTauri } from '../lib/tauri';

export function LauncherSettingsSections() {
  const t = useT();
  const qc = useQueryClient();
  const behaviorId = useId();
  const parallelId = useId();
  const limitId = useId();
  const modeId = useId();
  const st = useQuery({ queryKey: ['update-status'], queryFn: updateStatus, enabled: isTauri(), refetchInterval: 5000 });
  const check = useMutation({ mutationFn: () => checkForUpdate(), onSettled: () => void st.refetch() });
  const q = useQuery({ queryKey: SETTINGS_KEY, queryFn: getSettings, enabled: isTauri() });
  const save = useMutation({
    mutationFn: (patch: Parameters<typeof updateSettings>[0]) => updateSettings(patch),
    onSuccess: (s: LauncherSettings) => qc.setQueryData(SETTINGS_KEY, s),
  });
  // Slider and number field: shown from local state, saved when let go (not per key stroke).
  const [parallel, setParallel] = useState<number | null>(null);
  const [limit, setLimit] = useState<string | null>(null);
  useEffect(() => {
    if (q.data) {
      setParallel(q.data.downloads.parallel);
      setLimit(String(q.data.downloads.speedLimitKbps ?? 0));
    }
  }, [q.data]);
  if (!isTauri() || !q.data) return null;
  const s = q.data;
  const commitParallel = () => {
    if (parallel != null && parallel !== s.downloads.parallel) save.mutate({ downloads: { parallel } });
  };
  const commitLimit = () => {
    const v = Math.max(0, Math.floor(Number(limit) || 0));
    const next = v === 0 ? null : v;
    if (next !== s.downloads.speedLimitKbps) save.mutate({ downloads: { speedLimitKbps: next } });
  };

  return (
    <>
      <fieldset className="flex flex-col gap-3">
        <legend className="font-pixel mb-3 text-lg text-text">{t('settings.gameStart')}</legend>
        <label htmlFor={behaviorId} className="text-sm text-text">
          {t('settings.launchBehavior')}
        </label>
        <select
          id={behaviorId}
          value={s.launchBehavior}
          onChange={(e) => save.mutate({ launchBehavior: e.target.value as LaunchBehavior })}
          className="w-72 rounded-dbl border border-border bg-surface px-3 py-2 text-text"
        >
          <option value="keepOpen">{t('settings.behavior.keepOpen')}</option>
          <option value="minimize">{t('settings.behavior.minimize')}</option>
          <option value="tray">{t('settings.behavior.tray')}</option>
        </select>
        <p className="text-xs text-text-muted">{t('settings.behaviorHint')}</p>
      </fieldset>

      <fieldset className="flex flex-col gap-3">
        <legend className="font-pixel mb-3 text-lg text-text">{t('settings.downloads')}</legend>
        <label htmlFor={parallelId} className="flex items-center gap-3 text-sm text-text">
          {t('settings.parallel')}
          <input
            id={parallelId}
            type="range"
            min={1}
            max={32}
            value={parallel ?? s.downloads.parallel}
            onChange={(e) => setParallel(Number(e.target.value))}
            onPointerUp={commitParallel}
            onKeyUp={commitParallel}
            onBlur={commitParallel}
          />
          <span className="tabular-nums text-text-muted">{parallel ?? s.downloads.parallel}</span>
        </label>
        <label htmlFor={limitId} className="flex items-center gap-3 text-sm text-text">
          {t('settings.speedLimit')}
          <input
            id={limitId}
            type="number"
            min={0}
            step={512}
            value={limit ?? ''}
            onChange={(e) => setLimit(e.target.value)}
            onBlur={commitLimit}
            onKeyDown={(e) => {
              if (e.key === 'Enter') commitLimit();
            }}
            className="w-32 rounded-dbl border border-border bg-surface px-2 py-1 text-text"
          />
          <span className="text-text-muted">{t('settings.speedLimitUnit')}</span>
        </label>
      </fieldset>
      <fieldset className="flex flex-col gap-3">
        <legend className="font-pixel mb-3 text-lg text-text">{t('settings.updates')}</legend>
        {st.data?.state === 'disabled' ? (
          <p className="text-sm text-text-muted">{t('update.disabled')}</p>
        ) : (
          <>
            <div className="flex flex-wrap items-center gap-3 text-sm text-text">
              <label htmlFor={modeId}>{t('settings.updateMode')}</label>
              <select id={modeId} value={s.updates.mode} onChange={(e) => save.mutate({ updates: { mode: e.target.value as UpdateMode } })} className="rounded-dbl border border-border bg-surface px-3 py-2 text-text">
                <option value="autoInstall">{t('settings.updateMode.autoInstall')}</option>
                <option value="notifyOnly">{t('settings.updateMode.notifyOnly')}</option>
                <option value="off">{t('settings.updateMode.off')}</option>
              </select>
              {/* Beta channel: shown once there is an own beta address (DBL_UPDATE_URL_BETA). */}
            </div>
            <div className="flex flex-wrap items-center gap-3 text-sm">
              <button type="button" disabled={check.isPending} onClick={() => check.mutate()} className="rounded-dbl border border-border px-3 py-1 text-text disabled:opacity-50">
                {t('update.checkNow')}
              </button>
              <span role="status" className="text-text-muted">
                {st.data?.state === 'checking' && t('update.checking')}
                {st.data?.state === 'upToDate' && t('update.upToDate')}
                {(st.data?.state === 'available' || st.data?.state === 'ready' || st.data?.state === 'downloading') && t('update.found', { version: st.data.version })}
                {st.data?.state === 'error' && t('update.error')}
              </span>
            </div>
          </>
        )}
      </fieldset>
      {save.error != null && (
        <p role="alert" className="text-sm text-danger">
          {errorMessage(save.error)}
        </p>
      )}
    </>
  );
}
