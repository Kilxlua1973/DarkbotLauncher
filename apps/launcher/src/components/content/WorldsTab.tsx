// Welten eines Profils: direkt hinein, sichern, löschen (mit „Rückgängig“), Datenpakete.
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { useT } from '../../i18n';
import { backupWorld, deleteWorld, listWorlds, openFolder, restoreWorld, worldsKey, type World } from '../../lib/content';
import type { InstanceView } from '../../lib/game';
import { worldPicture } from '../../lib/pictures';
import { byVersion, formatBytes } from '../../lib/profiles';
import { useGame } from '../../stores/game';
import { notify, whileBusy } from '../../stores/notices';
import { useSettings } from '../../stores/settings';
import { useGameErrorText } from '../gameText';
import { Icon } from '../Icon';
import { useLastPlayed } from '../profiles/ProfileRow';
import { useProfileActions } from '../profiles/useProfiles';
import { usePlay } from '../usePlay';
import { useNow } from '../useNow';
import { Alert, Dialog, Menu, Waiting } from '../ui';
import { ContentPicture } from './ContentPicture';

/** Direkt in eine Welt starten kann Minecraft erst seit 1.20. */
export const startsWorlds = (minecraft: string) => !/^\d/.test(minecraft) || byVersion(minecraft, '1.20') <= 0;

export function WorldsTab({ profile, onDataPacks }: { profile: InstanceView; onDataPacks: (world: string) => void }) {
  const t = useT();
  const qc = useQueryClient();
  const errText = useGameErrorText();
  const language = useSettings((s) => s.language);
  const now = useNow(60);
  const lastPlayed = useLastPlayed();
  const { run } = useProfileActions();
  const status = useGame((s) => s.slots[profile.id]?.status) ?? (profile.running ? 'running' : 'idle');
  const { disabled, onPlay } = usePlay(profile, status);
  const list = useQuery({ queryKey: worldsKey(profile.id), queryFn: () => listWorlds(profile.id) });
  const [deleting, setDeleting] = useState<World | null>(null);
  const refresh = () => qc.invalidateQueries({ queryKey: worldsKey(profile.id) });
  const direct = startsWorlds(profile.minecraft);
  const running = status !== 'idle';

  const backup = (w: World) => run(async () => notify(t('world.backedUp', { path: await whileBusy(t('world.backingUp', { name: w.name }), () => backupWorld(profile.id, w.folder)) })));
  const remove = (w: World) =>
    run(async () => {
      const key = await deleteWorld(profile.id, w.folder);
      await refresh();
      notify(t('world.trashed', { name: w.name }), {
        undo: async () => {
          await restoreWorld(profile.id, key);
          await refresh();
        },
      });
    });

  if (list.isPending) return <div className="pt-4"><Waiting /></div>;
  if (list.error) return <div className="pt-4"><Alert>{errText(list.error)}</Alert></div>;
  return (
    <div className="grid grid-cols-1 content-start gap-2 pt-4">
      {list.data.length === 0 && <p className="text-sm text-text-muted">{t('world.none')}</p>}
      {list.data.map((w) => (
        <article key={w.folder} aria-label={w.name} className="dbl-row flex items-center gap-3 px-3 py-2">
          <ContentPicture sources={[w.icon ? worldPicture(profile.id, w.folder) : null]} name={w.name} size={48} />
          <div className="min-w-0 flex-1">
            <h3 className="truncate font-semibold">{w.name}</h3>
            <p className="dbl-info">
              {w.mode && <span>{t(`world.mode.${w.mode}`)}</span>}
              {w.version && (
                <span>
                  <Icon name="cube" size={11} />
                  {w.version}
                </span>
              )}
              <span>
                <Icon name="clock" size={11} />
                {lastPlayed({ lastPlayedAt: w.lastPlayed || null }, now)}
              </span>
              <span>{formatBytes(w.bytes, language)}</span>
            </p>
          </div>
          {direct && (
            <button
              type="button"
              disabled={disabled}
              aria-label={t('world.playNamed', { name: w.name })}
              onClick={() => onPlay({ kind: 'world', name: w.folder })}
              className="dbl-btn"
            >
              <Icon name="play" size={12} />
              {t('home.play')}
            </button>
          )}
          <Menu
            label={t('content.menuOf', { name: w.name })}
            items={[
              { icon: 'database', label: t('world.backup'), run: () => void backup(w), disabled: running },
              { icon: 'package', label: t('tab.datapacks'), run: () => onDataPacks(w.folder) },
              { icon: 'folder', label: t('instanceSettings.openFolder'), run: () => void run(() => openFolder(profile.id, `saves/${w.folder}`)) },
              { icon: 'trash', label: t('instances.delete'), run: () => setDeleting(w), disabled: running, bad: true },
            ]}
          />
        </article>
      ))}
      {deleting && (
        <Dialog title={t('world.delete')} onClose={() => setDeleting(null)} width={440}>
          <p>{t('world.deleteConfirm', { name: deleting.name })}</p>
          <div className="dbl-foot">
            <button type="button" data-focus onClick={() => setDeleting(null)} className="dbl-btn dbl-btn--second">
              {t('versions.cancel')}
            </button>
            <button
              type="button"
              onClick={() => {
                setDeleting(null);
                void remove(deleting);
              }}
              className="dbl-btn"
            >
              {t('instances.deleteYes')}
            </button>
          </div>
        </Dialog>
      )}
    </div>
  );
}
