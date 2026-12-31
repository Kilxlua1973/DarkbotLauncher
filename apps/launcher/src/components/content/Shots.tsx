// Bilder aus dem Spiel (F2): als Raster, groß mit Blättern, löschen mit „Rückgängig“. Für ein Profil
// und für die Galerie über alle.
import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { useT } from '../../i18n';
import { deleteShot, openFolder, restoreShot, type Shot } from '../../lib/content';
import { shotLarge, shotSmall } from '../../lib/pictures';
import { notify } from '../../stores/notices';
import { useNav } from '../../stores/navigation';
import { useProfileActions } from '../profiles/useProfiles';
import { Icon } from '../Icon';
import { Dialog } from '../ui';
import { useWhen } from '../useWhen';

export interface ShotOf extends Shot {
  /** Das Profil. */
  id: string;
  /** Sein Name; fehlt auf der Seite des Profils selbst. */
  profile?: string;
}

const PAGE = 60;
const keyOf = (s: ShotOf) => `${s.id}/${s.file}`;

export function ShotGrid({ shots }: { shots: ShotOf[] }) {
  const t = useT();
  const when = useWhen();
  const [open, setOpen] = useState<string | null>(null);
  const [shown, setShown] = useState(PAGE);
  const at = shots.findIndex((s) => keyOf(s) === open);
  return (
    <>
      <ul className="grid grid-cols-[repeat(auto-fill,minmax(calc(210*var(--u)),1fr))] gap-3">
        {shots.slice(0, shown).map((s) => (
          <li key={keyOf(s)}>
            <button type="button" aria-label={t('shot.open', { name: s.file })} onClick={() => setOpen(keyOf(s))} className="dbl-row block w-full cursor-pointer text-left hover:border-accent">
              <img src={shotSmall(s.id, s.file)} alt="" loading="lazy" decoding="async" className="aspect-video w-full bg-bg object-cover" />
              <span className="block truncate px-2 py-1.5 text-xs text-text-muted">
                {when(s.taken)}
                {s.profile && ` · ${s.profile}`}
              </span>
            </button>
          </li>
        ))}
      </ul>
      {shots.length > shown && (
        <div className="mt-4 text-center">
          <button type="button" onClick={() => setShown(shown + PAGE)} className="dbl-btn dbl-btn--second">
            {t('content.more')}
          </button>
        </div>
      )}
      {at >= 0 && <Large shots={shots} at={at} onMove={(n) => setOpen(shots[n] ? keyOf(shots[n]) : null)} onClose={() => setOpen(null)} />}
    </>
  );
}

function Large({ shots, at, onMove, onClose }: { shots: ShotOf[]; at: number; onMove: (n: number) => void; onClose: () => void }) {
  const t = useT();
  const when = useWhen();
  const qc = useQueryClient();
  const go = useNav((s) => s.go);
  const { run } = useProfileActions();
  const shot = shots[at] as ShotOf;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'ArrowLeft' && at > 0) onMove(at - 1);
      if (e.key === 'ArrowRight' && at < shots.length - 1) onMove(at + 1);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [at, onMove, shots.length]);
  const refresh = () => qc.invalidateQueries({ queryKey: ['shots'] });
  const remove = () =>
    run(async () => {
      const key = await deleteShot(shot.id, shot.file);
      // Weiter mit dem nächsten Bild, am Ende mit dem davor.
      onMove(at < shots.length - 1 ? at + 1 : at - 1);
      await refresh();
      notify(t('shot.trashed'), {
        undo: async () => {
          await restoreShot(shot.id, key);
          await refresh();
        },
      });
    });
  return (
    <Dialog title={[when(shot.taken), shot.profile].filter(Boolean).join(' · ')} onClose={onClose} width={1040}>
      <img src={shotLarge(shot.id, shot.file)} alt={shot.file} className="max-h-[calc(100vh-calc(210*var(--u)))] w-full bg-bg object-contain" />
      <div className="dbl-foot">
        <button type="button" disabled={at === 0} onClick={() => onMove(at - 1)} aria-label={t('shot.previous')} className="dbl-btn dbl-btn--second dbl-btn--icon">
          <Icon name="back" size={14} />
        </button>
        <span className="text-sm text-text-muted tabular-nums">
          {at + 1} / {shots.length}
        </span>
        <button type="button" disabled={at === shots.length - 1} onClick={() => onMove(at + 1)} aria-label={t('shot.next')} className="dbl-btn dbl-btn--second dbl-btn--icon">
          <Icon name="forward" size={14} />
        </button>
        <span className="flex-1" />
        {shot.profile && (
          <button
            type="button"
            onClick={() => {
              onClose();
              go('profile', { profile: shot.id, tab: 'shots' });
            }}
            className="dbl-btn dbl-btn--second"
          >
            {t('shot.toProfile')}
          </button>
        )}
        <button type="button" onClick={() => void run(() => openFolder(shot.id, 'screenshots'))} className="dbl-btn dbl-btn--second">
          <Icon name="folder" size={13} />
          {t('instanceSettings.openFolder')}
        </button>
        <button type="button" onClick={() => void remove()} className="dbl-btn dbl-btn--second dbl-btn--bad">
          <Icon name="trash" size={13} />
          {t('instances.delete')}
        </button>
      </div>
    </Dialog>
  );
}
