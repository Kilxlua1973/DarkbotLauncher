// Abschnitte, deren Werte in settings.json stehen: Verhalten (Updates, Spielstart) und Downloads.
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useId, useState } from 'react';
import { useT } from '../../i18n';
import { errorMessage } from '../../lib/accounts';
import { getSettings, SETTINGS_KEY, updateSettings, type LaunchBehavior, type LauncherSettings, type UpdateMode } from '../../lib/settings';
import { isTauri } from '../../lib/tauri';
import { checkForUpdate } from '../../lib/updater';
import { useGame } from '../../stores/game';
import { gameRuns, useUpdate } from '../../stores/update';
import { DesktopOnly, PanelButton, Row, Section, Select, SwitchRow } from './parts';

function useSaved() {
  const qc = useQueryClient();
  const { data: saved } = useQuery({ queryKey: SETTINGS_KEY, queryFn: getSettings, enabled: isTauri() });
  const save = useMutation({
    mutationFn: (patch: Parameters<typeof updateSettings>[0]) => updateSettings(patch),
    onSuccess: (s: LauncherSettings) => qc.setQueryData(SETTINGS_KEY, s),
  });
  const problem = save.error != null && (
    <p role="alert" className="py-3 text-sm text-danger">
      {errorMessage(save.error)}
    </p>
  );
  return { saved, save: save.mutate, problem };
}

export function BehaviorSection() {
  const t = useT();
  const id = useId();
  const { saved, save, problem } = useSaved();
  const setMode = (mode: UpdateMode) => save({ updates: { mode } });
  return (
    <Section id="behavior">
      <DesktopOnly>
        {saved && (
          <>
            <Updates mode={saved.updates.mode} setMode={setMode} />
            <Row label={t('settings.gameStart')} hint={t('settings.behaviorHint')} hintId={`${id}-hint`} htmlFor={id}>
              <Select id={id} aria-describedby={`${id}-hint`} value={saved.launchBehavior} onChange={(e) => save({ launchBehavior: e.target.value as LaunchBehavior })}>
                <option value="keepOpen">{t('settings.behavior.keepOpen')}</option>
                <option value="minimize">{t('settings.behavior.minimize')}</option>
                <option value="tray">{t('settings.behavior.tray')}</option>
              </Select>
            </Row>
          </>
        )}
        {problem}
      </DesktopOnly>
    </Section>
  );
}

function Updates({ mode, setMode }: { mode: UpdateMode; setMode: (mode: UpdateMode) => void }) {
  const t = useT();
  const { status, version, wanted, update } = useUpdate();
  const playing = useGame(gameRuns);
  // Loads by itself only with automatic updates.
  const check = useMutation({ mutationFn: () => checkForUpdate(mode === 'autoInstall') });
  if (status.state === 'disabled') return <Row label={t('settings.autoUpdate')} hint={t('update.disabled')} />;
  return (
    <>
      <SwitchRow
        label={t('settings.autoUpdate')}
        hint={t('settings.autoUpdateHint')}
        checked={mode === 'autoInstall'}
        onChange={(on) => setMode(on ? 'autoInstall' : 'notifyOnly')}
      />
      {mode !== 'autoInstall' && (
        <SwitchRow
          label={t('settings.updateNotice')}
          hint={t('settings.updateNoticeHint')}
          checked={mode === 'notifyOnly'}
          onChange={(on) => setMode(on ? 'notifyOnly' : 'off')}
        />
      )}
      {/* Beta channel: shown once there is an own beta address (DBL_UPDATE_URL_BETA). */}
      <Row
        label={t('settings.updateCheck')}
        hint={
          <span role="status">
            {status.state === 'checking' && t('update.checking')}
            {status.state === 'upToDate' && t('update.upToDate')}
            {'version' in status && t('update.found', { version: status.version })} {version != null && playing && t('update.afterGame')}
            {status.state === 'error' && t('update.error')}
          </span>
        }
      >
        {version != null ? (
          <PanelButton disabled={wanted || playing} onClick={() => void update()}>
            {t('update.now')}
          </PanelButton>
        ) : (
          <PanelButton disabled={check.isPending} onClick={() => check.mutate()}>
            {t('update.checkNow')}
          </PanelButton>
        )}
      </Row>
    </>
  );
}

export function DownloadsSection() {
  const { saved, save, problem } = useSaved();
  return (
    <Section id="downloads">
      <DesktopOnly>
        {saved && <Downloads saved={saved.downloads} save={(downloads) => save({ downloads })} />}
        {problem}
      </DesktopOnly>
    </Section>
  );
}

type Downloads = Pick<LauncherSettings['downloads'], 'parallel' | 'speedLimitKbps'>;

function Downloads({ saved, save }: { saved: Downloads; save: (downloads: Partial<Downloads>) => void }) {
  const t = useT();
  const id = useId();
  // Slider and number field: shown from local state, saved when let go (not per key stroke).
  const [parallel, setParallel] = useState(saved.parallel);
  const [limit, setLimit] = useState('');
  // Each on its own: saving the one must not take back what was just changed in the other.
  useEffect(() => setParallel(saved.parallel), [saved.parallel]);
  useEffect(() => setLimit(String(saved.speedLimitKbps ?? 0)), [saved.speedLimitKbps]);
  const commitParallel = () => {
    if (parallel !== saved.parallel) save({ parallel });
  };
  const commitLimit = () => {
    const speedLimitKbps = Math.max(0, Math.floor(Number(limit) || 0)) || null;
    if (speedLimitKbps !== saved.speedLimitKbps) save({ speedLimitKbps });
  };

  return (
    <>
      <Row label={t('settings.parallel')} hint={t('settings.parallelHint')} hintId={`${id}-parallel-hint`} htmlFor={`${id}-parallel`}>
        <span className="flex items-center gap-3">
          <input
            id={`${id}-parallel`}
            type="range"
            min={1}
            max={32}
            value={parallel}
            aria-describedby={`${id}-parallel-hint`}
            onChange={(e) => setParallel(Number(e.target.value))}
            onPointerUp={commitParallel}
            onKeyUp={commitParallel}
            onBlur={commitParallel}
            className="dbl-range"
          />
          <span className="w-12 text-right text-sm tabular-nums text-text">{parallel}</span>
        </span>
      </Row>
      <Row label={t('settings.speedLimit')} hint={t('settings.speedLimitHint')} hintId={`${id}-limit-hint`} htmlFor={`${id}-limit`}>
        <span className="flex items-center gap-3">
          <input
            id={`${id}-limit`}
            type="number"
            min={0}
            step={512}
            value={limit}
            aria-describedby={`${id}-limit-hint`}
            onChange={(e) => setLimit(e.target.value)}
            onBlur={commitLimit}
            onKeyDown={(e) => {
              if (e.key === 'Enter') commitLimit();
            }}
            className="min-h-11 w-32 border border-border bg-bg px-3 text-text"
          />
          <span className="w-12 text-sm text-text-muted">KB/s</span>
        </span>
      </Row>
    </>
  );
}
